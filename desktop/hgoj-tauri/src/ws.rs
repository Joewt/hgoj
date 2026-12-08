//! 本地受控子进程 WebSocket 通道：
//! - `/desktop/ws/pty`：内置交互终端（`portable-pty` 0.9，自动注入工具链 PATH）
//! - `/desktop/ws/lsp`：语言服务器协议桥（Rust 侧完成 `Content-Length` 分帧）
//! - `/desktop/ws/dap`：断点调试适配器桥（先以 `-g -O0` 编译，再按平台启动 `lldb-dap`/`gdb`/`debugpy`/`dlv`）
//!
//! 所有通道在 HTTP Upgrade 阶段均复用 `LocalAuthState::verify_api_request`（`hgoj_desktop_auth` Cookie + Origin）。

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, Response, StatusCode};
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::process::{kill_process_tree, register_child_pid, unregister_child_pid};
use crate::proxy::json_error;
use crate::runner::compile_workspace_file;
use crate::server::ServerState;
use crate::workspace::default_main_file;

#[derive(Debug, Deserialize)]
struct PtyInitFrame {
    #[serde(rename = "type")]
    kind: String,
    workspace: String,
    #[serde(default = "default_cols")]
    cols: u16,
    #[serde(default = "default_rows")]
    rows: u16,
}

#[derive(Debug, Deserialize)]
struct PtyControlFrame {
    #[serde(rename = "type")]
    kind: String,
    cols: Option<u16>,
    rows: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct LspInitFrame {
    #[serde(rename = "type")]
    kind: String,
    language: String,
    workspace: String,
    main_file: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DapInitFrame {
    #[serde(rename = "type")]
    kind: String,
    language: String,
    workspace: String,
    main_file: Option<String>,
}

fn default_cols() -> u16 {
    100
}
fn default_rows() -> u16 {
    24
}

pub async fn ws_pty_handler(
    State(state): State<ServerState>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response<Body> {
    let ticket = params.get("ticket").map(String::as_str);
    if let Err(err) = state.auth.verify_ws_request(&headers, ticket) {
        state.logger.warn(
            "ws",
            &format!(
                "pty rejected code={} has_ticket={} has_cookie={}",
                err.code(),
                ticket.is_some(),
                headers.contains_key(axum::http::header::COOKIE)
            ),
        );
        return json_error(StatusCode::FORBIDDEN, err.code(), err.message());
    }
    let Ok(ws) = ws else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "ws_upgrade_required",
            "需要 WebSocket 升级请求",
        );
    };
    ws.on_upgrade(move |socket| handle_pty_socket(socket, state))
        .into_response()
}

pub async fn ws_lsp_handler(
    State(state): State<ServerState>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response<Body> {
    let ticket = params.get("ticket").map(String::as_str);
    if let Err(err) = state.auth.verify_ws_request(&headers, ticket) {
        state.logger.warn(
            "ws",
            &format!(
                "lsp rejected code={} has_ticket={} has_cookie={}",
                err.code(),
                ticket.is_some(),
                headers.contains_key(axum::http::header::COOKIE)
            ),
        );
        return json_error(StatusCode::FORBIDDEN, err.code(), err.message());
    }
    let Ok(ws) = ws else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "ws_upgrade_required",
            "需要 WebSocket 升级请求",
        );
    };
    ws.on_upgrade(move |socket| handle_lsp_socket(socket, state))
        .into_response()
}

pub async fn ws_dap_handler(
    State(state): State<ServerState>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response<Body> {
    let ticket = params.get("ticket").map(String::as_str);
    if let Err(err) = state.auth.verify_ws_request(&headers, ticket) {
        state.logger.warn(
            "ws",
            &format!(
                "dap rejected code={} has_ticket={} has_cookie={}",
                err.code(),
                ticket.is_some(),
                headers.contains_key(axum::http::header::COOKIE)
            ),
        );
        return json_error(StatusCode::FORBIDDEN, err.code(), err.message());
    }
    let Ok(ws) = ws else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "ws_upgrade_required",
            "需要 WebSocket 升级请求",
        );
    };
    ws.on_upgrade(move |socket| handle_dap_socket(socket, state))
        .into_response()
}

async fn handle_pty_socket(mut socket: WebSocket, state: ServerState) {
    let Some(Ok(Message::Text(first))) = socket.recv().await else {
        return;
    };
    let Ok(init) = serde_json::from_str::<PtyInitFrame>(&first) else {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":"非法初始化帧"}),
        )
        .await;
        return;
    };
    if init.kind != "init" {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":"首帧必须为 init"}),
        )
        .await;
        return;
    }
    let cwd = match state.workspaces.resolve_workspace_dir(&init.workspace) {
        Ok(d) => d,
        Err(err) => {
            let _ = send_json_and_close(&mut socket, json!({"type":"error","message":err})).await;
            return;
        }
    };

    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(PtySize {
        rows: init.rows.clamp(8, 200),
        cols: init.cols.clamp(20, 400),
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(p) => p,
        Err(e) => {
            let _ = send_json_and_close(
                &mut socket,
                json!({"type":"error","message":format!("创建 PTY 失败: {e}")}),
            )
            .await;
            return;
        }
    };

    let preferred_shell = state
        .settings
        .as_ref()
        .and_then(|s| s.get().workbench.terminal_shell);
    let cmd = build_shell_command(
        &cwd,
        &state.toolchains.all_bin_dirs(),
        preferred_shell.as_deref(),
    );
    let mut child = match pair.slave.spawn_command(cmd) {
        Ok(c) => c,
        Err(first_err) => {
            #[cfg(unix)]
            {
                let _ = first_err;
                let mut fallback = CommandBuilder::new("/bin/sh");
                fallback.cwd(&cwd);
                match pair.slave.spawn_command(fallback) {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = send_json_and_close(
                            &mut socket,
                            json!({"type":"error","message":format!("启动终端 shell 失败: {e}")}),
                        )
                        .await;
                        return;
                    }
                }
            }
            #[cfg(not(unix))]
            {
                let _ = send_json_and_close(
                    &mut socket,
                    json!({"type":"error","message":format!("启动终端 shell 失败: {first_err}")}),
                )
                .await;
                return;
            }
        }
    };
    drop(pair.slave);

    let pid = child.process_id().unwrap_or(0);
    if pid > 0 {
        register_child_pid(pid, "pty");
    }
    state.logger.info(
        "ws",
        &format!("pty started workspace={} pid={pid}", init.workspace),
    );

    let Ok(mut reader) = pair.master.try_clone_reader() else {
        let _ = child.kill();
        if pid > 0 {
            unregister_child_pid(pid);
        }
        return;
    };
    let Ok(mut writer) = pair.master.take_writer() else {
        let _ = child.kill();
        if pid > 0 {
            unregister_child_pid(pid);
        }
        return;
    };

    let (mut ws_tx, mut ws_rx) = socket.split();
    let _ = ws_tx
        .send(Message::Text(json!({"type":"ready"}).to_string().into()))
        .await;

    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if out_tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let write_task = tokio::spawn(async move {
        while let Some(chunk) = out_rx.recv().await {
            if ws_tx.send(Message::Binary(chunk.into())).await.is_err() {
                break;
            }
        }
        let _ = ws_tx
            .send(Message::Text(
                json!({"type":"exit","code":0}).to_string().into(),
            ))
            .await;
    });

    while let Some(Ok(msg)) = ws_rx.next().await {
        match msg {
            Message::Binary(bytes) => {
                if writer.write_all(&bytes).is_err() {
                    break;
                }
                let _ = writer.flush();
            }
            Message::Text(txt) => {
                if let Ok(ctrl) = serde_json::from_str::<PtyControlFrame>(&txt) {
                    match ctrl.kind.as_str() {
                        "resize" => {
                            if let (Some(cols), Some(rows)) = (ctrl.cols, ctrl.rows) {
                                let _ = pair.master.resize(PtySize {
                                    rows: rows.clamp(8, 200),
                                    cols: cols.clamp(20, 400),
                                    pixel_width: 0,
                                    pixel_height: 0,
                                });
                            }
                        }
                        "input" => {}
                        "close" => break,
                        _ => {}
                    }
                } else {
                    if writer.write_all(txt.as_bytes()).is_err() {
                        break;
                    }
                    let _ = writer.flush();
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    let _ = child.kill();
    if pid > 0 {
        kill_process_tree(pid);
        unregister_child_pid(pid);
    }
    write_task.abort();
}

async fn handle_lsp_socket(mut socket: WebSocket, state: ServerState) {
    let Some(Ok(Message::Text(first))) = socket.recv().await else {
        return;
    };
    let Ok(init) = serde_json::from_str::<LspInitFrame>(&first) else {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":"非法 LSP 初始化帧"}),
        )
        .await;
        return;
    };
    if init.kind != "init" {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":"首帧必须为 init"}),
        )
        .await;
        return;
    }

    let ws_dir = match state.workspaces.resolve_workspace_dir(&init.workspace) {
        Ok(d) => d,
        Err(err) => {
            let _ = send_json_and_close(&mut socket, json!({"type":"error","message":err})).await;
            return;
        }
    };

    let lang = init.language.as_str();
    let main_file = init
        .main_file
        .as_deref()
        .unwrap_or_else(|| default_main_file(lang));
    let resolved = state.toolchains.resolve_language(lang);
    let Some(lsp_bin) = resolved.lsp.clone() else {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":format!("未找到 {lang} 语言服务器")}),
        )
        .await;
        return;
    };

    let mut args: Vec<String> = Vec::new();
    match lang {
        "c" | "cpp" => {
            if let Some(ref comp) = resolved.compiler {
                let _ = state.workspaces.write_compile_commands(
                    &init.workspace,
                    lang,
                    main_file,
                    comp,
                    resolved.sdk_root.as_deref(),
                );
                args.push(format!("--query-driver={}", comp.display()));
            }
            args.extend([
                "--background-index".into(),
                "--clang-tidy=false".into(),
                "--header-insertion=never".into(),
            ]);
        }
        "rust" => {
            let sysroot_src = resolved
                .compiler
                .as_deref()
                .and_then(|c| c.parent())
                .and_then(|p| p.parent())
                .map(|root| root.join("lib/rustlib/src/rust/library"))
                .filter(|p| p.exists());
            let _ = state.workspaces.write_rust_project_json(
                &init.workspace,
                main_file,
                sysroot_src.as_deref(),
            );
            args.push("--no-log-buffering".into());
        }
        "java" => {
            let data_dir = ws_dir.join(".hgoj/jdtls-data");
            let _ = std::fs::create_dir_all(&data_dir);
            args.extend(["-data".into(), data_dir.display().to_string()]);
        }
        _ => {}
    }

    bridge_content_length_process(
        socket,
        &lsp_bin,
        &args,
        &ws_dir,
        &resolved.bin_dirs,
        "lsp",
        json!({
            "type": "ready",
            "language": lang,
            "root_uri": path_to_file_uri(&ws_dir),
            "main_uri": path_to_file_uri(&ws_dir.join(main_file)),
        }),
        None,
    )
    .await;
}

async fn handle_dap_socket(mut socket: WebSocket, state: ServerState) {
    let Some(Ok(Message::Text(first))) = socket.recv().await else {
        return;
    };
    let Ok(init) = serde_json::from_str::<DapInitFrame>(&first) else {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":"非法 DAP 初始化帧"}),
        )
        .await;
        return;
    };
    if init.kind != "init" {
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":"首帧必须为 init"}),
        )
        .await;
        return;
    }

    let ws_dir = match state.workspaces.resolve_workspace_dir(&init.workspace) {
        Ok(d) => d,
        Err(err) => {
            let _ = send_json_and_close(&mut socket, json!({"type":"error","message":err})).await;
            return;
        }
    };
    let lang = init.language.as_str();
    let main_file = init
        .main_file
        .as_deref()
        .unwrap_or_else(|| default_main_file(lang));
    let source_path = match state
        .workspaces
        .resolve_file_path(&init.workspace, main_file)
    {
        Ok(p) => p,
        Err(err) => {
            let _ = send_json_and_close(&mut socket, json!({"type":"error","message":err})).await;
            return;
        }
    };

    // 先以调试符号编译目标代码
    let compile =
        compile_workspace_file(&state.toolchains, lang, &source_path, &ws_dir, true).await;
    if !compile.ok {
        let _ = send_json_and_close(
            &mut socket,
            json!({
                "type": "compile_error",
                "compile": compile
            }),
        )
        .await;
        return;
    }

    let resolved = state.toolchains.resolve_language(lang);
    let Some(dap_bin) = resolved.dap.clone() else {
        if let Some(ref td) = compile.temp_dir {
            let _ = std::fs::remove_dir_all(td);
        }
        let _ = send_json_and_close(
            &mut socket,
            json!({"type":"error","message":format!("未找到 {lang} 调试适配器")}),
        )
        .await;
        return;
    };

    let dap_name = dap_bin
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("dap")
        .to_ascii_lowercase();
    let args: Vec<String> = match lang {
        "c" | "cpp" | "rust" => {
            if dap_name.contains("gdb") {
                vec!["-nx".into(), "--interpreter=dap".into()]
            } else {
                Vec::new()
            }
        }
        "python" => {
            if dap_name.contains("python") {
                vec!["-m".into(), "debugpy.adapter".into()]
            } else {
                Vec::new()
            }
        }
        "go" => vec!["dap".into()],
        _ => Vec::new(),
    };

    let temp_dir_cleanup = compile.temp_dir.clone().map(PathBuf::from);
    bridge_content_length_process(
        socket,
        &dap_bin,
        &args,
        &ws_dir,
        &resolved.bin_dirs,
        "dap",
        json!({
            "type": "ready",
            "adapter": dap_name,
            "program": compile.binary_path,
            "source": source_path.display().to_string(),
            "cwd": ws_dir.display().to_string(),
        }),
        temp_dir_cleanup,
    )
    .await;
}

/// 通用 `Content-Length: N\r\n\r\n<json>` 子进程 ↔ WebSocket 双向桥（LSP 与 DAP 共享）。
#[allow(clippy::too_many_arguments)]
async fn bridge_content_length_process(
    mut socket: WebSocket,
    bin: &Path,
    args: &[String],
    cwd: &Path,
    extra_bin_dirs: &[PathBuf],
    kind: &str,
    ready_frame: Value,
    cleanup_dir: Option<PathBuf>,
) {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    if !extra_bin_dirs.is_empty() {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = extra_bin_dirs.to_vec();
        paths.extend(std::env::split_paths(&existing));
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(d) = cleanup_dir {
                let _ = std::fs::remove_dir_all(d);
            }
            let _ = send_json_and_close(
                &mut socket,
                json!({"type":"error","message":format!("启动 {} 进程失败: {e}", bin.display())}),
            )
            .await;
            return;
        }
    };

    let pid = child.id();
    register_child_pid(pid, kind);

    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        unregister_child_pid(pid);
        return;
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        unregister_child_pid(pid);
        return;
    };

    let (mut ws_tx, mut ws_rx) = socket.split();
    let _ = ws_tx
        .send(Message::Text(ready_frame.to_string().into()))
        .await;

    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        while let Some(frame) = read_content_length_frame(&mut reader) {
            if out_tx.send(frame).is_err() {
                break;
            }
        }
    });

    let write_task = tokio::spawn(async move {
        while let Some(json_str) = out_rx.recv().await {
            if ws_tx.send(Message::Text(json_str.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = ws_rx.next().await {
        match msg {
            Message::Text(txt) => {
                if write_content_length_frame(&mut stdin, txt.as_str()).is_err() {
                    break;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    let _ = child.kill();
    let _ = child.wait();
    kill_process_tree(pid);
    unregister_child_pid(pid);
    write_task.abort();
    if let Some(d) = cleanup_dir {
        let _ = std::fs::remove_dir_all(d);
    }
}

pub fn read_content_length_frame<R: BufRead>(reader: &mut R) -> Option<String> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return None,
            Ok(_) => {
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    break;
                }
                if let Some((k, v)) = trimmed.split_once(':')
                    && k.trim().eq_ignore_ascii_case("content-length")
                {
                    content_length = v.trim().parse::<usize>().ok();
                }
            }
        }
    }
    let len = content_length?;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

pub fn write_content_length_frame<W: Write>(
    writer: &mut W,
    json_body: &str,
) -> std::io::Result<()> {
    let header = format!("Content-Length: {}\r\n\r\n", json_body.len());
    writer.write_all(header.as_bytes())?;
    writer.write_all(json_body.as_bytes())?;
    writer.flush()
}

fn build_shell_command(
    cwd: &Path,
    extra_bin_dirs: &[PathBuf],
    preferred_shell: Option<&str>,
) -> CommandBuilder {
    let preferred = preferred_shell.map(str::trim).filter(|s| !s.is_empty());
    #[cfg(target_os = "windows")]
    let mut cmd = if let Some(shell) = preferred {
        CommandBuilder::new(shell)
    } else {
        let mut c = CommandBuilder::new("powershell.exe");
        c.args([
            "-NoLogo",
            "-NoExit",
            "-Command",
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8",
        ]);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let shell = preferred
            .map(ToString::to_string)
            .or_else(|| std::env::var("SHELL").ok())
            .unwrap_or_else(|| "/bin/sh".to_string());
        CommandBuilder::new(shell)
    };
    cmd.cwd(cwd);
    cmd.env("TERM", "xterm-256color");
    cmd.env("PYTHONUTF8", "1");
    if !extra_bin_dirs.is_empty() {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = extra_bin_dirs.to_vec();
        paths.extend(std::env::split_paths(&existing));
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    cmd
}

async fn send_json_and_close(socket: &mut WebSocket, val: Value) -> Result<(), axum::Error> {
    let _ = socket.send(Message::Text(val.to_string().into())).await;
    socket.send(Message::Close(None)).await
}

fn path_to_file_uri(path: &Path) -> String {
    let raw = path.display().to_string().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

/// 仅供单测/集成验证使用的 `Arc` 辅助，确保模块编译期无未用导入告警。
#[allow(dead_code)]
fn _assert_arc_send(_: Arc<ServerState>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn content_length_frame_roundtrips_utf8_json() {
        let payload = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"name":"中文"}}"#;
        let mut wire = Vec::new();
        write_content_length_frame(&mut wire, payload).unwrap();

        let mut cursor = Cursor::new(wire);
        let decoded = read_content_length_frame(&mut cursor).unwrap();
        assert_eq!(decoded, payload);
        assert!(read_content_length_frame(&mut cursor).is_none());
    }
}
