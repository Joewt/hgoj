pub mod compile;
#[cfg(target_os = "linux")]
pub mod landlock;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub mod seccomp;
#[cfg(target_os = "linux")]
pub mod syscalls;

use hgoj_domain::MemoryMeasureMode;
use std::path::PathBuf;

pub const MAX_DIAGNOSTIC_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct SandboxConfig {
    pub judge_uid: u32,
    pub judge_gid: u32,
    pub use_chroot: bool,
    pub use_ptrace: bool,
    pub use_seccomp: bool,
    pub use_landlock: bool,
    pub cpu_compensation: f64,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            judge_uid: 1536,
            judge_gid: 1536,
            use_chroot: false,
            use_ptrace: true,
            use_seccomp: true,
            use_landlock: true,
            cpu_compensation: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompileOutcome {
    pub success: bool,
    pub output: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Ok,
    TimeLimitExceeded,
    MemoryLimitExceeded,
    OutputLimitExceeded,
    RuntimeError,
}

#[derive(Debug, Clone)]
pub struct RunRequest {
    pub work_dir: PathBuf,
    pub cmd: Vec<String>,
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub error_path: PathBuf,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub max_output_bytes: u64,
    pub memory_mode: MemoryMeasureMode,
    pub language_id: i16,
    pub relaxed_as: bool,
    pub max_procs: u64,
}

#[derive(Debug, Clone)]
pub struct RunOutcome {
    pub status: RunStatus,
    pub time_ms: i32,
    pub memory_kb: i32,
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    pub denied_syscall: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("sandbox execution is only supported on Linux (current OS cannot run ptrace/rlimit sandbox)")]
    UnsupportedPlatform,
    #[error("sandbox failure: {0}")]
    Failed(String),
}

pub fn run_sandboxed(config: &SandboxConfig, req: &RunRequest) -> Result<RunOutcome, SandboxError> {
    #[cfg(target_os = "linux")]
    {
        linux::run_sandboxed(config, req)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (config, req);
        Err(SandboxError::UnsupportedPlatform)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpjMode {
    /// Traditional HUSTOJ SPJ: `spj <in> <expected_out> <user_out>`, exit 0 = AC
    Hustoj,
    /// Codeforces testlib.h checker (`tpj`): `tpj <in> <user_out> <expected_out>`,
    /// exit 0 = AC, exit 7 = partial points ("points <val>" on stderr)
    Testlib,
}

#[derive(Debug, Clone)]
pub struct SpjOutcome {
    pub accepted: bool,
    /// Normalized score in `0.0..=1.0` when testlib returns exit code 7 (`_points`)
    pub partial_score: Option<f64>,
    pub message: Option<String>,
}

// Mirrors `linux::run_spj`: the checker invocation is naturally 8 parameters.
#[allow(clippy::too_many_arguments)]
pub fn run_spj(
    config: &SandboxConfig,
    spj_bin: &std::path::Path,
    mode: SpjMode,
    in_file: &std::path::Path,
    expected_out: &std::path::Path,
    user_out: &std::path::Path,
    work_dir: &std::path::Path,
    timeout_sec: u64,
) -> Result<SpjOutcome, SandboxError> {
    #[cfg(target_os = "linux")]
    {
        linux::run_spj(
            config,
            spj_bin,
            mode,
            in_file,
            expected_out,
            user_out,
            work_dir,
            timeout_sec,
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (
            config,
            spj_bin,
            mode,
            in_file,
            expected_out,
            user_out,
            work_dir,
            timeout_sec,
        );
        Err(SandboxError::UnsupportedPlatform)
    }
}

pub fn truncate_utf8(bytes: &[u8], max_bytes: usize) -> String {
    if bytes.len() <= max_bytes {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut s = String::from_utf8_lossy(&bytes[..max_bytes]).into_owned();
    s.push_str("\n...[output truncated]");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_config_defaults_are_hardened() {
        let cfg = SandboxConfig::default();
        assert_eq!(cfg.judge_uid, 1536);
        assert_eq!(cfg.judge_gid, 1536);
        assert!(!cfg.use_chroot);
        assert!(cfg.use_ptrace);
        assert!(cfg.use_seccomp);
        assert!(cfg.use_landlock);
        assert!((cfg.cpu_compensation - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn truncate_utf8_handles_exact_overflow_and_multibyte() {
        assert_eq!(truncate_utf8(b"", 10), "");
        assert_eq!(truncate_utf8(b"hello", 5), "hello");
        assert_eq!(truncate_utf8(b"hello", 10), "hello");
        let truncated = truncate_utf8(b"abcdef", 3);
        assert_eq!(truncated, "abc\n...[output truncated]");

        // Multi-byte UTF-8 character cut mid-sequence should not panic
        let utf8 = "你好世界".as_bytes();
        let cut = truncate_utf8(utf8, 4);
        assert!(cut.ends_with("\n...[output truncated]"));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn non_linux_platform_returns_unsupported_error() {
        use std::path::Path;

        let cfg = SandboxConfig::default();
        let req = RunRequest {
            work_dir: PathBuf::from("/tmp"),
            cmd: vec!["./Main".into()],
            input_path: PathBuf::from("/tmp/in"),
            output_path: PathBuf::from("/tmp/out"),
            error_path: PathBuf::from("/tmp/err"),
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            max_output_bytes: 1024,
            memory_mode: MemoryMeasureMode::VmPeak,
            language_id: 1,
            relaxed_as: false,
            max_procs: 1,
        };
        assert!(matches!(
            run_sandboxed(&cfg, &req),
            Err(SandboxError::UnsupportedPlatform)
        ));
        assert!(matches!(
            run_spj(
                &cfg,
                Path::new("/tmp/spj"),
                SpjMode::Hustoj,
                Path::new("/tmp/in"),
                Path::new("/tmp/exp"),
                Path::new("/tmp/usr"),
                Path::new("/tmp"),
                5
            ),
            Err(SandboxError::UnsupportedPlatform)
        ));
    }
}
