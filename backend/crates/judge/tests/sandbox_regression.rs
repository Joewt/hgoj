//! Linux sandbox & judge core end-to-end regression suite.
//! Run inside Linux container (e.g. Debian Bookworm with g++, python3, default-jdk-headless, golang-go):
//!   cargo test -p hgoj-judge --test sandbox_regression -- --nocapture

#[cfg(target_os = "linux")]
mod linux_tests {
    use hgoj_domain::language::{LANG_CPP, LANG_GO, LANG_JAVA, LANG_PYTHON, LANG_RUST};
    use hgoj_domain::{
        CustomRunDispatchPayload, JudgeResult, ScoringMode, SubmissionDispatchPayload,
        SubmissionJudgeOutcome, SubtaskSpec,
    };
    use hgoj_judge::runner::{execute_custom_run, execute_judge_job, JudgeRunnerConfig};
    use hgoj_sandbox::compile::compile_spj;
    use hgoj_sandbox::SandboxConfig;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

    static NEXT_SUB_ID: AtomicI64 = AtomicI64::new(1);

    struct TestEnv {
        root: PathBuf,
        problems_dir: PathBuf,
        work_dir: PathBuf,
    }

    impl TestEnv {
        fn new(tag: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("hgoj_judge_reg_{}_{}", tag, std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let problems_dir = root.join("problems");
            let work_dir = root.join("work");
            std::fs::create_dir_all(&problems_dir).unwrap();
            std::fs::create_dir_all(&work_dir).unwrap();
            Self {
                root,
                problems_dir,
                work_dir,
            }
        }

        fn add_problem(&self, pid: i64, cases: &[(&str, &str, &str)]) {
            let pdir = self.problems_dir.join(pid.to_string());
            std::fs::create_dir_all(&pdir).unwrap();
            for (name, input, expected) in cases {
                std::fs::write(pdir.join(format!("{}.in", name)), input).unwrap();
                std::fs::write(pdir.join(format!("{}.out", name)), expected).unwrap();
            }
        }

        fn add_spj(&self, pid: i64, spj_cc: &str) -> String {
            let pdir = self.problems_dir.join(pid.to_string());
            std::fs::create_dir_all(&pdir).unwrap();
            let src = pdir.join("spj.cc");
            let bin = pdir.join("spj");
            std::fs::write(&src, spj_cc).unwrap();
            let (outcome, sha) = compile_spj(&src, &bin).unwrap();
            assert!(outcome.success, "SPJ compile failed: {}", outcome.output);
            sha.expect("spj sha256")
        }

        fn add_tpj(&self, pid: i64, tpj_cc: &str) -> String {
            let pdir = self.problems_dir.join(pid.to_string());
            std::fs::create_dir_all(&pdir).unwrap();
            let src = pdir.join("tpj.cc");
            let bin = pdir.join("tpj");
            std::fs::write(&src, tpj_cc).unwrap();
            let (outcome, sha) = compile_spj(&src, &bin).unwrap();
            assert!(outcome.success, "TPJ compile failed: {}", outcome.output);
            sha.expect("tpj sha256")
        }

        fn cfg(&self) -> JudgeRunnerConfig {
            JudgeRunnerConfig {
                work_root_dir: self.work_dir.clone(),
                sandbox: SandboxConfig {
                    judge_uid: 1536,
                    judge_gid: 1536,
                    use_chroot: false,
                    use_ptrace: true,
                    use_seccomp: true,
                    use_landlock: true,
                    cpu_compensation: 1.0,
                },
                oi_mode: false,
                use_max_time: true,
                max_total_time_ms: 15_000,
            }
        }

        fn run_job(
            &self,
            pid: i64,
            lang: i16,
            source: &str,
            time_limit_ms: i32,
            memory_limit_kb: i32,
            spj_sha: Option<String>,
        ) -> SubmissionJudgeOutcome {
            let job = SubmissionDispatchPayload {
                id: NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst),
                user_id: 1,
                problem_id: pid,
                contest_id: None,
                language_id: lang,
                source: source.to_string(),
                time_limit_ms,
                memory_limit_kb,
                is_special_judge: spj_sha.is_some(),
                spj_type: if spj_sha.is_some() {
                    "hustoj".to_string()
                } else {
                    "none".to_string()
                },
                spj_sha256: spj_sha,
                testdata_sha256: None,
                judge_attempts: 1,
                scoring_mode: None,
                subtasks: vec![],
            };
            let pdir = self.problems_dir.join(pid.to_string());
            let cancel = AtomicBool::new(false);
            execute_judge_job(&self.cfg(), &pdir, &job, &cancel, |_, _, _, _| {})
                .expect("execute_judge_job failed")
        }
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn cpp_all_verdicts_and_security() {
        let env = TestEnv::new("cpp");
        env.add_problem(
            1001,
            &[("01", "1 2\n", "3\n"), ("02", "100 250\n", "350\n")],
        );

        // 1. AC
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"#include <iostream>
int main(){ long long a,b; if(std::cin>>a>>b) std::cout<<(a+b)<<"\n"; return 0; }"#,
            1000,
            65536,
            None,
        );
        assert_eq!(
            res.result,
            JudgeResult::Accepted,
            "detail={:?} err={:?}",
            res.judge_detail,
            res.runtime_output
        );
        assert_eq!(res.judge_detail.len(), 2);

        // 2. WA
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"#include <iostream>
int main(){ long long a,b; std::cin>>a>>b; std::cout<<(a+b+1)<<"\n"; }"#,
            1000,
            65536,
            None,
        );
        assert_eq!(res.result, JudgeResult::WrongAnswer);

        // 3. PE (extra leading newline before token)
        env.add_problem(1002, &[("01", "1 2\n", "1 2\n")]);
        let res = env.run_job(
            1002,
            LANG_CPP,
            r#"#include <iostream>
int main(){ std::cout<<"1   2\n"; }"#,
            1000,
            65536,
            None,
        );
        assert_eq!(res.result, JudgeResult::PresentationError);

        // 4. CE
        let res = env.run_job(1001, LANG_CPP, "int main( { bad syntax", 1000, 65536, None);
        assert_eq!(res.result, JudgeResult::CompileError);
        assert!(!res.compile_output.as_deref().unwrap_or("").is_empty());

        // 5. TLE (CPU spin)
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"int main(){ volatile unsigned long long x = 0; while(1) x++; }"#,
            500,
            65536,
            None,
        );
        assert_eq!(res.result, JudgeResult::TimeLimitExceeded);

        // 6. MLE (allocate & touch 80MB under 32MB limit; use runtime input + volatile writes
        // so modern GCC -O2 cannot elide the heap allocation)
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"#include <cstdlib>
#include <iostream>
int main(){
    int a = 0;
    std::cin >> a;
    size_t sz = (size_t)(80 + (a & 1)) * 1024 * 1024;
    volatile char* p = static_cast<volatile char*>(std::malloc(sz));
    if (!p) return 1;
    for (size_t i = 0; i < sz; i += 4096) p[i] = static_cast<char>(a + i);
    std::cout << (int)p[sz - 4096] << "\n";
}"#,
            2000,
            32768,
            None,
        );
        assert_eq!(
            res.result,
            JudgeResult::MemoryLimitExceeded,
            "got {:?} mem={} note={:?}",
            res.result,
            res.memory_kb,
            res.runtime_output
        );

        // 7. OLE (print > 200KB when expected out is 2 bytes)
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"#include <cstdio>
int main(){ for(int i=0;i<200000;i++) puts("0123456789"); }"#,
            2000,
            65536,
            None,
        );
        assert_eq!(res.result, JudgeResult::OutputLimitExceeded);

        // 8. RE (segfault)
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"int main(){ int *p = nullptr; *p = 42; return 0; }"#,
            1000,
            65536,
            None,
        );
        assert_eq!(res.result, JudgeResult::RuntimeError);

        // 9. Malicious: fork() blocked by ptrace syscall whitelist -> RE
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"#include <unistd.h>
int main(){ while(1) fork(); }"#,
            1000,
            65536,
            None,
        );
        assert_eq!(
            res.result,
            JudgeResult::RuntimeError,
            "fork bomb should be RE: {:?}",
            res.runtime_output
        );

        // 10. Malicious: socket() blocked by ptrace syscall whitelist -> RE
        let res = env.run_job(
            1001,
            LANG_CPP,
            r#"#include <sys/socket.h>
int main(){ int fd = socket(AF_INET, SOCK_STREAM, 0); return fd < 0 ? 1 : 0; }"#,
            1000,
            65536,
            None,
        );
        assert_eq!(
            res.result,
            JudgeResult::RuntimeError,
            "socket should be RE: {:?}",
            res.runtime_output
        );
    }

    #[test]
    fn special_judge_accepts_and_rejects() {
        let env = TestEnv::new("spj");
        env.add_problem(2001, &[("01", "10\n", "3.14159265\n")]);
        let sha = env.add_spj(
            2001,
            r#"#include <cmath>
#include <fstream>
int main(int argc, char** argv) {
    if (argc < 4) return 1;
    std::ifstream fexp(argv[2]), fusr(argv[3]);
    double a = 0, b = 0;
    if (!(fexp >> a) || !(fusr >> b)) return 1;
    return std::fabs(a - b) <= 1e-4 ? 0 : 1;
}"#,
        );

        let ac = env.run_job(
            2001,
            LANG_CPP,
            r#"#include <iostream>
int main(){ std::cout << "3.14160\n"; }"#,
            1000,
            65536,
            Some(sha.clone()),
        );
        assert_eq!(ac.result, JudgeResult::Accepted);

        let wa = env.run_job(
            2001,
            LANG_CPP,
            r#"#include <iostream>
int main(){ std::cout << "3.15\n"; }"#,
            1000,
            65536,
            Some(sha),
        );
        assert_eq!(wa.result, JudgeResult::WrongAnswer);
    }

    #[test]
    fn multi_language_python_java_go() {
        let env = TestEnv::new("multilang");
        env.add_problem(3001, &[("01", "7 8\n", "15\n")]);

        if Path::new("/usr/bin/python3").exists() {
            let py_ac = env.run_job(
                3001,
                LANG_PYTHON,
                "a, b = map(int, input().split())\nprint(a + b)\n",
                2000,
                131072,
                None,
            );
            assert_eq!(
                py_ac.result,
                JudgeResult::Accepted,
                "py err={:?}",
                py_ac.runtime_output
            );
        }

        if Path::new("/usr/bin/javac").exists() && Path::new("/usr/bin/java").exists() {
            let java_ac = env.run_job(
                3001,
                LANG_JAVA,
                r#"import java.util.Scanner;
public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        System.out.println(sc.nextInt() + sc.nextInt());
    }
}"#,
                3000,
                262144,
                None,
            );
            assert_eq!(
                java_ac.result,
                JudgeResult::Accepted,
                "java err={:?}",
                java_ac.runtime_output
            );
        }

        if Path::new("/usr/bin/go").exists() {
            let go_ac = env.run_job(
                3001,
                LANG_GO,
                r#"package main
import "fmt"
func main() {
    var a, b int
    fmt.Scan(&a, &b)
    fmt.Println(a + b)
}"#,
                3000,
                262144,
                None,
            );
            assert_eq!(
                go_ac.result,
                JudgeResult::Accepted,
                "go err={:?}",
                go_ac.runtime_output
            );
        }

        if Path::new("/usr/bin/rustc").exists() {
            let rust_ac = env.run_job(
                3001,
                LANG_RUST,
                r#"use std::io::{self, Read};
fn main() {
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace().map(|v| v.parse::<i64>().unwrap());
    println!("{}", it.next().unwrap() + it.next().unwrap());
}
"#,
                3000,
                262144,
                None,
            );
            assert_eq!(
                rust_ac.result,
                JudgeResult::Accepted,
                "rust err={:?}",
                rust_ac.runtime_output
            );
        }
    }

    #[test]
    fn seccomp_blocks_socket_even_without_ptrace_and_landlock_blocks_etc_passwd() {
        let env = TestEnv::new("hardening");
        env.add_problem(4001, &[("01", "\n", "BLOCKED\n")]);

        // 1. Verify Landlock blocks reading /etc/passwd when kernel supports Landlock
        let landlock_res = env.run_job(
            4001,
            LANG_CPP,
            r#"#include <fstream>
#include <iostream>
int main() {
    std::ifstream f("/etc/passwd");
    if (f.is_open()) { std::cout << "LEAKED\n"; } else { std::cout << "BLOCKED\n"; }
}"#,
            1000,
            65536,
            None,
        );
        // Check whether kernel supports Landlock (ABI >= 1)
        let abi = unsafe { libc::syscall(444, std::ptr::null::<libc::c_void>(), 0usize, 1u32) };
        if abi >= 1 {
            assert_eq!(
                landlock_res.result,
                JudgeResult::Accepted,
                "Landlock ABI {} active, /etc/passwd MUST be blocked! detail={:?}",
                abi,
                landlock_res.judge_detail
            );
        }

        // 2. Verify seccomp-bpf blocks socket() independently with ptrace DISABLED
        let mut cfg = env.cfg();
        cfg.sandbox.use_ptrace = false;
        cfg.sandbox.use_seccomp = true;
        let job = SubmissionDispatchPayload {
            id: NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst),
            user_id: 1,
            problem_id: 4001,
            contest_id: None,
            language_id: LANG_CPP,
            source: r#"#include <sys/socket.h>
int main(){ int fd = socket(AF_INET, SOCK_STREAM, 0); return fd < 0 ? 1 : 0; }"#
                .to_string(),
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            spj_type: "none".to_string(),
            spj_sha256: None,
            testdata_sha256: None,
            judge_attempts: 1,
            scoring_mode: None,
            subtasks: vec![],
        };
        let cancel = AtomicBool::new(false);
        let seccomp_res = execute_judge_job(
            &cfg,
            &env.problems_dir.join("4001"),
            &job,
            &cancel,
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(
            seccomp_res.result,
            JudgeResult::RuntimeError,
            "seccomp-bpf must kill socket() with SIGSYS even when ptrace=false: {:?}",
            seccomp_res.runtime_output
        );
    }

    #[test]
    fn v12_compile_landlock_testlib_subtask_and_custom_run() {
        let env = TestEnv::new("v12");

        // 1. Compile-time Landlock blocks #include </etc/passwd>
        env.add_problem(5001, &[("01", "\n", "ok\n")]);
        let abi = unsafe { libc::syscall(444, std::ptr::null::<libc::c_void>(), 0usize, 1u32) };
        if abi >= 1 {
            let ce = env.run_job(
                5001,
                LANG_CPP,
                "#include </etc/passwd>\nint main(){ return 0; }\n",
                1000,
                65536,
                None,
            );
            assert_eq!(
                ce.result,
                JudgeResult::CompileError,
                "compile-time Landlock must block #include </etc/passwd>: {:?}",
                ce.compile_output
            );
            let out = ce.compile_output.as_deref().unwrap_or("");
            assert!(
                !out.contains("root:x:0:0"),
                "compiler error output must NEVER leak /etc/passwd contents! got: {}",
                out
            );
        }

        // 2. Testlib `tpj` partial score (exit code 7 + stderr "points 0.6") in OI mode
        env.add_problem(5002, &[("01", "10\n", "10\n")]);
        let tpj_sha = env.add_tpj(
            5002,
            r#"#include <cstdio>
#include <fstream>
int main(int argc, char** argv) {
    // testlib argv: <in> <user_out> <ans>
    if (argc < 4) return 3;
    std::ifstream fu(argv[2]), fa(argv[3]);
    int u = 0, a = 0;
    if (!(fu >> u) || !(fa >> a)) return 1;
    if (u == a) return 0;
    if (u == a / 2) {
        std::fprintf(stderr, "points 0.6 half credit\n");
        return 7;
    }
    return 1;
}"#,
        );
        let mut oi_cfg = env.cfg();
        oi_cfg.oi_mode = true;
        let tpj_job = SubmissionDispatchPayload {
            id: NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst),
            user_id: 1,
            problem_id: 5002,
            contest_id: None,
            language_id: LANG_CPP,
            source: "#include <iostream>\nint main(){ std::cout << 5 << \"\\n\"; }\n".to_string(),
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: true,
            spj_type: "testlib".to_string(),
            spj_sha256: Some(tpj_sha),
            testdata_sha256: None,
            judge_attempts: 1,
            scoring_mode: None,
            subtasks: vec![],
        };
        let cancel = AtomicBool::new(false);
        let tpj_res = execute_judge_job(
            &oi_cfg,
            &env.problems_dir.join("5002"),
            &tpj_job,
            &cancel,
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(tpj_res.result, JudgeResult::WrongAnswer);
        let rate = tpj_res.pass_rate.expect("pass_rate in OI mode");
        assert!(
            (rate - 0.6).abs() < 1e-6,
            "expected testlib partial score 0.6, got {} detail={:?}",
            rate,
            tpj_res.judge_detail
        );

        // 3. Subtask bundled scoring: sub1.01 passes, sub1.02 fails -> sub1=0; sub2.01 passes -> sub2=1 => pass_rate=0.5
        env.add_problem(
            5003,
            &[
                ("sub1.01", "1\n", "1\n"),
                ("sub1.02", "2\n", "2\n"),
                ("sub2.01", "3\n", "3\n"),
            ],
        );
        let sub_job = SubmissionDispatchPayload {
            id: NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst),
            user_id: 1,
            problem_id: 5003,
            contest_id: None,
            language_id: LANG_CPP,
            source: "#include <iostream>\nint main(){ int x; std::cin>>x; std::cout<<(x==2?99:x)<<\"\\n\"; }\n"
                .to_string(),
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            spj_type: "none".to_string(),
            spj_sha256: None,
            testdata_sha256: None,
            judge_attempts: 1,
            scoring_mode: None,
            subtasks: vec![],
        };
        let sub_res = execute_judge_job(
            &oi_cfg,
            &env.problems_dir.join("5003"),
            &sub_job,
            &cancel,
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(sub_res.result, JudgeResult::WrongAnswer);
        let sub_rate = sub_res.pass_rate.expect("subtask pass_rate");
        assert!(
            (sub_rate - 0.5).abs() < 1e-6,
            "expected subtask bundled pass_rate 0.5, got {}",
            sub_rate
        );

        // 3b. Explicit subtask points + dependency gating
        env.add_problem(
            5004,
            &[
                ("subA.01", "1\n", "1\n"),
                ("subA.02", "2\n", "2\n"),
                ("subB.01", "3\n", "3\n"),
            ],
        );
        let explicit_specs = vec![
            SubtaskSpec {
                key: "A".into(),
                points: 30,
                depends_on: vec![],
                cases: vec!["subA.01".into(), "subA.02".into()],
            },
            SubtaskSpec {
                key: "B".into(),
                points: 70,
                depends_on: vec!["A".into()],
                cases: vec!["subB.01".into()],
            },
        ];
        let mut explicit_job = SubmissionDispatchPayload {
            id: NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst),
            user_id: 1,
            problem_id: 5004,
            contest_id: None,
            language_id: LANG_CPP,
            source:
                "#include <iostream>\nint main(){ int x; std::cin>>x; std::cout<<0<<\"\\n\"; }\n"
                    .to_string(),
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            spj_type: "none".to_string(),
            spj_sha256: None,
            testdata_sha256: None,
            judge_attempts: 1,
            scoring_mode: Some(ScoringMode::Subtask),
            subtasks: explicit_specs.clone(),
        };
        let failed = execute_judge_job(
            &oi_cfg,
            &env.problems_dir.join("5004"),
            &explicit_job,
            &cancel,
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(failed.result, JudgeResult::WrongAnswer);
        assert_eq!(failed.score, 0.0);
        assert_eq!(failed.score_max, 100);
        let b = failed.subtasks.iter().find(|s| s.key == "B").unwrap();
        assert!(!b.depends_on_met, "B must be skipped when A is not solved");

        explicit_job.source =
            "#include <iostream>\nint main(){ int x; std::cin>>x; std::cout<<x<<\"\\n\"; }\n"
                .to_string();
        explicit_job.id = NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst);
        let passed = execute_judge_job(
            &oi_cfg,
            &env.problems_dir.join("5004"),
            &explicit_job,
            &cancel,
            |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(passed.result, JudgeResult::Accepted);
        assert_eq!(passed.score, 100.0);
        assert_eq!(passed.score_max, 100);
        assert!(passed.subtasks.iter().all(|s| s.solved && s.depends_on_met));

        // 4. Online custom run returns stdout & timing
        let run = CustomRunDispatchPayload {
            id: NEXT_SUB_ID.fetch_add(1, Ordering::SeqCst),
            user_id: 1,
            language_id: LANG_CPP,
            source: "#include <iostream>\nint main(){ long long a,b; std::cin>>a>>b; std::cout<<(a*b)<<\"\\n\"; }\n"
                .to_string(),
            input_text: "6 7\n".to_string(),
        };
        let custom_res = execute_custom_run(&env.cfg(), &run).unwrap();
        assert_eq!(custom_res.result, JudgeResult::Accepted);
        assert_eq!(custom_res.stdout_text.as_deref().map(str::trim), Some("42"));
    }
}
