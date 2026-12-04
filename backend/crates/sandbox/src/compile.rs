use crate::{truncate_utf8, CompileOutcome, SandboxError, MAX_DIAGNOSTIC_BYTES};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

/// Compile user source code inside `work_dir` with CPU/file-size/wall-clock limits.
pub fn compile_command(
    work_dir: &Path,
    cmd_args: &[&str],
    cpu_limit_sec: u64,
) -> Result<CompileOutcome, SandboxError> {
    if cmd_args.is_empty() {
        return Err(SandboxError::Failed("empty compile command".into()));
    }

    let mut command = Command::new(cmd_args[0]);
    command
        .args(&cmd_args[1..])
        .current_dir(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("HOME", work_dir)
        .env("GOCACHE", work_dir.join(".gocache"))
        .env("GOPATH", work_dir.join(".gopath"))
        .env("TMPDIR", work_dir);

    #[cfg(target_os = "linux")]
    let compile_landlock = crate::landlock::PreparedLandlock::prepare_for_compile(work_dir);

    #[cfg(target_os = "linux")]
    unsafe {
        let cpu = cpu_limit_sec;
        command.pre_exec(move || {
            let cpu_lim = libc::rlimit {
                rlim_cur: cpu,
                rlim_max: cpu + 2,
            };
            libc::setrlimit(libc::RLIMIT_CPU, &cpu_lim);

            // Max compiled output file size: 64 MB
            let fsize = libc::rlimit {
                rlim_cur: 64 * 1024 * 1024,
                rlim_max: 64 * 1024 * 1024,
            };
            libc::setrlimit(libc::RLIMIT_FSIZE, &fsize);

            let core = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            libc::setrlimit(libc::RLIMIT_CORE, &core);

            libc::setsid();

            // Prevent compile-time #include </dev/random> or #include </data/problems/...> attacks
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
            let _ = compile_landlock.enforce();
            Ok(())
        });
    }

    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(cpu_limit_sec + 10);

    loop {
        if let Some(_status) = child.try_wait()? {
            let output = child.wait_with_output()?;
            let mut combined = Vec::new();
            combined.extend_from_slice(&output.stderr);
            if combined.is_empty() && !output.stdout.is_empty() {
                combined.extend_from_slice(&output.stdout);
            }
            return Ok(CompileOutcome {
                success: output.status.success(),
                output: truncate_utf8(&combined, MAX_DIAGNOSTIC_BYTES),
            });
        }
        if Instant::now() >= deadline {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
            return Ok(CompileOutcome {
                success: false,
                output: "Compilation timed out".to_string(),
            });
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Compile a Special Judge (`spj.c` or `spj.cc`) into `output_bin`, returning outcome + SHA-256 hex.
pub fn compile_spj(
    source_path: &Path,
    output_bin: &Path,
) -> Result<(CompileOutcome, Option<String>), SandboxError> {
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let compiler = match ext {
        "c" => "/usr/bin/gcc",
        "cc" | "cpp" | "cxx" => "/usr/bin/g++",
        _ => {
            return Err(SandboxError::Failed(
                "SPJ source must have .c, .cc, or .cpp extension".into(),
            ))
        }
    };

    let work_dir = source_path
        .parent()
        .ok_or_else(|| SandboxError::Failed("invalid spj source path".into()))?;
    let src_str = source_path
        .to_str()
        .ok_or_else(|| SandboxError::Failed("non-utf8 spj source path".into()))?;
    let out_str = output_bin
        .to_str()
        .ok_or_else(|| SandboxError::Failed("non-utf8 spj output path".into()))?;

    let args: Vec<&str> = if compiler.ends_with("g++") {
        vec![compiler, "-O2", "-std=c++17", src_str, "-o", out_str, "-lm"]
    } else {
        vec![compiler, "-O2", "-std=c11", src_str, "-o", out_str, "-lm"]
    };

    let outcome = compile_command(work_dir, &args, 20)?;
    if !outcome.success {
        return Ok((outcome, None));
    }

    let bin_bytes = std::fs::read(output_bin)?;
    let mut hasher = Sha256::new();
    hasher.update(&bin_bytes);
    let sha256 = hex::encode(hasher.finalize());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(output_bin, std::fs::Permissions::from_mode(0o755))?;
    }

    Ok((outcome, Some(sha256)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_work_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "hgoj-sandbox-test-{}-{}-{}",
            label,
            std::process::id(),
            id
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn compile_command_rejects_empty_args() {
        let dir = temp_work_dir("empty");
        let err = compile_command(&dir, &[], 5).unwrap_err();
        assert!(matches!(err, SandboxError::Failed(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compile_command_captures_success_stdout_and_failure_stderr() {
        let dir = temp_work_dir("cmd");

        let ok = compile_command(&dir, &["/bin/sh", "-c", "printf 'compiled ok'"], 5).unwrap();
        assert!(ok.success);
        assert_eq!(ok.output, "compiled ok");

        let fail = compile_command(
            &dir,
            &["/bin/sh", "-c", "echo 'syntax error' >&2; exit 2"],
            5,
        )
        .unwrap();
        assert!(!fail.success);
        assert!(fail.output.contains("syntax error"));

        let missing = compile_command(&dir, &["/nonexistent-hgoj-compiler-bin"], 5);
        assert!(matches!(missing, Err(SandboxError::Io(_))));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compile_spj_rejects_unsupported_extension() {
        let dir = temp_work_dir("spj-ext");
        let src = dir.join("spj.py");
        let bin = dir.join("spj");
        std::fs::write(&src, "print(1)").unwrap();

        let err = compile_spj(&src, &bin).unwrap_err();
        assert!(matches!(err, SandboxError::Failed(msg) if msg.contains(".c, .cc, or .cpp")));

        let no_ext = dir.join("spj");
        let err2 = compile_spj(&no_ext, &bin).unwrap_err();
        assert!(matches!(err2, SandboxError::Failed(_)));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
