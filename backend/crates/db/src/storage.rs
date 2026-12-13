//! v3.19.0 storage and avatar settings persisted in the generic `settings` table.

use chrono::{DateTime, Utc};
use hgoj_domain::{
    S3AddressingStyle, S3Provider, StorageBackend, DEFAULT_AVATAR_PENDING_TTL_DAYS,
    DEFAULT_AVATAR_RATE_PER_DAY, DEFAULT_MAX_TOTAL_BYTES, DEFAULT_MIN_FREE_BYTES,
    DEFAULT_TRASH_RETENTION_DAYS, DEFAULT_UNBOUND_TTL_HOURS, DEFAULT_UPLOAD_RATE_PER_MIN,
    DEFAULT_WARN_PERCENT, PACKAGE_MAX_BYTES,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageConfig {
    pub backend: StorageBackend,
    pub s3_provider: S3Provider,
    pub s3_endpoint: String,
    pub s3_bucket: String,
    pub s3_region: String,
    pub s3_prefix: String,
    pub s3_addressing_style: S3AddressingStyle,
    pub s3_disable_bulk_delete: bool,
    /// Encrypted access key (`v1:` ciphertext), never exposed as plaintext.
    pub s3_access_key_enc: Option<String>,
    /// Encrypted secret key (`v1:` ciphertext), never exposed as plaintext.
    pub s3_secret_key_enc: Option<String>,
    pub credentials_updated_at: Option<DateTime<Utc>>,
    pub max_total_bytes: i64,
    pub warn_percent: i64,
    pub min_free_bytes: i64,
    pub trash_retention_days: i64,
    pub unbound_ttl_hours: i64,
    pub upload_rate_per_min: i64,
    pub package_max_bytes: i64,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            backend: StorageBackend::Local,
            s3_provider: S3Provider::Generic,
            s3_endpoint: String::new(),
            s3_bucket: String::new(),
            s3_region: String::new(),
            s3_prefix: "assets".to_string(),
            s3_addressing_style: S3AddressingStyle::Path,
            s3_disable_bulk_delete: true,
            s3_access_key_enc: None,
            s3_secret_key_enc: None,
            credentials_updated_at: None,
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            warn_percent: DEFAULT_WARN_PERCENT,
            min_free_bytes: DEFAULT_MIN_FREE_BYTES,
            trash_retention_days: DEFAULT_TRASH_RETENTION_DAYS,
            unbound_ttl_hours: DEFAULT_UNBOUND_TTL_HOURS,
            upload_rate_per_min: DEFAULT_UPLOAD_RATE_PER_MIN,
            package_max_bytes: PACKAGE_MAX_BYTES as i64,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AvatarSettings {
    pub upload_enabled: bool,
    pub review_required: bool,
    pub pending_ttl_days: i64,
    pub upload_rate_per_day: i64,
}

impl Default for AvatarSettings {
    fn default() -> Self {
        Self {
            upload_enabled: true,
            review_required: true,
            pending_ttl_days: DEFAULT_AVATAR_PENDING_TTL_DAYS,
            upload_rate_per_day: DEFAULT_AVATAR_RATE_PER_DAY,
        }
    }
}

async fn load_raw(pool: &PgPool) -> Result<Vec<(String, serde_json::Value)>, sqlx::Error> {
    sqlx::query_as("SELECT key, value FROM settings")
        .fetch_all(pool)
        .await
}

pub async fn get_storage_config(pool: &PgPool) -> Result<StorageConfig, sqlx::Error> {
    let mut cfg = StorageConfig::default();
    for (key, value) in load_raw(pool).await? {
        match key.as_str() {
            "storage.backend" => {
                if let Some(v) = value.as_str().and_then(StorageBackend::parse) {
                    cfg.backend = v;
                }
            }
            "storage.s3.provider" => {
                if let Some(v) = value.as_str().and_then(S3Provider::parse) {
                    cfg.s3_provider = v;
                }
            }
            "storage.s3.endpoint" => {
                if let Some(v) = value.as_str() {
                    cfg.s3_endpoint = v.to_string();
                }
            }
            "storage.s3.bucket" => {
                if let Some(v) = value.as_str() {
                    cfg.s3_bucket = v.to_string();
                }
            }
            "storage.s3.region" => {
                if let Some(v) = value.as_str() {
                    cfg.s3_region = v.to_string();
                }
            }
            "storage.s3.prefix" => {
                if let Some(v) = value.as_str() {
                    cfg.s3_prefix = v.to_string();
                }
            }
            "storage.s3.addressing_style" => {
                if let Some(v) = value.as_str().and_then(S3AddressingStyle::parse) {
                    cfg.s3_addressing_style = v;
                }
            }
            "storage.s3.disable_bulk_delete" => {
                if let Some(v) = value.as_bool() {
                    cfg.s3_disable_bulk_delete = v;
                }
            }
            "storage.s3.access_key_enc" => {
                if let Some(v) = value.as_str().filter(|s| !s.is_empty()) {
                    cfg.s3_access_key_enc = Some(v.to_string());
                }
            }
            "storage.s3.secret_key_enc" => {
                if let Some(v) = value.as_str().filter(|s| !s.is_empty()) {
                    cfg.s3_secret_key_enc = Some(v.to_string());
                }
            }
            "storage.s3.updated_at" => {
                if let Some(v) = value.as_str() {
                    cfg.credentials_updated_at = DateTime::parse_from_rfc3339(v)
                        .ok()
                        .map(|d| d.with_timezone(&Utc));
                }
            }
            "storage.max_total_bytes" => {
                if let Some(v) = value.as_i64() {
                    cfg.max_total_bytes = v;
                }
            }
            "storage.warn_percent" => {
                if let Some(v) = value.as_i64() {
                    cfg.warn_percent = v.clamp(1, 100);
                }
            }
            "storage.min_free_bytes" => {
                if let Some(v) = value.as_i64() {
                    cfg.min_free_bytes = v;
                }
            }
            "storage.trash_retention_days" => {
                if let Some(v) = value.as_i64() {
                    cfg.trash_retention_days = v;
                }
            }
            "storage.unbound_ttl_hours" => {
                if let Some(v) = value.as_i64() {
                    cfg.unbound_ttl_hours = v;
                }
            }
            "storage.upload_rate_per_min" => {
                if let Some(v) = value.as_i64() {
                    cfg.upload_rate_per_min = v.max(0);
                }
            }
            "storage.package_max_bytes" => {
                if let Some(v) = value.as_i64() {
                    cfg.package_max_bytes = v;
                }
            }
            _ => {}
        }
    }
    Ok(cfg)
}

async fn upsert(pool: &PgPool, key: &str, value: serde_json::Value) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES ($1, $2, now())
        ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
        "#,
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

async fn upsert_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    key: &str,
    value: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES ($1, $2, now())
        ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
        "#,
    )
    .bind(key)
    .bind(value)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn delete_key_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM settings WHERE key = $1")
        .bind(key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct StorageConfigUpdate {
    pub backend: Option<StorageBackend>,
    pub s3_provider: Option<S3Provider>,
    pub s3_endpoint: Option<String>,
    pub s3_bucket: Option<String>,
    pub s3_region: Option<String>,
    pub s3_prefix: Option<String>,
    pub s3_addressing_style: Option<S3AddressingStyle>,
    pub s3_disable_bulk_delete: Option<bool>,
    /// Plaintext access key. `None` keeps the stored value; empty string clears it.
    pub s3_access_key: Option<String>,
    /// Plaintext secret key. `None` keeps the stored value; empty string clears it.
    pub s3_secret_key: Option<String>,
    pub max_total_bytes: Option<i64>,
    pub warn_percent: Option<i64>,
    pub min_free_bytes: Option<i64>,
    pub trash_retention_days: Option<i64>,
    pub unbound_ttl_hours: Option<i64>,
    pub upload_rate_per_min: Option<i64>,
    pub package_max_bytes: Option<i64>,
}

impl StorageConfigUpdate {
    fn has_plaintext_credentials(&self) -> bool {
        self.s3_access_key.is_some() || self.s3_secret_key.is_some()
    }
}

/// Persist non-secret storage fields. Credentials are handled separately because they must be
/// encrypted by the API process (which owns `STORAGE_ENCRYPTION_KEY`).
pub async fn update_storage_config(
    pool: &PgPool,
    update: &StorageConfigUpdate,
    encrypted: Option<(Option<String>, Option<String>)>,
) -> Result<StorageConfig, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if let Some(v) = update.backend {
        upsert_tx(&mut tx, "storage.backend", serde_json::json!(v.as_str())).await?;
    }
    if let Some(v) = update.s3_provider {
        upsert_tx(
            &mut tx,
            "storage.s3.provider",
            serde_json::json!(v.as_str()),
        )
        .await?;
    }
    if let Some(v) = &update.s3_endpoint {
        upsert_tx(&mut tx, "storage.s3.endpoint", serde_json::json!(v.trim())).await?;
    }
    if let Some(v) = &update.s3_bucket {
        upsert_tx(&mut tx, "storage.s3.bucket", serde_json::json!(v.trim())).await?;
    }
    if let Some(v) = &update.s3_region {
        upsert_tx(&mut tx, "storage.s3.region", serde_json::json!(v.trim())).await?;
    }
    if let Some(v) = &update.s3_prefix {
        let cleaned = v.trim().trim_matches('/');
        upsert_tx(&mut tx, "storage.s3.prefix", serde_json::json!(cleaned)).await?;
    }
    if let Some(v) = update.s3_addressing_style {
        upsert_tx(
            &mut tx,
            "storage.s3.addressing_style",
            serde_json::json!(v.as_str()),
        )
        .await?;
    }
    if let Some(v) = update.s3_disable_bulk_delete {
        upsert_tx(
            &mut tx,
            "storage.s3.disable_bulk_delete",
            serde_json::json!(v),
        )
        .await?;
    }
    if let Some((access, secret)) = encrypted {
        if let Some(access) = access {
            if access.is_empty() {
                delete_key_tx(&mut tx, "storage.s3.access_key_enc").await?;
            } else {
                upsert_tx(
                    &mut tx,
                    "storage.s3.access_key_enc",
                    serde_json::json!(access),
                )
                .await?;
            }
        }
        if let Some(secret) = secret {
            if secret.is_empty() {
                delete_key_tx(&mut tx, "storage.s3.secret_key_enc").await?;
            } else {
                upsert_tx(
                    &mut tx,
                    "storage.s3.secret_key_enc",
                    serde_json::json!(secret),
                )
                .await?;
            }
        }
        upsert_tx(
            &mut tx,
            "storage.s3.updated_at",
            serde_json::json!(Utc::now().to_rfc3339()),
        )
        .await?;
    }
    if let Some(v) = update.max_total_bytes {
        upsert_tx(
            &mut tx,
            "storage.max_total_bytes",
            serde_json::json!(v.max(0)),
        )
        .await?;
    }
    if let Some(v) = update.warn_percent {
        upsert_tx(
            &mut tx,
            "storage.warn_percent",
            serde_json::json!(v.clamp(1, 100)),
        )
        .await?;
    }
    if let Some(v) = update.min_free_bytes {
        upsert_tx(
            &mut tx,
            "storage.min_free_bytes",
            serde_json::json!(v.max(0)),
        )
        .await?;
    }
    if let Some(v) = update.trash_retention_days {
        upsert_tx(
            &mut tx,
            "storage.trash_retention_days",
            serde_json::json!(v.clamp(1, 365)),
        )
        .await?;
    }
    if let Some(v) = update.unbound_ttl_hours {
        upsert_tx(
            &mut tx,
            "storage.unbound_ttl_hours",
            serde_json::json!(v.clamp(1, 720)),
        )
        .await?;
    }
    if let Some(v) = update.upload_rate_per_min {
        upsert_tx(
            &mut tx,
            "storage.upload_rate_per_min",
            serde_json::json!(v.max(0)),
        )
        .await?;
    }
    if let Some(v) = update.package_max_bytes {
        upsert_tx(
            &mut tx,
            "storage.package_max_bytes",
            serde_json::json!(v.max(0)),
        )
        .await?;
    }
    tx.commit().await?;
    get_storage_config(pool).await
}

/// Replace only the encrypted credential columns (used by rotate-keys).
pub async fn set_encrypted_credentials(
    pool: &PgPool,
    access_enc: Option<&str>,
    secret_enc: Option<&str>,
) -> Result<(), sqlx::Error> {
    if let Some(v) = access_enc {
        upsert(pool, "storage.s3.access_key_enc", serde_json::json!(v)).await?;
    }
    if let Some(v) = secret_enc {
        upsert(pool, "storage.s3.secret_key_enc", serde_json::json!(v)).await?;
    }
    upsert(
        pool,
        "storage.s3.updated_at",
        serde_json::json!(Utc::now().to_rfc3339()),
    )
    .await?;
    Ok(())
}

pub async fn get_avatar_settings(pool: &PgPool) -> Result<AvatarSettings, sqlx::Error> {
    let mut cfg = AvatarSettings::default();
    for (key, value) in load_raw(pool).await? {
        match key.as_str() {
            "site.avatar_upload_enabled" => {
                if let Some(v) = value.as_bool() {
                    cfg.upload_enabled = v;
                }
            }
            "site.avatar_review_required" => {
                if let Some(v) = value.as_bool() {
                    cfg.review_required = v;
                }
            }
            "site.avatar_pending_ttl_days" => {
                if let Some(v) = value.as_i64() {
                    cfg.pending_ttl_days = v.clamp(1, 90);
                }
            }
            "site.avatar_upload_rate_per_day" => {
                if let Some(v) = value.as_i64() {
                    cfg.upload_rate_per_day = v.max(0);
                }
            }
            _ => {}
        }
    }
    Ok(cfg)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct AvatarSettingsUpdate {
    pub upload_enabled: Option<bool>,
    pub review_required: Option<bool>,
    pub pending_ttl_days: Option<i64>,
    pub upload_rate_per_day: Option<i64>,
}

pub async fn update_avatar_settings(
    pool: &PgPool,
    update: &AvatarSettingsUpdate,
) -> Result<AvatarSettings, sqlx::Error> {
    if let Some(v) = update.upload_enabled {
        upsert(pool, "site.avatar_upload_enabled", serde_json::json!(v)).await?;
    }
    if let Some(v) = update.review_required {
        upsert(pool, "site.avatar_review_required", serde_json::json!(v)).await?;
    }
    if let Some(v) = update.pending_ttl_days {
        upsert(
            pool,
            "site.avatar_pending_ttl_days",
            serde_json::json!(v.clamp(1, 90)),
        )
        .await?;
    }
    if let Some(v) = update.upload_rate_per_day {
        upsert(
            pool,
            "site.avatar_upload_rate_per_day",
            serde_json::json!(v.max(0)),
        )
        .await?;
    }
    get_avatar_settings(pool).await
}

/// Whether the update carries plaintext credentials that need encryption/rotation.
pub fn update_has_credentials(update: &StorageConfigUpdate) -> bool {
    update.has_plaintext_credentials()
}

/// Whether the update modifies any storage setting.
pub fn update_has_storage_changes(update: &StorageConfigUpdate) -> bool {
    update.backend.is_some()
        || update.s3_provider.is_some()
        || update.s3_endpoint.is_some()
        || update.s3_bucket.is_some()
        || update.s3_region.is_some()
        || update.s3_prefix.is_some()
        || update.s3_addressing_style.is_some()
        || update.s3_disable_bulk_delete.is_some()
        || update.s3_access_key.is_some()
        || update.s3_secret_key.is_some()
        || update.max_total_bytes.is_some()
        || update.warn_percent.is_some()
        || update.min_free_bytes.is_some()
        || update.trash_retention_days.is_some()
        || update.unbound_ttl_hours.is_some()
        || update.upload_rate_per_min.is_some()
        || update.package_max_bytes.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_plan() {
        let cfg = StorageConfig::default();
        assert_eq!(cfg.backend, StorageBackend::Local);
        assert_eq!(cfg.max_total_bytes, DEFAULT_MAX_TOTAL_BYTES);
        assert_eq!(cfg.warn_percent, 80);
        assert_eq!(cfg.min_free_bytes, DEFAULT_MIN_FREE_BYTES);
        assert_eq!(cfg.trash_retention_days, 30);
        assert_eq!(cfg.unbound_ttl_hours, 24);
        assert_eq!(cfg.upload_rate_per_min, 30);
        assert_eq!(cfg.package_max_bytes, PACKAGE_MAX_BYTES as i64);
        assert!(cfg.s3_disable_bulk_delete);

        let avatar = AvatarSettings::default();
        assert!(avatar.upload_enabled);
        assert!(avatar.review_required);
        assert_eq!(avatar.pending_ttl_days, 7);
        assert_eq!(avatar.upload_rate_per_day, 5);
    }
}
