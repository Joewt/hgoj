//! 桌面端持久化配置（settings.json），不含任何会话凭证或密码。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use url::Url;

pub const DEFAULT_UPSTREAM: &str = match option_env!("HGOJ_DEFAULT_UPSTREAM") {
    Some(url) => url,
    None => "https://hgoj.ac",
};
pub const APP_IDENTIFIER: &str = "ac.hgoj.desktop";
pub const MIN_ZOOM: f64 = 0.5;
pub const MAX_ZOOM: f64 = 2.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NotificationSettings {
    #[serde(default = "default_true")]
    pub judge: bool,
    #[serde(default = "default_true")]
    pub contest: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            judge: true,
            contest: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum CloseAction {
    #[default]
    Tray,
    Quit,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdaterSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub channel: UpdateChannel,
    #[serde(default)]
    pub endpoint: Option<String>,
}

impl Default for UpdaterSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            channel: UpdateChannel::Stable,
            endpoint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WindowStateSettings {
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default = "default_height")]
    pub height: f64,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
    #[serde(default)]
    pub maximized: bool,
}

impl Default for WindowStateSettings {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkbenchSettings {
    #[serde(default = "default_wb_language")]
    pub default_language: String,
    #[serde(default = "default_wb_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default = "default_wb_memory_limit_mb")]
    pub memory_limit_mb: u64,
    #[serde(default = "default_true")]
    pub lsp_enabled: bool,
    #[serde(default)]
    pub terminal_shell: Option<String>,
    #[serde(default)]
    pub toolchains_manifest_url: Option<String>,
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        Self {
            default_language: default_wb_language(),
            timeout_secs: default_wb_timeout_secs(),
            memory_limit_mb: default_wb_memory_limit_mb(),
            lsp_enabled: true,
            terminal_shell: None,
            toolchains_manifest_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DesktopSettings {
    #[serde(default = "default_schema")]
    pub schema: u32,
    #[serde(default = "default_upstream")]
    pub upstream: String,
    #[serde(default)]
    pub notifications: NotificationSettings,
    #[serde(default)]
    pub close_action: CloseAction,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub updater: UpdaterSettings,
    #[serde(default)]
    pub download_dir: Option<String>,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
    #[serde(default)]
    pub window: WindowStateSettings,
    #[serde(default)]
    pub workbench: WorkbenchSettings,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            schema: default_schema(),
            upstream: default_upstream(),
            notifications: NotificationSettings::default(),
            close_action: CloseAction::Tray,
            autostart: false,
            updater: UpdaterSettings::default(),
            download_dir: None,
            zoom: default_zoom(),
            window: WindowStateSettings::default(),
            workbench: WorkbenchSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DesktopSettingsPatch {
    pub upstream: Option<String>,
    pub notifications: Option<NotificationSettings>,
    pub close_action: Option<CloseAction>,
    pub autostart: Option<bool>,
    pub updater: Option<UpdaterSettings>,
    pub download_dir: Option<Option<String>>,
    pub zoom: Option<f64>,
    pub window: Option<WindowStateSettings>,
    pub workbench: Option<WorkbenchSettings>,
}

fn default_true() -> bool {
    true
}
fn default_schema() -> u32 {
    1
}
fn default_upstream() -> String {
    DEFAULT_UPSTREAM.to_string()
}
fn default_zoom() -> f64 {
    1.0
}
fn default_width() -> f64 {
    1280.0
}
fn default_height() -> f64 {
    860.0
}
fn default_wb_language() -> String {
    "cpp".to_string()
}
fn default_wb_timeout_secs() -> u64 {
    5
}
fn default_wb_memory_limit_mb() -> u64 {
    512
}

/// 严格校验服务器地址：仅允许 http / https，必须包含 host，无尾斜杠。
pub fn validate_upstream(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed)
        .map_err(|_| "服务器地址格式无效，请以 http:// 或 https:// 开头".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("仅支持 http:// 或 https:// 协议".to_string());
    }
    if parsed.host_str().is_none() {
        return Err("服务器地址缺少主机名".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("服务器地址不允许携带凭据".to_string());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("服务器地址不允许包含查询参数或锚点".to_string());
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

pub fn app_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_IDENTIFIER)
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| app_config_dir().join("downloads"))
}

pub struct SettingsStore {
    path: PathBuf,
    env_upstream: Option<String>,
    needs_onboarding: Mutex<bool>,
    current: Mutex<DesktopSettings>,
}

impl SettingsStore {
    pub fn load_default() -> Self {
        let dir = app_config_dir();
        let env_upstream = std::env::var("HGOJ_UPSTREAM")
            .ok()
            .and_then(|v| validate_upstream(&v).ok());
        Self::load_from_path(dir.join("settings.json"), env_upstream)
    }

    pub fn load_from_path(path: PathBuf, env_upstream: Option<String>) -> Self {
        let existed = path.exists();
        let mut settings = if existed {
            match fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<DesktopSettings>(&s).ok())
            {
                Some(mut parsed) => {
                    match validate_upstream(&parsed.upstream) {
                        Ok(valid) => parsed.upstream = valid,
                        Err(_) => parsed.upstream = DEFAULT_UPSTREAM.to_string(),
                    }
                    parsed.zoom = parsed.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
                    parsed
                }
                None => {
                    let bak = path.with_extension("json.bak");
                    let _ = fs::copy(&path, &bak);
                    DesktopSettings::default()
                }
            }
        } else {
            DesktopSettings::default()
        };

        if let Some(ref env_url) = env_upstream {
            settings.upstream = env_url.clone();
        }

        let needs_onboarding = !existed && env_upstream.is_none();

        Self {
            path,
            env_upstream,
            needs_onboarding: Mutex::new(needs_onboarding),
            current: Mutex::new(settings),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_upstream_overridden(&self) -> bool {
        self.env_upstream.is_some()
    }

    pub fn needs_onboarding(&self) -> bool {
        *self.needs_onboarding.lock().expect("onboarding lock")
    }

    pub fn mark_onboarded(&self) {
        *self.needs_onboarding.lock().expect("onboarding lock") = false;
    }

    pub fn get(&self) -> DesktopSettings {
        self.current.lock().expect("settings lock").clone()
    }

    pub fn effective_download_dir(&self) -> PathBuf {
        let cfg = self.get();
        cfg.download_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(default_download_dir)
    }

    pub fn update(&self, patch: DesktopSettingsPatch) -> Result<(DesktopSettings, bool), String> {
        let mut guard = self.current.lock().expect("settings lock");
        let mut next = guard.clone();
        let mut upstream_changed = false;

        if let Some(raw_up) = patch.upstream
            && self.env_upstream.is_none()
        {
            let valid = validate_upstream(&raw_up)?;
            if valid != next.upstream {
                upstream_changed = true;
                next.upstream = valid;
            }
        }
        if let Some(notif) = patch.notifications {
            next.notifications = notif;
        }
        if let Some(close) = patch.close_action {
            next.close_action = close;
        }
        if let Some(auto) = patch.autostart {
            next.autostart = auto;
        }
        if let Some(mut upd) = patch.updater {
            if let Some(ref ep) = upd.endpoint {
                let trimmed = ep.trim();
                if trimmed.is_empty() {
                    upd.endpoint = None;
                } else {
                    upd.endpoint = Some(validate_upstream(trimmed)?);
                }
            }
            next.updater = upd;
        }
        if let Some(dir) = patch.download_dir {
            next.download_dir = dir.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
        if let Some(z) = patch.zoom {
            if !z.is_finite() {
                return Err("缩放比例无效".to_string());
            }
            next.zoom = z.clamp(MIN_ZOOM, MAX_ZOOM);
        }
        if let Some(win) = patch.window {
            next.window = win;
        }
        if let Some(mut wb) = patch.workbench {
            if !matches!(
                wb.default_language.as_str(),
                "c" | "cpp" | "python" | "java" | "go" | "rust"
            ) {
                wb.default_language = default_wb_language();
            }
            wb.timeout_secs = wb.timeout_secs.clamp(1, 30);
            wb.memory_limit_mb = wb.memory_limit_mb.clamp(64, 4096);
            wb.terminal_shell = wb
                .terminal_shell
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if let Some(ref raw_url) = wb.toolchains_manifest_url {
                let trimmed = raw_url.trim();
                if trimmed.is_empty() {
                    wb.toolchains_manifest_url = None;
                } else {
                    wb.toolchains_manifest_url = Some(validate_upstream(trimmed)?);
                }
            }
            next.workbench = wb;
        }

        write_atomic(&self.path, &next)?;
        *guard = next.clone();
        self.mark_onboarded();
        Ok((next, upstream_changed))
    }

    pub fn reset_defaults(&self) -> Result<(DesktopSettings, bool), String> {
        let mut guard = self.current.lock().expect("settings lock");
        let mut next = DesktopSettings::default();
        if let Some(ref env_url) = self.env_upstream {
            next.upstream = env_url.clone();
        }
        let upstream_changed = next.upstream != guard.upstream;
        write_atomic(&self.path, &next)?;
        *guard = next.clone();
        self.mark_onboarded();
        Ok((next, upstream_changed))
    }
}

fn write_atomic(path: &Path, settings: &DesktopSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json =
        serde_json::to_string_pretty(settings).map_err(|e| format!("序列化配置失败: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("写入临时配置失败: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("原子替换配置失败: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_upstream_enforces_http_and_rejects_bad_schemes() {
        assert_eq!(
            validate_upstream("https://hgoj.ac/").unwrap(),
            "https://hgoj.ac"
        );
        assert_eq!(
            validate_upstream("http://10.0.0.8:8080///").unwrap(),
            "http://10.0.0.8:8080"
        );
        assert!(validate_upstream("file:///etc/passwd").is_err());
        assert!(validate_upstream("javascript:alert(1)").is_err());
        assert!(validate_upstream("https://user:pass@hgoj.ac").is_err());
        assert!(validate_upstream("https://hgoj.ac?a=1").is_err());
    }

    #[test]
    fn settings_store_persists_atomically_and_recovers_corrupted_file() {
        let dir =
            std::env::temp_dir().join(format!("hgoj-settings-test-{}", rand::random::<u64>()));
        let path = dir.join("settings.json");

        // Fresh load enters onboarding when no env override
        let store = SettingsStore::load_from_path(path.clone(), None);
        assert!(store.needs_onboarding());

        let (updated, changed) = store
            .update(DesktopSettingsPatch {
                upstream: Some("http://127.0.0.1:18080/".into()),
                zoom: Some(3.5),
                ..Default::default()
            })
            .unwrap();
        assert!(changed);
        assert_eq!(updated.upstream, "http://127.0.0.1:18080");
        assert!((updated.zoom - MAX_ZOOM).abs() < f64::EPSILON);
        assert!(!store.needs_onboarding());

        // Reload reads persisted state
        let reloaded = SettingsStore::load_from_path(path.clone(), None);
        assert!(!reloaded.needs_onboarding());
        assert_eq!(reloaded.get().upstream, "http://127.0.0.1:18080");

        // Workbench settings clamping, validation, and roundtrip persistence
        let (wb_saved, _) = reloaded
            .update(DesktopSettingsPatch {
                workbench: Some(WorkbenchSettings {
                    default_language: "rust".to_string(),
                    timeout_secs: 99,
                    memory_limit_mb: 16,
                    lsp_enabled: false,
                    terminal_shell: Some("  /bin/zsh  ".to_string()),
                    toolchains_manifest_url: Some(
                        "https://mirror.hgoj.ac/toolchains.json/".to_string(),
                    ),
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(wb_saved.workbench.default_language, "rust");
        assert_eq!(wb_saved.workbench.timeout_secs, 30);
        assert_eq!(wb_saved.workbench.memory_limit_mb, 64);
        assert!(!wb_saved.workbench.lsp_enabled);
        assert_eq!(
            wb_saved.workbench.terminal_shell.as_deref(),
            Some("/bin/zsh")
        );
        assert_eq!(
            wb_saved.workbench.toolchains_manifest_url.as_deref(),
            Some("https://mirror.hgoj.ac/toolchains.json")
        );

        // Corrupt file falls back to defaults and saves .bak
        fs::write(&path, "{not valid json").unwrap();
        let recovered = SettingsStore::load_from_path(path.clone(), None);
        assert_eq!(recovered.get().upstream, DEFAULT_UPSTREAM);
        assert!(path.with_extension("json.bak").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
