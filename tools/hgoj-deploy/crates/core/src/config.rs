use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::models::{DeployConfig, Secrets, CONFIG_VERSION};

pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("HGOJ_DEPLOY_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("HGOJ Deploy")
}

pub fn detect_hgoj_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("HGOJ_DIR") {
        let path = PathBuf::from(dir);
        if is_hgoj_root(&path) {
            return Some(path);
        }
    }
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            starts.push(parent.to_path_buf());
        }
    }
    for start in starts {
        let mut current = Some(start.as_path());
        while let Some(dir) = current {
            if is_hgoj_root(dir) {
                return Some(dir.to_path_buf());
            }
            current = dir.parent();
        }
    }
    None
}

pub fn is_hgoj_root(path: &Path) -> bool {
    path.join("backend/Cargo.toml").is_file() && path.join("deploy/docker-compose.yml").is_file()
}

pub fn normalize_config(config: &mut DeployConfig) {
    if config.version == 0 {
        config.version = CONFIG_VERSION;
    }
    if config.data_dir.trim().is_empty() {
        config.data_dir = default_data_dir().to_string_lossy().into_owned();
    }
    if config.hgoj_dir.is_none() {
        config.hgoj_dir = detect_hgoj_dir().map(|p| p.to_string_lossy().into_owned());
    }
    if config.server_url.trim().is_empty() {
        config.server_url = format!("http://127.0.0.1:{}", config.port);
    }
    if config.image_tag.trim().is_empty() {
        config.image_tag = "v3.16.3".into();
    }
    config.image_platform = config
        .image_platform
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "auto")
        .map(str::to_string);
    for image in [
        &mut config.custom_images.api,
        &mut config.custom_images.judge,
        &mut config.custom_images.web,
    ] {
        *image = image
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
    }
    config.port = config.port.clamp(1, 65535);
}

pub fn load_config(path: &Path) -> Result<DeployConfig> {
    if !path.exists() {
        let mut config = DeployConfig::default();
        normalize_config(&mut config);
        return Ok(config);
    }
    let raw = fs::read_to_string(path)?;
    let mut config: DeployConfig = serde_json::from_str(&raw)?;
    normalize_config(&mut config);
    Ok(config)
}

pub fn save_config(path: &Path, config: &DeployConfig) -> Result<()> {
    let raw = serde_json::to_vec_pretty(config)?;
    atomic_write(path, &raw, 0o644)
}

pub fn load_secrets(path: &Path) -> Result<Secrets> {
    if !path.exists() {
        let secrets = Secrets {
            db_password: format!("hgoj_db_{}", uuid::Uuid::new_v4().simple()),
            bootstrap_token: format!("hgoj_boot_{}", uuid::Uuid::new_v4().simple()),
            ..Secrets::default()
        };
        save_secrets(path, &secrets)?;
        return Ok(secrets);
    }
    let raw = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&raw)?)
}

pub fn save_secrets(path: &Path, secrets: &Secrets) -> Result<()> {
    let raw = serde_json::to_vec_pretty(secrets)?;
    atomic_write(path, &raw, 0o600)
}

fn atomic_write(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4().simple()));
    fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    {
        let _ = mode;
    }
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn ensure_server_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}
