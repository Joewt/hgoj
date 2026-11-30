use crate::auth_extract::{
    ensure_session, load_session_context, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::submissions::SubmissionSummary;
use crate::security::{hash_password, verify_password};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::contests::{
    can_manage_contest, compute_scoreboard, create_contest, delete_contest, get_contest_by_id,
    get_contest_password_hash, get_contest_problem_by_label, list_contest_problems, list_contests,
    replace_contest_problems, update_contest, ContestProblemAssignment, ContestProblemRow,
    ContestRow, CreateContestInput, ScoreboardResponse, UpdateContestInput,
};
use hgoj_db::models::{ProblemRow, SessionRow, UserRow};
use hgoj_db::sessions::{grant_contest_access, session_has_contest_access};
use hgoj_db::submissions::{list_submissions, ListSubmissionsFilter};
use hgoj_domain::{AppError, PaginatedResponse, ScoringRule};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct PageQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListContestsQuery {
    /// Optional keyword: exact contest ID or case-insensitive title match.
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContestDetailResponse {
    pub contest: ContestRow,
    pub server_time: DateTime<Utc>,
    pub can_manage: bool,
    pub has_access: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContestProblemDetailResponse {
    pub contest_id: i64,
    pub label: String,
    pub problem: ProblemRow,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct JoinContestRequest {
    pub password: String,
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
    pub password: Option<String>,
    #[serde(default)]
    pub freeze_minutes: i32,
    #[serde(default)]
    pub hide_other_submissions: bool,
    pub allowed_language_ids: Option<Vec<i16>>,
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
    /// Provide non-empty string to set/change password, empty string "" to clear password
    pub password: Option<String>,
    pub freeze_minutes: Option<i32>,
    pub hide_other_submissions: Option<bool>,
    pub allowed_language_ids: Option<Option<Vec<i16>>>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetContestProblemsRequest {
    pub problems: Vec<ContestProblemAssignment>,
}

pub fn user_has_contest_access(
    contest: &ContestRow,
    user: Option<&UserRow>,
    session: Option<&SessionRow>,
) -> bool {
    if contest.is_public && !contest.has_password {
        return true;
    }
    if let Some(u) = user {
        if can_manage_contest(contest, u) {
            return true;
        }
    }
    if let Some(s) = session {
        if session_has_contest_access(s, contest.id) {
            return true;
        }
    }
    false
}

#[utoipa::path(
    get,
    path = "/api/v1/contests",
    tag = "Contests",
    params(ListContestsQuery),
    responses((status = 200, body = PaginatedResponse<ContestRow>))
)]
pub async fn list_public_contests(
    State(state): State<AppState>,
    Query(query): Query<ListContestsQuery>,
) -> ApiResult<Json<PaginatedResponse<ContestRow>>> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let q = query.q.as_deref().filter(|s| !s.trim().is_empty());
    let (items, total) = list_contests(&state.pool, false, None, q, page, page_size).await?;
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
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    let has_access = user_has_contest_access(&contest, ctx.user.as_ref(), ctx.session.as_ref());

    Ok(Json(ContestDetailResponse {
        contest,
        server_time: Utc::now(),
        can_manage,
        has_access,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/contests/{id}/join",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    request_body = JoinContestRequest,
    responses((status = 204))
)]
pub async fn join_private_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<JoinContestRequest>,
) -> ApiResult<StatusCode> {
    let (session, user, _) = ensure_session(&state, &headers).await?;
    verify_csrf(&headers, &session)?;

    let is_admin = user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);
    let contest = get_contest_by_id(&state.pool, id, is_admin, user.as_ref().map(|u| u.id))
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    if !contest.has_password {
        grant_contest_access(&state.pool, &session.id, id).await?;
        return Ok(StatusCode::NO_CONTENT);
    }

    let hash = get_contest_password_hash(&state.pool, id)
        .await?
        .unwrap_or_default();
    if !verify_password(req.password.trim(), &hash) {
        return Err(AppError::forbidden("forbidden", "比赛密码错误").into());
    }

    grant_contest_access(&state.pool, &session.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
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
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    if !user_has_contest_access(&contest, ctx.user.as_ref(), ctx.session.as_ref()) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    if !can_manage && Utc::now() < contest.start_at {
        return Err(
            AppError::forbidden("contest_not_started", "比赛尚未开始，暂不可查看题目").into(),
        );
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
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    if !user_has_contest_access(&contest, ctx.user.as_ref(), ctx.session.as_ref()) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    if !can_manage && Utc::now() < contest.start_at {
        return Err(
            AppError::forbidden("contest_not_started", "比赛尚未开始，暂不可查看题目").into(),
        );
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
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    if !user_has_contest_access(&contest, ctx.user.as_ref(), ctx.session.as_ref()) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    let board = compute_scoreboard(&state.pool, &contest, can_manage).await?;
    Ok(Json(board))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/scoreboard/export",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, description = "UTF-8 BOM CSV export of contest scoreboard"))
)]
pub async fn export_contest_scoreboard_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    if !user_has_contest_access(&contest, ctx.user.as_ref(), ctx.session.as_ref()) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    let board = compute_scoreboard(&state.pool, &contest, can_manage).await?;

    // UTF-8 BOM for seamless Microsoft Excel compatibility
    let mut csv = String::from("\u{FEFF}");
    let metric_header = if board.scoring_rule == ScoringRule::Acm {
        "Solved,Penalty(min)"
    } else {
        "Solved,TotalScore"
    };
    csv.push_str(&format!("Rank,Username,Nickname,School,{}", metric_header));
    for p in &board.problems {
        csv.push(',');
        csv.push_str(&p.label);
    }
    csv.push('\n');

    for row in &board.rows {
        let metric = if board.scoring_rule == ScoringRule::Acm {
            format!("{},{}", row.solved_count, row.penalty_min)
        } else {
            format!("{},{:.1}", row.solved_count, row.total_score)
        };
        csv.push_str(&format!(
            "{},{},{},{},{}",
            row.rank,
            csv_escape(&row.username),
            csv_escape(&row.nickname),
            csv_escape(row.school.as_deref().unwrap_or("")),
            metric
        ));
        for cell in &row.problems {
            csv.push(',');
            let val = if board.scoring_rule == ScoringRule::Acm {
                if cell.solved {
                    if cell.wrong_attempts > 0 {
                        format!(
                            "+{} ({}m)",
                            cell.wrong_attempts,
                            cell.ac_time_min.unwrap_or(0)
                        )
                    } else {
                        format!("+ ({}m)", cell.ac_time_min.unwrap_or(0))
                    }
                } else if cell.wrong_attempts > 0 {
                    format!("-{}", cell.wrong_attempts)
                } else {
                    String::new()
                }
            } else {
                cell.score.map(|s| format!("{:.1}", s)).unwrap_or_default()
            };
            csv.push_str(&csv_escape(&val));
        }
        csv.push('\n');
    }

    let mut resp = (StatusCode::OK, csv).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"contest_{}_scoreboard.csv\"", id)
            .parse()
            .unwrap(),
    );
    Ok(resp)
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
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
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);

    let contest = get_contest_by_id(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    if !user_has_contest_access(&contest, ctx.user.as_ref(), ctx.session.as_ref()) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }

    let can_manage = ctx
        .user
        .as_ref()
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);

    // Exam mode: hide other contestants' submissions unless viewer is admin/contest creator
    let user_filter = if contest.hide_other_submissions && !can_manage {
        match viewer_id {
            Some(uid) => Some(uid),
            None => {
                return Ok(Json(PaginatedResponse {
                    items: vec![],
                    total: 0,
                    page: 1,
                    page_size: 20,
                }));
            }
        }
    } else {
        None
    };

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    let (rows, total) = list_submissions(
        &state.pool,
        ListSubmissionsFilter {
            include_hidden_problems: true,
            viewer_user_id: viewer_id,
            user_id: user_filter,
            username: None,
            problem_id: None,
            contest_id: Some(id),
            language_id: None,
            status: None,
            result: None,
            query: None,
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
    params(ListContestsQuery),
    responses((status = 200, body = PaginatedResponse<ContestRow>))
)]
pub async fn admin_list_contests(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListContestsQuery>,
) -> ApiResult<Json<PaginatedResponse<ContestRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let q = query.q.as_deref().filter(|s| !s.trim().is_empty());

    let owner_filter = if user.role.is_admin() {
        None
    } else {
        Some(user.id)
    };
    let (items, total) = list_contests(&state.pool, true, owner_filter, q, page, page_size).await?;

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
    if req.freeze_minutes < 0 {
        return Err(AppError::validation("封榜分钟数不能为负", None).into());
    }

    let pwd_hash = match req.password.as_deref().map(str::trim) {
        Some(p) if !p.is_empty() => Some(hash_password(p)?),
        _ => None,
    };
    let is_public = if pwd_hash.is_some() {
        false
    } else {
        req.is_public
    };
    let allowed = req
        .allowed_language_ids
        .as_ref()
        .filter(|v| !v.is_empty())
        .map(|v| v.as_slice());

    let contest = create_contest(
        &state.pool,
        CreateContestInput {
            title: req.title.trim(),
            description_md: &req.description_md,
            start_at: req.start_at,
            end_at: req.end_at,
            scoring_rule: req.scoring_rule,
            is_public,
            password_hash: pwd_hash.as_deref(),
            freeze_minutes: req.freeze_minutes,
            hide_other_submissions: req.hide_other_submissions,
            allowed_language_ids: allowed,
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

    let pwd_update = match req.password.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(p) => Some(Some(hash_password(p)?)),
    };
    let pwd_ref = pwd_update.as_ref().map(|opt| opt.as_deref());
    let langs_ref = req
        .allowed_language_ids
        .as_ref()
        .map(|opt| opt.as_deref().filter(|s| !s.is_empty()));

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
            password_hash: pwd_ref,
            freeze_minutes: req.freeze_minutes,
            hide_other_submissions: req.hide_other_submissions,
            allowed_language_ids: langs_ref,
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
            return Err(
                AppError::validation("赛题编号长度须为 1-3 个字符（如 A, B, C）", None).into(),
            );
        }
    }

    let updated = replace_contest_problems(&state.pool, id, &req.problems).await?;
    Ok(Json(updated))
}
