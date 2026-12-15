use crate::audit::{actor_from_user, request_context};
use crate::auth_extract::{
    client_ip, load_session_context, require_admin, require_user, verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::notifications::notify_best_effort;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::comments::{get_comment_config, list_enabled_sensitive_word_rules};
use hgoj_db::models::UserRow;
use hgoj_db::notifications::CreateNotificationInput;
use hgoj_db::points::get_points_config;
use hgoj_db::problems::is_problem_in_active_contest;
use hgoj_db::settings::get_site_settings;
use hgoj_db::solutions::{
    admin_get_solution_detail, admin_list_solutions, admin_moderate_solution,
    admin_solution_summary, check_problem_solution_guard, create_solution,
    evaluate_solution_eligibility, get_solution_config, get_solution_detail,
    get_solution_for_mutation, is_language_enabled, list_my_solutions, list_problem_solutions,
    list_solution_tips, report_solution, set_problem_solutions_locked, soft_delete_solution,
    tip_solution, toggle_solution_like, update_solution, update_solution_config,
    AdminSolutionDetail, AdminSolutionItem, AdminSolutionListFilter, AdminSolutionSummary,
    CreateSolutionInput, ModeratedSolutionOutcome, MySolutionItem, SolutionDetailView,
    SolutionSummaryView, SolutionTipItem, TipSolutionResult,
};
use hgoj_domain::{
    avatar_url, evaluate_solution_content, notification_kind, AppError, AuditCategory, AuditEvent,
    AuditOutcome, AuditSeverity, AuditTarget, CommentModerationMode, CommentReportReason,
    CommentStatus, ModerationAction, PaginatedResponse, PublicSolutionConfig, SolutionConfig,
    SolutionEligibility, SolutionEligibilityReason, SolutionModerationAction, SolutionSort,
    ADMIN_SOLUTION_PAGE_SIZE_MAX, SOLUTION_PAGE_SIZE_MAX,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListProblemSolutionsQuery {
    pub language_id: Option<i16>,
    pub featured_only: Option<bool>,
    pub sort: Option<SolutionSort>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProblemSolutionsResponse {
    pub items: Vec<SolutionSummaryView>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub solutions_locked: bool,
    pub config: PublicSolutionConfig,
    pub eligibility: Option<SolutionEligibility>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSolutionRequest {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    pub language_id: Option<i16>,
    pub content_md: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSolutionRequest {
    pub title: Option<String>,
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub language_id: Option<Option<i16>>,
    pub content_md: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SolutionLikeResponse {
    pub liked: bool,
    pub like_count: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReportSolutionRequest {
    pub reason: CommentReportReason,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportSolutionResponse {
    pub hidden: bool,
    pub report_count: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TipSolutionRequest {
    pub amount: i32,
    #[serde(default)]
    pub message: String,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct SolutionTipsQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct MySolutionsQuery {
    pub status: Option<CommentStatus>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminSolutionsQuery {
    pub status: Option<CommentStatus>,
    pub problem_id: Option<i64>,
    pub author_id: Option<i64>,
    pub featured_only: Option<bool>,
    pub only_actionable: Option<bool>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminModerateSolutionRequest {
    pub action: SolutionModerationAction,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetProblemSolutionsLockRequest {
    pub locked: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OkActionResponse {
    pub ok: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/solutions/config",
    tag = "Solutions",
    responses((status = 200, body = PublicSolutionConfig))
)]
pub async fn get_public_solution_config(
    State(state): State<AppState>,
) -> ApiResult<Json<PublicSolutionConfig>> {
    let cfg = get_solution_config(&state.pool).await?;
    Ok(Json(PublicSolutionConfig::from(&cfg)))
}

#[utoipa::path(
    get,
    path = "/api/v1/problems/{id}/solutions",
    tag = "Solutions",
    params(
        ("id" = i64, Path, description = "Problem ID"),
        ListProblemSolutionsQuery
    ),
    responses((status = 200, body = ProblemSolutionsResponse))
)]
pub async fn list_solutions_for_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
    Query(query): Query<ListProblemSolutionsQuery>,
) -> ApiResult<Json<ProblemSolutionsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer = ctx.user.as_ref();
    let is_admin = viewer.map(|u| u.role.is_admin()).unwrap_or(false);

    let guard = check_problem_solution_guard(&state.pool, problem_id, is_admin).await?;
    if !guard.exists || !guard.visible {
        return Err(AppError::not_found("题目不存在").into());
    }
    if !is_admin && guard.in_active_contest {
        return Err(AppError::forbidden(
            "problem_in_active_contest",
            "该题目正在进行中的比赛内，暂不可查看题解",
        )
        .into());
    }
    if !is_admin {
        if let Some(u) = viewer {
            if hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                &state.pool,
                u.id,
                problem_id,
            )
            .await?
            {
                return Err(AppError::forbidden(
                    "problem_in_virtual_round",
                    "你在该题所属比赛的虚拟场次中，题解已临时锁定",
                )
                .into());
            }
        }
    }

    let site = get_site_settings(&state.pool).await?;
    let sol_cfg = get_solution_config(&state.pool).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(10)
        .clamp(1, SOLUTION_PAGE_SIZE_MAX);

    let (items, total) = list_problem_solutions(
        &state.pool,
        problem_id,
        query.language_id,
        query.featured_only.unwrap_or(false),
        query.sort.unwrap_or_default(),
        viewer.map(|u| u.id),
        is_admin,
        site.avatar_provider,
        page,
        page_size,
    )
    .await?;

    let eligibility = if let Some(user) = viewer {
        let points_cfg = get_points_config(&state.pool).await?;
        Some(
            evaluate_solution_eligibility(
                &state.pool,
                problem_id,
                &guard,
                user,
                &site,
                &points_cfg,
                &sol_cfg,
            )
            .await?,
        )
    } else {
        None
    };

    Ok(Json(ProblemSolutionsResponse {
        items,
        total,
        page,
        page_size,
        solutions_locked: guard.solutions_locked,
        config: PublicSolutionConfig::from(&sol_cfg),
        eligibility,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/problems/{id}/solutions",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Problem ID")),
    request_body = CreateSolutionRequest,
    responses((status = 200, body = SolutionDetailView))
)]
pub async fn post_solution_for_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
    Json(req): Json<CreateSolutionRequest>,
) -> ApiResult<Json<SolutionDetailView>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let is_admin = user.role.is_admin();
    let is_staff = user.role.is_teacher_or_admin();
    if !is_admin
        && hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
            &state.pool,
            user.id,
            problem_id,
        )
        .await?
    {
        return Err(
            AppError::forbidden("problem_in_active_contest", "虚拟赛进行中，题解区已锁定").into(),
        );
    }
    let guard = check_problem_solution_guard(&state.pool, problem_id, is_admin).await?;
    if !guard.exists || !guard.visible {
        return Err(AppError::not_found("题目不存在").into());
    }

    if let Some(language_id) = req.language_id {
        if !is_language_enabled(&state.pool, language_id).await? {
            return Err(AppError::validation("请选择已启用的题解语言", None).into());
        }
    }

    let site = get_site_settings(&state.pool).await?;
    let points_cfg = get_points_config(&state.pool).await?;
    let sol_cfg = get_solution_config(&state.pool).await?;

    let elig = evaluate_solution_eligibility(
        &state.pool,
        problem_id,
        &guard,
        user,
        &site,
        &points_cfg,
        &sol_cfg,
    )
    .await?;
    if !elig.can_post {
        return Err(eligibility_error(elig.reason).into());
    }

    let ip = client_ip(&headers);
    if !is_staff {
        state
            .rate_limiter
            .check(
                &format!("solution_min:{}", user.id),
                2,
                Duration::from_secs(60),
            )
            .await?;
        state
            .rate_limiter
            .check(
                &format!("solution_day:{}", user.id),
                20,
                Duration::from_secs(86_400),
            )
            .await?;
    }

    let words = list_enabled_sensitive_word_rules(&state.pool).await?;
    let outcome = evaluate_solution_content(
        &req.title,
        &req.summary,
        &req.content_md,
        &sol_cfg,
        &words,
        is_staff,
    )?;
    if outcome.action == ModerationAction::Block {
        return Err(AppError::bad_request(
            "comment_blocked_by_policy",
            "题解包含违反社区规范的内容，无法发布",
        )
        .into());
    }

    let status = match outcome.action {
        ModerationAction::Publish => CommentStatus::Published,
        ModerationAction::PendingReview => CommentStatus::PendingReview,
        ModerationAction::Block => unreachable!(),
    };

    let new_id = create_solution(
        &state.pool,
        CreateSolutionInput {
            problem_id,
            author_id: user.id,
            language_id: req.language_id,
            title: &outcome.sanitized_title,
            summary: &outcome.sanitized_summary,
            content_md: &outcome.sanitized_md,
            content_hash: &outcome.content_hash,
            status,
            client_ip: &ip,
            matched_rules: &outcome.matched_rules,
        },
    )
    .await?;

    let detail = get_solution_detail(
        &state.pool,
        new_id,
        Some(user.id),
        is_admin,
        site.avatar_provider,
    )
    .await?;
    Ok(Json(detail))
}

#[utoipa::path(
    get,
    path = "/api/v1/solutions/me",
    tag = "Solutions",
    params(MySolutionsQuery),
    responses((status = 200, body = PaginatedResponse<MySolutionItem>))
)]
pub async fn get_my_solutions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MySolutionsQuery>,
) -> ApiResult<Json<PaginatedResponse<MySolutionItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, true)?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(20)
        .clamp(1, SOLUTION_PAGE_SIZE_MAX);

    let (items, total) =
        list_my_solutions(&state.pool, user.id, query.status, page, page_size).await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/solutions/{id}",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID")),
    responses((status = 200, body = SolutionDetailView))
)]
pub async fn get_solution_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<SolutionDetailView>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer = ctx.user.as_ref();
    let is_admin = viewer.map(|u| u.role.is_admin()).unwrap_or(false);
    let site = get_site_settings(&state.pool).await?;

    let detail = get_solution_detail(
        &state.pool,
        id,
        viewer.map(|u| u.id),
        is_admin,
        site.avatar_provider,
    )
    .await?;
    if !is_admin {
        if let Some(u) = viewer {
            if hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                &state.pool,
                u.id,
                detail.problem_id,
            )
            .await?
            {
                return Err(AppError::forbidden(
                    "problem_in_virtual_round",
                    "你在该题所属比赛的虚拟场次中，题解已临时锁定",
                )
                .into());
            }
        }
    }
    Ok(Json(detail))
}

#[utoipa::path(
    patch,
    path = "/api/v1/solutions/{id}",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID")),
    request_body = UpdateSolutionRequest,
    responses((status = 200, body = SolutionDetailView))
)]
pub async fn patch_solution_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateSolutionRequest>,
) -> ApiResult<Json<SolutionDetailView>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let existing = get_solution_for_mutation(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("题解不存在"))?;

    let is_admin = user.role.is_admin();
    let is_staff = user.role.is_teacher_or_admin();
    if existing.author_id != user.id && !is_admin {
        return Err(AppError::forbidden("forbidden", "仅作者或管理员可编辑此题解").into());
    }
    if existing.status.is_deleted() {
        return Err(AppError::not_found("题解已删除").into());
    }
    if !is_admin && existing.status == CommentStatus::HiddenByReports {
        return Err(AppError::forbidden(
            "solution_hidden_by_reports",
            "题解因举报被折叠，暂不可编辑",
        )
        .into());
    }
    if !is_admin
        && (is_problem_in_active_contest(&state.pool, existing.problem_id).await?
            || hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                &state.pool,
                user.id,
                existing.problem_id,
            )
            .await?)
    {
        return Err(AppError::forbidden(
            "problem_in_active_contest",
            "该题目正在进行中的比赛内，暂不可编辑题解",
        )
        .into());
    }

    let site = get_site_settings(&state.pool).await?;
    if !user.role.is_admin()
        && user
            .comment_muted_until
            .map(|until| until > chrono::Utc::now())
            .unwrap_or(false)
    {
        return Err(AppError::forbidden("comment_muted", "账号禁言期间暂不可编辑题解").into());
    }
    if !is_staff && site.email_verification_required && !user.email_verified {
        return Err(AppError::forbidden(
            "email_verification_required",
            "请先在个人中心验证邮箱后再编辑题解",
        )
        .into());
    }

    let sol_cfg = get_solution_config(&state.pool).await?;
    if !user.role.is_admin()
        && (!sol_cfg.enabled || sol_cfg.moderation_mode == CommentModerationMode::Readonly)
    {
        return Err(AppError::forbidden("solutions_readonly", "题解区当前不可编辑").into());
    }

    let next_title = req.title.as_deref().unwrap_or(&existing.title);
    let next_summary = req.summary.as_deref().unwrap_or(&existing.summary);
    let next_content = req.content_md.as_deref().unwrap_or(&existing.content_md);
    let next_language = match req.language_id {
        Some(v) => v,
        None => existing.language_id,
    };
    if let Some(Some(language_id)) = req.language_id {
        // Allow keeping a language that was disabled after the solution was published;
        // only a newly selected language must be enabled.
        if existing.language_id != Some(language_id)
            && !is_language_enabled(&state.pool, language_id).await?
        {
            return Err(AppError::validation("请选择已启用的题解语言", None).into());
        }
    }

    let words = list_enabled_sensitive_word_rules(&state.pool).await?;
    let outcome = evaluate_solution_content(
        next_title,
        next_summary,
        next_content,
        &sol_cfg,
        &words,
        is_staff,
    )?;
    if outcome.action == ModerationAction::Block {
        return Err(AppError::bad_request(
            "comment_blocked_by_policy",
            "题解包含违反社区规范的内容，无法保存",
        )
        .into());
    }

    update_solution(
        &state.pool,
        id,
        user.id,
        is_staff,
        is_admin,
        next_language,
        &outcome.sanitized_title,
        &outcome.sanitized_summary,
        &outcome.sanitized_md,
        &outcome.content_hash,
        outcome.action == ModerationAction::Publish,
        &outcome.matched_rules,
    )
    .await?;

    if is_admin && existing.author_id != user.id {
        record_admin_solution_audit(
            &state,
            &headers,
            user,
            "PATCH",
            "/api/v1/solutions/{id}",
            &format!("/api/v1/solutions/{}", id),
            "solution_moderate",
            "content_update",
            id,
            &outcome.sanitized_title,
            json!({ "author_id": existing.author_id }),
        )
        .await;
    }

    let detail = get_solution_detail(
        &state.pool,
        id,
        Some(user.id),
        is_admin,
        site.avatar_provider,
    )
    .await?;
    Ok(Json(detail))
}

#[utoipa::path(
    delete,
    path = "/api/v1/solutions/{id}",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID")),
    responses((status = 200, body = OkActionResponse))
)]
pub async fn delete_solution_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<OkActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let existing = get_solution_for_mutation(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("题解不存在"))?;

    let is_admin = user.role.is_admin();
    if existing.author_id != user.id && !is_admin {
        return Err(AppError::forbidden("forbidden", "仅作者或管理员可删除此题解").into());
    }
    if existing.status.is_deleted() {
        return Err(AppError::not_found("题解已删除").into());
    }

    if is_admin && existing.author_id != user.id {
        let out = admin_moderate_solution(
            &state.pool,
            id,
            SolutionModerationAction::Delete,
            user.id,
            "",
        )
        .await?;
        record_admin_solution_audit(
            &state,
            &headers,
            user,
            "DELETE",
            "/api/v1/solutions/{id}",
            &format!("/api/v1/solutions/{}", id),
            "solution_moderate",
            "delete",
            id,
            &out.title,
            json!({ "author_id": out.author_id }),
        )
        .await;
        notify_solution_moderated(&state, &out, SolutionModerationAction::Delete, user, "").await;
        return Ok(Json(OkActionResponse { ok: true }));
    }

    soft_delete_solution(&state.pool, id, false, None, "").await?;
    Ok(Json(OkActionResponse { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/solutions/{id}/like",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID")),
    responses((status = 200, body = SolutionLikeResponse))
)]
pub async fn like_solution_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<SolutionLikeResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let (liked, like_count) =
        toggle_solution_like(&state.pool, id, user.id, user.role.is_admin()).await?;
    Ok(Json(SolutionLikeResponse { liked, like_count }))
}

#[utoipa::path(
    post,
    path = "/api/v1/solutions/{id}/report",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID")),
    request_body = ReportSolutionRequest,
    responses((status = 200, body = ReportSolutionResponse))
)]
pub async fn report_solution_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ReportSolutionRequest>,
) -> ApiResult<Json<ReportSolutionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    if req.detail.chars().count() > 500 {
        return Err(AppError::validation("举报补充说明不能超过 500 字符", None).into());
    }

    let sol_cfg = get_solution_config(&state.pool).await?;
    let comment_cfg = get_comment_config(&state.pool).await?;
    let (hidden, report_count) = report_solution(
        &state.pool,
        id,
        user.id,
        req.reason,
        &req.detail,
        sol_cfg.auto_hide_report_threshold,
        comment_cfg.daily_report_limit,
        user.role.is_admin(),
    )
    .await?;

    Ok(Json(ReportSolutionResponse {
        hidden,
        report_count,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/solutions/{id}/tip",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID")),
    request_body = TipSolutionRequest,
    responses((status = 200, body = TipSolutionResult))
)]
pub async fn tip_solution_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<TipSolutionRequest>,
) -> ApiResult<Json<TipSolutionResult>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let site = get_site_settings(&state.pool).await?;
    if !user.role.is_admin()
        && user
            .comment_muted_until
            .map(|until| until > chrono::Utc::now())
            .unwrap_or(false)
    {
        return Err(AppError::forbidden("comment_muted", "账号禁言期间暂不可打赏").into());
    }
    if !user.role.is_teacher_or_admin() && site.email_verification_required && !user.email_verified
    {
        return Err(AppError::forbidden(
            "email_verification_required",
            "请先在个人中心验证邮箱后再进行打赏",
        )
        .into());
    }

    let sol_cfg = get_solution_config(&state.pool).await?;
    let res = tip_solution(
        &state.pool,
        id,
        user.id,
        req.amount,
        &req.message,
        req.client_request_id.as_deref(),
        &sol_cfg,
        user.role.is_admin(),
    )
    .await?;

    if !res.idempotent_replay {
        let tipper_avatar = avatar_url(
            site.avatar_provider,
            &user.email,
            user.avatar_asset_public_id,
        );
        let link = format!(
            "/problems/{}?tab=solutions#solution-{}",
            res.problem_id, res.solution_id
        );
        notify_best_effort(
            &state.pool,
            CreateNotificationInput {
                user_id: res.author_id,
                kind: notification_kind::SOLUTION_TIPPED,
                i18n_key: "notifications.events.solutionTipped",
                payload: json!({
                    "actor": user.nickname,
                    "amount": res.amount,
                    "solutionTitle": res.solution_title,
                }),
                actor_id: Some(user.id),
                actor_nickname: &user.nickname,
                actor_avatar_url: tipper_avatar.as_deref(),
                link_path: Some(&link),
                dedupe_key: Some(&format!("solution_tip:{}", res.tip_id)),
            },
        )
        .await;
    }

    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/solutions/{id}/tips",
    tag = "Solutions",
    params(("id" = i64, Path, description = "Solution ID"), SolutionTipsQuery),
    responses((status = 200, body = PaginatedResponse<SolutionTipItem>))
)]
pub async fn list_solution_tips_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<SolutionTipsQuery>,
) -> ApiResult<Json<PaginatedResponse<SolutionTipItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer = ctx.user.as_ref();
    let is_admin = viewer.map(|u| u.role.is_admin()).unwrap_or(false);
    let site = get_site_settings(&state.pool).await?;

    // Validate visibility and active-contest guard
    let _ = get_solution_detail(
        &state.pool,
        id,
        viewer.map(|u| u.id),
        is_admin,
        site.avatar_provider,
    )
    .await?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(20)
        .clamp(1, SOLUTION_PAGE_SIZE_MAX);
    let (items, total) =
        list_solution_tips(&state.pool, id, site.avatar_provider, page, page_size).await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/solutions/config",
    tag = "Admin",
    responses((status = 200, body = SolutionConfig))
)]
pub async fn admin_get_solution_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<SolutionConfig>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    Ok(Json(get_solution_config(&state.pool).await?))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/solutions/config",
    tag = "Admin",
    request_body = SolutionConfig,
    responses((status = 200, body = SolutionConfig))
)]
pub async fn admin_update_solution_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SolutionConfig>,
) -> ApiResult<Json<SolutionConfig>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    req.validate()?;
    let updated = update_solution_config(&state.pool, &req).await?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/solutions/summary",
    tag = "Admin",
    responses((status = 200, body = AdminSolutionSummary))
)]
pub async fn admin_get_solution_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AdminSolutionSummary>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    Ok(Json(admin_solution_summary(&state.pool).await?))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/solutions",
    tag = "Admin",
    params(AdminSolutionsQuery),
    responses((status = 200, body = PaginatedResponse<AdminSolutionItem>))
)]
pub async fn admin_list_solutions_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminSolutionsQuery>,
) -> ApiResult<Json<PaginatedResponse<AdminSolutionItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(20)
        .clamp(1, ADMIN_SOLUTION_PAGE_SIZE_MAX);

    let (items, total) = admin_list_solutions(
        &state.pool,
        &AdminSolutionListFilter {
            status: query.status,
            problem_id: query.problem_id,
            author_id: query.author_id,
            featured_only: query.featured_only.unwrap_or(false),
            only_actionable: query.only_actionable.unwrap_or(false),
            q: query.q.as_deref(),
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
    get,
    path = "/api/v1/admin/solutions/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Solution ID")),
    responses((status = 200, body = AdminSolutionDetail))
)]
pub async fn admin_get_solution_detail_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<AdminSolutionDetail>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let detail = admin_get_solution_detail(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("题解不存在"))?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/solutions/{id}/moderate",
    tag = "Admin",
    params(("id" = i64, Path, description = "Solution ID")),
    request_body = AdminModerateSolutionRequest,
    responses((status = 200, body = OkActionResponse))
)]
pub async fn admin_moderate_solution_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<AdminModerateSolutionRequest>,
) -> ApiResult<Json<OkActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let out = admin_moderate_solution(&state.pool, id, req.action, admin.id, &req.reason).await?;

    notify_solution_moderated(&state, &out, req.action, admin, &req.reason).await;

    Ok(Json(OkActionResponse { ok: true }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/problems/{id}/solutions-lock",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    request_body = SetProblemSolutionsLockRequest,
    responses((status = 200, body = OkActionResponse))
)]
pub async fn admin_set_problem_solutions_lock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
    Json(req): Json<SetProblemSolutionsLockRequest>,
) -> ApiResult<Json<OkActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if !set_problem_solutions_locked(&state.pool, problem_id, req.locked).await? {
        return Err(AppError::not_found("题目不存在").into());
    }
    Ok(Json(OkActionResponse { ok: true }))
}

/// Distinguish an omitted `language_id` (no change) from an explicit JSON `null` (clear it).
fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    #[derive(serde::Deserialize)]
    struct Wrapper<T>(Option<T>);
    let Wrapper(inner) = Wrapper::<T>::deserialize(deserializer)?;
    Ok(Some(inner))
}

#[allow(clippy::too_many_arguments)]
async fn record_admin_solution_audit(
    state: &AppState,
    headers: &HeaderMap,
    admin: &UserRow,
    method: &str,
    route: &str,
    path: &str,
    action: &str,
    operation: &str,
    solution_id: i64,
    title: &str,
    details: serde_json::Value,
) {
    let event = AuditEvent::new(
        AuditCategory::Admin,
        action,
        operation,
        AuditOutcome::Success,
        AuditSeverity::Warning,
    )
    .with_actor(actor_from_user(admin))
    .with_target(AuditTarget::new("solution", solution_id.to_string()).with_label(title))
    .with_request(request_context(headers, method, path, route, 200, None))
    .with_details(details);
    state.audit.record(event).await;
}

async fn notify_solution_moderated(
    state: &AppState,
    out: &ModeratedSolutionOutcome,
    action: SolutionModerationAction,
    admin: &UserRow,
    reason: &str,
) {
    if out.author_id == admin.id {
        return;
    }

    // Notify on the state transition, not on every repeated click. This keeps duplicate
    // moderation clicks quiet while still notifying after a real hide -> restore -> re-approve
    // or unfeature -> feature transition.
    match action {
        SolutionModerationAction::Feature if out.was_featured => return,
        SolutionModerationAction::Approve if out.previous_status == CommentStatus::Published => {
            return;
        }
        SolutionModerationAction::Delete
            if out.previous_status == CommentStatus::DeletedByAdmin =>
        {
            return;
        }
        _ => {}
    }

    let link = format!(
        "/problems/{}?tab=solutions#solution-{}",
        out.problem_id, out.solution_id
    );
    match action {
        SolutionModerationAction::Feature => {
            notify_best_effort(
                &state.pool,
                CreateNotificationInput {
                    user_id: out.author_id,
                    kind: notification_kind::SOLUTION_FEATURED,
                    i18n_key: "notifications.events.solutionFeatured",
                    payload: json!({ "solutionTitle": out.title }),
                    actor_id: Some(admin.id),
                    actor_nickname: &admin.nickname,
                    actor_avatar_url: None,
                    link_path: Some(&link),
                    dedupe_key: None,
                },
            )
            .await;
        }
        SolutionModerationAction::Approve => {
            notify_best_effort(
                &state.pool,
                CreateNotificationInput {
                    user_id: out.author_id,
                    kind: notification_kind::CONTENT_MODERATED,
                    i18n_key: "notifications.events.solutionApproved",
                    payload: json!({ "solutionTitle": out.title }),
                    actor_id: None,
                    actor_nickname: "",
                    actor_avatar_url: None,
                    link_path: Some(&link),
                    dedupe_key: None,
                },
            )
            .await;
        }
        SolutionModerationAction::Delete => {
            notify_best_effort(
                &state.pool,
                CreateNotificationInput {
                    user_id: out.author_id,
                    kind: notification_kind::CONTENT_MODERATED,
                    i18n_key: "notifications.events.solutionDeleted",
                    payload: json!({ "solutionTitle": out.title, "reason": reason.trim() }),
                    actor_id: None,
                    actor_nickname: "",
                    actor_avatar_url: None,
                    link_path: Some("/profile/solutions"),
                    dedupe_key: None,
                },
            )
            .await;
        }
        _ => {}
    }
}

fn eligibility_error(reason: SolutionEligibilityReason) -> AppError {
    match reason {
        SolutionEligibilityReason::Disabled => {
            AppError::forbidden("solutions_disabled", "全站题解区当前已关闭")
        }
        SolutionEligibilityReason::Readonly => {
            AppError::forbidden("solutions_readonly", "全站题解区当前为只读模式")
        }
        SolutionEligibilityReason::ActiveContest => AppError::forbidden(
            "problem_in_active_contest",
            "该题目正在进行中的比赛内，暂不可发表题解",
        ),
        SolutionEligibilityReason::ProblemLocked => {
            AppError::forbidden("solutions_locked", "当前题目已锁定题解区")
        }
        SolutionEligibilityReason::Muted => {
            AppError::forbidden("comment_muted", "你的账号已被禁言，暂时无法发表题解")
        }
        SolutionEligibilityReason::EmailUnverified => AppError::forbidden(
            "email_verification_required",
            "请先在个人中心验证邮箱后再发表题解",
        ),
        SolutionEligibilityReason::InsufficientPoints => AppError::forbidden(
            "solution_points_required",
            "当前累计成长值尚未达到发表题解门槛",
        ),
        SolutionEligibilityReason::AcRequired => {
            AppError::forbidden("solution_ac_required", "请先通过（AC）本题后再发表题解")
        }
        SolutionEligibilityReason::LimitReached => {
            AppError::bad_request("solution_limit_reached", "你在本题发表的题解数量已达上限")
        }
        SolutionEligibilityReason::Ok => AppError::bad_request("validation_error", "无法发表题解"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_solution_request_distinguishes_null_and_missing_language() {
        let missing: UpdateSolutionRequest = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(missing.language_id, None);

        let cleared: UpdateSolutionRequest =
            serde_json::from_value(serde_json::json!({ "language_id": null })).unwrap();
        assert_eq!(cleared.language_id, Some(None));

        let set: UpdateSolutionRequest =
            serde_json::from_value(serde_json::json!({ "language_id": 3 })).unwrap();
        assert_eq!(set.language_id, Some(Some(3)));
    }
}
