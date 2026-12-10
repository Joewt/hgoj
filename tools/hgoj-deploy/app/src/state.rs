use std::time::Instant;

use hgoj_deploy_core::config::{
    load_config, load_secrets, normalize_config, save_config, save_secrets,
};
use hgoj_deploy_core::models::{DeployConfig, Secrets};
use hgoj_deploy_core::paths::AppPaths;
use hgoj_deploy_core::Result;
use tokio::sync::{watch, Mutex};
use tokio::task::JoinHandle;

#[derive(Debug, Clone)]
pub struct AdminSession {
    pub cookie: String,
    pub csrf: String,
    pub username: String,
}

pub struct LogHandle {
    pub shutdown: watch::Sender<bool>,
    pub task: JoinHandle<()>,
}

pub struct AppState {
    pub config: Mutex<DeployConfig>,
    pub secrets: Mutex<Secrets>,
    pub logs: Mutex<Option<LogHandle>>,
    pub started_at: Mutex<Option<Instant>>,
    pub admin_session: Mutex<Option<AdminSession>>,
}

impl AppState {
    pub async fn new() -> Result<Self> {
        hgoj_deploy_core::docker::ensure_docker_path();
        let default_paths = AppPaths::resolve("");
        default_paths.ensure()?;
        let mut config = load_config(&default_paths.config_file)?;
        normalize_config(&mut config);
        let paths = AppPaths::resolve(&config.data_dir);
        paths.ensure()?;
        if paths.config_file != default_paths.config_file && paths.config_file.exists() {
            config = load_config(&paths.config_file)?;
        }
        let secrets = load_secrets(&paths.secrets_file)?;
        save_config(&paths.config_file, &config)?;
        save_secrets(&paths.secrets_file, &secrets)?;
        Ok(Self {
            config: Mutex::new(config),
            secrets: Mutex::new(secrets),
            logs: Mutex::new(None),
            started_at: Mutex::new(None),
            admin_session: Mutex::new(None),
        })
    }

    pub async fn paths(&self) -> AppPaths {
        let config = self.config.lock().await;
        AppPaths::resolve(&config.data_dir)
    }

    pub async fn save(&self) -> Result<()> {
        let paths = self.paths().await;
        paths.ensure()?;
        save_config(&paths.config_file, &*self.config.lock().await)?;
        save_secrets(&paths.secrets_file, &*self.secrets.lock().await)?;
        Ok(())
    }
}
