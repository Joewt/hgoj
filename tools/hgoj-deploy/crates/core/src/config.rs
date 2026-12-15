use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::models::{DeployConfig, ImageMode, Secrets, CONFIG_VERSION, DEFAULT_IMAGE_TAG};

pub const DATA_DIR_NAME: &str = "HGOJ Deploy";
pub const DATA_DIR_ENV: &str = "HGOJ_DEPLOY_DATA_DIR";

pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var(DATA_DIR_ENV) {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(DATA_DIR_NAME)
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
        config.image_tag = DEFAULT_IMAGE_TAG.into();
    }
    // HGOJ Deploy pulls released images; local image builds are intentionally
    // disabled. Normalize older configs that saved "build".
    config.image_mode = ImageMode::Release;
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
    config.server.local_judge_concurrency = config.server.local_judge_concurrency.max(1);
    config.judge.instances = config.judge.instances.max(1);
    config.judge.concurrency = config.judge.concurrency.max(1);
    let mut cleaned_overrides = std::collections::BTreeMap::new();
    for (svc, vars) in &config.env_overrides {
        let svc_key = svc.trim().to_ascii_lowercase();
        if svc_key.is_empty() {
            continue;
        }
        let mut cleaned_vars = std::collections::BTreeMap::new();
        for (k, v) in vars {
            let key = k.trim();
            if is_valid_env_key(key) {
                cleaned_vars.insert(key.to_string(), v.clone());
            }
        }
        if !cleaned_vars.is_empty() {
            cleaned_overrides.insert(svc_key, cleaned_vars);
        }
    }
    config.env_overrides = cleaned_overrides;
}

pub fn is_valid_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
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

pub fn ensure_secrets_populated(secrets: &mut Secrets) -> bool {
    let mut changed = false;
    if secrets.db_password.trim().is_empty() {
        secrets.db_password = format!("hgoj_db_{}", uuid::Uuid::new_v4().simple());
        changed = true;
    }
    if secrets.bootstrap_token.trim().is_empty() {
        secrets.bootstrap_token = format!("hgoj_boot_{}", uuid::Uuid::new_v4().simple());
        changed = true;
    }
    if secrets.storage_encryption_key.trim().len() != 64 {
        secrets.storage_encryption_key = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        changed = true;
    }
    if secrets.rustfs_access_key.trim().is_empty() {
        let suffix = uuid::Uuid::new_v4().simple().to_string();
        secrets.rustfs_access_key = format!("hgoj_{}", &suffix[..12]);
        changed = true;
    }
    if secrets.rustfs_secret_key.trim().is_empty() {
        secrets.rustfs_secret_key = format!("hgoj_s3_{}", uuid::Uuid::new_v4().simple());
        changed = true;
    }
    changed
}

pub fn load_secrets(path: &Path) -> Result<Secrets> {
    if !path.exists() {
        let mut secrets = Secrets::default();
        ensure_secrets_populated(&mut secrets);
        save_secrets(path, &secrets)?;
        return Ok(secrets);
    }
    let raw = fs::read_to_string(path)?;
    let mut secrets: Secrets = serde_json::from_str(&raw)?;
    if ensure_secrets_populated(&mut secrets) {
        save_secrets(path, &secrets)?;
    }
    Ok(secrets)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn default_data_dir_uses_native_directory_name() {
        // The test process does not normally set the native override; if it is
        // set externally, only verify the env override behaves as documented.
        let dir = default_data_dir();
        if std::env::var(DATA_DIR_ENV).is_err() {
            assert!(dir.ends_with(DATA_DIR_NAME));
        }
    }

    #[test]
    fn atomic_save_applies_expected_permissions() {
        let dir = tempfile::tempdir().expect("tempdir");
        let config_path = dir.path().join("config.json");
        let secrets_path = dir.path().join("secrets.json");
        let mut config = DeployConfig::default();
        normalize_config(&mut config);
        save_config(&config_path, &config).expect("save config");
        save_secrets(
            &secrets_path,
            &Secrets {
                db_password: "db".into(),
                bootstrap_token: "boot".into(),
                ..Secrets::default()
            },
        )
        .expect("save secrets");
        let config_mode = fs::metadata(&config_path).unwrap().permissions().mode() & 0o777;
        let secrets_mode = fs::metadata(&secrets_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(config_mode, 0o644);
        assert_eq!(secrets_mode, 0o600);
    }

    #[test]
    fn normalize_fills_native_defaults() {
        let mut config = DeployConfig {
            data_dir: String::new(),
            image_tag: String::new(),
            image_platform: Some("auto".into()),
            ..DeployConfig::default()
        };
        normalize_config(&mut config);
        assert!(config.data_dir.ends_with(DATA_DIR_NAME));
        assert_eq!(config.image_tag, DEFAULT_IMAGE_TAG);
        assert_eq!(config.image_mode, ImageMode::Release);
        assert!(config.image_platform.is_none());
        assert_eq!(config.server_url, "http://127.0.0.1:8080");
    }

    #[test]
    fn load_secrets_generates_six_hundred_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("secrets.json");
        let secrets = load_secrets(&path).expect("secrets");
        assert!(!secrets.db_password.is_empty());
        assert!(!secrets.bootstrap_token.is_empty());
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
