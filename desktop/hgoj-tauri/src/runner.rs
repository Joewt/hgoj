//! 6 种判题语言本地编译/运行引擎与格式化器（严格对齐 `backend/crates/domain/src/language.rs`）：
//! - C (`c`):      `gcc -std=c11 -Wall -DONLINE_JUDGE` + `-lm`
//! - C++ (`cpp`):  `g++ -std=c++17 -Wall -DONLINE_JUDGE`（三平台统一 GCC 14）
//! - Python:       `python3 -I` + `PYTHONUTF8=1`
//! - Java:         `javac -encoding UTF-8 Main.java` + `java -DONLINE_JUDGE=true Main`
//! - Go:           `go build`
//! - Rust:         `rustc --edition 2021`

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::process::{MAX_OUTPUT_BYTES, ProcessRunOutput, RunLimits, run_bounded_command};
use crate::toolchains::ToolchainManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileDiagnostic {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalCompileResult {
    pub ok: bool,
    pub command: String,
    pub stdout: String,
    pub stderr: String,
    pub elapsed_ms: u64,
    pub diagnostics: Vec<CompileDiagnostic>,
    pub binary_path: Option<String>,
    pub temp_dir: Option<String>,
    pub fallback_to_cloud: bool,
    pub missing_pack: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalRunResult {
    pub compile: LocalCompileResult,
    pub run: Option<ProcessRunOutput>,
}

/// 仅编译（支持调试模式 `-g -O0` / `rustc -g`），输出临时产物目录供运行或 DAP 调试使用。
pub async fn compile_workspace_file(
    toolchains: &ToolchainManager,
    lang_code: &str,
    source_path: &Path,
    cwd: &Path,
    debug_symbols: bool,
) -> LocalCompileResult {
    let resolved = toolchains.resolve_language(lang_code);
    if !resolved.integrity_ok {
        return LocalCompileResult {
            ok: false,
            command: String::new(),
            stdout: String::new(),
            stderr: String::new(),
            elapsed_ms: 0,
            diagnostics: Vec::new(),
            binary_path: None,
            temp_dir: None,
            fallback_to_cloud: true,
            missing_pack: None,
            error: resolved
                .error
                .or_else(|| Some("工具链校验失败，请修复或降级云端运行".into())),
        };
    }

    let Some(compiler) = resolved.compiler else {
        let pack_name = resolved.pack.clone();
        let hint = if pack_name == "gcc" {
            format!("未找到 {lang_code} 本地编译器，请修复工具链或切换云端运行")
        } else {
            format!(
                "未安装 {lang_code} 按需工具链（{pack_name}），可点击「按需下载」一键安装或切换云端运行"
            )
        };
        return LocalCompileResult {
            ok: false,
            command: String::new(),
            stdout: String::new(),
            stderr: String::new(),
            elapsed_ms: 0,
            diagnostics: Vec::new(),
            binary_path: None,
            temp_dir: None,
            fallback_to_cloud: true,
            missing_pack: Some(pack_name),
            error: Some(hint),
        };
    };

    #[cfg(target_os = "macos")]
    if matches!(lang_code, "c" | "cpp") && resolved.sdk_root.is_none() {
        return LocalCompileResult {
            ok: false,
            command: String::new(),
            stdout: String::new(),
            stderr: String::new(),
            elapsed_ms: 0,
            diagnostics: Vec::new(),
            binary_path: None,
            temp_dir: None,
            fallback_to_cloud: true,
            missing_pack: None,
            error: Some(
                "未检测到 macOS Xcode Command Line Tools，请先点击安装 CLT 或降级云端运行".into(),
            ),
        };
    }

    let tmp_dir = std::env::temp_dir().join(format!("hgoj-run-{}", rand::random::<u64>()));
    if let Err(e) = fs::create_dir_all(&tmp_dir) {
        return LocalCompileResult {
            ok: false,
            command: String::new(),
            stdout: String::new(),
            stderr: String::new(),
            elapsed_ms: 0,
            diagnostics: Vec::new(),
            binary_path: None,
            temp_dir: None,
            fallback_to_cloud: false,
            missing_pack: None,
            error: Some(format!("创建临时目录失败: {e}")),
        };
    }

    let bin_name = if cfg!(target_os = "windows") {
        "main.exe"
    } else {
        "main"
    };
    let out_bin = tmp_dir.join(bin_name);
    let src_str = source_path.display().to_string();
    let out_str = out_bin.display().to_string();

    let mut args: Vec<String> = Vec::new();
    let mut envs = build_utf8_envs(&resolved.bin_dirs);

    match lang_code {
        "c" => {
            args.extend(["-std=c11".into(), "-Wall".into(), "-DONLINE_JUDGE".into()]);
            if cfg!(target_os = "windows") {
                args.push("-finput-charset=UTF-8".into());
            }
            if debug_symbols {
                args.extend(["-g".into(), "-O0".into()]);
            } else {
                args.push("-O2".into());
            }
            if let Some(sdk) = &resolved.sdk_root {
                args.extend(["-isysroot".into(), sdk.display().to_string()]);
            }
            args.extend([src_str, "-o".into(), out_str.clone(), "-lm".into()]);
        }
        "cpp" => {
            args.extend(["-std=c++17".into(), "-Wall".into(), "-DONLINE_JUDGE".into()]);
            if cfg!(target_os = "windows") {
                args.push("-finput-charset=UTF-8".into());
            }
            if debug_symbols {
                args.extend(["-g".into(), "-O0".into()]);
            } else {
                args.push("-O2".into());
            }
            if let Some(sdk) = &resolved.sdk_root {
                args.extend(["-isysroot".into(), sdk.display().to_string()]);
            }
            args.extend([src_str, "-o".into(), out_str.clone()]);
        }
        "python" => {
            args.extend([
                "-I".into(),
                "-X".into(),
                "utf8".into(),
                "-m".into(),
                "py_compile".into(),
                src_str,
            ]);
            envs.push(("PYTHONUTF8".into(), "1".into()));
        }
        "java" => {
            args.extend([
                "-encoding".into(),
                "UTF-8".into(),
                "-d".into(),
                tmp_dir.display().to_string(),
            ]);
            if debug_symbols {
                args.push("-g".into());
            }
            args.push(src_str);
        }
        "go" => {
            args.push("build".into());
            if debug_symbols {
                args.push("-gcflags=all=-N -l".into());
            }
            args.extend(["-o".into(), out_str.clone(), src_str]);
        }
        "rust" => {
            args.extend(["--edition".into(), "2021".into()]);
            if debug_symbols {
                args.push("-g".into());
            } else {
                args.push("-O".into());
            }
            args.extend(["-o".into(), out_str.clone(), src_str]);
        }
        _ => {
            let _ = fs::remove_dir_all(&tmp_dir);
            return LocalCompileResult {
                ok: false,
                command: String::new(),
                stdout: String::new(),
                stderr: String::new(),
                elapsed_ms: 0,
                diagnostics: Vec::new(),
                binary_path: None,
                temp_dir: None,
                fallback_to_cloud: true,
                missing_pack: None,
                error: Some(format!("不支持的语言: {lang_code}")),
            };
        }
    }

    let cmd_preview = format!("{} {}", compiler.display(), args.join(" "));
    let compile_limits = RunLimits {
        timeout: Duration::from_secs(30),
        memory_limit_mb: 2048,
        max_output_bytes: MAX_OUTPUT_BYTES,
    };

    match run_bounded_command(&compiler, &args, cwd, &envs, None, &compile_limits).await {
        Ok(out) => {
            let ok = !out.timed_out && !out.memory_exceeded && out.exit_code == Some(0);
            let diagnostics = parse_compile_diagnostics(lang_code, &out.stderr);
            let binary_path = if ok {
                match lang_code {
                    "python" => Some(source_path.display().to_string()),
                    "java" => Some(tmp_dir.display().to_string()),
                    _ => Some(out_str),
                }
            } else {
                let _ = fs::remove_dir_all(&tmp_dir);
                None
            };
            LocalCompileResult {
                ok,
                command: cmd_preview,
                stdout: out.stdout,
                stderr: out.stderr,
                elapsed_ms: out.elapsed_ms,
                diagnostics,
                binary_path,
                temp_dir: if ok {
                    Some(tmp_dir.display().to_string())
                } else {
                    None
                },
                fallback_to_cloud: false,
                missing_pack: None,
                error: if out.timed_out {
                    Some("编译超时（30 秒）".into())
                } else if !ok {
                    Some("编译失败".into())
                } else {
                    None
                },
            }
        }
        Err(err) => {
            let _ = fs::remove_dir_all(&tmp_dir);
            LocalCompileResult {
                ok: false,
                command: cmd_preview,
                stdout: String::new(),
                stderr: String::new(),
                elapsed_ms: 0,
                diagnostics: Vec::new(),
                binary_path: None,
                temp_dir: None,
                fallback_to_cloud: true,
                missing_pack: None,
                error: Some(err),
            }
        }
    }
}

/// 本地编译并运行单份样例/自定义 stdin，运行结束后自动清理临时目录。
pub async fn compile_and_run_local(
    toolchains: &ToolchainManager,
    lang_code: &str,
    source_path: &Path,
    cwd: &Path,
    stdin_text: &str,
    timeout_secs: u64,
    memory_limit_mb: u64,
) -> LocalRunResult {
    let compile = compile_workspace_file(toolchains, lang_code, source_path, cwd, false).await;
    if !compile.ok {
        return LocalRunResult { compile, run: None };
    }

    let resolved = toolchains.resolve_language(lang_code);
    let envs = build_utf8_envs(&resolved.bin_dirs);
    let limits = RunLimits {
        timeout: Duration::from_secs(timeout_secs.clamp(1, 30)),
        memory_limit_mb: memory_limit_mb.clamp(128, 2048),
        max_output_bytes: MAX_OUTPUT_BYTES,
    };

    let (prog, run_args): (PathBuf, Vec<String>) = match lang_code {
        "python" => {
            let Some(py) = resolved.runner.or(resolved.compiler) else {
                cleanup_temp(compile.temp_dir.as_deref());
                return LocalRunResult { compile, run: None };
            };
            (
                py,
                vec![
                    "-I".into(),
                    "-X".into(),
                    "utf8".into(),
                    source_path.display().to_string(),
                ],
            )
        }
        "java" => {
            let Some(java) = resolved.runner else {
                cleanup_temp(compile.temp_dir.as_deref());
                return LocalRunResult { compile, run: None };
            };
            let cp = compile.temp_dir.clone().unwrap_or_else(|| ".".into());
            let class_name = source_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Main")
                .to_string();
            (
                java,
                vec![
                    "-DONLINE_JUDGE=true".into(),
                    "-Dfile.encoding=UTF-8".into(),
                    "-Dstdout.encoding=UTF-8".into(),
                    "-Dstdin.encoding=UTF-8".into(),
                    "-cp".into(),
                    cp,
                    class_name,
                ],
            )
        }
        _ => {
            let Some(bin) = compile.binary_path.as_deref() else {
                cleanup_temp(compile.temp_dir.as_deref());
                return LocalRunResult { compile, run: None };
            };
            (PathBuf::from(bin), Vec::new())
        }
    };

    let run = run_bounded_command(
        &prog,
        &run_args,
        cwd,
        &envs,
        Some(stdin_text.as_bytes()),
        &limits,
    )
    .await
    .ok();

    cleanup_temp(compile.temp_dir.as_deref());
    LocalRunResult { compile, run }
}

/// 调用各语言格式化器（`clang-format` / `ruff format` / `gofmt` / `rustfmt`）。
pub async fn format_source_code(
    toolchains: &ToolchainManager,
    lang_code: &str,
    source: &str,
    cwd: &Path,
) -> Result<String, String> {
    let resolved = toolchains.resolve_language(lang_code);
    let Some(formatter) = resolved.formatter else {
        return Err(format!("未找到 {lang_code} 格式化工具"));
    };
    let args: Vec<String> = match lang_code {
        "c" => vec!["--assume-filename=main.c".into()],
        "cpp" => vec!["--assume-filename=main.cpp".into()],
        "python" => vec![
            "format".into(),
            "--stdin-filename".into(),
            "main.py".into(),
            "-".into(),
        ],
        "go" => Vec::new(),
        "rust" => vec!["--edition".into(), "2021".into()],
        _ => return Err(format!("{lang_code} 请通过 LSP 格式化")),
    };
    let envs = build_utf8_envs(&resolved.bin_dirs);
    let limits = RunLimits {
        timeout: Duration::from_secs(5),
        memory_limit_mb: 512,
        max_output_bytes: 2 * 1024 * 1024,
    };
    let out = run_bounded_command(
        &formatter,
        &args,
        cwd,
        &envs,
        Some(source.as_bytes()),
        &limits,
    )
    .await?;
    if out.exit_code == Some(0) && !out.timed_out {
        Ok(out.stdout)
    } else {
        Err(if out.stderr.trim().is_empty() {
            "格式化失败".to_string()
        } else {
            out.stderr
        })
    }
}

/// 解析 GCC / javac / go / rustc 的典型 `file:line:col: severity: message` 诊断行。
pub fn parse_compile_diagnostics(lang_code: &str, stderr: &str) -> Vec<CompileDiagnostic> {
    let mut out = Vec::new();
    for line in stderr.lines() {
        if let Some(diag) = parse_colon_diagnostic(line) {
            out.push(diag);
        } else if lang_code == "rust"
            && let Some(rest) = line.trim().strip_prefix("--> ")
            && let Some((file, line_num, col_num)) = parse_file_line_col(rest)
        {
            out.push(CompileDiagnostic {
                file,
                line: line_num,
                column: col_num,
                severity: "error".to_string(),
                message: "Rust 编译诊断位置".to_string(),
            });
        }
    }
    out
}

fn parse_colon_diagnostic(line: &str) -> Option<CompileDiagnostic> {
    // Handle `path:line:col: error: msg` or `path:line: error: msg` (including Windows drive `C:\...`)
    let mut parts = Vec::new();
    let mut cur = line;
    // Preserve Windows drive prefix like `C:`
    let prefix =
        if cur.len() >= 2 && cur.as_bytes()[1] == b':' && cur.as_bytes()[0].is_ascii_alphabetic() {
            let p = &cur[..2];
            cur = &cur[2..];
            p
        } else {
            ""
        };
    for seg in cur.splitn(5, ':') {
        parts.push(seg);
    }
    if parts.len() < 4 {
        return None;
    }
    let file = format!("{prefix}{}", parts[0].trim());
    let line_num = parts[1].trim().parse::<u32>().ok()?;
    let (col_num, sev_raw, msg) = if let Ok(col) = parts[2].trim().parse::<u32>() {
        if parts.len() < 5 {
            (col, "error", parts[3].trim())
        } else {
            (col, parts[3].trim(), parts[4].trim())
        }
    } else {
        (1, parts[2].trim(), parts[3].trim())
    };
    let sev_lower = sev_raw.to_ascii_lowercase();
    let severity = if sev_lower.contains("warn") {
        "warning"
    } else if sev_lower.contains("note") {
        "info"
    } else if sev_lower.contains("error") || sev_lower.contains("fatal") {
        "error"
    } else {
        return None;
    };

    Some(CompileDiagnostic {
        file,
        line: line_num,
        column: col_num,
        severity: severity.to_string(),
        message: msg.to_string(),
    })
}

fn parse_file_line_col(raw: &str) -> Option<(String, u32, u32)> {
    let mut parts: Vec<&str> = raw.rsplitn(3, ':').collect();
    if parts.len() != 3 {
        return None;
    }
    let col = parts.remove(0).trim().parse::<u32>().ok()?;
    let line = parts.remove(0).trim().parse::<u32>().ok()?;
    let file = parts.remove(0).trim().to_string();
    Some((file, line, col))
}

fn build_utf8_envs(extra_bin_dirs: &[PathBuf]) -> Vec<(String, String)> {
    let mut envs = vec![
        ("PYTHONUTF8".to_string(), "1".to_string()),
        ("LANG".to_string(), "en_US.UTF-8".to_string()),
    ];
    if !extra_bin_dirs.is_empty() {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = extra_bin_dirs.to_vec();
        paths.extend(std::env::split_paths(&existing));
        if let Ok(joined) = std::env::join_paths(paths) {
            envs.push(("PATH".to_string(), joined.to_string_lossy().to_string()));
        }
    }
    envs
}

fn cleanup_temp(dir: Option<&str>) {
    if let Some(d) = dir {
        let _ = fs::remove_dir_all(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gcc_and_windows_diagnostics() {
        let stderr = "main.cpp:12:5: error: 'x' was not declared in this scope\nC:\\work\\main.cpp:4:1: warning: unused variable\n";
        let diags = parse_compile_diagnostics("cpp", stderr);
        assert_eq!(diags.len(), 2);
        assert_eq!(diags[0].file, "main.cpp");
        assert_eq!(diags[0].line, 12);
        assert_eq!(diags[0].column, 5);
        assert_eq!(diags[0].severity, "error");
        assert_eq!(diags[1].file, "C:\\work\\main.cpp");
        assert_eq!(diags[1].severity, "warning");
    }
}
