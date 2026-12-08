//! 桌面系统集成：
//! - 判题结束通知（256 环形去重 + 1 分钟 5 条节流 + 封榜/OI 遮罩保护）；
//! - 比赛开始提醒（10 分钟前 + 开赛时幂等提醒）；
//! - 跨平台系统通知、单实例唤醒、开机自启、外链与下载目录打开、更新清单检查。

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, mpsc};
use url::Url;

use crate::logging::DesktopLogger;
use crate::proxy::Proxy;
use crate::settings::{SettingsStore, UpdateChannel, app_config_dir};

const DEDUP_RING_CAPACITY: usize = 256;
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);
const RATE_LIMIT_MAX: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstanceLock {
    port: u16,
    secret: String,
    pid: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub download_url: Option<String>,
    pub message: String,
}

pub struct NotificationLimiter {
    seen_order: VecDeque<i64>,
    seen_set: HashSet<i64>,
    recent_timestamps: VecDeque<Instant>,
    suppressed_in_window: usize,
}

impl Default for NotificationLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl NotificationLimiter {
    pub fn new() -> Self {
        Self {
            seen_order: VecDeque::with_capacity(DEDUP_RING_CAPACITY),
            seen_set: HashSet::with_capacity(DEDUP_RING_CAPACITY),
            recent_timestamps: VecDeque::new(),
            suppressed_in_window: 0,
        }
    }

    /// 返回 `Ok(true)` 表示应发送通知；`Ok(false)` 表示重复或被节流。
    pub fn check_and_record(&mut self, submission_id: i64, now: Instant) -> bool {
        if self.seen_set.contains(&submission_id) {
            return false;
        }
        if self.seen_order.len() >= DEDUP_RING_CAPACITY
            && let Some(old) = self.seen_order.pop_front()
        {
            self.seen_set.remove(&old);
        }
        self.seen_order.push_back(submission_id);
        self.seen_set.insert(submission_id);

        while let Some(&front) = self.recent_timestamps.front() {
            if now.duration_since(front) > RATE_LIMIT_WINDOW {
                self.recent_timestamps.pop_front();
                self.suppressed_in_window = 0;
            } else {
                break;
            }
        }

        if self.recent_timestamps.len() >= RATE_LIMIT_MAX {
            self.suppressed_in_window += 1;
            return false;
        }
        self.recent_timestamps.push_back(now);
        true
    }

    pub fn suppressed_count(&self) -> usize {
        self.suppressed_in_window
    }
}

/// 判题通知后台循环：订阅提交 SSE，完成后补拉提交详情（含 `is_masked` 检查）再弹窗。
pub fn spawn_judge_notifier(
    mut rx: mpsc::UnboundedReceiver<i64>,
    proxy: Arc<Proxy>,
    settings: Arc<SettingsStore>,
    logger: Arc<DesktopLogger>,
) {
    let limiter = Arc::new(Mutex::new(NotificationLimiter::new()));
    tauri::async_runtime::spawn(async move {
        while let Some(sub_id) = rx.recv().await {
            if !settings.get().notifications.judge {
                continue;
            }
            let proxy = Arc::clone(&proxy);
            let settings = Arc::clone(&settings);
            let logger = Arc::clone(&logger);
            let limiter = Arc::clone(&limiter);

            tauri::async_runtime::spawn(async move {
                let Some(ev) = proxy.wait_submission_finished(sub_id).await else {
                    return;
                };
                if !settings.get().notifications.judge {
                    return;
                }
                let allowed = {
                    let mut guard = limiter.lock().await;
                    guard.check_and_record(sub_id, Instant::now())
                };
                if !allowed {
                    return;
                }

                let (title, body) = match proxy.fetch_submission_detail(sub_id).await {
                    Some(detail) if detail.is_masked => (
                        format!("提交 #{} 评测完成", detail.id),
                        format!(
                            "题目 #{} {} · 成绩待公布",
                            detail.problem_id, detail.problem_title
                        ),
                    ),
                    Some(detail) => {
                        let verdict =
                            format_verdict(detail.result.as_deref().unwrap_or(&detail.status));
                        let metrics = match (detail.time_ms, detail.memory_kb) {
                            (Some(t), Some(m)) => format!(" · {t}ms / {m}KB"),
                            _ => String::new(),
                        };
                        (
                            format!("提交 #{} {}", detail.id, verdict),
                            format!(
                                "题目 #{} {}{}",
                                detail.problem_id, detail.problem_title, metrics
                            ),
                        )
                    }
                    None => {
                        let verdict = format_verdict(ev.result.as_deref().unwrap_or(&ev.status));
                        (
                            format!("提交 #{sub_id} {verdict}"),
                            "点击回到 HGOJ Desktop 查看评测详情".to_string(),
                        )
                    }
                };
                logger.info("notify", &format!("judge notification sub_id={sub_id}"));
                send_system_notification(&title, &body);
            });
        }
    });
}

/// 比赛提醒后台循环：拉取 `/api/v1/contests?page=1&page_size=50`，本地按 `start_at` 过滤并按阶段幂等提醒。
pub fn spawn_contest_reminder(
    proxy: Arc<Proxy>,
    settings: Arc<SettingsStore>,
    logger: Arc<DesktopLogger>,
) {
    tauri::async_runtime::spawn(async move {
        let mut notified: HashSet<(i64, &'static str)> = HashSet::new();
        loop {
            if settings.get().notifications.contest {
                let contests = proxy.fetch_contests_page().await;
                let now = Utc::now();
                for contest in contests {
                    let secs_until = (contest.start_at - now).num_seconds();
                    if secs_until > 0 && secs_until <= 600 && notified.insert((contest.id, "10m")) {
                        let mins = (secs_until + 59) / 60;
                        let body = format!("{} · 约 {mins} 分钟后开始", contest.title);
                        logger.info("notify", &format!("contest 10m reminder id={}", contest.id));
                        send_system_notification("比赛即将开始", &body);
                    } else if (-120..=0).contains(&secs_until)
                        && notified.insert((contest.id, "start"))
                    {
                        logger.info(
                            "notify",
                            &format!("contest start reminder id={}", contest.id),
                        );
                        send_system_notification("比赛已开始", &contest.title);
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

pub fn format_verdict(raw: &str) -> &'static str {
    match raw {
        "AC" | "accepted" => "通过 (AC)",
        "WA" | "wrong_answer" => "答案错误 (WA)",
        "TLE" | "time_limit_exceeded" => "运行超时 (TLE)",
        "MLE" | "memory_limit_exceeded" => "内存超限 (MLE)",
        "RE" | "runtime_error" => "运行错误 (RE)",
        "CE" | "compile_error" => "编译错误 (CE)",
        "PE" | "presentation_error" => "格式错误 (PE)",
        "OLE" | "output_limit_exceeded" => "输出超限 (OLE)",
        "SE" | "system_error" | "failed" => "系统异常",
        _ => "评测完成",
    }
}

/// 跨平台发送原生系统通知（失败时静默降级，不阻塞主线程）。
pub fn send_system_notification(title: &str, body: &str) {
    let title = title.replace(['"', '\\', '\n', '\r'], " ");
    let body = body.replace(['"', '\\', '\n', '\r'], " ");

    #[cfg(target_os = "macos")]
    {
        let script = format!("display notification \"{body}\" with title \"{title}\"");
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .spawn();
    }

    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("notify-send")
            .arg(&title)
            .arg(&body)
            .spawn();
    }

    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
             $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);\
             $nodes = $xml.GetElementsByTagName('text');\
             $nodes.Item(0).AppendChild($xml.CreateTextNode('{title}')) > $null;\
             $nodes.Item(1).AppendChild($xml.CreateTextNode('{body}')) > $null;\
             $toast = [Windows.UI.Notifications.ToastNotification]::new($xml);\
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('HGOJ Desktop').Show($toast);"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .spawn();
    }
}

/// 仅允许 `http`、`https`、`mailto` 交给系统默认程序打开。
pub fn open_external_url_checked(raw: &str) -> Result<(), String> {
    let parsed = Url::parse(raw.trim()).map_err(|_| "外部链接格式无效".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https" | "mailto") {
        return Err("不允许打开非 http/https/mailto 协议链接".to_string());
    }
    open::that(parsed.as_str()).map_err(|e| format!("无法调用系统浏览器: {e}"))
}

pub fn reveal_path_in_os(path: &Path) -> Result<(), String> {
    let target = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    open::that(target).map_err(|e| format!("无法打开目录: {e}"))
}

/// 单实例检查：若已有运行实例，把当前启动参数（含深链）转发后返回 `true`（本进程应直接退出）。
pub fn try_forward_to_existing_instance(args: &[String]) -> bool {
    let lock_path = instance_lock_path();
    let Ok(raw) = fs::read_to_string(&lock_path) else {
        return false;
    };
    let Ok(lock) = serde_json::from_str::<InstanceLock>(&raw) else {
        return false;
    };

    let url = format!("http://127.0.0.1:{}/__desktop_ipc/activate", lock.port);
    let payload = serde_json::json!({
        "secret": lock.secret,
        "args": args,
    });

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return false,
    };

    rt.block_on(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(800))
            .build()
            .ok()?;
        let resp = client.post(url).json(&payload).send().await.ok()?;
        Some(resp.status().is_success())
    })
    .unwrap_or(false)
}

pub fn write_instance_lock(port: u16, secret: &str) {
    let path = instance_lock_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let lock = InstanceLock {
        port,
        secret: secret.to_string(),
        pid: std::process::id(),
    };
    if let Ok(json) = serde_json::to_string(&lock) {
        let _ = fs::write(path, json);
    }
}

pub fn remove_instance_lock() {
    let _ = fs::remove_file(instance_lock_path());
}

fn instance_lock_path() -> PathBuf {
    app_config_dir().join("instance.lock")
}

/// 跨平台开机自启配置（macOS LaunchAgent / Linux XDG autostart / Windows Run）。
pub fn apply_autostart(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    let exe_str = exe.to_string_lossy().to_string();

    #[cfg(target_os = "macos")]
    {
        let plist_dir = dirs::home_dir()
            .ok_or_else(|| "无法确定用户主目录".to_string())?
            .join("Library/LaunchAgents");
        let plist_path = plist_dir.join("ac.hgoj.desktop.plist");
        if !enabled {
            if plist_path.exists() {
                let _ = fs::remove_file(&plist_path);
            }
            return Ok(());
        }
        fs::create_dir_all(&plist_dir).map_err(|e| format!("创建 LaunchAgents 目录失败: {e}"))?;
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>ac.hgoj.desktop</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe_str}</string>
    <string>--minimized</string>
  </array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
        );
        fs::write(&plist_path, plist).map_err(|e| format!("写入 LaunchAgent 失败: {e}"))?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let autostart_dir = dirs::config_dir()
            .ok_or_else(|| "无法确定配置目录".to_string())?
            .join("autostart");
        let desktop_file = autostart_dir.join("hgoj-desktop.desktop");
        if !enabled {
            if desktop_file.exists() {
                let _ = fs::remove_file(&desktop_file);
            }
            return Ok(());
        }
        fs::create_dir_all(&autostart_dir).map_err(|e| format!("创建 autostart 目录失败: {e}"))?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=HGOJ Desktop\nExec=\"{exe_str}\" --minimized\nX-GNOME-Autostart-enabled=true\n"
        );
        fs::write(&desktop_file, content).map_err(|e| format!("写入 autostart 文件失败: {e}"))?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            let value = format!("\"{exe_str}\" --minimized");
            let status = std::process::Command::new("reg")
                .args([
                    "add",
                    key,
                    "/v",
                    "HGOJDesktop",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &value,
                    "/f",
                ])
                .status()
                .map_err(|e| format!("写入注册表失败: {e}"))?;
            if !status.success() {
                return Err("设置 Windows 开机自启失败".to_string());
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", key, "/v", "HGOJDesktop", "/f"])
                .status();
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = (enabled, exe_str);
        Ok(())
    }
}

/// 检查更新清单（支持自定义内网清单地址与 stable/beta 通道，失败不阻塞）。
pub async fn check_update_manifest(settings: &SettingsStore) -> UpdateCheckResult {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let cfg = settings.get();
    if !cfg.updater.enabled {
        return UpdateCheckResult {
            has_update: false,
            current_version,
            latest_version: None,
            notes: None,
            download_url: None,
            message: "自动更新已在设置中关闭".to_string(),
        };
    }

    let endpoint = cfg.updater.endpoint.clone().unwrap_or_else(|| {
        let ch = match cfg.updater.channel {
            UpdateChannel::Stable => "stable",
            UpdateChannel::Beta => "beta",
        };
        format!("https://downloads.hgoj.ac/desktop/{ch}/latest.json")
    });

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(concat!("HGOJ-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return UpdateCheckResult {
                has_update: false,
                current_version,
                latest_version: None,
                notes: None,
                download_url: None,
                message: format!("初始化更新客户端失败: {e}"),
            };
        }
    };

    let resp = match client.get(&endpoint).send().await {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            return UpdateCheckResult {
                has_update: false,
                current_version,
                latest_version: None,
                notes: None,
                download_url: None,
                message: format!("获取更新清单失败（HTTP {}）", r.status().as_u16()),
            };
        }
        Err(_) => {
            return UpdateCheckResult {
                has_update: false,
                current_version,
                latest_version: None,
                notes: None,
                download_url: None,
                message: "暂时无法访问更新源（内网环境可在设置中关闭自动更新）".to_string(),
            };
        }
    };

    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return UpdateCheckResult {
            has_update: false,
            current_version,
            latest_version: None,
            notes: None,
            download_url: None,
            message: "更新清单格式无效".to_string(),
        };
    };

    let latest = json
        .get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.trim_start_matches('v').to_string());
    let notes = json
        .get("notes")
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    let download_url = json
        .get("platforms")
        .and_then(|p| p.get(current_platform_key()))
        .and_then(|entry| entry.get("url"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);

    let has_update = latest
        .as_deref()
        .is_some_and(|l| is_newer_semver(&current_version, l));

    let message = match (&latest, has_update) {
        (Some(v), true) => format!("发现新版本 v{v}，请下载并重启安装"),
        (Some(v), false) => format!("当前已是最新版本（v{v}）"),
        (None, _) => "更新清单缺少 version 字段".to_string(),
    };

    UpdateCheckResult {
        has_update,
        current_version,
        latest_version: latest,
        notes,
        download_url,
        message,
    }
}

fn current_platform_key() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "darwin-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "darwin-x86_64"
    }
    #[cfg(target_os = "windows")]
    {
        "windows-x86_64"
    }
    #[cfg(target_os = "linux")]
    {
        "linux-x86_64"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "unknown"
    }
}

pub fn is_newer_semver(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> Option<(u64, u64, u64)> {
        let core = s.trim_start_matches('v').split('-').next()?;
        let mut parts = core.split('.');
        Some((
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        ))
    };
    match (parse(current), parse(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_limiter_dedups_and_throttles_per_minute() {
        let mut lim = NotificationLimiter::new();
        let t0 = Instant::now();
        assert!(lim.check_and_record(1, t0));
        // Duplicate ID is suppressed
        assert!(!lim.check_and_record(1, t0));
        for id in 2..=5 {
            assert!(lim.check_and_record(id, t0));
        }
        // 6th unique notification within 60 s is throttled
        assert!(!lim.check_and_record(6, t0));
        assert_eq!(lim.suppressed_count(), 1);

        // After 61 s window resets
        assert!(lim.check_and_record(7, t0 + Duration::from_secs(61)));
    }

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_semver("3.14.0", "3.15.0"));
        assert!(is_newer_semver("3.15.0", "3.15.1"));
        assert!(!is_newer_semver("3.15.0", "3.15.0"));
        assert!(!is_newer_semver("3.16.0", "3.15.9"));
    }
}
