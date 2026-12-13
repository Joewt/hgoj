//! v3.19.0 user avatars: upload, pending review, approve/reject/reset and notifications.

use crate::audit::{actor_from_user, request_context};
use crate::auth_extract::{load_session_context, require_admin, require_user, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use crate::storage::service::{self, CreateAssetInput};
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::assets::{self, AdminAvatarFilter};
use hgoj_db::models::UserRow;
use hgoj_db::notifications::CreateNotificationInput;
use hgoj_domain::{asset_url, AssetReviewStatus, AssetScope, PaginatedResponse, AVATAR_MAX_BYTES};
use hgoj_domain::{AppError, AuditCategory, AuditEvent, AuditOutcome, AuditSeverity, AuditTarget};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const AVATAR_BODY_LIMIT: usize = 3 * 1024 * 1024;
const REJECT_NOTE_MAX_CHARS: usize = 200;

#[derive(Debug, Serialize, ToSchema)]
pub struct AvatarAssetView {
    pub public_id: Uuid,
    pub url: String,
    pub thumb_url: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PendingAvatarView {
    pub public_id: Uuid,
    pub url: String,
    pub thumb_url: String,
    pub submitted_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RejectedAvatarView {
    pub public_id: Uuid,
    pub reason: Option<String>,
    pub reviewed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AvatarStatusResponse {
    pub avatar_url: Option<String>,
    pub approved: Option<AvatarAssetView>,
    pub pending: Option<PendingAvatarView>,
    pub rejected: Option<RejectedAvatarView>,
    pub can_upload: bool,
    pub upload_enabled: bool,
    pub review_required: bool,
    pub is_custom: bool,
}

async fn build_status(state: &AppState, user: &UserRow) -> Result<AvatarStatusResponse, AppError> {
    let settings = hgoj_db::storage::get_avatar_settings(&state.pool).await?;
    let approved = match user.avatar_asset_public_id {
        Some(public_id) => assets::find_asset_by_public_id(&state.pool, public_id)
            .await?
            .filter(|a| a.review_status == AssetReviewStatus::Approved && a.deleted_at.is_none())
            .map(|asset| AvatarAssetView {
                public_id: asset.public_id,
                url: asset_url(asset.public_id),
                thumb_url: hgoj_domain::asset_thumb_url(asset.public_id),
                created_at: asset.created_at,
            }),
        None => None,
    };
    let pending = assets::find_pending_avatar(&state.pool, user.id)
        .await?
        .map(|asset| PendingAvatarView {
            public_id: asset.public_id,
            url: asset_url(asset.public_id),
            thumb_url: hgoj_domain::asset_thumb_url(asset.public_id),
            submitted_at: asset.created_at,
        });
    let rejected = assets::find_latest_rejected_avatar(&state.pool, user.id)
        .await?
        .filter(|rej| match &approved {
            // Only show a rejection notice if it happened after the currently active approved avatar.
            Some(app) => rej.reviewed_at.unwrap_or(rej.created_at) > app.created_at,
            None => true,
        })
        .map(|asset| RejectedAvatarView {
            public_id: asset.public_id,
            reason: asset.review_note.clone(),
            reviewed_at: asset.reviewed_at,
        });
    let email_ok = user.email_verified || user.role.is_teacher_or_admin();
    let provider = hgoj_db::settings::get_site_settings(&state.pool)
        .await?
        .avatar_provider;
    let is_custom = approved.is_some();
    Ok(AvatarStatusResponse {
        avatar_url: approved
            .as_ref()
            .map(|a| a.url.clone())
            .or_else(|| hgoj_domain::avatar_url(provider, &user.email, None)),
        approved,
        pending,
        rejected,
        can_upload: settings.upload_enabled && email_ok,
        upload_enabled: settings.upload_enabled,
        review_required: settings.review_required,
        is_custom,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/users/me/avatar",
    tag = "Avatars",
    responses((status = 200, body = AvatarStatusResponse))
)]
pub async fn get_my_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AvatarStatusResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, true)?;
    Ok(Json(build_status(&state, user).await?))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AvatarUploadResponse {
    pub status: String,
    pub avatar: AvatarStatusResponse,
}

async fn record_avatar_event(
    state: &AppState,
    headers: &HeaderMap,
    action: &'static str,
    method: &'static str,
    status_code: u16,
    user: &UserRow,
    public_id: Uuid,
) {
    let event = AuditEvent::new(
        AuditCategory::Security,
        action,
        "avatar",
        AuditOutcome::Success,
        AuditSeverity::Info,
    )
    .with_actor(actor_from_user(user))
    .with_target(AuditTarget::new("asset", public_id.to_string()))
    .with_request(request_context(
        headers,
        method,
        "/api/v1/users/me/avatar",
        "/api/v1/users/me/avatar",
        status_code,
        None,
    ));
    state.audit.record(event).await;
}

fn notify_avatar(
    state: &AppState,
    user_id: i64,
    kind: &'static str,
    i18n_key: &'static str,
    payload: serde_json::Value,
    dedupe: String,
) {
    let pool = state.pool.clone();
    tokio::spawn(async move {
        crate::routes::notifications::notify_best_effort(
            &pool,
            CreateNotificationInput {
                user_id,
                kind,
                i18n_key,
                payload,
                actor_id: None,
                actor_nickname: "",
                actor_avatar_url: None,
                link_path: Some("/profile/settings"),
                dedupe_key: Some(&dedupe),
            },
        )
        .await;
    });
}

#[utoipa::path(
    post,
    path = "/api/v1/users/me/avatar",
    tag = "Avatars",
    request_body(content = String, content_type = "multipart/form-data", description = "file"),
    responses((status = 202, body = AvatarUploadResponse), (status = 200, body = AvatarUploadResponse))
)]
pub async fn upload_my_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    if !user.email_verified && !user.role.is_teacher_or_admin() {
        return Err(AppError::Forbidden {
            code: "email_verification_required",
            message: "请先验证邮箱后再上传头像".to_string(),
        }
        .into());
    }

    let settings = hgoj_db::storage::get_avatar_settings(&state.pool).await?;
    if !settings.upload_enabled {
        return Err(AppError::Forbidden {
            code: "avatar_upload_disabled",
            message: "站点已关闭头像上传".to_string(),
        }
        .into());
    }
    if settings.upload_rate_per_day > 0 {
        state
            .rate_limiter
            .check(
                &format!("avatar_upload:{}", user.id),
                settings.upload_rate_per_day as usize,
                Duration::from_secs(86_400),
            )
            .await?;
    }

    let mut raw: Option<Vec<u8>> = None;
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        AppError::bad_request("invalid_avatar_upload", format!("multipart error: {e}"))
    })? {
        if field.name() == Some("file") {
            let data = field.bytes().await.map_err(|e| {
                AppError::bad_request("invalid_avatar_upload", format!("read file: {e}"))
            })?;
            if data.len() > AVATAR_BODY_LIMIT || data.len() > AVATAR_MAX_BYTES {
                return Err(AppError::BadRequest {
                    code: "avatar_too_large",
                    message: "头像文件不能超过 2MB".to_string(),
                    details: None,
                }
                .into());
            }
            raw = Some(data.to_vec());
        } else {
            let _ = field.bytes().await;
        }
    }
    let raw = raw.ok_or_else(|| {
        AppError::bad_request("invalid_avatar_upload", "请上传头像图片（字段名 file）")
    })?;

    let review_status = if settings.review_required {
        AssetReviewStatus::Pending
    } else {
        AssetReviewStatus::Approved
    };

    if settings.review_required {
        // Cancel any previous pending upload before inserting the new one: the partial unique
        // index allows only one pending avatar per user.
        let mut tx = state.pool.begin().await?;
        let old: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM assets WHERE scope_type = 'avatar' AND scope_id = $1 AND review_status = 'pending' AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(user.id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(old_id) = old {
            let _ = assets::cancel_avatar_tx(&mut tx, old_id, user.id).await;
        }
        tx.commit().await?;
    }

    let asset = service::create_asset(
        &state,
        CreateAssetInput {
            original_name: "avatar.webp".to_string(),
            scope: AssetScope::Avatar,
            scope_id: Some(user.id),
            review_status,
            uploaded_by: user.id,
            avatar: true,
        },
        raw,
    )
    .await?;

    let status_code = if settings.review_required {
        StatusCode::ACCEPTED.as_u16()
    } else {
        StatusCode::OK.as_u16()
    };
    record_avatar_event(
        &state,
        &headers,
        "avatar_upload",
        "POST",
        status_code,
        user,
        asset.public_id,
    )
    .await;

    if settings.review_required {
        let refreshed = hgoj_db::users::find_by_id(&state.pool, user.id)
            .await?
            .ok_or_else(|| AppError::unauthorized("请先登录"))?;
        let status = build_status(&state, &refreshed).await?;
        return Ok((
            StatusCode::ACCEPTED,
            Json(AvatarUploadResponse {
                status: "pending".to_string(),
                avatar: status,
            }),
        ));
    }

    // Review disabled: activate immediately in one transaction.
    activate_avatar(&state, user.id, asset.id, asset.public_id, None).await?;
    let refreshed = hgoj_db::users::find_by_id(&state.pool, user.id)
        .await?
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    let status = build_status(&state, &refreshed).await?;
    Ok((
        StatusCode::OK,
        Json(AvatarUploadResponse {
            status: "approved".to_string(),
            avatar: status,
        }),
    ))
}

/// Point the user at a newly approved avatar, retiring the old one.
async fn activate_avatar(
    state: &AppState,
    user_id: i64,
    asset_id: i64,
    public_id: Uuid,
    reviewer: Option<i64>,
) -> Result<(), AppError> {
    let mut tx = state.pool.begin().await?;
    let old_avatar_id: Option<i64> =
        sqlx::query_scalar("SELECT avatar_asset_id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();

    if let Some(reviewer) = reviewer {
        assets::approve_avatar_tx(&mut tx, asset_id, reviewer).await?;
    }
    hgoj_db::users::set_user_avatar_tx(&mut tx, user_id, asset_id, public_id).await?;
    assets::delete_references_for_target_tx(&mut tx, "user", user_id).await?;
    assets::insert_reference_tx(&mut tx, asset_id, "user", user_id, "avatar").await?;

    if let Some(old_id) = old_avatar_id.filter(|old| *old != asset_id) {
        sqlx::query(
            "UPDATE assets SET deleted_at = now(), deleted_by = $2 WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(old_id)
        .bind(reviewer.unwrap_or(user_id))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AvatarActionResponse {
    pub ok: bool,
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/me/avatar",
    tag = "Avatars",
    responses((status = 200, body = AvatarActionResponse))
)]
pub async fn delete_my_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AvatarActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let mut tx = state.pool.begin().await?;
    let current: Option<i64> =
        sqlx::query_scalar("SELECT avatar_asset_id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
    hgoj_db::users::clear_user_avatar_tx(&mut tx, user.id).await?;
    assets::delete_references_for_target_tx(&mut tx, "user", user.id).await?;
    if let Some(asset_id) = current {
        sqlx::query(
            "UPDATE assets SET deleted_at = now(), deleted_by = $2 WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(asset_id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    if let Some(public_id) = user.avatar_asset_public_id {
        record_avatar_event(
            &state,
            &headers,
            "avatar_delete",
            "DELETE",
            StatusCode::OK.as_u16(),
            user,
            public_id,
        )
        .await;
    }
    Ok(Json(AvatarActionResponse { ok: true }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/me/avatar/pending",
    tag = "Avatars",
    responses((status = 200, body = AvatarActionResponse))
)]
pub async fn cancel_my_pending_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AvatarActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let Some(pending) = assets::find_pending_avatar(&state.pool, user.id).await? else {
        return Err(AppError::not_found("没有待审核的头像").into());
    };
    let mut tx = state.pool.begin().await?;
    assets::cancel_avatar_tx(&mut tx, pending.id, user.id).await?;
    tx.commit().await?;
    Ok(Json(AvatarActionResponse { ok: true }))
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminAvatarsQuery {
    pub status: Option<String>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/avatars",
    tag = "Admin Avatars",
    params(AdminAvatarsQuery),
    responses((status = 200, body = PaginatedResponse<hgoj_db::assets::AdminAvatarRow>))
)]
pub async fn admin_list_avatars(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminAvatarsQuery>,
) -> ApiResult<Json<PaginatedResponse<hgoj_db::assets::AdminAvatarRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let status = match query.status.as_deref() {
        None => Some(AssetReviewStatus::Pending),
        Some(raw) if raw.trim().is_empty() || raw == "all" => None,
        Some(raw) => AssetReviewStatus::parse(raw),
    };
    let filter = AdminAvatarFilter {
        status,
        q: query.q.as_deref(),
        page,
        page_size,
    };
    let (items, total) = assets::list_admin_avatars(&state.pool, &filter).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PendingAvatarCount {
    pub pending_count: i64,
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/avatars/pending-count",
    tag = "Admin Avatars",
    responses((status = 200, body = PendingAvatarCount))
)]
pub async fn admin_pending_avatar_count(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<PendingAvatarCount>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    Ok(Json(PendingAvatarCount {
        pending_count: assets::count_pending_avatars(&state.pool).await?,
    }))
}

async fn load_pending_avatar(
    state: &AppState,
    public_id: Uuid,
) -> Result<assets::AssetRow, AppError> {
    let asset = assets::find_asset_by_public_id(&state.pool, public_id)
        .await?
        .ok_or_else(|| AppError::not_found("头像不存在"))?;
    if asset.scope_type != AssetScope::Avatar || asset.review_status != AssetReviewStatus::Pending {
        return Err(AppError::Conflict {
            code: "avatar_not_pending",
            message: "该头像不在待审核状态".to_string(),
        });
    }
    Ok(asset)
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/avatars/{public_id}/approve",
    tag = "Admin Avatars",
    params(("public_id" = Uuid, Path, description = "Avatar asset public UUID")),
    responses((status = 200, body = AvatarActionResponse))
)]
pub async fn admin_approve_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
) -> ApiResult<Json<AvatarActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let id = Uuid::parse_str(public_id.trim()).map_err(|_| AppError::not_found("头像不存在"))?;
    let asset = load_pending_avatar(&state, id).await?;
    let user_id = asset
        .scope_id
        .ok_or_else(|| AppError::Internal("avatar asset missing scope_id".to_string()))?;

    activate_avatar(&state, user_id, asset.id, asset.public_id, Some(admin.id)).await?;
    notify_avatar(
        &state,
        user_id,
        hgoj_domain::notification_kind::AVATAR_APPROVED,
        "notifications.events.avatarApproved",
        serde_json::json!({}),
        format!("avatar-approved:{}", asset.public_id),
    );
    Ok(Json(AvatarActionResponse { ok: true }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RejectAvatarRequest {
    pub reason: Option<String>,
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/avatars/{public_id}/reject",
    tag = "Admin Avatars",
    params(("public_id" = Uuid, Path, description = "Avatar asset public UUID")),
    request_body = RejectAvatarRequest,
    responses((status = 200, body = AvatarActionResponse))
)]
pub async fn admin_reject_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
    Json(body): Json<RejectAvatarRequest>,
) -> ApiResult<Json<AvatarActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let id = Uuid::parse_str(public_id.trim()).map_err(|_| AppError::not_found("头像不存在"))?;
    let asset = load_pending_avatar(&state, id).await?;
    let user_id = asset
        .scope_id
        .ok_or_else(|| AppError::Internal("avatar asset missing scope_id".to_string()))?;
    let note = body
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(REJECT_NOTE_MAX_CHARS).collect::<String>());

    let mut tx = state.pool.begin().await?;
    assets::reject_avatar_tx(&mut tx, asset.id, admin.id, note.as_deref()).await?;
    // Do NOT remove ("user", user_id) references: those protect the user's current approved avatar.
    tx.commit().await?;

    notify_avatar(
        &state,
        user_id,
        hgoj_domain::notification_kind::AVATAR_REJECTED,
        "notifications.events.avatarRejected",
        serde_json::json!({ "reason": note.clone().unwrap_or_default() }),
        format!("avatar-rejected:{}", asset.public_id),
    );
    Ok(Json(AvatarActionResponse { ok: true }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{id}/avatar",
    tag = "Admin Avatars",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = AvatarActionResponse))
)]
pub async fn admin_reset_user_avatar(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<i64>,
) -> ApiResult<Json<AvatarActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let mut tx = state.pool.begin().await?;
    let current: Option<i64> =
        sqlx::query_scalar("SELECT avatar_asset_id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
    let Some(asset_id) = current else {
        tx.rollback().await.ok();
        return Err(AppError::not_found("该用户没有自定义头像").into());
    };
    hgoj_db::users::clear_user_avatar_tx(&mut tx, user_id).await?;
    assets::delete_references_for_target_tx(&mut tx, "user", user_id).await?;
    sqlx::query(
        "UPDATE assets SET deleted_at = now(), deleted_by = $2 WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(asset_id)
    .bind(admin.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    notify_avatar(
        &state,
        user_id,
        hgoj_domain::notification_kind::AVATAR_REJECTED,
        "notifications.events.avatarReset",
        serde_json::json!({}),
        format!("avatar-reset:{asset_id}"),
    );
    Ok(Json(AvatarActionResponse { ok: true }))
}

pub const AVATAR_UPLOAD_BODY_LIMIT: usize = AVATAR_BODY_LIMIT;
