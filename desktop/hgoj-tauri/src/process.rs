//! 本地受控子进程执行器：
//! - Unix 独立进程组（`process_group(0)`）整体回收 + RSS 内存上限监控防跑炸本机；
//! - 输出严格截断 256 KB，超时必杀；
//! - 记录活跃子进程到 `<app_data>/sessions.json`，应用启动时清理上次异常退出残留的孤儿进程。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::settings::app_config_dir;

pub const MAX_OUTPUT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct RunLimits {
    pub timeout: Duration,
    pub memory_limit_mb: u64,
    pub max_output_bytes: usize,
}

impl Default for RunLimits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(5),
            memory_limit_mb: 512,
            max_output_bytes: MAX_OUTPUT_BYTES,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessRunOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub timed_out: bool,
    pub memory_exceeded: bool,
    pub elapsed_ms: u64,
    pub peak_memory_kb: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SessionRecord {
    pid: u32,
    kind: String,
    started_at: i64,
}

static SESSIONS_LOCK: Mutex<()> = Mutex::new(());

fn sessions_file_path() -> PathBuf {
    app_config_dir().join("sessions.json")
}

pub fn register_child_pid(pid: u32, kind: &str) {
    let _g = SESSIONS_LOCK.lock().expect("sessions lock");
    let path = sessions_file_path();
    let mut records: Vec<SessionRecord> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    records.retain(|r| r.pid != pid);
    records.push(SessionRecord {
        pid,
        kind: kind.to_string(),
        started_at: chrono::Utc::now().timestamp(),
    });
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(&records) {
        let _ = fs::write(path, json);
    }
}

pub fn unregister_child_pid(pid: u32) {
    let _g = SESSIONS_LOCK.lock().expect("sessions lock");
    let path = sessions_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut records) = serde_json::from_str::<Vec<SessionRecord>>(&raw) else {
        return;
    };
    records.retain(|r| r.pid != pid);
    if let Ok(json) = serde_json::to_string(&records) {
        let _ = fs::write(path, json);
    }
}

/// 启动时清理上次异常退出遗留的子进程组，保证 0 孤儿进程。
pub fn cleanup_orphan_sessions() -> usize {
    let _g = SESSIONS_LOCK.lock().expect("sessions lock");
    let path = sessions_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return 0;
    };
    let Ok(records) = serde_json::from_str::<Vec<SessionRecord>>(&raw) else {
        let _ = fs::remove_file(&path);
        return 0;
    };
    let mut killed = 0usize;
    for rec in &records {
        kill_process_tree(rec.pid);
        killed += 1;
    }
    let _ = fs::write(&path, "[]");
    killed
}

pub fn kill_process_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(unix)]
    unsafe {
        let pgid = -(pid as libc::pid_t);
        libc::kill(pgid, libc::SIGTERM);
        std::thread::sleep(Duration::from_millis(50));
        libc::kill(pgid, libc::SIGKILL);
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// 在受控进程组内执行程序：支持 stdin 注入、超时强杀、内存上限强杀、256 KB 输出截断。
pub async fn run_bounded_command(
    program: &Path,
    args: &[String],
    cwd: &Path,
    envs: &[(String, String)],
    stdin_data: Option<&[u8]>,
    limits: &RunLimits,
) -> Result<ProcessRunOutput, String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    for (k, v) in envs {
        cmd.env(k, v);
    }

    #[cfg(unix)]
    {
        cmd.process_group(0);
    }

    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动进程 {} 失败: {e}", program.display()))?;
    let pid = child.id().unwrap_or(0);
    if pid > 0 {
        register_child_pid(pid, "runner");
    }

    if let (Some(data), Some(mut stdin)) = (stdin_data, child.stdin.take()) {
        let owned = data.to_vec();
        tokio::spawn(async move {
            let _ = stdin.write_all(&owned).await;
            let _ = stdin.shutdown().await;
        });
    }

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let cap = limits.max_output_bytes;

    let out_task = tokio::spawn(async move {
        match stdout_pipe {
            Some(p) => read_capped(p, cap).await,
            None => (Vec::new(), false),
        }
    });
    let err_task = tokio::spawn(async move {
        match stderr_pipe {
            Some(p) => read_capped(p, cap).await,
            None => (Vec::new(), false),
        }
    });

    let mem_limit_kb = limits.memory_limit_mb.saturating_mul(1024);
    let mut timed_out = false;
    let mut memory_exceeded = false;
    let mut peak_memory_kb: Option<u64> = None;
    let mut exit_code: Option<i32> = None;

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }

        if started.elapsed() >= limits.timeout {
            timed_out = true;
            kill_process_tree(pid);
            let _ = child.kill().await;
            break;
        }

        if pid > 0
            && let Some(rss_kb) = sample_rss_kb(pid)
        {
            peak_memory_kb = Some(peak_memory_kb.map_or(rss_kb, |prev| prev.max(rss_kb)));
            if mem_limit_kb > 0 && rss_kb > mem_limit_kb {
                memory_exceeded = true;
                kill_process_tree(pid);
                let _ = child.kill().await;
                break;
            }
        }

        tokio::time::sleep(Duration::from_millis(40)).await;
    }

    let _ = child.wait().await;
    if pid > 0 {
        unregister_child_pid(pid);
    }

    let elapsed_ms = started.elapsed().as_millis() as u64;
    let (stdout_bytes, stdout_truncated) = out_task.await.unwrap_or_default();
    let (stderr_bytes, stderr_truncated) = err_task.await.unwrap_or_default();

    Ok(ProcessRunOutput {
        exit_code,
        stdout: String::from_utf8_lossy(&stdout_bytes).to_string(),
        stderr: String::from_utf8_lossy(&stderr_bytes).to_string(),
        stdout_truncated,
        stderr_truncated,
        timed_out,
        memory_exceeded,
        elapsed_ms,
        peak_memory_kb,
    })
}

async fn read_capped<R: AsyncRead + Unpin>(mut reader: R, cap: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut truncated = false;
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => {
                if out.len() < cap {
                    let take = (cap - out.len()).min(n);
                    out.extend_from_slice(&buf[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (out, truncated)
}

fn sample_rss_kb(pid: u32) -> Option<u64> {
    #[cfg(unix)]
    {
        let out = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .filter_map(|t| t.parse::<u64>().ok())
            .sum::<u64>()
            .into()
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        None
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    #[tokio::test]
    async fn run_bounded_command_kills_infinite_loop_on_timeout() {
        #[cfg(unix)]
        {
            let limits = RunLimits {
                timeout: Duration::from_millis(300),
                memory_limit_mb: 256,
                max_output_bytes: 1024,
            };
            let res = run_bounded_command(
                Path::new("/bin/sh"),
                &["-c".into(), "while true; do :; done".into()],
                Path::new("/tmp"),
                &[],
                None,
                &limits,
            )
            .await
            .unwrap();
            assert!(res.timed_out);
        }
    }
}
