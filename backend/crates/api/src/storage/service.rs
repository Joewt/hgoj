//! Shared asset service: creation, visibility, reference sync, trash/purge and cleanup helpers.

use super::process::{process_upload, ProcessError, ProcessedAsset};
use super::StorageError;
use crate::state::AppState;
use chrono::Utc;
use hgoj_db::assets::{self, AssetRow, AssetVariantRow, NewAsset, NewVariant};
use hgoj_db::models::{SessionRow, UserRow};
use hgoj_db::sessions::session_has_contest_access;
use hgoj_domain::AppError;
use hgoj_domain::{
    evaluate_asset_binding, extract_asset_public_ids, AssetBindingOutcome, AssetReviewStatus,
    AssetScope, StorageBackend, UserRole,
};
use sqlx::{PgPool, Postgres, Transaction};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub struct AssetViewer<'a> {
    pub user: Option<&'a UserRow>,
    pub session: Option<&'a SessionRow>,
}

impl<'a> AssetViewer<'a> {
    pub fn user_id(&self) -> Option<i64> {
        self.user.map(|u| u.id)
    }

    pub fn is_admin(&self) -> bool {
        self.user.map(|u| u.role.is_admin()).unwrap_or(false)
    }
}

pub fn map_process_error(error: ProcessError) -> AppError {
    match error {
        ProcessError::TooLarge => AppError::BadRequest {
            code: "asset_too_large",
            message: "文件大小超过允许上限".to_string(),
            details: None,
        },
        ProcessError::UnsupportedType(mime) => AppError::BadRequest {
            code: "asset_type_not_allowed",
            message: "不支持的文件类型".to_string(),
            details: Some(serde_json::json!({ "detected": mime })),
        },
        ProcessError::DimensionsTooLarge => AppError::BadRequest {
            code: "asset_dimensions_too_large",
            message: "图片尺寸超过允许上限".to_string(),
            details: None,
        },
        ProcessError::AnimatedWebp => AppError::BadRequest {
            code: "asset_animated_webp_rejected",
            message: "不支持动画 WebP".to_string(),
            details: None,
        },
        ProcessError::Empty => AppError::BadRequest {
            code: "asset_empty",
            message: "上传内容为空".to_string(),
            details: None,
        },
        ProcessError::Decode(message) => {
            warn!(error = %message, "asset decode failed");
            AppError::BadRequest {
                code: "asset_decode_failed",
                message: "文件无法解码，可能已损坏".to_string(),
                details: None,
            }
        }
        ProcessError::Encode(message) => {
            AppError::Internal(format!("asset encode failed: {message}"))
        }
    }
}

pub fn map_storage_error(error: StorageError) -> AppError {
    error.into_app_error()
}

fn object_key(ext: &str) -> String {
    let now = Utc::now();
    format!(
        "{:04}/{:02}/{}.{}",
        chrono::Datelike::year(&now),
        chrono::Datelike::month(&now),
        Uuid::new_v4(),
        ext
    )
}

fn thumbnail_key_for(original: &str) -> String {
    match original.rsplit_once('.') {
        Some((stem, _)) => format!("{stem}.thumb.webp"),
        None => format!("{original}.thumb.webp"),
    }
}

pub struct CreateAssetInput {
    pub original_name: String,
    pub scope: AssetScope,
    pub scope_id: Option<i64>,
    pub review_status: AssetReviewStatus,
    pub uploaded_by: i64,
    pub avatar: bool,
}

/// Process, store and persist one uploaded asset. Returns the DB row (internal id included).
pub async fn create_asset(
    state: &AppState,
    input: CreateAssetInput,
    raw: Vec<u8>,
) -> Result<AssetRow, AppError> {
    let processed = process_upload(raw, input.avatar)
        .await
        .map_err(map_process_error)?;
    store_processed_asset(state, input, processed).await
}

pub async fn store_processed_asset(
    state: &AppState,
    input: CreateAssetInput,
    processed: ProcessedAsset,
) -> Result<AssetRow, AppError> {
    let thumb_size = processed
        .thumbnail
        .as_ref()
        .map(|v| v.bytes.len() as i64)
        .unwrap_or(0);
    let total_new = processed.bytes.len() as i64 + thumb_size;

    enforce_quota_and_disk(state, total_new).await?;

    let key = object_key(&processed.ext);
    let thumb_key = processed
        .thumbnail
        .as_ref()
        .map(|_| thumbnail_key_for(&key));

    let backend = state
        .storage
        .put_default(
            &key,
            bytes::Bytes::from(processed.bytes.clone()),
            &processed.mime,
        )
        .await
        .map_err(map_storage_error)?;

    let mut thumb_backend = None;
    if let (Some(thumb), Some(thumb_key)) = (&processed.thumbnail, thumb_key.as_deref()) {
        match state
            .storage
            .put(
                backend,
                thumb_key,
                bytes::Bytes::from(thumb.bytes.clone()),
                &thumb.mime,
            )
            .await
        {
            Ok(()) => thumb_backend = Some(backend),
            Err(error) => {
                warn!(error = %error, "thumbnail storage failed; upload continues without thumbnail");
            }
        }
    }

    let inserted = assets::insert_asset(
        &state.pool,
        &NewAsset {
            kind: processed.kind,
            mime: &processed.mime,
            ext: &processed.ext,
            original_name: &input.original_name,
            object_key: &key,
            storage_backend: backend,
            size_bytes: processed.bytes.len() as i64,
            width: processed.width,
            height: processed.height,
            sha256: &processed.sha256,
            scope_type: input.scope,
            scope_id: input.scope_id,
            review_status: input.review_status,
            uploaded_by: Some(input.uploaded_by),
        },
    )
    .await;

    let asset = match inserted {
        Ok(asset) => asset,
        Err(error) => {
            let _ = state.storage.delete(backend, &key).await;
            if let (Some(thumb_key), Some(thumb_backend)) = (thumb_key.as_deref(), thumb_backend) {
                let _ = state.storage.delete(thumb_backend, thumb_key).await;
            }
            return Err(AppError::from(error));
        }
    };

    if let (Some(thumb), Some(thumb_key), Some(thumb_backend)) =
        (&processed.thumbnail, thumb_key.as_deref(), thumb_backend)
    {
        if let Err(error) = assets::insert_variant(
            &state.pool,
            asset.id,
            &NewVariant {
                variant: "thumb",
                mime: &thumb.mime,
                object_key: thumb_key,
                storage_backend: thumb_backend,
                size_bytes: thumb.bytes.len() as i64,
                width: Some(thumb.width),
                height: Some(thumb.height),
            },
        )
        .await
        {
            warn!(asset = %asset.public_id, error = %error, "failed to persist thumbnail variant");
        }
    }

    Ok(asset)
}

async fn enforce_quota_and_disk(state: &AppState, add_bytes: i64) -> Result<(), AppError> {
    let config = state.storage.config();
    let usage = assets::usage_summary(&state.pool, config.max_total_bytes).await?;
    if config.max_total_bytes > 0 && usage.total_bytes + add_bytes > config.max_total_bytes {
        return Err(AppError::BadRequest {
            code: "storage_quota_exceeded",
            message: "站点资源存储配额不足".to_string(),
            details: Some(serde_json::json!({
                "used_bytes": usage.total_bytes,
                "max_total_bytes": config.max_total_bytes,
                "needed_bytes": add_bytes,
            })),
        });
    }

    if state.storage.default_backend() == StorageBackend::Local {
        if let Some(free) = state.storage.local_free_bytes() {
            let reserve = config.min_free_bytes.max(0) as u64;
            if free < reserve.saturating_add(add_bytes.max(0) as u64) {
                return Err(AppError::BadRequest {
                    code: "storage_disk_full",
                    message: "服务器磁盘可用空间不足".to_string(),
                    details: Some(serde_json::json!({
                        "free_bytes": free,
                        "min_free_bytes": reserve,
                        "needed_bytes": add_bytes,
                    })),
                });
            }
        }
    }
    Ok(())
}

pub async fn find_asset(pool: &PgPool, public_id: Uuid) -> Result<Option<AssetRow>, AppError> {
    assets::find_asset_by_public_id(pool, public_id)
        .await
        .map_err(AppError::from)
}

/// Read visibility for an asset. Hidden/private content is decided by the referenced scope.
pub async fn can_read_asset(
    pool: &PgPool,
    asset: &AssetRow,
    viewer: AssetViewer<'_>,
) -> Result<bool, AppError> {
    if viewer.is_admin() {
        return Ok(true);
    }
    if asset.deleted_at.is_some() {
        return Ok(false);
    }

    if asset.scope_type == AssetScope::Avatar {
        return Ok(match asset.review_status {
            AssetReviewStatus::Approved => true,
            AssetReviewStatus::Pending => {
                viewer.user_id().is_some() && viewer.user_id() == asset.uploaded_by
            }
            AssetReviewStatus::Rejected | AssetReviewStatus::Canceled => false,
        });
    }

    let allowed = match asset.scope_type {
        AssetScope::Global => true,
        AssetScope::Unbound => viewer.user_id().is_some() && viewer.user_id() == asset.uploaded_by,
        AssetScope::Announcement => {
            let Some(id) = asset.scope_id else {
                return Ok(false);
            };
            let row: Option<(bool,)> =
                sqlx::query_as("SELECT is_visible FROM announcements WHERE id = $1")
                    .bind(id)
                    .fetch_optional(pool)
                    .await?;
            row.map(|(visible,)| visible).unwrap_or(false)
        }
        AssetScope::Problem => {
            let Some(id) = asset.scope_id else {
                return Ok(false);
            };
            let row: Option<(bool, Option<i64>)> =
                sqlx::query_as("SELECT is_visible, created_by FROM problems WHERE id = $1")
                    .bind(id)
                    .fetch_optional(pool)
                    .await?;
            let Some((visible, created_by)) = row else {
                return Ok(false);
            };
            if visible {
                return Ok(true);
            }
            if viewer.user_id().is_some() && creator_matches(created_by, viewer) {
                return Ok(true);
            }
            if let Some(uid) = viewer.user_id() {
                if hgoj_db::classes::user_can_read_homework_problem(pool, uid, id).await? {
                    return Ok(true);
                }
            }
            // Hidden problem inside a visible contest is readable by contest managers anytime,
            // and by participants / public viewers ONLY after the contest has started.
            let now = Utc::now();
            let contest_ids: Vec<(i64,)> = sqlx::query_as(
                r#"
                SELECT c.id FROM contest_problems cp
                JOIN contests c ON c.id = cp.contest_id
                WHERE cp.problem_id = $1 AND c.is_visible
                "#,
            )
            .bind(id)
            .fetch_all(pool)
            .await?;
            for (contest_id,) in contest_ids {
                if let Some(contest) =
                    hgoj_db::contests::get_contest_by_id(pool, contest_id, true, viewer.user_id())
                        .await?
                {
                    if let Some(user) = viewer.user {
                        if hgoj_db::contests::can_manage_contest(&contest, user) {
                            return Ok(true);
                        }
                    }
                    if now < contest.start_at {
                        continue;
                    }
                    let has_session_access = viewer
                        .session
                        .map(|s| session_has_contest_access(s, contest.id))
                        .unwrap_or(false);
                    if has_session_access || (contest.is_public && !contest.has_password) {
                        return Ok(true);
                    }
                }
            }
            false
        }
        AssetScope::Contest => {
            let Some(id) = asset.scope_id else {
                return Ok(false);
            };
            let Some(contest) =
                hgoj_db::contests::get_contest_by_id(pool, id, true, viewer.user_id()).await?
            else {
                return Ok(false);
            };
            // Contest owner (Teacher) and Admin can always preview their own hidden contest assets.
            if let Some(user) = viewer.user {
                if hgoj_db::contests::can_manage_contest(&contest, user) {
                    return Ok(true);
                }
            }
            if !contest.is_visible {
                return Ok(false);
            }
            if contest.is_public && !contest.has_password {
                return Ok(true);
            }
            if let Some(session) = viewer.session {
                if session_has_contest_access(session, contest.id) {
                    return Ok(true);
                }
            }
            false
        }
        AssetScope::Avatar => false,
    };
    Ok(allowed)
}

fn creator_matches(created_by: Option<i64>, viewer: AssetViewer<'_>) -> bool {
    match (created_by, viewer.user_id()) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Whether this user may manage (soft-delete/restore) the asset.
pub async fn can_manage_asset(
    pool: &PgPool,
    asset: &AssetRow,
    user: &UserRow,
) -> Result<bool, AppError> {
    if user.role.is_admin() {
        return Ok(true);
    }
    if user.role == UserRole::Teacher {
        if asset.scope_type == AssetScope::Unbound && asset.uploaded_by == Some(user.id) {
            return Ok(true);
        }
        if asset.scope_type == AssetScope::Contest {
            if let Some(id) = asset.scope_id {
                if let Some(contest) =
                    hgoj_db::contests::get_contest_by_id(pool, id, true, Some(user.id)).await?
                {
                    return Ok(hgoj_db::contests::can_manage_contest(&contest, user));
                }
            }
        }
    }
    Ok(false)
}

/// Replace all references for a content item from its Markdown fields.
///
/// Must run inside the same transaction that saves the content. `allow_unbound_bind` is true for
/// Admins and for Teachers saving their own contest.
pub async fn sync_content_references_tx(
    tx: &mut Transaction<'_, Postgres>,
    ref_type: &str,
    ref_id: i64,
    target_scope: AssetScope,
    target_is_public: bool,
    allow_unbound_bind: bool,
    fields: &[(&str, &str)],
) -> Result<(), AppError> {
    sync_content_references_with_owner_tx(
        tx,
        ref_type,
        ref_id,
        target_scope,
        target_is_public,
        allow_unbound_bind,
        None,
        fields,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn sync_content_references_with_owner_tx(
    tx: &mut Transaction<'_, Postgres>,
    ref_type: &str,
    ref_id: i64,
    target_scope: AssetScope,
    target_is_public: bool,
    allow_unbound_bind: bool,
    required_unbound_owner: Option<i64>,
    fields: &[(&str, &str)],
) -> Result<(), AppError> {
    assets::delete_references_for_target_tx(tx, ref_type, ref_id).await?;

    for (field, text) in fields {
        let mut seen: Vec<Uuid> = Vec::new();
        for public_id in extract_asset_public_ids(text) {
            if seen.contains(&public_id) {
                continue;
            }
            seen.push(public_id);

            let Some(asset) = assets::find_asset_by_public_id_tx(tx, public_id).await? else {
                return Err(missing_asset());
            };
            if asset.deleted_at.is_some() {
                return Err(missing_asset());
            }
            if asset.scope_type == AssetScope::Avatar {
                return Err(AppError::BadRequest {
                    code: "asset_scope_mismatch",
                    message: "头像资源不能用于正文".to_string(),
                    details: None,
                });
            }

            match evaluate_asset_binding(
                asset.scope_type,
                asset.scope_id,
                target_scope,
                ref_id,
                target_is_public,
            ) {
                AssetBindingOutcome::Allow => {}
                AssetBindingOutcome::Bind => {
                    let owner_ok = match required_unbound_owner {
                        Some(owner_id) => asset.uploaded_by == Some(owner_id),
                        None => true,
                    };
                    if !allow_unbound_bind || !owner_ok {
                        return Err(AppError::Forbidden {
                            code: "asset_not_bindable",
                            message: "没有权限绑定该资源".to_string(),
                        });
                    }
                    assets::bind_asset_tx(tx, asset.id, target_scope, ref_id).await?;
                }
                AssetBindingOutcome::Reject("asset_public_scope_forbidden") => {
                    return Err(AppError::BadRequest {
                        code: "asset_public_scope_forbidden",
                        message: "隐藏或未发布内容不能引用全局资源，请替换为绑定到本内容的私有资源"
                            .to_string(),
                        details: Some(serde_json::json!({ "public_id": public_id })),
                    });
                }
                AssetBindingOutcome::Reject(code) => {
                    return Err(AppError::BadRequest {
                        code,
                        message: "资源不属于当前内容".to_string(),
                        details: Some(serde_json::json!({ "public_id": public_id })),
                    });
                }
            }

            assets::insert_reference_tx(tx, asset.id, ref_type, ref_id, field).await?;
        }
    }
    Ok(())
}

fn missing_asset() -> AppError {
    AppError::NotFound {
        code: "asset_not_found",
        message: "引用的资源不存在或已删除".to_string(),
    }
}

/// Soft-delete assets bound to a content item that is being deleted. Global assets keep existing.
pub async fn cascade_content_delete_tx(
    tx: &mut Transaction<'_, Postgres>,
    ref_type: &str,
    ref_id: i64,
    deleted_by: i64,
) -> Result<(), AppError> {
    let bound: Vec<(i64, AssetScope)> = sqlx::query_as(
        r#"
        SELECT DISTINCT a.id, a.scope_type
        FROM assets a
        JOIN asset_references r ON r.asset_id = a.id
        WHERE r.ref_type = $1 AND r.ref_id = $2
        "#,
    )
    .bind(ref_type)
    .bind(ref_id)
    .fetch_all(&mut **tx)
    .await?;

    assets::delete_references_for_target_tx(tx, ref_type, ref_id).await?;

    for (asset_id, scope) in bound {
        if scope == AssetScope::Global || scope == AssetScope::Avatar {
            continue;
        }
        let (remaining,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM asset_references WHERE asset_id = $1")
                .bind(asset_id)
                .fetch_one(&mut **tx)
                .await?;
        if remaining == 0 {
            sqlx::query(
                "UPDATE assets SET deleted_at = now(), deleted_by = $2 WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(asset_id)
            .bind(deleted_by)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

pub async fn variants(pool: &PgPool, asset_id: i64) -> Result<Vec<AssetVariantRow>, AppError> {
    assets::list_variants(pool, asset_id)
        .await
        .map_err(AppError::from)
}

/// Delete every stored object for the asset, then remove the DB row.
pub async fn purge_asset(state: &AppState, asset: &AssetRow) -> Result<(), AppError> {
    let variants = assets::list_variants(&state.pool, asset.id).await?;
    for variant in &variants {
        if let Err(error) = state
            .storage
            .delete(variant.storage_backend, &variant.object_key)
            .await
        {
            if !matches!(error, StorageError::NotFound) {
                warn!(asset = %asset.public_id, variant = %variant.variant, error = %error, "variant delete failed during purge");
                return Err(map_storage_error(error));
            }
        }
    }
    if let Err(error) = state
        .storage
        .delete(asset.storage_backend, &asset.object_key)
        .await
    {
        // Keep the row so a later cleanup pass can retry, unless the object is already gone.
        if !matches!(error, StorageError::NotFound) {
            return Err(map_storage_error(error));
        }
    }
    assets::purge_asset_row(&state.pool, asset.id)
        .await
        .map_err(AppError::from)?;
    Ok(())
}

pub async fn cleanup_expired_unbound(state: &AppState) -> Result<usize, AppError> {
    let config = state.storage.config();
    let mut purged = 0;
    for _ in 0..20 {
        let expired =
            assets::list_expired_unbound(&state.pool, config.unbound_ttl_hours, 200).await?;
        let batch_len = expired.len();
        let mut batch_purged = 0;
        for asset in expired {
            // Never purge an asset that gained a reference after the listing.
            if assets::count_references(&state.pool, asset.id).await? > 0 {
                continue;
            }
            match purge_asset(state, &asset).await {
                Ok(()) => {
                    purged += 1;
                    batch_purged += 1;
                }
                Err(error) => {
                    warn!(asset = %asset.public_id, error = ?error, "unbound cleanup failed")
                }
            }
        }
        if batch_len < 200 || batch_purged == 0 {
            break;
        }
    }
    Ok(purged)
}

pub async fn cleanup_expired_trash(state: &AppState) -> Result<usize, AppError> {
    let config = state.storage.config();
    let mut purged = 0;
    for _ in 0..20 {
        let expired =
            assets::list_expired_trash(&state.pool, config.trash_retention_days, 200).await?;
        let batch_len = expired.len();
        let mut batch_purged = 0;
        for asset in expired {
            let current_avatar: (bool,) =
                sqlx::query_as("SELECT EXISTS(SELECT 1 FROM users WHERE avatar_asset_id = $1)")
                    .bind(asset.id)
                    .fetch_one(&state.pool)
                    .await?;
            if current_avatar.0 {
                continue;
            }
            if assets::count_references(&state.pool, asset.id).await? > 0 {
                continue;
            }
            match purge_asset(state, &asset).await {
                Ok(()) => {
                    purged += 1;
                    batch_purged += 1;
                }
                Err(error) => {
                    warn!(asset = %asset.public_id, error = ?error, "trash cleanup failed")
                }
            }
        }
        if batch_len < 200 || batch_purged == 0 {
            break;
        }
    }
    Ok(purged)
}

pub async fn cleanup_expired_pending_avatars(state: &AppState) -> Result<usize, AppError> {
    let settings = hgoj_db::storage::get_avatar_settings(&state.pool).await?;
    let mut canceled = 0;
    for _ in 0..20 {
        let expired =
            assets::list_expired_pending_avatars(&state.pool, settings.pending_ttl_days, 100)
                .await?;
        let batch_len = expired.len();
        let mut batch_canceled = 0;
        for asset in expired {
            let mut tx = state.pool.begin().await?;
            let Some(user_id) = asset.scope_id else {
                tx.rollback().await.ok();
                continue;
            };
            if assets::cancel_avatar_tx(&mut tx, asset.id, user_id)
                .await
                .is_err()
            {
                tx.rollback().await.ok();
                continue;
            }
            // Do NOT delete ("user", user_id) references: that belongs to the user's current
            // approved avatar, not this pending upload.
            tx.commit().await?;
            let dedupe = format!("avatar-expired:{}", asset.public_id);
            crate::routes::notifications::notify_best_effort(
                &state.pool,
                hgoj_db::notifications::CreateNotificationInput {
                    user_id,
                    kind: hgoj_domain::notification_kind::AVATAR_REJECTED,
                    i18n_key: "notifications.events.avatarExpired",
                    payload: serde_json::json!({ "reason": "" }),
                    actor_id: None,
                    actor_nickname: "",
                    actor_avatar_url: None,
                    link_path: Some("/profile/settings"),
                    dedupe_key: Some(&dedupe),
                },
            )
            .await;
            canceled += 1;
            batch_canceled += 1;
            info!(asset = %asset.public_id, user_id, "pending avatar expired");
        }
        if batch_len < 100 || batch_canceled == 0 {
            break;
        }
    }
    Ok(canceled)
}

pub fn asset_public_url(public_id: Uuid) -> String {
    hgoj_domain::asset_url(public_id)
}

pub async fn run_daily_cleanup(state: &AppState) {
    match cleanup_expired_unbound(state).await {
        Ok(count) if count > 0 => info!(count, "purged expired unbound assets"),
        Ok(_) => {}
        Err(error) => warn!(error = ?error, "unbound asset cleanup failed"),
    }
    match cleanup_expired_trash(state).await {
        Ok(count) if count > 0 => info!(count, "purged expired trash assets"),
        Ok(_) => {}
        Err(error) => warn!(error = ?error, "trash cleanup failed"),
    }
    match cleanup_expired_pending_avatars(state).await {
        Ok(count) if count > 0 => info!(count, "expired pending avatars canceled"),
        Ok(_) => {}
        Err(error) => warn!(error = ?error, "pending avatar cleanup failed"),
    }
}
