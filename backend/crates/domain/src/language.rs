use serde::{Deserialize, Serialize};

/// Memory measurement strategy aligned with HUSTOJ/C judge_client.cc semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryMeasureMode {
    /// Read VmPeak from /proc/{pid}/status (C, C++, Python).
    VmPeak,
    /// Use rusage.ru_minflt * page_size (Java, Go, Node, etc. where virtual address reservation is large).
    MinFlt,
}

#[derive(Debug, Clone)]
pub struct LanguageSpec {
    pub id: i16,
    pub code: &'static str,
    pub name: &'static str,
    pub source_file: &'static str,
    pub compile_cmd: Option<&'static [&'static str]>,
    pub run_cmd: &'static [&'static str],
    pub memory_mode: MemoryMeasureMode,
    /// Additional time allowance in ms (e.g., JVM startup grace).
    pub time_bonus_ms: i32,
    /// Additional memory allowance in KB (e.g., JVM heap overhead).
    pub memory_bonus_kb: i32,
    /// Compile CPU time limit in seconds.
    pub compile_time_limit_sec: u64,
    /// Whether this runtime requires multiple threads / large address space (relaxed RLIMIT_AS).
    pub relaxed_as: bool,
    /// Max processes/threads for RLIMIT_NPROC (0 means no tight NPROC override or larger value for JVM/Go).
    pub max_procs: u64,
}

pub const LANG_C: i16 = 0;
pub const LANG_CPP: i16 = 1;
pub const LANG_JAVA: i16 = 3;
pub const LANG_PYTHON: i16 = 6;
pub const LANG_GO: i16 = 17;
pub const LANG_RUST: i16 = 21;

impl LanguageSpec {
    pub fn by_id(id: i16) -> Option<Self> {
        match id {
            LANG_C => Some(Self {
                id: LANG_C,
                code: "c",
                name: "C",
                source_file: "Main.c",
                compile_cmd: Some(&[
                    "/usr/bin/gcc",
                    "Main.c",
                    "-o",
                    "Main",
                    "-fno-asm",
                    "-Wall",
                    "-lm",
                    "--static",
                    "-std=c11",
                    "-DONLINE_JUDGE",
                ]),
                run_cmd: &["./Main"],
                memory_mode: MemoryMeasureMode::VmPeak,
                time_bonus_ms: 0,
                memory_bonus_kb: 0,
                compile_time_limit_sec: 15,
                relaxed_as: false,
                max_procs: 1,
            }),
            LANG_CPP => Some(Self {
                id: LANG_CPP,
                code: "cpp",
                name: "C++",
                source_file: "Main.cc",
                compile_cmd: Some(&[
                    "/usr/bin/g++",
                    "-fno-asm",
                    "-Wall",
                    "-O2",
                    "-std=c++17",
                    "-DONLINE_JUDGE",
                    "-o",
                    "Main",
                    "Main.cc",
                ]),
                run_cmd: &["./Main"],
                memory_mode: MemoryMeasureMode::VmPeak,
                time_bonus_ms: 0,
                memory_bonus_kb: 0,
                compile_time_limit_sec: 20,
                relaxed_as: false,
                max_procs: 1,
            }),
            LANG_JAVA => Some(Self {
                id: LANG_JAVA,
                code: "java",
                name: "Java",
                source_file: "Main.java",
                compile_cmd: Some(&["/usr/bin/javac", "-encoding", "UTF-8", "Main.java"]),
                run_cmd: &[
                    "/usr/bin/java",
                    "-Xms64m",
                    "-Xmx256m",
                    "-DONLINE_JUDGE=true",
                    "Main",
                ],
                memory_mode: MemoryMeasureMode::MinFlt,
                time_bonus_ms: 2000,
                memory_bonus_kb: 65536,
                compile_time_limit_sec: 30,
                relaxed_as: true,
                max_procs: 64,
            }),
            LANG_PYTHON => Some(Self {
                id: LANG_PYTHON,
                code: "python",
                name: "Python",
                source_file: "Main.py",
                compile_cmd: Some(&["/usr/bin/python3", "-m", "py_compile", "Main.py"]),
                run_cmd: &["/usr/bin/python3", "-I", "Main.py"],
                memory_mode: MemoryMeasureMode::VmPeak,
                time_bonus_ms: 0,
                memory_bonus_kb: 32768,
                compile_time_limit_sec: 15,
                relaxed_as: false,
                max_procs: 4,
            }),
            LANG_GO => Some(Self {
                id: LANG_GO,
                code: "go",
                name: "Go",
                source_file: "Main.go",
                compile_cmd: Some(&["/usr/bin/go", "build", "-o", "Main", "Main.go"]),
                run_cmd: &["./Main"],
                memory_mode: MemoryMeasureMode::MinFlt,
                time_bonus_ms: 0,
                memory_bonus_kb: 32768,
                compile_time_limit_sec: 30,
                relaxed_as: true,
                max_procs: 32,
            }),
            LANG_RUST => Some(Self {
                id: LANG_RUST,
                code: "rust",
                name: "Rust",
                source_file: "Main.rs",
                compile_cmd: Some(&[
                    "/usr/bin/rustc",
                    "--edition",
                    "2021",
                    "-O",
                    "-o",
                    "Main",
                    "Main.rs",
                ]),
                run_cmd: &["./Main"],
                memory_mode: MemoryMeasureMode::VmPeak,
                time_bonus_ms: 0,
                memory_bonus_kb: 0,
                compile_time_limit_sec: 30,
                relaxed_as: false,
                max_procs: 1,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_supported_languages_resolve_with_unique_ids_and_codes() {
        let ids = [LANG_C, LANG_CPP, LANG_JAVA, LANG_PYTHON, LANG_GO, LANG_RUST];
        let mut codes = HashSet::new();
        let mut names = HashSet::new();

        for id in ids {
            let spec = LanguageSpec::by_id(id).expect("supported language must resolve");
            assert_eq!(spec.id, id);
            assert!(codes.insert(spec.code), "duplicate code {}", spec.code);
            assert!(names.insert(spec.name), "duplicate name {}", spec.name);
            assert!(!spec.source_file.is_empty());
            assert!(!spec.run_cmd.is_empty());
            assert!(spec.compile_cmd.is_some());
            assert!(spec.compile_time_limit_sec >= 15);
            assert!(spec.max_procs >= 1);
        }

        assert!(LanguageSpec::by_id(-1).is_none());
        assert!(LanguageSpec::by_id(2).is_none());
        assert!(LanguageSpec::by_id(99).is_none());
    }

    #[test]
    fn language_runtime_profiles_match_expected_policies() {
        let c = LanguageSpec::by_id(LANG_C).unwrap();
        assert_eq!(c.code, "c");
        assert_eq!(c.memory_mode, MemoryMeasureMode::VmPeak);
        assert!(!c.relaxed_as);
        assert_eq!(c.max_procs, 1);

        let cpp = LanguageSpec::by_id(LANG_CPP).unwrap();
        assert_eq!(cpp.code, "cpp");
        assert_eq!(cpp.source_file, "Main.cc");
        assert!(!cpp.relaxed_as);

        let java = LanguageSpec::by_id(LANG_JAVA).unwrap();
        assert_eq!(java.memory_mode, MemoryMeasureMode::MinFlt);
        assert!(java.relaxed_as);
        assert!(java.time_bonus_ms > 0);
        assert!(java.memory_bonus_kb > 0);
        assert!(java.max_procs >= 32);

        let py = LanguageSpec::by_id(LANG_PYTHON).unwrap();
        assert_eq!(py.memory_mode, MemoryMeasureMode::VmPeak);
        assert!(py.run_cmd.contains(&"-I"));

        let go = LanguageSpec::by_id(LANG_GO).unwrap();
        assert_eq!(go.memory_mode, MemoryMeasureMode::MinFlt);
        assert!(go.relaxed_as);

        let rust = LanguageSpec::by_id(LANG_RUST).unwrap();
        assert_eq!(rust.code, "rust");
        assert_eq!(rust.source_file, "Main.rs");
        assert_eq!(rust.memory_mode, MemoryMeasureMode::VmPeak);
        assert!(!rust.relaxed_as);
        assert_eq!(rust.max_procs, 1);
    }
}
