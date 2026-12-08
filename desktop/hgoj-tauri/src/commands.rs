//! 白名单 Tauri IPC 命令：供本地设置页、引导页与前端桌面态调用。

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use url::Url;

use crate::auth::{LocalAuthState, sanitize_next_path};
use crate::desktop::{
    UpdateCheckResult, apply_autostart, check_update_manifest, open_external_url_checked,
    reveal_path_in_os,
};
use crate::logging::DesktopLogger;
use crate::proxy::{HealthCheckResult, Proxy};
use crate::runner::{
    LocalCompileResult, LocalRunResult, compile_and_run_local, compile_workspace_file,
    format_source_code,
};
use crate::settings::{DesktopSettings, DesktopSettingsPatch, SettingsStore};
use crate::toolchains::{ToolchainManager, ToolchainOverview, ToolchainUpdateCheckResult};
use crate::workspace::{
    WorkspaceFileEntry, WorkspaceInitResponse, WorkspaceManager, detect_local_includes,
};
use tauri::{WebviewUrl, WebviewWindowBuilder};

pub struct DesktopAppState {
    pub port: u16,
    pub auth: Arc<LocalAuthState>,
    pub proxy: Arc<Proxy>,
    pub settings: Arc<SettingsStore>,
    pub logger: Arc<DesktopLogger>,
    pub toolchains: Arc<ToolchainManager>,
    pub workspaces: Arc<WorkspaceManager>,
}

#[derive(Debug, Serialize)]
pub struct SettingsSnapshot {
    pub settings: DesktopSettings,
    pub upstream_from_env: bool,
    pub app_version: &'static str,
    pub site_version: Option<String>,
    pub platform: String,
    pub config_path: String,
    pub logs_dir: String,
}

impl DesktopAppState {
    pub async fn snapshot(&self) -> SettingsSnapshot {
        let site_version = self.proxy.fetch_site_version().await;
        SettingsSnapshot {
            settings: self.settings.get(),
            upstream_from_env: self.settings.is_upstream_overridden(),
            app_version: env!("CARGO_PKG_VERSION"),
            site_version,
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            config_path: self.settings.path().display().to_string(),
            logs_dir: self.logger.dir().display().to_string(),
        }
    }

    pub fn bootstrap_url(&self, next_path: &str) -> String {
        let token = self.auth.issue_bootstrap_token();
        let next = sanitize_next_path(Some(next_path));
        format!(
            "http://127.0.0.1:{}/__desktop_auth?t={}&next={}",
            self.port,
            token,
            urlencode_param(&next)
        )
    }
}

#[tauri::command]
pub async fn get_settings(state: State<'_, DesktopAppState>) -> Result<SettingsSnapshot, String> {
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn set_settings(
    app: AppHandle,
    state: State<'_, DesktopAppState>,
    patch: DesktopSettingsPatch,
) -> Result<SettingsSnapshot, String> {
    let prev = state.settings.get();
    let (next, upstream_changed) = state.settings.update(patch)?;

    if next.autostart != prev.autostart {
        apply_autostart(next.autostart)?;
    }
    if upstream_changed {
        state.proxy.set_upstream(&next.upstream).await?;
        close_workbench_windows(&app);
        reload_main_window(&app, &state, "/");
    }
    if (next.zoom - prev.zoom).abs() > f64::EPSILON
        && let Some(win) = app.get_webview_window("main")
    {
        let _ = win.set_zoom(next.zoom);
    }

    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn reset_settings(
    app: AppHandle,
    state: State<'_, DesktopAppState>,
) -> Result<SettingsSnapshot, String> {
    let (next, upstream_changed) = state.settings.reset_defaults()?;
    let _ = apply_autostart(next.autostart);
    if upstream_changed {
        state.proxy.set_upstream(&next.upstream).await?;
        close_workbench_windows(&app);
        reload_main_window(&app, &state, "/");
    }
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn complete_onboarding(
    app: AppHandle,
    state: State<'_, DesktopAppState>,
    upstream: String,
) -> Result<(), String> {
    let check = state.proxy.check_upstream_health(&upstream).await;
    if !check.ok {
        return Err(check.message);
    }
    state.settings.update(DesktopSettingsPatch {
        upstream: Some(check.upstream.clone()),
        ..Default::default()
    })?;
    state.proxy.set_upstream(&check.upstream).await?;
    reload_main_window(&app, &state, "/");
    Ok(())
}

#[tauri::command]
pub async fn check_health(
    state: State<'_, DesktopAppState>,
    upstream: String,
) -> Result<HealthCheckResult, String> {
    Ok(state.proxy.check_upstream_health(&upstream).await)
}

#[tauri::command]
pub async fn check_update(state: State<'_, DesktopAppState>) -> Result<UpdateCheckResult, String> {
    Ok(check_update_manifest(&state.settings).await)
}

#[tauri::command]
pub async fn copy_diagnostics(state: State<'_, DesktopAppState>) -> Result<String, String> {
    let cfg = state.settings.get();
    let site_version = state.proxy.fetch_site_version().await;
    let payload = serde_json::json!({
        "app_version": env!("CARGO_PKG_VERSION"),
        "site_version": site_version,
        "platform": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "upstream": cfg.upstream,
        "notifications": cfg.notifications,
        "close_action": cfg.close_action,
        "updater": {
            "enabled": cfg.updater.enabled,
            "channel": cfg.updater.channel,
        },
        "recent_logs": state.logger.tail_redacted(200),
    });
    serde_json::to_string_pretty(&payload).map_err(|e| format!("序列化诊断信息失败: {e}"))
}

#[tauri::command]
pub async fn open_logs_dir(state: State<'_, DesktopAppState>) -> Result<(), String> {
    reveal_path_in_os(state.logger.dir())
}

#[tauri::command]
pub async fn open_download_item(
    state: State<'_, DesktopAppState>,
    path: String,
) -> Result<(), String> {
    let base = crate::workspace::strip_windows_verbatim_prefix(
        state
            .settings
            .effective_download_dir()
            .canonicalize()
            .map_err(|_| "下载目录不可访问".to_string())?,
    );
    let target = crate::workspace::strip_windows_verbatim_prefix(
        PathBuf::from(&path)
            .canonicalize()
            .map_err(|_| "目标文件不存在".to_string())?,
    );
    if !target.starts_with(&base) {
        return Err("仅允许打开下载目录内的文件".to_string());
    }
    reveal_path_in_os(&target)
}

/// 桌面端前端调用系统默认浏览器打开当前站点路径（如设备授权 `/device-auth?code=...`、Passkey 绑定或 Turnstile 表单）。
#[tauri::command]
pub async fn open_external_url(
    state: State<'_, DesktopAppState>,
    path_or_url: String,
) -> Result<(), String> {
    let upstream = state.proxy.upstream();
    let trimmed = path_or_url.trim();
    let final_url = if trimmed.starts_with('/') {
        let safe = sanitize_next_path(Some(trimmed));
        format!("{upstream}{safe}")
    } else {
        let target = Url::parse(trimmed).map_err(|_| "目标链接格式无效".to_string())?;
        let base = Url::parse(&upstream).map_err(|_| "站点地址配置异常".to_string())?;
        if target.origin() != base.origin() {
            return Err("仅允许打开当前配置站点的授权链接".to_string());
        }
        target.to_string()
    };
    open_external_url_checked(&final_url)
}

/// 打开公开题或比赛题的独立工作台窗口（按题目/赛题唯一标识去重）。
#[tauri::command]
pub async fn open_workbench(
    app: AppHandle,
    state: State<'_, DesktopAppState>,
    kind: String,
    problem_id: Option<i64>,
    contest_id: Option<i64>,
    label: Option<String>,
    title: Option<String>,
) -> Result<(), String> {
    let (win_label, route_path, default_title) = match kind.as_str() {
        "contest" => {
            let cid = contest_id.ok_or_else(|| "缺少比赛 ID".to_string())?;
            let lbl = label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
                .ok_or_else(|| "比赛题目标号非法".to_string())?;
            (
                format!("workbench-c-{cid}-{lbl}"),
                format!("/workbench/contest/{cid}/{lbl}"),
                format!("工作台 · 比赛 #{cid} 题 {lbl}"),
            )
        }
        _ => {
            let pid = problem_id.ok_or_else(|| "缺少题目 ID".to_string())?;
            (
                format!("workbench-p-{pid}"),
                format!("/workbench/problem/{pid}"),
                format!("工作台 · 题目 #{pid}"),
            )
        }
    };

    if let Some(existing) = app.get_webview_window(&win_label) {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    let url_str = state.bootstrap_url(&route_path);
    let url: tauri::Url = url_str
        .parse()
        .map_err(|e| format!("构造工作台地址失败: {e}"))?;
    let local_origin = format!("http://127.0.0.1:{}", state.port);
    let init_script = format!(
        "window.__HGOJ_DESKTOP__ = Object.freeze({{ version: {:?} }});",
        env!("CARGO_PKG_VERSION")
    );
    let win_title = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("工作台 · {s}"))
        .unwrap_or(default_title);

    state.logger.info(
        "workbench",
        &format!("opening workbench window label={win_label} route={route_path}"),
    );

    WebviewWindowBuilder::new(&app, &win_label, WebviewUrl::External(url))
        .title(&win_title)
        .inner_size(1440.0, 900.0)
        .min_inner_size(1024.0, 680.0)
        .disable_drag_drop_handler()
        .initialization_script(&init_script)
        .on_navigation(move |nav_url| {
            let origin = nav_url.origin().ascii_serialization();
            if origin.eq_ignore_ascii_case(&local_origin) {
                return true;
            }
            let _ = open_external_url_checked(nav_url.as_str());
            false
        })
        .build()
        .map_err(|e| format!("打开工作台窗口失败: {e}"))?;

    Ok(())
}

#[tauri::command]
pub async fn close_all_workbenches(app: AppHandle) -> Result<(), String> {
    close_workbench_windows(&app);
    Ok(())
}

#[tauri::command]
pub async fn wb_init_workspace(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    lang_code: String,
    starter_code: String,
    legacy_draft: Option<String>,
) -> Result<WorkspaceInitResponse, String> {
    state.workspaces.init_workspace(
        &workspace_id,
        &lang_code,
        &starter_code,
        legacy_draft.as_deref(),
    )
}

#[tauri::command]
pub async fn wb_list_files(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    main_file: Option<String>,
) -> Result<Vec<WorkspaceFileEntry>, String> {
    state
        .workspaces
        .list_files(&workspace_id, main_file.as_deref())
}

#[tauri::command]
pub async fn wb_read_file(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    rel_path: String,
) -> Result<String, String> {
    state.workspaces.read_file(&workspace_id, &rel_path)
}

#[tauri::command]
pub async fn wb_write_file(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    rel_path: String,
    content: String,
) -> Result<(), String> {
    state
        .workspaces
        .write_file(&workspace_id, &rel_path, &content)
}

#[tauri::command]
pub async fn wb_rename_file(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    old_path: String,
    new_path: String,
) -> Result<(), String> {
    state
        .workspaces
        .rename_file(&workspace_id, &old_path, &new_path)
}

#[tauri::command]
pub async fn wb_delete_file(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    rel_path: String,
) -> Result<(), String> {
    state.workspaces.delete_file(&workspace_id, &rel_path)
}

#[tauri::command]
pub async fn wb_open_in_external_editor(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
) -> Result<(), String> {
    let dir = state.workspaces.resolve_workspace_dir(&workspace_id)?;
    if crate::toolchains::which_in_path("code").is_some() {
        let _ = std::process::Command::new("code").arg(&dir).spawn();
        return Ok(());
    }
    reveal_path_in_os(&dir)
}

#[tauri::command]
pub async fn wb_compile(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    lang_code: String,
    main_file: String,
) -> Result<LocalCompileResult, String> {
    let cwd = state.workspaces.resolve_workspace_dir(&workspace_id)?;
    let src = state
        .workspaces
        .resolve_file_path(&workspace_id, &main_file)?;
    let mut res = compile_workspace_file(&state.toolchains, &lang_code, &src, &cwd, false).await;
    if let Some(ref td) = res.temp_dir {
        let _ = std::fs::remove_dir_all(td);
        res.temp_dir = None;
    }
    Ok(res)
}

#[tauri::command]
pub async fn wb_run_local(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    lang_code: String,
    main_file: String,
    stdin_text: String,
    timeout_secs: Option<u64>,
    memory_limit_mb: Option<u64>,
) -> Result<LocalRunResult, String> {
    let wb = state.settings.get().workbench;
    let cwd = state.workspaces.resolve_workspace_dir(&workspace_id)?;
    let src = state
        .workspaces
        .resolve_file_path(&workspace_id, &main_file)?;
    Ok(compile_and_run_local(
        &state.toolchains,
        &lang_code,
        &src,
        &cwd,
        &stdin_text,
        timeout_secs.unwrap_or(wb.timeout_secs),
        memory_limit_mb.unwrap_or(wb.memory_limit_mb),
    )
    .await)
}

#[tauri::command]
pub async fn wb_format_code(
    state: State<'_, DesktopAppState>,
    workspace_id: String,
    lang_code: String,
    source: String,
) -> Result<String, String> {
    let cwd = state.workspaces.resolve_workspace_dir(&workspace_id)?;
    format_source_code(&state.toolchains, &lang_code, &source, &cwd).await
}

#[tauri::command]
pub async fn wb_detect_local_includes(lang_code: String, source: String) -> Vec<String> {
    detect_local_includes(&lang_code, &source)
}

#[tauri::command]
pub async fn wb_get_toolchains(
    state: State<'_, DesktopAppState>,
) -> Result<ToolchainOverview, String> {
    Ok(state.toolchains.overview())
}

#[tauri::command]
pub async fn wb_repair_toolchain(
    state: State<'_, DesktopAppState>,
    pack: String,
) -> Result<String, String> {
    state.toolchains.repair_pack(&pack)
}

#[tauri::command]
pub async fn wb_install_macos_clt(state: State<'_, DesktopAppState>) -> Result<String, String> {
    state.toolchains.trigger_clt_install()
}

#[tauri::command]
pub async fn wb_check_toolchain_updates(
    state: State<'_, DesktopAppState>,
    manifest_url: Option<String>,
) -> Result<ToolchainUpdateCheckResult, String> {
    let custom = manifest_url.or_else(|| state.settings.get().workbench.toolchains_manifest_url);
    let url = ToolchainManager::default_manifest_url(custom.as_deref());
    Ok(state.toolchains.check_remote_updates(&url).await)
}

#[tauri::command]
pub async fn wb_update_toolchain_pack(
    state: State<'_, DesktopAppState>,
    pack: String,
    archive_url: String,
    sha256: String,
) -> Result<String, String> {
    state
        .toolchains
        .install_pack_from_archive(&pack, &archive_url, &sha256)
        .await
}

#[tauri::command]
pub async fn wb_install_toolchain_pack(
    state: State<'_, DesktopAppState>,
    pack: String,
    manifest_url: Option<String>,
) -> Result<String, String> {
    let custom = manifest_url.or_else(|| state.settings.get().workbench.toolchains_manifest_url);
    let url = ToolchainManager::default_manifest_url(custom.as_deref());
    state.toolchains.install_pack_on_demand(&pack, &url).await
}

#[tauri::command]
pub async fn wb_uninstall_toolchain_pack(
    state: State<'_, DesktopAppState>,
    pack: String,
) -> Result<String, String> {
    state.toolchains.uninstall_pack(&pack)
}

/// 签发一次性本地 WebSocket 握手票据（供 PTY / LSP / DAP 通道兼容 macOS WKWebView）。
#[tauri::command]
pub async fn wb_issue_ws_ticket(state: State<'_, DesktopAppState>) -> Result<String, String> {
    Ok(state.auth.issue_ws_ticket())
}

fn close_workbench_windows(app: &AppHandle) {
    for (label, win) in app.webview_windows() {
        if label.starts_with("workbench-") {
            let _ = win.close();
        }
    }
}

fn reload_main_window(app: &AppHandle, state: &DesktopAppState, next_path: &str) {
    if let Some(win) = app.get_webview_window("main") {
        let url_str = state.bootstrap_url(next_path);
        if let Ok(url) = url_str.parse::<tauri::Url>() {
            let _ = win.navigate(url);
        }
    }
}

fn urlencode_param(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
