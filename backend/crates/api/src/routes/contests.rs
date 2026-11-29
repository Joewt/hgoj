use crate::auth_extract::{
    load_session_context, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::submissions::SubmissionSummary;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::contests::{
    can_manage_contest, compute_scoreboard, create_contest, delete_contest, get_contest_by_id,
    get_contest_problem_by_label, list_contest_problems, list_contests, replace_contest_problems,
    update_contest, ContestProblemAssignment, ContestProblemRow, ContestRow, CreateContestInput,
    ScoreboardResponse, UpdateContestInput,
};
use hgoj_db::models::ProblemRow;
use hgoj_db::submissions::{list_submissions, ListSubmissionsFilter};
use hgoj_domain::{AppError, PaginatedResponse, ScoringRule};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct PageQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContestDetailResponse {
    pub contest: ContestRow,
    pub server_time: DateTime<Utc>,
    pub can_manage: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContestProblemDetailResponse {
    pub contest_id: i64,
    pub label: String,
    pub problem: ProblemRow,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateContestRequest {
    pub title: String,
    #[serde(default)]
    pub description_md: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    #[serde(default = "default_acm")]
    pub scoring_rule: ScoringRule,
    #[serde(default = "default_true")]
    pub is_public: bool,
    #[serde(default = "default_true")]
    pub is_visible: bool,
}

fn default_acm() -> ScoringRule {
    ScoringRule::Acm
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateContestRequest {
    pub title: Option<String>,
    pub description_md: Option<String>,
    pub start_at: Option<DateTime<Utc>>,
    pub end_at: Option<DateTime<Utc>>,
    pub scoring_rule: Option<ScoringRule>,
    pub is_public: Option<bool>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetContestProblemsRequest {
    pub problems: Vec<ContestProblemAssignment>,
}

#[utoipa::path(
    get,
    path = "/api/v1/contests",
    tag = "Contests",
    params(PageQuery),
    responses((status = 200, body = PaginatedResponse<ContestRow>))
)]
pub async fn list_public_contests(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<PaginatedResponse<ContestRow>>> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (items, total) = list_contests(&state.pool, false, None, page, page_size).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = ContestDetailResponse))
)]
pub async fn get_public_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ContestDetailResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx.user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);

    Ok(Json(ContestDetailResponse {
        contest,
        server_time: Utc::now(),
        can_manage,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/problems",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = [ContestProblemRow]))
)]
pub async fn get_contest_problems(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<ContestProblemRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx.user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    if !can_manage && Utc::now() < contest.start_at {
        return Err(AppError::forbidden("contest_not_started", "比赛尚未开始，暂不可查看题目").into());
    }

    let list = list_contest_problems(&state.pool, id).await?;
    Ok(Json(list))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/problems/{label}",
    tag = "Contests",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        ("label" = String, Path, description = "Problem label (e.g. A, B, C)")
    ),
    responses((status = 200, body = ContestProblemDetailResponse))
)]
pub async fn get_contest_problem_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, label)): Path<(i64, String)>,
) -> ApiResult<Json<ContestProblemDetailResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx.user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    if !can_manage && Utc::now() < contest.start_at {
        return Err(AppError::forbidden("contest_not_started", "比赛尚未开始，暂不可查看题目").into());
    }

    let (cp, problem) = get_contest_problem_by_label(&state.pool, id, &label)
        .await?
        .ok_or_else(|| AppError::not_found("赛题不存在"))?;

    Ok(Json(ContestProblemDetailResponse {
        contest_id: id,
        label: cp.label,
        problem,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/scoreboard",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = ScoreboardResponse))
)]
pub async fn get_contest_scoreboard(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ScoreboardResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx.user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    let board = compute_scoreboard(&state.pool, &contest).await?;
    Ok(Json(board))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/submissions",
    tag = "Contests",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        PageQuery
    ),
    responses((status = 200, body = PaginatedResponse<SubmissionSummary>))
)]
pub async fn get_contest_submissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<PaginatedResponse<SubmissionSummary>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx.user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let _contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    // Contest submissions are always shown inside the contest even if the underlying problem is hidden
    let (rows, total) = list_submissions(
        &state.pool,
        ListSubmissionsFilter {
            include_hidden_problems: true,
            viewer_user_id: viewer_id,
            user_id: None,
            username: None,
            problem_id: None,
            contest_id: Some(id),
            language_id: None,
            status: None,
            result: None,
            page,
            page_size,
        },
    )
    .await?;

    let items = rows
        .into_iter()
        .map(|r| SubmissionSummary {
            id: r.id,
            user_id: r.user_id,
            username: r.username,
            nickname: r.nickname,
            problem_id: r.problem_id,
            problem_title: r.problem_title,
            contest_id: r.contest_id,
            language_id: r.language_id,
            language_code: r.language_code,
            language_name: r.language_name,
            status: r.status,
            result: r.result,
            time_ms: r.time_ms,
            memory_kb: r.memory_kb,
            pass_rate: r.pass_rate,
            code_length: r.code_length,
            queued_at: r.queued_at,
            judged_at: r.judged_at,
        })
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
    path = "/api/v1/admin/contests",
    tag = "Admin",
    params(PageQuery),
    responses((status = 200, body = PaginatedResponse<ContestRow>))
)]
pub async fn admin_list_contests(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<PaginatedResponse<ContestRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    // Teacher sees ONLY contests they created; Admin sees all contests
    let owner_filter = if user.role.is_admin() {
        None
    } else {
        Some(user.id)
    };
    let (items, total) = list_contests(&state.pool, true, owner_filter, page, page_size).await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/contests",
    tag = "Admin",
    request_body = CreateContestRequest,
    responses((status = 201, body = ContestRow))
)]
pub async fn admin_create_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateContestRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if req.title.trim().is_empty() {
        return Err(AppError::validation("比赛标题不能为空", None).into());
    }
    if req.end_at <= req.start_at {
        return Err(AppError::validation("结束时间必须晚于开始时间", None).into());
    }

    let contest = create_contest(
        &state.pool,
        CreateContestInput {
            title: req.title.trim(),
            description_md: &req.description_md,
            start_at: req.start_at,
            end_at: req.end_at,
            scoring_rule: req.scoring_rule,
            is_public: req.is_public,
            is_visible: req.is_visible,
            created_by: user.id,
        },
    )
    .await?;

    let mut resp = (StatusCode::CREATED, Json(&contest)).into_response();
    resp.headers_mut().insert(
        header::LOCATION,
        format!("/api/v1/contests/{}", contest.id).parse().unwrap(),
    );
    Ok(resp)
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/contests/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    request_body = UpdateContestRequest,
    responses((status = 200, body = ContestRow))
)]
pub async fn admin_update_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateContestRequest>,
) -> ApiResult<Json<ContestRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "仅管理员或比赛创建者可编辑该比赛").into());
    }

    let start = req.start_at.unwrap_or(existing.start_at);
    let end = req.end_at.unwrap_or(existing.end_at);
    if end <= start {
        return Err(AppError::validation("结束时间必须晚于开始时间", None).into());
    }

    let updated = update_contest(
        &state.pool,
        id,
        UpdateContestInput {
            title: req.title.as_deref().map(str::trim),
            description_md: req.description_md.as_deref(),
            start_at: req.start_at,
            end_at: req.end_at,
            scoring_rule: req.scoring_rule,
            is_public: req.is_public,
            is_visible: req.is_visible,
        },
    )
    .await?
    .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/contests/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 204))
)]
pub async fn admin_delete_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "仅管理员或比赛创建者可删除该比赛").into());
    }

    delete_contest(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/contests/{id}/problems",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    request_body = SetContestProblemsRequest,
    responses((status = 200, body = [ContestProblemRow]))
)]
pub async fn admin_set_contest_problems(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<SetContestProblemsRequest>,
) -> ApiResult<Json<Vec<ContestProblemRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "仅管理员或比赛创建者可编排赛题").into());
    }

    for p in &req.problems {
        let lbl = p.label.trim();
        if lbl.is_empty() || lbl.len() > 3 {
            return Err(AppError::validation("赛题编号长度须为 1-3 个字符（如 A, B, C）", None).into());
        }
    }

    let updated = replace_contest_problems(&state.pool, id, &req.problems).await?;
    Ok(Json(updated))
}
