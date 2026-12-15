use crate::auth_extract::{
    client_ip, load_session_context, require_admin, require_teacher_or_admin, require_user,
    require_verified_email, verify_csrf,
};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{Duration as ChronoDuration, Utc};
use hgoj_db::comments::{
    admin_batch_delete_comments, admin_batch_moderate_comments, admin_list_comments,
    admin_moderate_comment, check_duplicate_fingerprint, create_comment, delete_sensitive_word,
    edit_comment, get_comment_by_id, get_comment_config, get_comment_meta, inspect_comment_target,
    list_comment_replies, list_enabled_sensitive_word_rules, list_muted_users,
    list_sensitive_words, list_target_comments, mute_user, permanent_mute_timestamp,
    report_comment, set_comment_pinned, set_target_comments_locked, soft_delete_comment,
    toggle_comment_like, unmute_user, update_comment_config, update_sensitive_word,
    upsert_sensitive_words_batch, AdminCommentItem, AdminCommentsFilter,
    BatchDeleteCommentsResponse, BatchModerateResponse, CommentItem, CommentListResponse,
    CreateCommentInput, ModerateCommentAction, ModerateCommentInput, MutedUserItem,
    ReportCommentResponse, SensitiveWordRow, ToggleLikeResponse,
};
use hgoj_db::discussions::{
    create_discussion_channel, get_admin_comment_detail, get_admin_comment_summary,
    get_my_comment_summary, list_discussion_channels, list_my_comments, list_public_comment_feed,
    list_received_replies, update_discussion_channel, AdminCommentDetail, AdminCommentSummary,
    CommentFeedItem, CreateDiscussionChannelInput, DiscussionChannelItem,
    DiscussionChannelListResponse, MyCommentItem, MyCommentStatusFilter, MyCommentSummary,
    ReceivedReplyItem, UpdateDiscussionChannelInput,
};
use hgoj_db::points::get_points_config;
use hgoj_db::sessions::session_has_contest_access;
use hgoj_db::settings::get_site_settings;
use hgoj_domain::{
    business_day_window_utc, evaluate_capabilities, evaluate_comment_content, AdminCommentSort,
    AppError, CommentConfig, CommentEligibility, CommentEligibilityReason, CommentFeedScope,
    CommentFeedSort, CommentModerationMode, CommentReportReason, CommentSort, CommentStatus,
    CommentTargetType, ModerationAction, PaginatedResponse, SensitiveWordAction,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListCommentsQuery {
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub sort: Option<CommentSort>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct RepliesQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCommentRequest {
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub parent_id: Option<i64>,
    pub content_md: String,
    #[serde(default)]
    pub contains_spoiler: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditCommentRequest {
    pub content_md: String,
    #[serde(default)]
    pub contains_spoiler: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReportCommentRequest {
    pub reason: CommentReportReason,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PinCommentRequest {
    pub pinned: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PinCommentResponse {
    pub is_pinned: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetTargetLockRequest {
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub locked: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SetTargetLockResponse {
    pub locked: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminListCommentsQuery {
    pub status: Option<CommentStatus>,
    pub has_open_reports: Option<bool>,
    pub target_type: Option<CommentTargetType>,
    pub target_id: Option<i64>,
    pub author_id: Option<i64>,
    pub client_ip: Option<String>,
    pub q: Option<String>,
    pub only_actionable: Option<bool>,
    pub sort: Option<AdminCommentSort>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminModerateCommentRequest {
    pub action: ModerateCommentAction,
    #[serde(default)]
    pub reason: String,
    pub mute_hours: Option<i32>,
    #[serde(default)]
    pub permanent_mute: bool,
    #[serde(default)]
    pub penalty_points: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminBatchDeleteCommentsRequest {
    pub comment_ids: Option<Vec<i64>>,
    pub author_id: Option<i64>,
    pub client_ip: Option<String>,
    pub hours: Option<i32>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminSensitiveWordsQuery {
    pub q: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchAddSensitiveWordsRequest {
    /// One word per item (or newline-separated handled on frontend).
    pub words: Vec<String>,
    pub action: SensitiveWordAction,
    #[serde(default)]
    pub category: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchAddSensitiveWordsResponse {
    pub upserted_count: usize,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSensitiveWordRequest {
    pub action: Option<SensitiveWordAction>,
    pub category: Option<String>,
    pub is_enabled: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MuteUserRequest {
    pub user_id: i64,
    /// Duration in hours (ignored when `permanent = true`).
    pub hours: Option<i32>,
    #[serde(default)]
    pub permanent: bool,
    #[serde(default)]
    pub reason: String,
}

fn check_user_not_muted(user: &hgoj_db::models::UserRow) -> Result<(), AppError> {
    if let Some(until) = user.comment_muted_until {
        if until > Utc::now() {
            let msg = if user.comment_mute_reason.is_empty() {
                "你的账号已被禁言，暂时无法发表或操作评论".to_string()
            } else {
                format!("你的账号已被禁言（原因：{}）", user.comment_mute_reason)
            };
            return Err(AppError::forbidden("comment_muted", msg));
        }
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/comments",
    tag = "Comments",
    params(ListCommentsQuery),
    responses((status = 200, body = CommentListResponse))
)]
pub async fn list_comments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListCommentsQuery>,
) -> ApiResult<Json<CommentListResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer = ctx.user.as_ref();
    let cfg = get_comment_config(&state.pool).await?;
    let site = get_site_settings(&state.pool).await?;
    let points_cfg = get_points_config(&state.pool).await?;

    let has_contest_access = match (query.target_type, ctx.session.as_ref()) {
        (CommentTargetType::Contest, Some(s)) => session_has_contest_access(s, query.target_id),
        _ => false,
    };

    let mut target = inspect_comment_target(
        &state.pool,
        &cfg,
        query.target_type,
        query.target_id,
        viewer.map(|u| u.id),
        viewer.map(|u| u.role),
        has_contest_access,
    )
    .await?;

    if !target.exists || !target.visible {
        return Err(AppError::not_found("目标不存在或无权访问").into());
    }

    if !target.can_manage {
        if let Some(u) = viewer {
            let in_virtual = match query.target_type {
                CommentTargetType::Problem => {
                    hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                        &state.pool,
                        u.id,
                        query.target_id,
                    )
                    .await?
                }
                CommentTargetType::Contest => {
                    hgoj_db::virtual_contests::active_virtual_round_for_user(
                        &state.pool,
                        query.target_id,
                        u.id,
                    )
                    .await?
                    .is_some()
                }
                _ => false,
            };
            if in_virtual {
                target.locked = true;
                target.lock_reason = Some("active_contest".into());
            }
        }
    }

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 50);
    let sort = query.sort.unwrap_or_default();

    let is_active_contest_lock = target.lock_reason.as_deref() == Some("active_contest");
    let hide_for_anti_leak = is_active_contest_lock && !target.can_manage;

    let (items, total) = if !cfg.enabled || hide_for_anti_leak {
        (Vec::new(), 0)
    } else {
        list_target_comments(
            &state.pool,
            query.target_type,
            query.target_id,
            sort,
            page,
            page_size,
            viewer.map(|u| u.id),
            viewer.map(|u| u.role),
            target.can_manage,
            cfg.edit_window_minutes,
            site.avatar_provider,
        )
        .await?
    };

    let (user_lifetime_points, mute_until, mute_reason, can_comment) = if let Some(u) = viewer {
        let is_staff = u.role.is_teacher_or_admin();
        let email_restricted = site.email_verification_required && !u.email_verified && !is_staff;
        let caps = evaluate_capabilities(&points_cfg, u.lifetime_points, u.role)
            .with_email_restriction(email_restricted);
        let active_mute = u.comment_muted_until.filter(|&until| until > Utc::now());
        let writable_mode = cfg.enabled
            && (is_staff || cfg.moderation_mode != CommentModerationMode::Readonly)
            && (target.can_manage || !target.locked);
        let allowed = writable_mode && active_mute.is_none() && caps.can_comment;
        (
            u.lifetime_points,
            active_mute,
            active_mute.map(|_| u.comment_mute_reason.clone()),
            allowed,
        )
    } else {
        (0, None, None, false)
    };

    Ok(Json(CommentListResponse {
        items,
        total,
        page,
        page_size,
        enabled: cfg.enabled,
        moderation_mode: cfg.moderation_mode,
        target_locked: target.locked,
        lock_reason: target.lock_reason,
        can_comment,
        can_manage: target.can_manage,
        min_points_required: points_cfg.comment_min_lifetime_points,
        user_lifetime_points,
        mute_until,
        mute_reason,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/{id}/replies",
    tag = "Comments",
    params(("id" = i64, Path, description = "Root comment ID"), RepliesQuery),
    responses((status = 200, body = PaginatedResponse<CommentItem>))
)]
pub async fn get_comment_replies(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<RepliesQuery>,
) -> ApiResult<Json<PaginatedResponse<CommentItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer = ctx.user.as_ref();
    let cfg = get_comment_config(&state.pool).await?;
    let meta = get_comment_meta(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;

    let has_contest_access = match (meta.target_type, ctx.session.as_ref()) {
        (CommentTargetType::Contest, Some(s)) => session_has_contest_access(s, meta.target_id),
        _ => false,
    };
    let target = inspect_comment_target(
        &state.pool,
        &cfg,
        meta.target_type,
        meta.target_id,
        viewer.map(|u| u.id),
        viewer.map(|u| u.role),
        has_contest_access,
    )
    .await?;
    if !target.exists || !target.visible {
        return Err(AppError::not_found("目标不存在或无权访问").into());
    }
    let in_virtual = if !target.can_manage {
        if let Some(u) = viewer {
            match meta.target_type {
                CommentTargetType::Problem => {
                    hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                        &state.pool,
                        u.id,
                        meta.target_id,
                    )
                    .await?
                }
                CommentTargetType::Contest => {
                    hgoj_db::virtual_contests::active_virtual_round_for_user(
                        &state.pool,
                        meta.target_id,
                        u.id,
                    )
                    .await?
                    .is_some()
                }
                _ => false,
            }
        } else {
            false
        }
    } else {
        false
    };
    if (target.lock_reason.as_deref() == Some("active_contest") || in_virtual) && !target.can_manage
    {
        return Err(
            AppError::forbidden("comments_locked", "该题正在比赛中，评论区已临时锁定").into(),
        );
    }

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 50);
    let site = get_site_settings(&state.pool).await?;
    let (items, total) = list_comment_replies(
        &state.pool,
        id,
        meta.target_type,
        meta.target_id,
        page,
        page_size,
        viewer.map(|u| u.id),
        viewer.map(|u| u.role),
        target.can_manage,
        cfg.edit_window_minutes,
        site.avatar_provider,
    )
    .await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/comments",
    tag = "Comments",
    request_body = CreateCommentRequest,
    responses((status = 200, body = CommentItem))
)]
pub async fn post_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateCommentRequest>,
) -> ApiResult<Json<CommentItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let virtual_locked = match req.target_type {
        CommentTargetType::Problem => {
            hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                &state.pool,
                user.id,
                req.target_id,
            )
            .await?
        }
        CommentTargetType::Contest => {
            hgoj_db::virtual_contests::user_active_virtual_round_for_contest(
                &state.pool,
                user.id,
                req.target_id,
            )
            .await?
        }
        _ => false,
    };
    if virtual_locked {
        return Err(
            AppError::forbidden("discussion_locked_virtual", "虚拟赛进行中，讨论区已关闭").into(),
        );
    }

    let cfg = get_comment_config(&state.pool).await?;
    let is_staff = user.role.is_teacher_or_admin();
    if !cfg.enabled {
        return Err(AppError::forbidden("comments_disabled", "全站评论区当前已关闭").into());
    }
    if !is_staff && cfg.moderation_mode == CommentModerationMode::Readonly {
        return Err(AppError::forbidden(
            "comments_readonly",
            "全站评论区当前为只读模式，暂不可发表新评论",
        )
        .into());
    }

    check_user_not_muted(user)?;

    let points_cfg = get_points_config(&state.pool).await?;
    let caps = evaluate_capabilities(&points_cfg, user.lifetime_points, user.role);
    if !caps.can_comment {
        return Err(AppError::forbidden(
            "comment_points_required",
            format!(
                "发表评论需要累计成长值达到 {}（当前 {}）",
                caps.comment_min_points, user.lifetime_points
            ),
        )
        .into());
    }

    let has_contest_access = match req.target_type {
        CommentTargetType::Contest => session_has_contest_access(session, req.target_id),
        _ => false,
    };
    let target = inspect_comment_target(
        &state.pool,
        &cfg,
        req.target_type,
        req.target_id,
        Some(user.id),
        Some(user.role),
        has_contest_access,
    )
    .await?;
    if !target.exists || !target.visible {
        return Err(AppError::not_found("目标不存在或无权访问").into());
    }
    if target.locked && !target.can_manage {
        return Err(
            AppError::forbidden("comments_locked", "当前目标评论区已锁定，暂不可发表评论").into(),
        );
    }

    let ip = client_ip(&headers);
    if !is_staff {
        if cfg.cooldown_seconds > 0 {
            state
                .rate_limiter
                .check(
                    &format!("comment:cd:u:{}", user.id),
                    1,
                    Duration::from_secs(cfg.cooldown_seconds as u64),
                )
                .await
                .map_err(|_| AppError::TooManyRequests {
                    code: "comment_rate_limited",
                    message: format!("发言过于频繁，请 {} 秒后再试", cfg.cooldown_seconds),
                })?;
        }
        state
            .rate_limiter
            .check(
                &format!("comment:10m:u:{}", user.id),
                cfg.rate_limit_10m_user as usize,
                Duration::from_secs(600),
            )
            .await
            .map_err(|_| AppError::TooManyRequests {
                code: "comment_rate_limited",
                message: "10 分钟内发言次数已达上限，请稍后再试".to_string(),
            })?;
        let (day_label, _) = business_day_window_utc(Utc::now());
        state
            .rate_limiter
            .check(
                &format!("comment:day:u:{}:{}", user.id, day_label),
                cfg.rate_limit_daily_user as usize,
                Duration::from_secs(86_400),
            )
            .await
            .map_err(|_| AppError::TooManyRequests {
                code: "comment_rate_limited",
                message: "今日评论次数已达上限，请明天再来".to_string(),
            })?;
        state
            .rate_limiter
            .check(
                &format!("comment:10m:ip:{}", ip),
                cfg.rate_limit_10m_ip as usize,
                Duration::from_secs(600),
            )
            .await
            .map_err(|_| AppError::TooManyRequests {
                code: "comment_rate_limited",
                message: "当前网络环境发言过于频繁，请稍后再试".to_string(),
            })?;
    }

    let words = list_enabled_sensitive_word_rules(&state.pool).await?;
    let outcome = evaluate_comment_content(&req.content_md, &cfg, &words, is_staff)?;
    if outcome.action == ModerationAction::Block {
        return Err(AppError::bad_request(
            "comment_blocked_by_policy",
            "评论包含违反社区规范的内容，无法发布",
        )
        .into());
    }

    if !is_staff
        && check_duplicate_fingerprint(
            &state.pool,
            user.id,
            req.target_type,
            req.target_id,
            &outcome.content_hash,
        )
        .await?
    {
        return Err(AppError::bad_request("comment_duplicate", "请勿重复刷屏发送相同内容").into());
    }

    let status = match outcome.action {
        ModerationAction::Publish => CommentStatus::Published,
        ModerationAction::PendingReview => CommentStatus::PendingReview,
        ModerationAction::Block => unreachable!(),
    };

    let new_id = create_comment(
        &state.pool,
        CreateCommentInput {
            target_type: req.target_type,
            target_id: req.target_id,
            parent_id: req.parent_id,
            author_id: user.id,
            content_md: &outcome.sanitized_md,
            content_hash: &outcome.content_hash,
            contains_spoiler: req.contains_spoiler,
            status,
            client_ip: &ip,
            matched_rules: &outcome.matched_rules,
        },
    )
    .await?;

    let item = get_comment_by_id(
        &state.pool,
        new_id,
        Some(user.id),
        Some(user.role),
        target.can_manage,
        cfg.edit_window_minutes,
        site.avatar_provider,
    )
    .await?
    .ok_or_else(|| AppError::Internal("created comment missing".to_string()))?;

    if item.status == CommentStatus::Published {
        if let Some(reply_uid) = item.reply_to_user_id {
            if reply_uid != user.id {
                let link = match req.target_type {
                    CommentTargetType::Problem => {
                        format!(
                            "/problems/{}?tab=discussion#comment-{}",
                            req.target_id, new_id
                        )
                    }
                    CommentTargetType::Contest => {
                        format!(
                            "/contests/{}?tab=discussion#comment-{}",
                            req.target_id, new_id
                        )
                    }
                    CommentTargetType::Global => format!("/discussions#comment-{}", new_id),
                };
                let actor_avatar = hgoj_domain::avatar_url(
                    site.avatar_provider,
                    &user.email,
                    user.avatar_asset_public_id,
                );
                crate::routes::notifications::notify_best_effort(
                    &state.pool,
                    hgoj_db::notifications::CreateNotificationInput {
                        user_id: reply_uid,
                        kind: hgoj_domain::notification_kind::COMMENT_REPLY,
                        i18n_key: "notifications.events.commentReply",
                        payload: serde_json::json!({
                            "actor": user.nickname,
                            "excerpt": hgoj_domain::build_comment_excerpt(&item.content_md, item.contains_spoiler, 80),
                        }),
                        actor_id: Some(user.id),
                        actor_nickname: &user.nickname,
                        actor_avatar_url: actor_avatar.as_deref(),
                        link_path: Some(&link),
                        dedupe_key: Some(&format!("comment_reply:{}", new_id)),
                    },
                )
                .await;
            }
        }
    }

    Ok(Json(item))
}

#[utoipa::path(
    patch,
    path = "/api/v1/comments/{id}",
    tag = "Comments",
    params(("id" = i64, Path, description = "Comment ID")),
    request_body = EditCommentRequest,
    responses((status = 200, body = CommentItem))
)]
pub async fn patch_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<EditCommentRequest>,
) -> ApiResult<Json<CommentItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let cfg = get_comment_config(&state.pool).await?;
    let is_staff = user.role.is_teacher_or_admin();
    if !cfg.enabled {
        return Err(AppError::forbidden("comments_disabled", "全站评论区当前已关闭").into());
    }
    if !is_staff && cfg.moderation_mode == CommentModerationMode::Readonly {
        return Err(AppError::forbidden("comments_readonly", "全站评论区当前为只读模式").into());
    }
    check_user_not_muted(user)?;

    let meta = get_comment_meta(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;
    if !matches!(
        meta.status,
        CommentStatus::Published | CommentStatus::PendingReview
    ) {
        return Err(AppError::validation("已删除或隐藏的评论不可编辑", None).into());
    }

    if !user.role.is_admin() {
        if meta.author_id != user.id {
            return Err(AppError::forbidden("forbidden", "仅可编辑自己的评论").into());
        }
        let within_window = cfg.edit_window_minutes > 0
            && (Utc::now() - meta.created_at)
                <= ChronoDuration::minutes(cfg.edit_window_minutes as i64);
        if !within_window {
            return Err(AppError::forbidden("comment_edit_expired", "已超过可编辑时间窗口").into());
        }
    }

    let words = list_enabled_sensitive_word_rules(&state.pool).await?;
    let outcome = evaluate_comment_content(&req.content_md, &cfg, &words, is_staff)?;
    if outcome.action == ModerationAction::Block {
        return Err(AppError::bad_request(
            "comment_blocked_by_policy",
            "评论包含违反社区规范的内容，无法保存",
        )
        .into());
    }
    let new_status = match outcome.action {
        ModerationAction::Publish => CommentStatus::Published,
        ModerationAction::PendingReview => CommentStatus::PendingReview,
        ModerationAction::Block => unreachable!(),
    };

    edit_comment(
        &state.pool,
        id,
        &outcome.sanitized_md,
        &outcome.content_hash,
        req.contains_spoiler,
        new_status,
        &outcome.matched_rules,
    )
    .await?;

    let item = get_comment_by_id(
        &state.pool,
        id,
        Some(user.id),
        Some(user.role),
        user.role.is_admin(),
        cfg.edit_window_minutes,
        site.avatar_provider,
    )
    .await?
    .ok_or_else(|| AppError::not_found("评论不存在"))?;

    Ok(Json(item))
}

#[utoipa::path(
    delete,
    path = "/api/v1/comments/{id}",
    tag = "Comments",
    params(("id" = i64, Path, description = "Comment ID")),
    responses((status = 200))
)]
pub async fn delete_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let cfg = get_comment_config(&state.pool).await?;
    let meta = get_comment_meta(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;

    let target = inspect_comment_target(
        &state.pool,
        &cfg,
        meta.target_type,
        meta.target_id,
        Some(user.id),
        Some(user.role),
        true,
    )
    .await?;

    let is_author = meta.author_id == user.id;
    if !is_author && !target.can_manage {
        return Err(AppError::forbidden("forbidden", "无权删除该评论").into());
    }

    let new_status = if is_author && !target.can_manage {
        CommentStatus::DeletedByAuthor
    } else {
        CommentStatus::DeletedByAdmin
    };
    soft_delete_comment(&state.pool, id, new_status, user.id, "").await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[utoipa::path(
    post,
    path = "/api/v1/comments/{id}/like",
    tag = "Comments",
    params(("id" = i64, Path, description = "Comment ID")),
    responses((status = 200, body = ToggleLikeResponse))
)]
pub async fn like_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ToggleLikeResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let cfg = get_comment_config(&state.pool).await?;
    if !cfg.enabled {
        return Err(AppError::forbidden("comments_disabled", "全站评论区当前已关闭").into());
    }
    if !user.role.is_teacher_or_admin() && cfg.moderation_mode == CommentModerationMode::Readonly {
        return Err(AppError::forbidden("comments_readonly", "全站评论区当前为只读模式").into());
    }
    check_user_not_muted(user)?;

    let meta = get_comment_meta(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;
    let has_contest_access = match meta.target_type {
        CommentTargetType::Contest => session_has_contest_access(session, meta.target_id),
        _ => false,
    };
    let target = inspect_comment_target(
        &state.pool,
        &cfg,
        meta.target_type,
        meta.target_id,
        Some(user.id),
        Some(user.role),
        has_contest_access,
    )
    .await?;
    if !target.exists || !target.visible {
        return Err(AppError::not_found("目标不存在或无权访问").into());
    }

    let res = toggle_comment_like(&state.pool, id, user.id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/comments/{id}/report",
    tag = "Comments",
    params(("id" = i64, Path, description = "Comment ID")),
    request_body = ReportCommentRequest,
    responses((status = 200, body = ReportCommentResponse))
)]
pub async fn report_comment_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ReportCommentRequest>,
) -> ApiResult<Json<ReportCommentResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let cfg = get_comment_config(&state.pool).await?;
    if !cfg.enabled {
        return Err(AppError::forbidden("comments_disabled", "全站评论区当前已关闭").into());
    }
    check_user_not_muted(user)?;

    let points_cfg = get_points_config(&state.pool).await?;
    let caps = evaluate_capabilities(&points_cfg, user.lifetime_points, user.role);
    if !caps.can_comment {
        return Err(AppError::forbidden(
            "comment_points_required",
            format!("举报评论需要累计成长值达到 {}", caps.comment_min_points),
        )
        .into());
    }

    if !user.role.is_teacher_or_admin() {
        let (day_label, _) = business_day_window_utc(Utc::now());
        state
            .rate_limiter
            .check(
                &format!("comment:report:u:{}:{}", user.id, day_label),
                cfg.daily_report_limit as usize,
                Duration::from_secs(86_400),
            )
            .await
            .map_err(|_| AppError::TooManyRequests {
                code: "report_rate_limited",
                message: "今日举报次数已达上限".to_string(),
            })?;
    }

    if req.detail.chars().count() > 500 {
        return Err(AppError::validation("举报说明不能超过 500 字符", None).into());
    }

    let res = report_comment(&state.pool, &cfg, id, user.id, req.reason, &req.detail).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/comments/{id}/pin",
    tag = "Comments",
    params(("id" = i64, Path, description = "Comment ID")),
    request_body = PinCommentRequest,
    responses((status = 200, body = PinCommentResponse))
)]
pub async fn pin_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PinCommentRequest>,
) -> ApiResult<Json<PinCommentResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let cfg = get_comment_config(&state.pool).await?;
    let meta = get_comment_meta(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;
    let target = inspect_comment_target(
        &state.pool,
        &cfg,
        meta.target_type,
        meta.target_id,
        Some(user.id),
        Some(user.role),
        true,
    )
    .await?;
    if !target.can_manage {
        return Err(AppError::forbidden("forbidden", "无权置顶该评论").into());
    }

    let is_pinned = set_comment_pinned(&state.pool, id, req.pinned).await?;
    Ok(Json(PinCommentResponse { is_pinned }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/comments/target-lock",
    tag = "Comments",
    request_body = SetTargetLockRequest,
    responses((status = 200, body = SetTargetLockResponse))
)]
pub async fn set_comment_target_lock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SetTargetLockRequest>,
) -> ApiResult<Json<SetTargetLockResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let cfg = get_comment_config(&state.pool).await?;
    let target = inspect_comment_target(
        &state.pool,
        &cfg,
        req.target_type,
        req.target_id,
        Some(user.id),
        Some(user.role),
        true,
    )
    .await?;
    if !target.exists {
        return Err(AppError::not_found("目标不存在").into());
    }
    if !target.can_manage {
        return Err(AppError::forbidden("forbidden", "无权锁定或解锁该评论区").into());
    }

    set_target_comments_locked(&state.pool, req.target_type, req.target_id, req.locked).await?;
    Ok(Json(SetTargetLockResponse { locked: req.locked }))
}

// ---------- Admin-only Moderation Center ----------

#[utoipa::path(
    get,
    path = "/api/v1/admin/comments/config",
    tag = "Admin",
    responses((status = 200, body = CommentConfig))
)]
pub async fn admin_get_comment_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<CommentConfig>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let cfg = get_comment_config(&state.pool).await?;
    Ok(Json(cfg))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/comments/config",
    tag = "Admin",
    request_body = CommentConfig,
    responses((status = 200, body = CommentConfig))
)]
pub async fn admin_update_comment_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CommentConfig>,
) -> ApiResult<Json<CommentConfig>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    req.validate()?;
    let updated = update_comment_config(&state.pool, &req).await?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/comments",
    tag = "Admin",
    params(AdminListCommentsQuery),
    responses((status = 200, body = PaginatedResponse<AdminCommentItem>))
)]
pub async fn admin_list_comments_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminListCommentsQuery>,
) -> ApiResult<Json<PaginatedResponse<AdminCommentItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (items, total) = admin_list_comments(
        &state.pool,
        AdminCommentsFilter {
            status: query.status,
            has_open_reports: query.has_open_reports,
            target_type: query.target_type,
            target_id: query.target_id,
            author_id: query.author_id,
            client_ip: query.client_ip.as_deref(),
            q: query.q.as_deref(),
            only_actionable: query.only_actionable,
            sort: query.sort.unwrap_or_default(),
            page,
            page_size,
        },
    )
    .await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/comments/{id}/moderate",
    tag = "Admin",
    params(("id" = i64, Path, description = "Comment ID")),
    request_body = AdminModerateCommentRequest,
    responses((status = 200))
)]
pub async fn admin_moderate_comment_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<AdminModerateCommentRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if !(0..=10_000).contains(&req.penalty_points) {
        return Err(AppError::validation("附加罚分须在 0 到 10000 之间", None).into());
    }
    if let Some(h) = req.mute_hours {
        if !(0..=87_600).contains(&h) {
            return Err(AppError::validation("禁言时长无效", None).into());
        }
    }

    let author_before: Option<(i64,)> =
        sqlx::query_as("SELECT author_id FROM comments WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await
            .unwrap_or(None);

    admin_moderate_comment(
        &state.pool,
        ModerateCommentInput {
            comment_id: id,
            operator_id: admin.id,
            action: req.action,
            reason: &req.reason,
            mute_hours: req.mute_hours,
            permanent_mute: req.permanent_mute,
            penalty_points: req.penalty_points,
        },
    )
    .await?;

    if let Some((author_id,)) = author_before {
        if author_id != admin.id {
            let key = match req.action {
                ModerateCommentAction::Approve => Some("notifications.events.commentApproved"),
                ModerateCommentAction::Delete => Some("notifications.events.commentDeleted"),
                _ => None,
            };
            if let Some(i18n_key) = key {
                crate::routes::notifications::notify_best_effort(
                    &state.pool,
                    hgoj_db::notifications::CreateNotificationInput {
                        user_id: author_id,
                        kind: hgoj_domain::notification_kind::CONTENT_MODERATED,
                        i18n_key,
                        payload: serde_json::json!({ "reason": req.reason.trim() }),
                        actor_id: None,
                        actor_nickname: "",
                        actor_avatar_url: None,
                        link_path: Some("/profile/comments"),
                        dedupe_key: None,
                    },
                )
                .await;
            }
        }
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/comments/batch-delete",
    tag = "Admin",
    request_body = AdminBatchDeleteCommentsRequest,
    responses((status = 200, body = BatchDeleteCommentsResponse))
)]
pub async fn admin_batch_delete_comments_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AdminBatchDeleteCommentsRequest>,
) -> ApiResult<Json<BatchDeleteCommentsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let res = admin_batch_delete_comments(
        &state.pool,
        admin.id,
        req.comment_ids.as_deref(),
        req.author_id,
        req.client_ip.as_deref(),
        req.hours,
        &req.reason,
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/comments/sensitive-words",
    tag = "Admin",
    params(AdminSensitiveWordsQuery),
    responses((status = 200, body = Vec<SensitiveWordRow>))
)]
pub async fn admin_list_sensitive_words(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminSensitiveWordsQuery>,
) -> ApiResult<Json<Vec<SensitiveWordRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let items = list_sensitive_words(&state.pool, query.q.as_deref()).await?;
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/comments/sensitive-words",
    tag = "Admin",
    request_body = BatchAddSensitiveWordsRequest,
    responses((status = 200, body = BatchAddSensitiveWordsResponse))
)]
pub async fn admin_add_sensitive_words(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BatchAddSensitiveWordsRequest>,
) -> ApiResult<Json<BatchAddSensitiveWordsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if req.words.is_empty() || req.words.len() > 500 {
        return Err(AppError::validation("单次导入词条数量须在 1 到 500 之间", None).into());
    }
    let upserted_count =
        upsert_sensitive_words_batch(&state.pool, &req.words, req.action, &req.category, admin.id)
            .await?;
    Ok(Json(BatchAddSensitiveWordsResponse { upserted_count }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/comments/sensitive-words/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Sensitive word ID")),
    request_body = UpdateSensitiveWordRequest,
    responses((status = 200, body = SensitiveWordRow))
)]
pub async fn admin_update_sensitive_word(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateSensitiveWordRequest>,
) -> ApiResult<Json<SensitiveWordRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let row = update_sensitive_word(
        &state.pool,
        id,
        req.action,
        req.category.as_deref(),
        req.is_enabled,
    )
    .await?
    .ok_or_else(|| AppError::not_found("敏感词不存在"))?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/comments/sensitive-words/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Sensitive word ID")),
    responses((status = 200))
)]
pub async fn admin_delete_sensitive_word(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let deleted = delete_sensitive_word(&state.pool, id).await?;
    if !deleted {
        return Err(AppError::not_found("敏感词不存在").into());
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/comments/mutes",
    tag = "Admin",
    responses((status = 200, body = Vec<MutedUserItem>))
)]
pub async fn admin_list_muted_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<MutedUserItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let list = list_muted_users(&state.pool).await?;
    Ok(Json(list))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/comments/mutes",
    tag = "Admin",
    request_body = MuteUserRequest,
    responses((status = 200))
)]
pub async fn admin_mute_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<MuteUserRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if req.user_id == admin.id {
        return Err(AppError::validation("不能禁言自己", None).into());
    }
    let until = if req.permanent {
        permanent_mute_timestamp()
    } else {
        let hours = req.hours.unwrap_or(24);
        if !(1..=87_600).contains(&hours) {
            return Err(AppError::validation("禁言时长须在 1 到 87600 小时之间", None).into());
        }
        Utc::now() + ChronoDuration::hours(hours as i64)
    };
    let reason = if req.reason.trim().is_empty() {
        "违反社区评论规范"
    } else {
        req.reason.trim()
    };
    mute_user(&state.pool, req.user_id, until, reason).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/comments/mutes/{user_id}/unmute",
    tag = "Admin",
    params(("user_id" = i64, Path, description = "User ID")),
    responses((status = 200))
)]
pub async fn admin_unmute_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    unmute_user(&state.pool, user_id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------------------------------------------------------------------------
// v3.14.0 global discussions / personal comment center / admin governance
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, IntoParams)]
pub struct CommentFeedQuery {
    pub scope: Option<CommentFeedScope>,
    pub sort: Option<CommentFeedSort>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct MyCommentsQuery {
    pub target_type: Option<CommentTargetType>,
    pub status: Option<MyCommentStatusFilter>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyCommentsResponse {
    pub items: Vec<MyCommentItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub summary: MyCommentSummary,
    pub eligibility: CommentEligibility,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchModerateCommentsRequest {
    pub comment_ids: Vec<i64>,
    pub action: ModerateCommentAction,
    #[serde(default)]
    pub reason: String,
}

fn valid_search_q(raw: Option<&str>) -> Result<Option<&str>, AppError> {
    let q = raw.map(str::trim).filter(|s| !s.is_empty());
    if let Some(s) = q {
        if s.chars().count() > 50 {
            return Err(AppError::validation("搜索关键词最多 50 个字符", None));
        }
    }
    Ok(q)
}

#[utoipa::path(
    get,
    path = "/api/v1/discussion-channels",
    tag = "Comments",
    responses((status = 200, body = DiscussionChannelListResponse))
)]
pub async fn public_discussion_channels(
    State(state): State<AppState>,
) -> ApiResult<Json<DiscussionChannelListResponse>> {
    let cfg = get_comment_config(&state.pool).await?;
    let items = list_discussion_channels(&state.pool, false).await?;
    Ok(Json(DiscussionChannelListResponse {
        items,
        enabled: cfg.enabled,
        moderation_mode: cfg.moderation_mode,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/feed",
    tag = "Comments",
    params(CommentFeedQuery),
    responses((status = 200, body = PaginatedResponse<CommentFeedItem>))
)]
pub async fn comment_feed(
    State(state): State<AppState>,
    Query(query): Query<CommentFeedQuery>,
) -> ApiResult<Json<PaginatedResponse<CommentFeedItem>>> {
    let cfg = get_comment_config(&state.pool).await?;
    let site = get_site_settings(&state.pool).await?;
    let q = valid_search_q(query.q.as_deref())?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 20);
    let (items, total) = list_public_comment_feed(
        &state.pool,
        query.scope.unwrap_or_default(),
        query.sort.unwrap_or_default(),
        q,
        page,
        page_size,
        site.avatar_provider,
        cfg.lock_during_active_contest,
    )
    .await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/me",
    tag = "Comments",
    params(MyCommentsQuery),
    responses((status = 200, body = MyCommentsResponse))
)]
pub async fn my_comments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MyCommentsQuery>,
) -> ApiResult<Json<MyCommentsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;
    let cfg = get_comment_config(&state.pool).await?;
    let points_cfg = get_points_config(&state.pool).await?;
    let site = get_site_settings(&state.pool).await?;
    let q = valid_search_q(query.q.as_deref())?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 50);
    let now = Utc::now();
    let muted_until = user.comment_muted_until.filter(|until| *until > now);
    let muted = muted_until.is_some();
    let (items, total) = list_my_comments(
        &state.pool,
        user.id,
        query.status.unwrap_or_default(),
        query.target_type,
        q,
        page,
        page_size,
        user.role,
        muted,
        &cfg,
    )
    .await?;
    let summary =
        get_my_comment_summary(&state.pool, user.id, cfg.lock_during_active_contest).await?;
    let is_staff = user.role.is_teacher_or_admin();
    let email_restricted = site.email_verification_required && !user.email_verified && !is_staff;
    let caps = evaluate_capabilities(&points_cfg, user.lifetime_points, user.role)
        .with_email_restriction(email_restricted);
    let reason = if !cfg.enabled {
        CommentEligibilityReason::Disabled
    } else if !is_staff && cfg.moderation_mode == CommentModerationMode::Readonly {
        CommentEligibilityReason::Readonly
    } else if muted_until.is_some() {
        CommentEligibilityReason::Muted
    } else if !caps.can_comment {
        if email_restricted {
            CommentEligibilityReason::EmailUnverified
        } else {
            CommentEligibilityReason::Points
        }
    } else {
        CommentEligibilityReason::Ok
    };
    let eligibility = CommentEligibility {
        can_comment: reason == CommentEligibilityReason::Ok,
        reason,
        mute_until: muted_until,
        mute_reason: muted_until.map(|_| user.comment_mute_reason.clone()),
        min_points_required: points_cfg.comment_min_lifetime_points,
        my_lifetime_points: user.lifetime_points,
        email_verified: user.email_verified,
    };
    Ok(Json(MyCommentsResponse {
        items,
        total,
        page,
        page_size,
        summary,
        eligibility,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/me/replies",
    tag = "Comments",
    params(RepliesQuery),
    responses((status = 200, body = PaginatedResponse<ReceivedReplyItem>))
)]
pub async fn my_received_replies(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RepliesQuery>,
) -> ApiResult<Json<PaginatedResponse<ReceivedReplyItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;
    let cfg = get_comment_config(&state.pool).await?;
    let site = get_site_settings(&state.pool).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 50);
    let (items, total) = list_received_replies(
        &state.pool,
        user.id,
        page,
        page_size,
        site.avatar_provider,
        cfg.lock_during_active_contest,
    )
    .await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/discussion-channels",
    tag = "Admin",
    responses((status = 200, body = DiscussionChannelListResponse))
)]
pub async fn admin_discussion_channels(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<DiscussionChannelListResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let cfg = get_comment_config(&state.pool).await?;
    let items = list_discussion_channels(&state.pool, true).await?;
    Ok(Json(DiscussionChannelListResponse {
        items,
        enabled: cfg.enabled,
        moderation_mode: cfg.moderation_mode,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/discussion-channels",
    tag = "Admin",
    request_body = CreateDiscussionChannelInput,
    responses((status = 200, body = DiscussionChannelItem))
)]
pub async fn admin_create_discussion_channel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateDiscussionChannelInput>,
) -> ApiResult<Json<DiscussionChannelItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let item = create_discussion_channel(&state.pool, &req).await?;
    Ok(Json(item))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/discussion-channels/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Channel ID")),
    request_body = UpdateDiscussionChannelInput,
    responses((status = 200, body = DiscussionChannelItem))
)]
pub async fn admin_update_discussion_channel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateDiscussionChannelInput>,
) -> ApiResult<Json<DiscussionChannelItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let item = update_discussion_channel(&state.pool, id, &req).await?;
    Ok(Json(item))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/comments/summary",
    tag = "Admin",
    responses((status = 200, body = AdminCommentSummary))
)]
pub async fn admin_comment_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AdminCommentSummary>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let cfg = get_comment_config(&state.pool).await?;
    let summary = get_admin_comment_summary(&state.pool, &cfg).await?;
    Ok(Json(summary))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/comments/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Comment ID")),
    responses((status = 200, body = AdminCommentDetail))
)]
pub async fn admin_comment_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<AdminCommentDetail>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let detail = get_admin_comment_detail(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/comments/batch-moderate",
    tag = "Admin",
    request_body = BatchModerateCommentsRequest,
    responses((status = 200, body = BatchModerateResponse))
)]
pub async fn admin_batch_moderate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BatchModerateCommentsRequest>,
) -> ApiResult<Json<BatchModerateResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let result = admin_batch_moderate_comments(
        &state.pool,
        admin.id,
        &req.comment_ids,
        req.action,
        &req.reason,
    )
    .await?;
    Ok(Json(result))
}
