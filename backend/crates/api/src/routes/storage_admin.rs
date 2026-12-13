//! v3.19.0 admin storage settings, health test, key rotation and migration jobs.

use crate::auth_extract::{load_session_context, require_admin, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use crate::storage::s3::{effective_endpoint, S3RuntimeConfig, S3Storage};
use crate::storage::AssetStorage;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::assets::{self, AssetUsage, MigrationJobRow};
use hgoj_db::storage::{self, AvatarSettings, AvatarSettingsUpdate, StorageConfigUpdate};
use hgoj_domain::AppError;
use hgoj_domain::{S3AddressingStyle, S3Provider, StorageBackend};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct StorageSettingsView {
    pub backend: StorageBackend,
    pub s3_provider: S3Provider,
    pub s3_endpoint: String,
    pub s3_bucket: String,
    pub s3_region: String,
    pub s3_prefix: String,
    pub s3_addressing_style: S3AddressingStyle,
    pub s3_disable_bulk_delete: bool,
    pub access_key_configured: bool,
    pub secret_key_configured: bool,
    pub credentials_updated_at: Option<DateTime<Utc>>,
    pub key_writable: bool,
    pub max_total_bytes: i64,
    pub warn_percent: i64,
    pub min_free_bytes: i64,
    pub trash_retention_days: i64,
    pub unbound_ttl_hours: i64,
    pub upload_rate_per_min: i64,
    pub package_max_bytes: i64,
    pub local_dir: String,
    pub default_backend: StorageBackend,
    pub s3_configured: bool,
    pub s3_error: Option<String>,
    pub usage: AssetUsage,
    pub avatar: AvatarSettings,
}

async fn build_view(state: &AppState) -> Result<StorageSettingsView, AppError> {
    let config = hgoj_db::storage::get_storage_config(&state.pool).await?;
    let usage = assets::usage_summary(&state.pool, config.max_total_bytes).await?;
    let avatar = hgoj_db::storage::get_avatar_settings(&state.pool).await?;
    Ok(StorageSettingsView {
        backend: config.backend,
        s3_provider: config.s3_provider,
        s3_endpoint: config.s3_endpoint,
        s3_bucket: config.s3_bucket,
        s3_region: config.s3_region,
        s3_prefix: config.s3_prefix,
        s3_addressing_style: config.s3_addressing_style,
        s3_disable_bulk_delete: config.s3_disable_bulk_delete,
        access_key_configured: config.s3_access_key_enc.is_some(),
        secret_key_configured: config.s3_secret_key_enc.is_some(),
        credentials_updated_at: config.credentials_updated_at,
        key_writable: state.storage.keyring().is_writable(),
        max_total_bytes: config.max_total_bytes,
        warn_percent: config.warn_percent,
        min_free_bytes: config.min_free_bytes,
        trash_retention_days: config.trash_retention_days,
        unbound_ttl_hours: config.unbound_ttl_hours,
        upload_rate_per_min: config.upload_rate_per_min,
        package_max_bytes: config.package_max_bytes,
        local_dir: state.storage.local_dir().display().to_string(),
        default_backend: state.storage.default_backend(),
        s3_configured: state.storage.s3_configured(),
        s3_error: state.storage.s3_error(),
        usage,
        avatar,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/storage",
    tag = "Admin Storage",
    responses((status = 200, body = StorageSettingsView))
)]
pub async fn admin_get_storage(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<StorageSettingsView>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    Ok(Json(build_view(&state).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StorageUpdateRequest {
    pub storage: StorageConfigUpdate,
    pub avatar: Option<AvatarSettingsUpdate>,
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/storage",
    tag = "Admin Storage",
    request_body = StorageUpdateRequest,
    responses((status = 200, body = StorageSettingsView))
)]
pub async fn admin_update_storage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<StorageUpdateRequest>,
) -> ApiResult<Json<StorageSettingsView>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let keyring = state.storage.keyring();
    let has_storage_changes = storage::update_has_storage_changes(&body.storage);
    if has_storage_changes && !keyring.is_writable() {
        return Err(AppError::BadRequest {
            code: "storage_key_missing",
            message: "未配置 STORAGE_ENCRYPTION_KEY，存储设置当前为只读".to_string(),
            details: None,
        }
        .into());
    }

    let mut encrypted: Option<(Option<String>, Option<String>)> = None;
    if storage::update_has_credentials(&body.storage) {
        let encrypt = |raw: &Option<String>| -> Result<Option<String>, AppError> {
            match raw {
                None => Ok(None),
                Some(value) if value.is_empty() => Ok(Some(String::new())),
                Some(value) => keyring
                    .encrypt(value)
                    .map(Some)
                    .map_err(|e| AppError::Internal(format!("encrypt storage credential: {e}"))),
            }
        };
        encrypted = Some((
            encrypt(&body.storage.s3_access_key)?,
            encrypt(&body.storage.s3_secret_key)?,
        ));
    }

    if has_storage_changes {
        hgoj_db::storage::update_storage_config(&state.pool, &body.storage, encrypted).await?;
    }
    if let Some(avatar) = &body.avatar {
        hgoj_db::storage::update_avatar_settings(&state.pool, avatar).await?;
    }
    if has_storage_changes {
        state
            .storage
            .reload(&state.pool)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        state.redis.publish_storage_config_changed().await;
    }
    Ok(Json(build_view(&state).await?))
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct StorageTestRequest {
    pub backend: Option<StorageBackend>,
    pub s3_provider: Option<S3Provider>,
    pub s3_endpoint: Option<String>,
    pub s3_bucket: Option<String>,
    pub s3_region: Option<String>,
    pub s3_prefix: Option<String>,
    pub s3_addressing_style: Option<S3AddressingStyle>,
    pub s3_disable_bulk_delete: Option<bool>,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StorageTestResponse {
    pub ok: bool,
    pub backend: StorageBackend,
    pub message: String,
    pub latency_ms: Option<i64>,
}

fn env_secret(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/storage/test",
    tag = "Admin Storage",
    request_body = StorageTestRequest,
    responses((status = 200, body = StorageTestResponse))
)]
pub async fn admin_test_storage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<StorageTestRequest>,
) -> ApiResult<Json<StorageTestResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let config = hgoj_db::storage::get_storage_config(&state.pool).await?;
    let backend = body.backend.unwrap_or(config.backend);
    let started = std::time::Instant::now();

    if backend == StorageBackend::Local {
        return match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            state.storage.health(StorageBackend::Local),
        )
        .await
        {
            Ok(Ok(())) => Ok(Json(StorageTestResponse {
                ok: true,
                backend,
                message: "本地存储读写正常".to_string(),
                latency_ms: Some(started.elapsed().as_millis() as i64),
            })),
            Ok(Err(error)) => Ok(Json(StorageTestResponse {
                ok: false,
                backend,
                message: error.to_string(),
                latency_ms: Some(started.elapsed().as_millis() as i64),
            })),
            Err(_) => Ok(Json(StorageTestResponse {
                ok: false,
                backend,
                message: "本地存储探测超时".to_string(),
                latency_ms: None,
            })),
        };
    }

    let keyring = state.storage.keyring();
    let access = body
        .s3_access_key
        .clone()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            config
                .s3_access_key_enc
                .as_deref()
                .and_then(|ct| keyring.decrypt(ct).ok())
        })
        .or_else(|| env_secret("S3_ACCESS_KEY_ID"));
    let secret = body
        .s3_secret_key
        .clone()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            config
                .s3_secret_key_enc
                .as_deref()
                .and_then(|ct| keyring.decrypt(ct).ok())
        })
        .or_else(|| env_secret("S3_SECRET_ACCESS_KEY"));

    let provider = body.s3_provider.unwrap_or(config.s3_provider);
    let bucket = body.s3_bucket.unwrap_or(config.s3_bucket);
    let region = body.s3_region.unwrap_or(config.s3_region);
    let prefix = body.s3_prefix.unwrap_or_else(|| config.s3_prefix.clone());
    let requested_style = body
        .s3_addressing_style
        .unwrap_or(config.s3_addressing_style);
    let (endpoint, addressing_style) = effective_endpoint(
        provider,
        &body.s3_endpoint.unwrap_or(config.s3_endpoint),
        &bucket,
        &region,
        requested_style,
    );

    let build = S3Storage::build(&S3RuntimeConfig {
        endpoint,
        bucket,
        region,
        prefix,
        access_key: access.unwrap_or_default(),
        secret_key: secret.unwrap_or_default(),
        addressing_style,
        disable_bulk_delete: body
            .s3_disable_bulk_delete
            .unwrap_or(config.s3_disable_bulk_delete),
        unsigned_payload: matches!(
            std::env::var("S3_UNSIGNED_PAYLOAD").as_deref(),
            Ok("1") | Ok("true") | Ok("yes")
        ),
    });

    match build {
        Ok(storage) => {
            match tokio::time::timeout(std::time::Duration::from_secs(15), storage.health()).await {
                Ok(Ok(())) => Ok(Json(StorageTestResponse {
                    ok: true,
                    backend,
                    message: "S3 兼容存储读写正常".to_string(),
                    latency_ms: Some(started.elapsed().as_millis() as i64),
                })),
                Ok(Err(error)) => Ok(Json(StorageTestResponse {
                    ok: false,
                    backend,
                    message: error.to_string(),
                    latency_ms: Some(started.elapsed().as_millis() as i64),
                })),
                Err(_) => Ok(Json(StorageTestResponse {
                    ok: false,
                    backend,
                    message: "S3 探测超时".to_string(),
                    latency_ms: None,
                })),
            }
        }
        Err(error) => Ok(Json(StorageTestResponse {
            ok: false,
            backend,
            message: error.to_string(),
            latency_ms: None,
        })),
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RotateKeysResponse {
    pub ok: bool,
    pub rotated_credentials: i64,
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/storage/rotate-keys",
    tag = "Admin Storage",
    responses((status = 200, body = RotateKeysResponse))
)]
pub async fn admin_rotate_storage_keys(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<RotateKeysResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let keyring = state.storage.keyring();
    if !keyring.is_writable() {
        return Err(AppError::BadRequest {
            code: "storage_key_missing",
            message: "未配置 STORAGE_ENCRYPTION_KEY，无法轮换".to_string(),
            details: None,
        }
        .into());
    }
    let config = hgoj_db::storage::get_storage_config(&state.pool).await?;
    let mut rotated = 0i64;

    let access = config
        .s3_access_key_enc
        .as_deref()
        .map(|ct| keyring.decrypt(ct))
        .transpose()
        .map_err(|e| AppError::Internal(format!("decrypt access key: {e}")))?;
    let secret = config
        .s3_secret_key_enc
        .as_deref()
        .map(|ct| keyring.decrypt(ct))
        .transpose()
        .map_err(|e| AppError::Internal(format!("decrypt secret key: {e}")))?;

    let access_enc = access
        .as_deref()
        .map(|v| keyring.encrypt(v))
        .transpose()
        .map_err(|e| AppError::Internal(format!("encrypt access key: {e}")))?;
    let secret_enc = secret
        .as_deref()
        .map(|v| keyring.encrypt(v))
        .transpose()
        .map_err(|e| AppError::Internal(format!("encrypt secret key: {e}")))?;
    if access_enc.is_some() {
        rotated += 1;
    }
    if secret_enc.is_some() {
        rotated += 1;
    }

    hgoj_db::storage::set_encrypted_credentials(
        &state.pool,
        access_enc.as_deref(),
        secret_enc.as_deref(),
    )
    .await?;
    state
        .storage
        .reload(&state.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    state.redis.publish_storage_config_changed().await;
    Ok(Json(RotateKeysResponse {
        ok: true,
        rotated_credentials: rotated,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateMigrationRequest {
    pub target_backend: StorageBackend,
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/storage/migrations",
    tag = "Admin Storage",
    request_body = CreateMigrationRequest,
    responses((status = 201, body = MigrationJobRow))
)]
pub async fn admin_create_migration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateMigrationRequest>,
) -> ApiResult<(StatusCode, Json<MigrationJobRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    if body.target_backend == StorageBackend::S3 && !state.storage.s3_configured() {
        return Err(AppError::BadRequest {
            code: "storage_backend_unavailable",
            message: "目标 S3 存储尚未配置".to_string(),
            details: None,
        }
        .into());
    }
    let job =
        assets::create_migration_job(&state.pool, body.target_backend, Some(admin.id)).await?;
    crate::storage::migration::spawn_job(state.clone(), job.id);
    Ok((StatusCode::CREATED, Json(job)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/storage/migrations",
    tag = "Admin Storage",
    responses((status = 200, body = Vec<MigrationJobRow>))
)]
pub async fn admin_list_migrations(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<MigrationJobRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    Ok(Json(assets::list_migration_jobs(&state.pool, 30).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/storage/migrations/{id}",
    tag = "Admin Storage",
    params(("id" = i64, Path, description = "Migration job ID")),
    responses((status = 200, body = MigrationJobRow))
)]
pub async fn admin_get_migration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<MigrationJobRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    assets::get_migration_job(&state.pool, id)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::not_found("迁移任务不存在").into())
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/storage/migrations/{id}/cancel",
    tag = "Admin Storage",
    params(("id" = i64, Path, description = "Migration job ID")),
    responses((status = 200, body = MigrationJobRow))
)]
pub async fn admin_cancel_migration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<MigrationJobRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    assets::cancel_migration_job(&state.pool, id)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::not_found("迁移任务不存在或已结束").into())
}
