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
