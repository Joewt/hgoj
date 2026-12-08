//! 六语言本地编译运行端到端集成测试（C / C++ / Python / Java / Go / Rust）。
//!
//! 默认对宿主已安装的全部语言执行真实编译 + stdin 注入 + stdout 断言；
//! 设置 `HGOJ_REQUIRE_ALL_LANGS=1` 时要求全部 6 种语言均必须就绪（用于 CI 全量工具链验收）。

use std::fs;

use hgoj_tauri::runner::compile_and_run_local;
use hgoj_tauri::toolchains::ToolchainManager;
use hgoj_tauri::workspace::WorkspaceManager;

struct LangCase {
    code: &'static str,
    main_file: &'static str,
    source: &'static str,
    stdin: &'static str,
    expected_stdout: &'static str,
}

const CASES: &[LangCase] = &[
    LangCase {
        code: "c",
        main_file: "main.c",
        source: r#"#include <stdio.h>
int main(void) {
    int a = 0, b = 0;
    if (scanf("%d %d", &a, &b) == 2) {
        printf("%d\n", a + b);
    }
    return 0;
}
"#,
        stdin: "3 4\n",
        expected_stdout: "7",
    },
    LangCase {
        code: "cpp",
        main_file: "main.cpp",
        source: r#"#include <iostream>
int main() {
    int a = 0, b = 0;
    if (std::cin >> a >> b) {
        std::cout << (a + b) << "\n";
    }
    return 0;
}
"#,
        stdin: "10 20\n",
        expected_stdout: "30",
    },
    LangCase {
        code: "python",
        main_file: "main.py",
        source: r#"import sys
parts = sys.stdin.read().split()
a, b = int(parts[0]), int(parts[1])
label = parts[2] if len(parts) > 2 else ""
print(f"{a + b} {label}".strip())
"#,
        stdin: "15 27 你好\n",
        expected_stdout: "42 你好",
    },
    LangCase {
        code: "java",
        main_file: "Main.java",
        source: r#"import java.util.*;
public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        int a = sc.nextInt();
        int b = sc.nextInt();
        System.out.println(a + b);
    }
}
"#,
        stdin: "7 8\n",
        expected_stdout: "15",
    },
    LangCase {
        code: "go",
        main_file: "main.go",
        source: r#"package main
import "fmt"
func main() {
    var a, b int
    fmt.Scan(&a, &b)
    fmt.Println(a + b)
}
"#,
        stdin: "100 23\n",
        expected_stdout: "123",
    },
    LangCase {
        code: "rust",
        main_file: "main.rs",
        source: r#"use std::io::{self, Read};
fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut it = input.split_whitespace();
    let a: i64 = it.next().unwrap().parse().unwrap();
    let b: i64 = it.next().unwrap().parse().unwrap();
    println!("{}", a + b);
}
"#,
        stdin: "19 23\n",
        expected_stdout: "42",
    },
];

#[tokio::test]
async fn workbench_compiles_and_runs_available_languages_end_to_end() {
    let require_all = std::env::var("HGOJ_REQUIRE_ALL_LANGS").ok().as_deref() == Some("1");
    let tmp = std::env::temp_dir().join(format!("hgoj-wb-e2e-{}", rand::random::<u64>()));
    let tc = ToolchainManager::from_roots(
        tmp.join("bundled"),
        tmp.join("writable"),
        std::env::var("HGOJ_TOOLCHAIN_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(Into::into),
    );
    let ws = WorkspaceManager::from_base_dir(tmp.join("workspaces"));

    let mut passed_langs = Vec::new();
    let mut skipped_langs = Vec::new();

    for case in CASES {
        let resolved = tc.resolve_language(case.code);
        if resolved.compiler.is_none() {
            if require_all {
                panic!(
                    "HGOJ_REQUIRE_ALL_LANGS=1 but compiler for '{}' is missing",
                    case.code
                );
            }
            skipped_langs.push(case.code);
            continue;
        }

        let ws_id = format!("p-e2e-{}", case.code);
        ws.init_workspace(&ws_id, case.code, case.source, None)
            .unwrap();
        let cwd = ws.resolve_workspace_dir(&ws_id).unwrap();
        let src = ws.resolve_file_path(&ws_id, case.main_file).unwrap();

        let res = compile_and_run_local(&tc, case.code, &src, &cwd, case.stdin, 15, 1024).await;
        assert!(
            res.compile.ok,
            "[{}] compile failed: stderr={} error={:?}",
            case.code, res.compile.stderr, res.compile.error
        );
        let run = res
            .run
            .unwrap_or_else(|| panic!("[{}] missing run output", case.code));
        assert_eq!(
            run.exit_code,
            Some(0),
            "[{}] non-zero exit: stderr={}",
            case.code,
            run.stderr
        );
        assert_eq!(
            run.stdout.trim(),
            case.expected_stdout,
            "[{}] unexpected stdout",
            case.code
        );
        passed_langs.push(case.code);
    }

    // Verify structured diagnostics when compiling broken C++ source (if C++ compiler exists)
    if tc.resolve_language("cpp").compiler.is_some() {
        let ws_id = "p-e2e-cpp-err";
        ws.init_workspace(ws_id, "cpp", "int main() { missing_ident = 1; }\n", None)
            .unwrap();
        let cwd = ws.resolve_workspace_dir(ws_id).unwrap();
        let src = ws.resolve_file_path(ws_id, "main.cpp").unwrap();
        let res = compile_and_run_local(&tc, "cpp", &src, &cwd, "", 10, 512).await;
        assert!(!res.compile.ok, "broken C++ must fail compilation");
        assert!(
            !res.compile.diagnostics.is_empty(),
            "expected structured diagnostics, stderr={}",
            res.compile.stderr
        );
    }

    eprintln!(
        "[workbench_e2e] passed={passed_langs:?} skipped={skipped_langs:?} require_all={require_all}"
    );
    assert!(
        !passed_langs.is_empty(),
        "expected at least one host language toolchain to execute"
    );

    let _ = fs::remove_dir_all(&tmp);
}
