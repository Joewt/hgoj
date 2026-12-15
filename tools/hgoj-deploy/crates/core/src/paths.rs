use std::fs;
use std::path::{Path, PathBuf};

use crate::config::default_data_dir;
use crate::error::Result;

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub config_file: PathBuf,
    pub secrets_file: PathBuf,
    pub compose_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub lock_file: PathBuf,
}

impl AppPaths {
    pub fn resolve(data_dir: &str) -> Self {
        let data_dir = if data_dir.trim().is_empty() {
            default_data_dir()
        } else {
            PathBuf::from(data_dir)
        };
        Self {
            config_file: data_dir.join("config.json"),
            secrets_file: data_dir.join("secrets.json"),
            compose_dir: data_dir.join("stack"),
            backups_dir: data_dir.join("backups"),
            logs_dir: data_dir.join("logs"),
            lock_file: data_dir.join(".app.lock"),
            data_dir,
        }
    }

    pub fn ensure(&self) -> Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.compose_dir)?;
        fs::create_dir_all(&self.backups_dir)?;
        fs::create_dir_all(&self.logs_dir)?;
        Ok(())
    }

    pub fn compose_file(&self) -> PathBuf {
        self.compose_dir.join("docker-compose.yml")
    }

    pub fn env_file(&self) -> PathBuf {
        self.compose_dir.join(".env")
    }

    pub fn judge_compose_file(&self) -> PathBuf {
        self.compose_dir.join("judge-compose.yml")
    }

    pub fn backup_file(&self, name: &str) -> PathBuf {
        self.backups_dir.join(name)
    }
}

impl Default for AppPaths {
    fn default() -> Self {
        Self::resolve("")
    }
}

pub fn path_display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_documented_layout() {
        let paths = AppPaths::resolve("/tmp/hgoj-native-test");
        assert_eq!(
            paths.config_file,
            Path::new("/tmp/hgoj-native-test/config.json")
        );
        assert_eq!(
            paths.secrets_file,
            Path::new("/tmp/hgoj-native-test/secrets.json")
        );
        assert_eq!(paths.compose_dir, Path::new("/tmp/hgoj-native-test/stack"));
        assert_eq!(
            paths.backups_dir,
            Path::new("/tmp/hgoj-native-test/backups")
        );
        assert_eq!(paths.logs_dir, Path::new("/tmp/hgoj-native-test/logs"));
    }
}
