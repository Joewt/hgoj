//! v3.19.0 asset storage kernel: trait, local/S3 backends, encrypted config and hot reload.

pub mod crypto;
pub mod local;
pub mod migration;
pub mod process;
pub mod s3;
pub mod service;

pub use crypto::{StorageKeyError, StorageKeyring};
pub use local::LocalStorage;
pub use s3::{effective_endpoint, S3RuntimeConfig, S3Storage};

use async_trait::async_trait;
use bytes::Bytes;
use hgoj_db::storage::{get_storage_config, StorageConfig};
use hgoj_domain::{AppError, S3AddressingStyle, S3Provider, StorageBackend};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tracing::{info, warn};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("object not found")]
    NotFound,
    #[error("storage backend unavailable: {0}")]
    Unavailable(String),
    #[error("storage backend error: {0}")]
    Backend(String),
    #[error("storage io error: {0}")]
    Io(String),
    #[error("invalid object key")]
    InvalidKey,
    #[error("storage encryption key is missing")]
    MissingKey,
}

impl StorageError {
    pub fn into_app_error(self) -> AppError {
        match self {
            Self::NotFound => AppError::NotFound {
                code: "asset_not_found",
                message: "资源不存在".to_string(),
            },
            Self::Unavailable(message) => AppError::BadGateway {
                code: "storage_backend_unavailable",
                message: format!("存储后端不可用：{message}"),
            },
            Self::Backend(message) => {
                warn!(error = %message, "storage backend operation failed");
                AppError::BadGateway {
                    code: "storage_backend_error",
                    message: "存储后端操作失败".to_string(),
                }
            }
            Self::Io(message) => AppError::Internal(message),
            Self::InvalidKey => AppError::Internal("invalid storage object key".to_string()),
            Self::MissingKey => AppError::BadRequest {
                code: "storage_key_missing",
                message: "未配置 STORAGE_ENCRYPTION_KEY，存储设置当前为只读".to_string(),
                details: None,
            },
        }
    }
}

#[async_trait]
pub trait AssetStorage: Send + Sync {
    async fn put(&self, key: &str, bytes: Bytes, content_type: &str) -> Result<(), StorageError>;
    async fn get(&self, key: &str) -> Result<Bytes, StorageError>;
    async fn get_range(&self, key: &str, start: u64, end: u64) -> Result<Bytes, StorageError>;
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
    async fn health(&self) -> Result<(), StorageError>;
}

struct Runtime {
    default_backend: StorageBackend,
    s3: Option<Arc<S3Storage>>,
    s3_error: Option<String>,
}

/// Owns the local backend and an optional S3 runtime. Writes use the configured default backend;
/// reads dispatch on the backend recorded on each asset.
pub struct StorageManager {
    local: Arc<LocalStorage>,
    local_dir: PathBuf,
    keyring: StorageKeyring,
    runtime: RwLock<Runtime>,
    config: RwLock<StorageConfig>,
}

impl StorageManager {
    pub fn new(local_dir: PathBuf, keyring: StorageKeyring) -> Result<Self, StorageError> {
        let local = Arc::new(LocalStorage::new(local_dir.clone())?);
        Ok(Self {
            local,
            local_dir,
            keyring,
            runtime: RwLock::new(Runtime {
                default_backend: StorageBackend::Local,
                s3: None,
                s3_error: None,
            }),
            config: RwLock::new(StorageConfig::default()),
        })
    }

    pub fn keyring(&self) -> &StorageKeyring {
        &self.keyring
    }

    pub fn local_dir(&self) -> &Path {
        &self.local_dir
    }

    pub fn config(&self) -> StorageConfig {
        self.config.read().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn default_backend(&self) -> StorageBackend {
        self.runtime
            .read()
            .map(|r| r.default_backend)
            .unwrap_or(StorageBackend::Local)
    }

    pub fn s3_configured(&self) -> bool {
        self.runtime.read().map(|r| r.s3.is_some()).unwrap_or(false)
    }

    pub fn s3_error(&self) -> Option<String> {
        self.runtime.read().ok().and_then(|r| r.s3_error.clone())
    }

    /// Fetch the latest settings and rebuild the S3 runtime. The local backend is always present.
    pub async fn reload(&self, pool: &sqlx::PgPool) -> Result<(), StorageError> {
        let config = get_storage_config(pool)
            .await
            .map_err(|e| StorageError::Io(format!("load storage settings: {e}")))?;
        self.apply(config);
        Ok(())
    }

    pub fn apply(&self, config: StorageConfig) {
        let runtime = self.build_runtime(&config);
        if let Ok(mut guard) = self.runtime.write() {
            *guard = runtime;
        }
        if let Ok(mut guard) = self.config.write() {
            *guard = config;
        }
    }

    fn build_runtime(&self, config: &StorageConfig) -> Runtime {
        let mut runtime = Runtime {
            default_backend: StorageBackend::Local,
            s3: None,
            s3_error: None,
        };

        let db_s3_configured = !config.s3_bucket.trim().is_empty();
        let provider = if db_s3_configured {
            config.s3_provider
        } else {
            env_parse_provider().unwrap_or(config.s3_provider)
        };
        let endpoint = first_non_empty(&config.s3_endpoint, "S3_ENDPOINT");
        let bucket = first_non_empty(&config.s3_bucket, "S3_BUCKET");
        let region = first_non_empty(&config.s3_region, "S3_REGION");
        let prefix = if config.s3_prefix.trim().is_empty() {
            std::env::var("S3_PREFIX")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "assets".to_string())
        } else {
            config.s3_prefix.clone()
        };
        let requested_style = if db_s3_configured {
            config.s3_addressing_style
        } else {
            env_parse_style().unwrap_or(config.s3_addressing_style)
        };
        let (endpoint, addressing_style) =
            effective_endpoint(provider, &endpoint, &bucket, &region, requested_style);

        if bucket.trim().is_empty() {
            runtime.s3_error = Some("S3 bucket is not configured".to_string());
            return runtime;
        }

        let access_key =
            self.resolve_secret(config.s3_access_key_enc.as_deref(), "S3_ACCESS_KEY_ID");
        let secret_key =
            self.resolve_secret(config.s3_secret_key_enc.as_deref(), "S3_SECRET_ACCESS_KEY");
        let (Some(access_key), Some(secret_key)) = (access_key, secret_key) else {
            runtime.s3_error = Some(
                "S3 credentials are not configured or the encryption key is unavailable"
                    .to_string(),
            );
            return runtime;
        };

        let disable_bulk_delete = if db_s3_configured {
            config.s3_disable_bulk_delete || provider == S3Provider::AliyunOss
        } else {
            env_bool("S3_DISABLE_BULK_DELETE")
                .unwrap_or(config.s3_disable_bulk_delete || provider == S3Provider::AliyunOss)
        };
        let unsigned_payload = env_bool("S3_UNSIGNED_PAYLOAD").unwrap_or(false);
        let desired_backend = if db_s3_configured {
            config.backend
        } else {
            env_parse_backend().unwrap_or(config.backend)
        };

        match S3Storage::build(&S3RuntimeConfig {
            endpoint,
            bucket,
            region,
            prefix,
            access_key,
            secret_key,
            addressing_style,
            disable_bulk_delete,
            unsigned_payload,
        }) {
            Ok(s3) => {
                runtime.s3 = Some(Arc::new(s3));
                // Missing master key keeps storage settings read-only and routes new uploads to
                // local storage (env S3 credentials remain available for reading legacy S3 objects).
                if desired_backend == StorageBackend::S3 && self.keyring.is_writable() {
                    runtime.default_backend = StorageBackend::S3;
                }
            }
            Err(error) => {
                runtime.s3_error = Some(error.to_string());
                warn!(error = %error, "S3 storage runtime unavailable, falling back to local writes");
            }
        }
        runtime
    }

    fn resolve_secret(&self, encrypted: Option<&str>, env_key: &str) -> Option<String> {
        if let Some(payload) = encrypted {
            match self.keyring.decrypt(payload) {
                Ok(plain) if !plain.is_empty() => return Some(plain),
                Ok(_) => {}
                Err(error) => {
                    warn!(error = %error, env_key, "failed to decrypt stored S3 credential");
                }
            }
        }
        std::env::var(env_key)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    fn backend(&self, backend: StorageBackend) -> Result<Arc<dyn AssetStorage>, StorageError> {
        match backend {
            StorageBackend::Local => Ok(self.local.clone()),
            StorageBackend::S3 => {
                let guard = self
                    .runtime
                    .read()
                    .map_err(|_| StorageError::Unavailable("storage runtime poisoned".into()))?;
                guard
                    .s3
                    .clone()
                    .map(|s| s as Arc<dyn AssetStorage>)
                    .ok_or_else(|| {
                        StorageError::Unavailable(
                            guard
                                .s3_error
                                .clone()
                                .unwrap_or_else(|| "S3 backend is not configured".to_string()),
                        )
                    })
            }
        }
    }

    pub async fn put(
        &self,
        backend: StorageBackend,
        key: &str,
        bytes: Bytes,
        content_type: &str,
    ) -> Result<(), StorageError> {
        self.backend(backend)?.put(key, bytes, content_type).await
    }

    /// Store using the current default backend and return the chosen backend.
    pub async fn put_default(
        &self,
        key: &str,
        bytes: Bytes,
        content_type: &str,
    ) -> Result<StorageBackend, StorageError> {
        let backend = self.default_backend();
        self.put(backend, key, bytes, content_type).await?;
        Ok(backend)
    }

    pub async fn get(&self, backend: StorageBackend, key: &str) -> Result<Bytes, StorageError> {
        self.backend(backend)?.get(key).await
    }

    pub async fn get_range(
        &self,
        backend: StorageBackend,
        key: &str,
        start: u64,
        end: u64,
    ) -> Result<Bytes, StorageError> {
        self.backend(backend)?.get_range(key, start, end).await
    }

    pub async fn delete(&self, backend: StorageBackend, key: &str) -> Result<(), StorageError> {
        self.backend(backend)?.delete(key).await
    }

    pub async fn health(&self, backend: StorageBackend) -> Result<(), StorageError> {
        self.backend(backend)?.health().await
    }

    /// Local disk free space in bytes (Unix); `None` when unavailable.
    pub fn local_free_bytes(&self) -> Option<u64> {
        free_bytes(&self.local_dir)
    }

    /// Quota snapshot helper: total bytes allowed (0 = unlimited).
    pub fn max_total_bytes(&self) -> i64 {
        self.config().max_total_bytes
    }
}

fn first_non_empty(db_value: &str, env_key: &str) -> String {
    let trimmed = db_value.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    std::env::var(env_key)
        .map(|v| v.trim().to_string())
        .unwrap_or_default()
}

fn parse_env_bool(raw: &str) -> Option<bool> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    Some(matches!(trimmed.as_str(), "1" | "true" | "yes" | "on"))
}

fn env_bool(key: &str) -> Option<bool> {
    std::env::var(key).ok().and_then(|v| parse_env_bool(&v))
}

fn env_parse_backend() -> Option<StorageBackend> {
    std::env::var("STORAGE_BACKEND")
        .ok()
        .and_then(|v| StorageBackend::parse(&v))
}

fn env_parse_provider() -> Option<S3Provider> {
    std::env::var("S3_PROVIDER")
        .ok()
        .and_then(|v| S3Provider::parse(&v))
}

fn env_parse_style() -> Option<S3AddressingStyle> {
    std::env::var("S3_ADDRESSING_STYLE")
        .ok()
        .and_then(|v| S3AddressingStyle::parse(&v))
}

#[cfg(unix)]
pub fn free_bytes(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc == 0 {
        Some(stat.f_bavail as u64 * stat.f_frsize as u64)
    } else {
        None
    }
}

#[cfg(not(unix))]
pub fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

/// Reload storage configuration from the database; log but do not fail startup.
pub async fn initialise_storage(pool: &sqlx::PgPool, storage: &StorageManager) {
    match storage.reload(pool).await {
        Ok(()) => {
            let config = storage.config();
            info!(
                backend = config.backend.as_str(),
                s3_configured = storage.s3_configured(),
                "asset storage initialised"
            );
            if let Some(error) = storage.s3_error() {
                warn!(error = %error, "S3 storage configured but unavailable");
            }
            if !storage.keyring().is_writable() {
                warn!(
                    "STORAGE_ENCRYPTION_KEY is not configured; storage settings are read-only and new uploads use local storage"
                );
            }
        }
        Err(error) => warn!(error = %error, "failed to initialise asset storage from settings"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_env_bool_ignores_empty_strings() {
        assert_eq!(parse_env_bool(""), None);
        assert_eq!(parse_env_bool("   "), None);
        assert_eq!(parse_env_bool("1"), Some(true));
        assert_eq!(parse_env_bool("true"), Some(true));
        assert_eq!(parse_env_bool("YES"), Some(true));
        assert_eq!(parse_env_bool("0"), Some(false));
        assert_eq!(parse_env_bool("false"), Some(false));
    }
}
