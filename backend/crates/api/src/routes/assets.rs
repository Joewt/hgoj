//! v3.19.0 asset API: upload, authenticated read, Range, thumbnails, trash and admin library.

use crate::audit::{actor_from_user, request_context};
use crate::auth_extract::{
    load_session_context, require_admin, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::state::AppState;
use crate::storage::service::{
    self, can_manage_asset, can_read_asset, AssetViewer, CreateAssetInput,
};
use axum::body::Body;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use hgoj_db::assets::{self, AdminAssetFilter, AssetRow, AssetVariantRow};
use hgoj_db::models::UserRow;
use hgoj_domain::{
    asset_markdown, asset_thumb_url, asset_url, AppError, AssetKind, AssetReviewStatus, AssetScope,
    AuditCategory, AuditEvent, AuditOutcome, AuditSeverity, AuditTarget, PaginatedResponse,
    StorageBackend,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const ASSET_BODY_LIMIT: usize = 21 * 1024 * 1024;

fn parse_public_id(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::NotFound {
        code: "asset_not_found",
        message: "资源不存在".to_string(),
    })
}

#[allow(clippy::too_many_arguments)]
async fn record_asset_event(
    state: &AppState,
    headers: &HeaderMap,
    user: &UserRow,
    action: &'static str,
    operation: &'static str,
    method: &'static str,
    route: &'static str,
    status: StatusCode,
    public_id: Uuid,
) {
    let severity = if operation == "delete" {
        AuditSeverity::Warning
    } else {
        AuditSeverity::Info
    };
    let event = AuditEvent::new(
        AuditCategory::Admin,
        action,
        operation,
        AuditOutcome::Success,
        severity,
    )
    .with_actor(actor_from_user(user))
    .with_target(AuditTarget::new("asset", public_id.to_string()))
    .with_request(request_context(
        headers,
        method,
        route,
        route,
        status.as_u16(),
        None,
    ));
    state.audit.record(event).await;
}

fn scope_label(scope: AssetScope) -> &'static str {
    scope.as_str()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetUploadResponse {
    pub public_id: Uuid,
    pub url: String,
    pub thumb_url: String,
    pub markdown: String,
    pub kind: AssetKind,
    pub mime: String,
    pub ext: String,
    pub original_name: String,
    pub size: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub scope: String,
    pub scope_id: Option<i64>,
    pub review_status: AssetReviewStatus,
    pub created_at: DateTime<Utc>,
}

impl AssetUploadResponse {
    pub fn from_row(asset: &AssetRow) -> Self {
        let thumb_url = hgoj_domain::asset_thumb_url(asset.public_id);
        Self {
            public_id: asset.public_id,
            url: asset_url(asset.public_id),
            thumb_url,
            markdown: asset_markdown(asset.public_id, &asset.original_name, asset.kind),
            kind: asset.kind,
            mime: asset.mime.clone(),
            ext: asset.ext.clone(),
            original_name: asset.original_name.clone(),
            size: asset.size_bytes,
            width: asset.width,
            height: asset.height,
            scope: scope_label(asset.scope_type).to_string(),
            scope_id: asset.scope_id,
            review_status: asset.review_status,
            created_at: asset.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetActionResponse {
    pub ok: bool,
    pub public_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchAssetItemResult {
    pub public_id: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchAssetResponse {
    pub results: Vec<BatchAssetItemResult>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchAssetRequest {
    pub public_ids: Vec<String>,
}

async fn resolve_upload_scope(
    state: &AppState,
    user: &UserRow,
    purpose: Option<&str>,
    scope_id: Option<i64>,
) -> Result<(AssetScope, Option<i64>), AppError> {
    let purpose = purpose.unwrap_or("").trim().to_ascii_lowercase();
    let is_admin = user.role.is_admin();

    match purpose.as_str() {
        "global" => {
            if !is_admin {
                return Err(AppError::Forbidden {
                    code: "forbidden",
                    message: "仅管理员可上传全局资源".to_string(),
                });
            }
            Ok((AssetScope::Global, None))
        }
        "problem" | "announcement" => {
            if !is_admin {
                return Err(AppError::Forbidden {
                    code: "forbidden",
                    message: "仅管理员可上传题目或公告资源".to_string(),
                });
            }
            match scope_id {
                None => Ok((AssetScope::Unbound, None)),
                Some(id) if purpose == "problem" => {
                    let exists: Option<(i64,)> =
                        sqlx::query_as("SELECT id FROM problems WHERE id = $1")
                            .bind(id)
                            .fetch_optional(&state.pool)
                            .await?;
                    if exists.is_none() {
                        return Err(AppError::not_found("题目不存在"));
                    }
                    Ok((AssetScope::Problem, Some(id)))
                }
                Some(id) => {
                    let exists: Option<(i64,)> =
                        sqlx::query_as("SELECT id FROM announcements WHERE id = $1")
                            .bind(id)
                            .fetch_optional(&state.pool)
                            .await?;
                    if exists.is_none() {
                        return Err(AppError::not_found("公告不存在"));
                    }
                    Ok((AssetScope::Announcement, Some(id)))
                }
            }
        }
        "contest" => match scope_id {
            None => Ok((AssetScope::Unbound, None)),
            Some(id) => {
                let contest =
                    hgoj_db::contests::get_contest_by_id(&state.pool, id, true, Some(user.id))
                        .await?
                        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
                if !is_admin && !hgoj_db::contests::can_manage_contest(&contest, user) {
                    return Err(AppError::Forbidden {
                        code: "forbidden",
                        message: "只能为自建比赛上传资源".to_string(),
                    });
                }
                Ok((AssetScope::Contest, Some(id)))
            }
        },
        "" => Ok((AssetScope::Unbound, None)),
        _ => Err(AppError::bad_request(
            "invalid_asset_purpose",
            "无效的资源用途",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/assets",
    tag = "Assets",
    request_body(content = String, content_type = "multipart/form-data",
        description = "file, purpose(problem|announcement|contest|global), scope_id"),
    responses((status = 201, body = AssetUploadResponse))
)]
pub async fn upload_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<AssetUploadResponse>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let config = state.storage.config();
    if config.upload_rate_per_min > 0 {
        state
            .rate_limiter
            .check(
                &format!("asset_upload:{}", user.id),
                config.upload_rate_per_min as usize,
                Duration::from_secs(60),
            )
            .await?;
    }

    let mut file: Option<(Vec<u8>, String)> = None;
    let mut purpose: Option<String> = None;
    let mut scope_id: Option<i64> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        AppError::bad_request("invalid_asset_upload", format!("multipart error: {e}"))
    })? {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                let filename = field.file_name().unwrap_or("file").to_string();
                let data = field.bytes().await.map_err(|e| {
                    AppError::bad_request("invalid_asset_upload", format!("read file: {e}"))
                })?;
                if data.len() > ASSET_BODY_LIMIT {
                    return Err(AppError::bad_request("asset_too_large", "文件过大").into());
                }
                file = Some((data.to_vec(), filename));
            }
            "purpose" => {
                purpose = Some(field.text().await.map_err(|e| {
                    AppError::bad_request("invalid_asset_upload", format!("read purpose: {e}"))
                })?);
            }
            "scope_id" => {
                let raw = field.text().await.unwrap_or_default();
                scope_id = raw.trim().parse::<i64>().ok();
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }

    let (raw, filename) = file.ok_or_else(|| {
        AppError::bad_request("invalid_asset_upload", "请上传文件（字段名 file）")
    })?;
    let (scope, resolved_scope_id) =
        resolve_upload_scope(&state, user, purpose.as_deref(), scope_id).await?;

    let original_name = hgoj_domain::sanitize_filename(&filename);
    let asset = service::create_asset(
        &state,
        CreateAssetInput {
            original_name,
            scope,
            scope_id: resolved_scope_id,
            review_status: AssetReviewStatus::Approved,
            uploaded_by: user.id,
            avatar: false,
        },
        raw,
    )
    .await?;

    record_asset_event(
        &state,
        &headers,
        user,
        "asset_upload",
        "upload",
        "POST",
        "/api/v1/assets",
        StatusCode::CREATED,
        asset.public_id,
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(AssetUploadResponse::from_row(&asset)),
    ))
}

fn rfc5987_encode(name: &str) -> String {
    let mut out = String::new();
    for byte in name.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '_' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn response_cache_control(public: bool) -> HeaderValue {
    HeaderValue::from_static(if public {
        "public, max-age=31536000, immutable"
    } else {
        "private, no-store"
    })
}

async fn asset_public_for_cache(state: &AppState, asset: &AssetRow) -> Result<bool, AppError> {
    if asset.deleted_at.is_some() {
        return Ok(false);
    }
    match asset.scope_type {
        AssetScope::Global => Ok(true),
        AssetScope::Avatar => Ok(asset.review_status == AssetReviewStatus::Approved),
        AssetScope::Announcement => {
            let Some(id) = asset.scope_id else {
                return Ok(false);
            };
            let visible: Option<(bool,)> =
                sqlx::query_as("SELECT is_visible FROM announcements WHERE id = $1")
                    .bind(id)
                    .fetch_optional(&state.pool)
                    .await?;
            Ok(visible.map(|(v,)| v).unwrap_or(false))
        }
        AssetScope::Problem => {
            let Some(id) = asset.scope_id else {
                return Ok(false);
            };
            let visible: Option<(bool,)> =
                sqlx::query_as("SELECT is_visible FROM problems WHERE id = $1")
                    .bind(id)
                    .fetch_optional(&state.pool)
                    .await?;
            Ok(visible.map(|(v,)| v).unwrap_or(false))
        }
        AssetScope::Contest => {
            let Some(id) = asset.scope_id else {
                return Ok(false);
            };
            let row: Option<(bool, bool, bool)> = sqlx::query_as(
                "SELECT is_visible, is_public, (password_hash IS NOT NULL) FROM contests WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
            Ok(row
                .map(|(visible, is_public, has_password)| visible && is_public && !has_password)
                .unwrap_or(false))
        }
        AssetScope::Unbound => Ok(false),
    }
}

fn build_asset_response(
    bytes: Bytes,
    mime: &str,
    original_name: &str,
    etag: &str,
    public: bool,
    inline: bool,
    range: Option<(u64, u64, u64)>,
) -> Response {
    let disposition = if inline {
        format!(
            "inline; filename=\"asset\"; filename*=UTF-8''{}",
            rfc5987_encode(original_name)
        )
    } else {
        format!(
            "attachment; filename=\"download\"; filename*=UTF-8''{}",
            rfc5987_encode(original_name)
        )
    };

    let mut builder = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, response_cache_control(public))
        .header(header::ETAG, etag)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_DISPOSITION, disposition);

    if let Some((start, end, total)) = range {
        builder = builder
            .status(StatusCode::PARTIAL_CONTENT)
            .header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total}"),
            )
            .header(header::CONTENT_LENGTH, (end - start + 1).to_string());
    } else {
        builder = builder
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, bytes.len().to_string());
    }

    builder
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn parse_range(raw: &str, size: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(spec) = raw.trim().strip_prefix("bytes=") else {
        return Err(());
    };
    if spec.contains(',') {
        return Err(());
    }
    let (start_raw, end_raw) = spec.split_once('-').ok_or(())?;
    if start_raw.is_empty() && end_raw.is_empty() {
        return Err(());
    }
    if size == 0 {
        return Err(());
    }
    if start_raw.is_empty() {
        let suffix: u64 = end_raw.trim().parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = size.saturating_sub(suffix);
        return Ok(Some((start, size - 1)));
    }
    let start: u64 = start_raw.trim().parse().map_err(|_| ())?;
    if start >= size {
        return Err(());
    }
    let end = if end_raw.trim().is_empty() {
        size - 1
    } else {
        let end: u64 = end_raw.trim().parse().map_err(|_| ())?;
        if end < start {
            return Err(());
        }
        end.min(size - 1)
    };
    Ok(Some((start, end)))
}

async fn serve_asset(
    state: &AppState,
    headers: &HeaderMap,
    public_id: Uuid,
    thumb: bool,
) -> ApiResult<Response> {
    let ctx = load_session_context(state, headers).await?;
    let viewer = AssetViewer {
        user: ctx.user.as_ref(),
        session: ctx.session.as_ref(),
    };
    let asset = assets::find_asset_by_public_id(&state.pool, public_id)
        .await?
        .ok_or_else(|| AppError::NotFound {
            code: "asset_not_found",
            message: "资源不存在".to_string(),
        })?;

    if !can_read_asset(&state.pool, &asset, viewer).await? {
        return Err(AppError::NotFound {
            code: "asset_not_found",
            message: "资源不存在".to_string(),
        }
        .into());
    }

    let variant: Option<AssetVariantRow> = if thumb {
        assets::list_variants(&state.pool, asset.id)
            .await?
            .into_iter()
            .find(|v| v.variant == "thumb")
    } else {
        None
    };

    let (backend, key, mime, size, etag) = match (&variant, thumb) {
        (Some(v), true) => (
            v.storage_backend,
            v.object_key.clone(),
            v.mime.clone(),
            v.size_bytes,
            format!("W/\"{}-thumb-{}\"", asset.public_id, v.size_bytes),
        ),
        (None, true) => {
            return Err(AppError::NotFound {
                code: "asset_not_found",
                message: "缩略图不存在".to_string(),
            }
            .into())
        }
        _ => (
            asset.storage_backend,
            asset.object_key.clone(),
            asset.mime.clone(),
            asset.size_bytes,
            format!("\"{}\"", asset.sha256),
        ),
    };

    let asset_is_public = asset_public_for_cache(state, &asset).await?;
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !if_none_match.is_empty() && if_none_match.split(',').any(|v| v.trim() == etag) {
        let mut response = StatusCode::NOT_MODIFIED.into_response();
        response
            .headers_mut()
            .insert(header::ETAG, HeaderValue::from_str(&etag).unwrap());
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            response_cache_control(asset_is_public),
        );
        return Ok(response);
    }

    let public = asset_is_public;
    let inline = thumb || asset.kind == AssetKind::Image;
    let size_u64 = size.max(0) as u64;

    if let Some(raw) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        match parse_range(raw, size_u64) {
            Ok(Some((start, end))) => {
                let bytes = state
                    .storage
                    .get_range(backend, &key, start, end)
                    .await
                    .map_err(service::map_storage_error)?;
                return Ok(build_asset_response(
                    bytes,
                    &mime,
                    &asset.original_name,
                    &etag,
                    public,
                    inline,
                    Some((start, end, size_u64)),
                ));
            }
            Ok(None) => {}
            Err(()) => {
                let mut response = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
                response.headers_mut().insert(
                    header::CONTENT_RANGE,
                    HeaderValue::from_str(&format!("bytes */{size_u64}")).unwrap(),
                );
                return Ok(response);
            }
        }
    }

    let bytes = state
        .storage
        .get(backend, &key)
        .await
        .map_err(service::map_storage_error)?;
    Ok(build_asset_response(
        bytes,
        &mime,
        &asset.original_name,
        &etag,
        public,
        inline,
        None,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/assets/{public_id}",
    tag = "Assets",
    params(("public_id" = Uuid, Path, description = "Asset public UUID")),
    responses((status = 200, description = "Asset bytes"), (status = 404, body = hgoj_domain::ErrorEnvelope))
)]
pub async fn get_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Response> {
    let id = parse_public_id(&public_id)?;
    serve_asset(&state, &headers, id, false).await
}

#[utoipa::path(
    get,
    path = "/api/v1/assets/{public_id}/thumb",
    tag = "Assets",
    params(("public_id" = Uuid, Path, description = "Asset public UUID")),
    responses((status = 200, description = "Asset thumbnail"), (status = 404, body = hgoj_domain::ErrorEnvelope))
)]
pub async fn get_asset_thumb(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Response> {
    let id = parse_public_id(&public_id)?;
    serve_asset(&state, &headers, id, true).await
}

#[utoipa::path(
    delete,
    path = "/api/v1/assets/{public_id}",
    tag = "Assets",
    params(("public_id" = Uuid, Path, description = "Asset public UUID")),
    responses((status = 200, body = AssetActionResponse), (status = 409, body = hgoj_domain::ErrorEnvelope))
)]
pub async fn delete_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Json<AssetActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let id = parse_public_id(&public_id)?;
    let asset = assets::find_asset_by_public_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound {
            code: "asset_not_found",
            message: "资源不存在".to_string(),
        })?;
    if !can_manage_asset(&state.pool, &asset, user).await? {
        return Err(AppError::Forbidden {
            code: "forbidden",
            message: "无权删除该资源".to_string(),
        }
        .into());
    }
    if assets::count_references(&state.pool, asset.id).await? > 0 {
        return Err(AppError::Conflict {
            code: "asset_referenced",
            message: "资源仍被内容引用，无法删除".to_string(),
        }
        .into());
    }
    assets::soft_delete_asset(&state.pool, id, Some(user.id))
        .await?
        .ok_or_else(|| AppError::not_found("资源不存在"))?;
    record_asset_event(
        &state,
        &headers,
        user,
        "asset_delete",
        "delete",
        "DELETE",
        "/api/v1/assets/{public_id}",
        StatusCode::OK,
        id,
    )
    .await;
    Ok(Json(AssetActionResponse {
        ok: true,
        public_id: id,
    }))
}

async fn content_scope_exists(state: &AppState, asset: &AssetRow) -> Result<bool, AppError> {
    if asset.scope_type == AssetScope::Global {
        return Ok(true);
    }
    let Some(scope_id) = asset.scope_id else {
        return Ok(false);
    };
    let exists: bool = match asset.scope_type {
        AssetScope::Problem => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM problems WHERE id = $1)")
                .bind(scope_id)
                .fetch_one(&state.pool)
                .await?
        }
        AssetScope::Announcement => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM announcements WHERE id = $1)")
                .bind(scope_id)
                .fetch_one(&state.pool)
                .await?
        }
        AssetScope::Contest => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM contests WHERE id = $1)")
                .bind(scope_id)
                .fetch_one(&state.pool)
                .await?
        }
        AssetScope::Avatar => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
                .bind(scope_id)
                .fetch_one(&state.pool)
                .await?
        }
        AssetScope::Global => true,
        AssetScope::Unbound => false,
    };
    Ok(exists)
}

async fn restore_one(state: &AppState, asset: &AssetRow) -> Result<(), AppError> {
    if asset.deleted_at.is_none() {
        return Err(AppError::Conflict {
            code: "asset_not_trashed",
            message: "资源不在回收站".to_string(),
        });
    }
    if asset.scope_type == AssetScope::Avatar && asset.review_status != AssetReviewStatus::Approved
    {
        return Err(AppError::Conflict {
            code: "asset_not_restorable",
            message: "已驳回或取消的头像无法恢复，请用户重新上传".to_string(),
        });
    }
    let restored = assets::restore_asset(&state.pool, asset.public_id)
        .await?
        .ok_or_else(|| AppError::Conflict {
            code: "asset_not_trashed",
            message: "资源不在回收站".to_string(),
        })?;
    if !content_scope_exists(state, &restored).await? {
        assets::set_asset_scope(&state.pool, restored.id, AssetScope::Unbound, None).await?;
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/assets/{public_id}/restore",
    tag = "Assets",
    params(("public_id" = Uuid, Path, description = "Asset public UUID")),
    responses((status = 200, body = AssetActionResponse))
)]
pub async fn restore_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Json<AssetActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let id = parse_public_id(&public_id)?;
    let asset = assets::find_asset_by_public_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound {
            code: "asset_not_found",
            message: "资源不存在".to_string(),
        })?;
    if !can_manage_asset(&state.pool, &asset, user).await? {
        return Err(AppError::Forbidden {
            code: "forbidden",
            message: "无权恢复该资源".to_string(),
        }
        .into());
    }
    restore_one(&state, &asset).await?;
    record_asset_event(
        &state,
        &headers,
        user,
        "asset_restore",
        "restore",
        "POST",
        "/api/v1/assets/{public_id}/restore",
        StatusCode::OK,
        id,
    )
    .await;
    Ok(Json(AssetActionResponse {
        ok: true,
        public_id: id,
    }))
}

async fn purge_one(state: &AppState, id: Uuid, admin_id: i64) -> Result<(), AppError> {
    let asset = assets::find_asset_by_public_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("资源不存在"))?;
    if asset.deleted_at.is_none() {
        return Err(AppError::Conflict {
            code: "asset_not_trashed",
            message: "只能彻底删除回收站中的资源".to_string(),
        });
    }
    let current_avatar: (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM users WHERE avatar_asset_id = $1)")
            .bind(asset.id)
            .fetch_one(&state.pool)
            .await?;
    if current_avatar.0 {
        return Err(AppError::Conflict {
            code: "asset_referenced",
            message: "该资源仍是用户当前头像".to_string(),
        });
    }
    if assets::count_references(&state.pool, asset.id).await? > 0 {
        return Err(AppError::Conflict {
            code: "asset_referenced",
            message: "资源仍被引用".to_string(),
        });
    }
    let _ = admin_id;
    service::purge_asset(state, &asset).await
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/assets/{public_id}/purge",
    tag = "Admin Assets",
    params(("public_id" = Uuid, Path, description = "Asset public UUID")),
    responses((status = 200, body = AssetActionResponse))
)]
pub async fn admin_purge_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Json<AssetActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let id = parse_public_id(&public_id)?;
    purge_one(&state, id, user.id).await?;
    Ok(Json(AssetActionResponse {
        ok: true,
        public_id: id,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/assets/batch-delete",
    tag = "Admin Assets",
    request_body = BatchAssetRequest,
    responses((status = 200, body = BatchAssetResponse))
)]
pub async fn admin_batch_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BatchAssetRequest>,
) -> ApiResult<Json<BatchAssetResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let mut results = Vec::new();
    for raw in body.public_ids {
        let Ok(id) = Uuid::parse_str(raw.trim()) else {
            results.push(BatchAssetItemResult {
                public_id: raw,
                ok: false,
                error: Some("asset_not_found".to_string()),
            });
            continue;
        };
        let outcome = async {
            let asset = assets::find_asset_by_public_id(&state.pool, id)
                .await?
                .ok_or_else(|| AppError::not_found("资源不存在"))?;
            if assets::count_references(&state.pool, asset.id).await? > 0 {
                return Err(AppError::Conflict {
                    code: "asset_referenced",
                    message: "资源仍被引用".to_string(),
                });
            }
            assets::soft_delete_asset(&state.pool, id, Some(user.id))
                .await?
                .ok_or_else(|| AppError::not_found("资源不存在"))?;
            Ok::<(), AppError>(())
        }
        .await;
        results.push(batch_result(id, outcome));
    }
    Ok(Json(BatchAssetResponse { results }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/assets/batch-restore",
    tag = "Admin Assets",
    request_body = BatchAssetRequest,
    responses((status = 200, body = BatchAssetResponse))
)]
pub async fn admin_batch_restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BatchAssetRequest>,
) -> ApiResult<Json<BatchAssetResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let mut results = Vec::new();
    for raw in body.public_ids {
        let Ok(id) = Uuid::parse_str(raw.trim()) else {
            results.push(BatchAssetItemResult {
                public_id: raw,
                ok: false,
                error: Some("asset_not_found".to_string()),
            });
            continue;
        };
        let outcome = async {
            let asset = assets::find_asset_by_public_id(&state.pool, id)
                .await?
                .ok_or_else(|| AppError::not_found("资源不存在"))?;
            restore_one(&state, &asset).await
        }
        .await;
        results.push(batch_result(id, outcome));
    }
    Ok(Json(BatchAssetResponse { results }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/assets/batch-purge",
    tag = "Admin Assets",
    request_body = BatchAssetRequest,
    responses((status = 200, body = BatchAssetResponse))
)]
pub async fn admin_batch_purge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BatchAssetRequest>,
) -> ApiResult<Json<BatchAssetResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let mut results = Vec::new();
    for raw in body.public_ids {
        let Ok(id) = Uuid::parse_str(raw.trim()) else {
            results.push(BatchAssetItemResult {
                public_id: raw,
                ok: false,
                error: Some("asset_not_found".to_string()),
            });
            continue;
        };
        let outcome = purge_one(&state, id, user.id).await;
        results.push(batch_result(id, outcome));
    }
    Ok(Json(BatchAssetResponse { results }))
}

fn batch_result(id: Uuid, outcome: Result<(), AppError>) -> BatchAssetItemResult {
    match outcome {
        Ok(()) => BatchAssetItemResult {
            public_id: id.to_string(),
            ok: true,
            error: None,
        },
        Err(error) => {
            let (_, envelope) = error.status_and_envelope();
            BatchAssetItemResult {
                public_id: id.to_string(),
                ok: false,
                error: Some(envelope.error.code),
            }
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminAssetsQuery {
    pub status: Option<String>,
    pub kind: Option<String>,
    pub scope_type: Option<String>,
    pub review_status: Option<String>,
    pub uploaded_by: Option<i64>,
    pub q: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub unreferenced: Option<bool>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminAssetItem {
    pub public_id: Uuid,
    pub url: String,
    pub thumb_url: String,
    pub kind: AssetKind,
    pub mime: String,
    pub ext: String,
    pub original_name: String,
    pub storage_backend: StorageBackend,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub scope: String,
    pub scope_id: Option<i64>,
    pub review_status: AssetReviewStatus,
    pub uploaded_by: Option<i64>,
    pub uploader_name: String,
    pub reference_count: i64,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub trash_days_left: Option<i64>,
}

fn admin_item(row: assets::AdminAssetRow, trash_retention_days: i64) -> AdminAssetItem {
    let days_left = row.deleted_at.map(|deleted| {
        let elapsed = (Utc::now() - deleted).num_days();
        (trash_retention_days - elapsed).max(0)
    });
    AdminAssetItem {
        public_id: row.public_id,
        url: asset_url(row.public_id),
        thumb_url: asset_thumb_url(row.public_id),
        kind: row.kind,
        mime: row.mime,
        ext: row.ext,
        original_name: row.original_name,
        storage_backend: row.storage_backend,
        size_bytes: row.size_bytes,
        width: row.width,
        height: row.height,
        scope: row.scope_type.as_str().to_string(),
        scope_id: row.scope_id,
        review_status: row.review_status,
        uploaded_by: row.uploaded_by,
        uploader_name: row.uploader_name.unwrap_or_else(|| "—".to_string()),
        reference_count: row.reference_count,
        created_at: row.created_at,
        deleted_at: row.deleted_at,
        trash_days_left: days_left,
    }
}

fn parse_time(raw: Option<&str>) -> Option<DateTime<Utc>> {
    raw.and_then(|v| {
        DateTime::parse_from_rfc3339(v.trim())
            .ok()
            .map(|d| d.with_timezone(&Utc))
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/assets",
    tag = "Admin Assets",
    params(AdminAssetsQuery),
    responses((status = 200, body = PaginatedResponse<AdminAssetItem>))
)]
pub async fn admin_list_assets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminAssetsQuery>,
) -> ApiResult<Json<PaginatedResponse<AdminAssetItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let filter = AdminAssetFilter {
        status: query.status.as_deref(),
        kind: query.kind.as_deref().and_then(AssetKind::parse),
        scope_type: query.scope_type.as_deref().and_then(AssetScope::parse),
        scope_id: None,
        review_status: query
            .review_status
            .as_deref()
            .and_then(AssetReviewStatus::parse),
        uploaded_by: query.uploaded_by,
        q: query.q.as_deref(),
        from: parse_time(query.from.as_deref()),
        to: parse_time(query.to.as_deref()),
        unreferenced: query.unreferenced.unwrap_or(false),
        page,
        page_size,
    };
    let (rows, total) = assets::list_admin_assets(&state.pool, &filter).await?;
    let retention = state.storage.config().trash_retention_days;
    let items = rows
        .into_iter()
        .map(|row| admin_item(row, retention))
        .collect();
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/assets/{public_id}/references",
    tag = "Admin Assets",
    params(("public_id" = Uuid, Path, description = "Asset public UUID")),
    responses((status = 200, body = Vec<hgoj_db::assets::AssetReferenceView>))
)]
pub async fn admin_asset_references(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Json<Vec<hgoj_db::assets::AssetReferenceView>>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    let id = parse_public_id(&public_id)?;
    let asset = assets::find_asset_by_public_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("资源不存在"))?;
    let refs = assets::list_references_for_asset(&state.pool, asset.id).await?;
    Ok(Json(refs))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetUsageResponse {
    pub usage: hgoj_db::assets::AssetUsage,
    pub warn_percent: i64,
    pub warn_threshold_hit: bool,
    pub local_free_bytes: Option<u64>,
    pub min_free_bytes: i64,
    pub default_backend: StorageBackend,
    pub s3_configured: bool,
    pub s3_error: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/assets/usage",
    tag = "Admin Assets",
    responses((status = 200, body = AssetUsageResponse))
)]
pub async fn admin_asset_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AssetUsageResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    let config = state.storage.config();
    let usage = assets::usage_summary(&state.pool, config.max_total_bytes).await?;
    let warn_threshold_hit = config.max_total_bytes > 0
        && usage.total_bytes.saturating_mul(100)
            >= config.max_total_bytes.saturating_mul(config.warn_percent);
    Ok(Json(AssetUsageResponse {
        usage,
        warn_percent: config.warn_percent,
        warn_threshold_hit,
        local_free_bytes: state.storage.local_free_bytes(),
        min_free_bytes: config.min_free_bytes,
        default_backend: state.storage.default_backend(),
        s3_configured: state.storage.s3_configured(),
        s3_error: state.storage.s3_error(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/assets",
    tag = "Assets",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = Vec<AdminAssetItem>))
)]
pub async fn contest_assets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<AdminAssetItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let contest = hgoj_db::contests::get_contest_by_id(&state.pool, id, true, Some(user.id))
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !user.role.is_admin() && !hgoj_db::contests::can_manage_contest(&contest, user) {
        return Err(AppError::Forbidden {
            code: "forbidden",
            message: "只能查看自建比赛资源".to_string(),
        }
        .into());
    }
    let filter = AdminAssetFilter {
        status: Some("active"),
        scope_type: Some(AssetScope::Contest),
        scope_id: Some(id),
        page: 1,
        page_size: 500,
        ..Default::default()
    };
    let (rows, _) = assets::list_admin_assets(&state.pool, &filter).await?;
    let retention = state.storage.config().trash_retention_days;
    let items = rows
        .into_iter()
        .map(|row| admin_item(row, retention))
        .collect();
    Ok(Json(items))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetConfigResponse {
    pub upload_rate_per_min: i64,
    pub max_image_bytes: i64,
    pub max_attachment_bytes: i64,
    pub max_avatar_bytes: i64,
    pub max_total_bytes: i64,
}

#[utoipa::path(
    get,
    path = "/api/v1/assets/config",
    tag = "Assets",
    responses((status = 200, body = AssetConfigResponse))
)]
pub async fn asset_config(State(state): State<AppState>) -> ApiResult<Json<AssetConfigResponse>> {
    let config = state.storage.config();
    Ok(Json(AssetConfigResponse {
        upload_rate_per_min: config.upload_rate_per_min,
        max_image_bytes: hgoj_domain::IMAGE_MAX_BYTES as i64,
        max_attachment_bytes: hgoj_domain::ATTACHMENT_MAX_BYTES as i64,
        max_avatar_bytes: hgoj_domain::AVATAR_MAX_BYTES as i64,
        max_total_bytes: config.max_total_bytes,
    }))
}

/// Reject oversized request bodies early for the upload route.
pub const UPLOAD_BODY_LIMIT: usize = ASSET_BODY_LIMIT;
