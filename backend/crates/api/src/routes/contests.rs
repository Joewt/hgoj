use crate::auth_extract::{
    ensure_session, load_session_context, require_admin, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::submissions::{to_submission_summary, SubmissionSummary};
use crate::security::{hash_password, verify_password};
use crate::state::AppState;
use crate::storage::service::{cascade_content_delete_tx, sync_content_references_with_owner_tx};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::contests::{
    apply_scoreboard_filters, can_manage_contest, compute_scoreboard, create_contest_tx,
    delete_contest_participant, delete_contest_tx, get_contest_by_id, get_contest_password_hash,
    get_contest_problem_by_label, list_contest_participants, list_contest_problems, list_contests,
    replace_contest_problems, set_contest_unfrozen_at, update_contest_tx,
    upsert_contest_participant, ContestParticipantRow, ContestProblemAssignment, ContestProblemRow,
    ContestRow, CreateContestInput, ScoreboardResponse, UpdateContestInput,
};
use hgoj_db::models::{ProblemRow, SessionRow, UserRow};
use hgoj_db::ranklist::{recalculate_all_rated_contests, CalculateRatingResponse};
use hgoj_db::sessions::{grant_contest_access, session_has_contest_access};
use hgoj_db::submissions::{list_submissions, ListSubmissionsFilter};
use hgoj_db::users::find_by_id as find_user_by_id;
use hgoj_domain::{
    is_valid_hex_color, AppError, AssetScope, ContestRuleConfig, MedalKind, PaginatedResponse,
    ScoringRule, TimePrecision,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

const SCOREBOARD_CACHE_TTL_SECS: u64 = 3;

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

#[derive(Debug, Deserialize, IntoParams)]
pub struct ScoreboardQuery {
    /// Filter by username, nickname, or school.
    pub q: Option<String>,
    /// Filter by exact school name (case-insensitive).
    pub school: Option<String>,
    /// Hide starred / unofficial contestants.
    pub official_only: Option<bool>,
    /// Manager-only perspective switch: "live" (default for managers) or "frozen" (preview public frozen view).
    pub view: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ContestSubmissionsQuery {
    pub user_id: Option<i64>,
    pub problem_id: Option<i64>,
    pub virtual_round_id: Option<i64>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContestDetailResponse {
    pub contest: ContestRow,
    pub server_time: DateTime<Utc>,
    pub can_manage: bool,
    pub has_access: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub virtual_round: Option<hgoj_db::virtual_contests::VirtualRoundRow>,
}

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
pub struct ContestDetailQuery {
    pub virtual_round_id: Option<i64>,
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
    pub rule_config: Option<ContestRuleConfig>,
    #[serde(default = "default_true")]
    pub is_public: bool,
    pub password: Option<String>,
    #[serde(default)]
    pub freeze_minutes: i32,
    #[serde(default)]
    pub is_rated: bool,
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
    pub rule_config: Option<ContestRuleConfig>,
    pub is_public: Option<bool>,
    /// Provide non-empty string to set/change password, empty string "" to clear password
    pub password: Option<String>,
    pub freeze_minutes: Option<i32>,
    pub is_rated: Option<bool>,
    pub hide_other_submissions: Option<bool>,
    pub allowed_language_ids: Option<Option<Vec<i16>>>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetContestProblemsRequest {
    pub problems: Vec<ContestProblemAssignment>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpsertContestParticipantRequest {
    #[serde(default)]
    pub is_starred: bool,
    #[serde(default)]
    pub is_disqualified: bool,
    #[serde(default)]
    pub remark: String,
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

async fn load_cached_scoreboard(
    state: &AppState,
    contest: &ContestRow,
    viewer_is_manager: bool,
    preview_frozen: bool,
) -> Result<ScoreboardResponse, sqlx::Error> {
    let bucket = if !viewer_is_manager {
        "pub"
    } else if preview_frozen {
        "mgr_frozen"
    } else {
        "mgr_live"
    };
    let cache_key = format!("hgoj:scoreboard:{}:{}", contest.id, bucket);
    if let Some(Some(cached)) = state.redis.get_kv(&cache_key).await {
        if let Ok(mut board) = serde_json::from_str::<ScoreboardResponse>(&cached) {
            board.server_time = Utc::now();
            return Ok(board);
        }
    }
    let board = compute_scoreboard(&state.pool, contest, viewer_is_manager, preview_frozen).await?;
    if let Ok(json) = serde_json::to_string(&board) {
        state
            .redis
            .set_kv_ex(&cache_key, &json, SCOREBOARD_CACHE_TTL_SECS)
            .await;
    }
    Ok(board)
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
    params(("id" = i64, Path, description = "Contest ID"), ContestDetailQuery),
    responses((status = 200, body = ContestDetailResponse))
)]
pub async fn get_public_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<ContestDetailQuery>,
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

    let virtual_round = match query.virtual_round_id {
        Some(round_id) => {
            let round =
                hgoj_db::virtual_contests::get_virtual_round(&state.pool, round_id, viewer_id)
                    .await?
                    .filter(|r| r.contest_id == id)
                    .ok_or_else(|| AppError::not_found("虚拟赛场次不存在"))?;
            Some(round)
        }
        None => None,
    };

    Ok(Json(ContestDetailResponse {
        contest,
        server_time: Utc::now(),
        can_manage,
        has_access,
        virtual_round,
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

    let (cp, mut problem) = get_contest_problem_by_label(&state.pool, id, &label)
        .await?
        .ok_or_else(|| AppError::not_found("赛题不存在"))?;
    if let Some(user) = ctx.user.as_ref() {
        if !can_manage
            && hgoj_db::virtual_contests::user_active_virtual_round_for_contest(
                &state.pool,
                user.id,
                id,
            )
            .await?
        {
            problem.solutions_locked = true;
        }
    }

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
    params(("id" = i64, Path, description = "Contest ID"), ScoreboardQuery),
    responses((status = 200, body = ScoreboardResponse))
)]
pub async fn get_contest_scoreboard(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<ScoreboardQuery>,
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
    let preview_frozen = can_manage
        && query
            .view
            .as_deref()
            .map(|v| v.eq_ignore_ascii_case("frozen"))
            .unwrap_or(false);

    let full_board = load_cached_scoreboard(&state, &contest, can_manage, preview_frozen).await?;
    let filtered = apply_scoreboard_filters(
        full_board,
        viewer_id,
        query.q.as_deref(),
        query.school.as_deref(),
        query.official_only.unwrap_or(false),
    );
    Ok(Json(filtered))
}

fn format_hms(total_sec: i64) -> String {
    let s = total_sec.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    format!("{:02}:{:02}:{:02}", h, m, sec)
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/scoreboard/export",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID"), ScoreboardQuery),
    responses((status = 200, description = "UTF-8 BOM CSV export of contest scoreboard"))
)]
pub async fn export_contest_scoreboard_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<ScoreboardQuery>,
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
    let preview_frozen = can_manage
        && query
            .view
            .as_deref()
            .map(|v| v.eq_ignore_ascii_case("frozen"))
            .unwrap_or(false);

    let full_board = load_cached_scoreboard(&state, &contest, can_manage, preview_frozen).await?;
    let board = apply_scoreboard_filters(
        full_board,
        viewer_id,
        query.q.as_deref(),
        query.school.as_deref(),
        query.official_only.unwrap_or(false),
    );

    let use_seconds = board.rule_config.time_precision == TimePrecision::Second;

    // UTF-8 BOM for seamless Microsoft Excel compatibility
    let mut csv = String::from("\u{FEFF}");
    let metric_header = match board.scoring_rule {
        ScoringRule::Acm => {
            if use_seconds {
                "Solved,Penalty"
            } else {
                "Solved,Penalty(min)"
            }
        }
        ScoringRule::Leetcode => "Score,FinishTime",
        ScoringRule::Oi => "Solved,TotalScore",
    };
    csv.push_str(&format!(
        "Rank,Medal,Status,Username,Nickname,School,{}",
        metric_header
    ));
    for p in &board.problems {
        csv.push(',');
        csv.push_str(&csv_escape(&p.label));
    }
    csv.push('\n');

    for row in &board.rows {
        let rank_str = if row.is_disqualified {
            "DQ".to_string()
        } else if row.is_starred {
            "*".to_string()
        } else {
            row.rank.to_string()
        };
        let medal_str = match row.medal {
            Some(MedalKind::Gold) => "Gold",
            Some(MedalKind::Silver) => "Silver",
            Some(MedalKind::Bronze) => "Bronze",
            None => "",
        };
        let status_str = if row.is_disqualified {
            "Disqualified"
        } else if row.is_starred {
            "Starred"
        } else {
            "Official"
        };
        let metric = match board.scoring_rule {
            ScoringRule::Acm => {
                if use_seconds {
                    format!("{},{}", row.solved_count, format_hms(row.penalty_sec))
                } else {
                    format!("{},{}", row.solved_count, row.penalty_min)
                }
            }
            ScoringRule::Leetcode => {
                format!("{:.1},{}", row.total_score, format_hms(row.penalty_sec))
            }
            ScoringRule::Oi => format!("{},{:.1}", row.solved_count, row.total_score),
        };
        csv.push_str(&format!(
            "{},{},{},{},{},{},{}",
            rank_str,
            medal_str,
            status_str,
            csv_escape(&row.username),
            csv_escape(&row.nickname),
            csv_escape(row.school.as_deref().unwrap_or("")),
            metric
        ));
        for cell in &row.problems {
            csv.push(',');
            let val = match board.scoring_rule {
                ScoringRule::Acm | ScoringRule::Leetcode => {
                    if cell.solved {
                        let t_str = if use_seconds {
                            format_hms(cell.ac_time_sec.unwrap_or(0))
                        } else {
                            format!("{}m", cell.ac_time_min.unwrap_or(0))
                        };
                        if cell.wrong_attempts > 0 {
                            format!("+{} ({})", cell.wrong_attempts, t_str)
                        } else {
                            format!("+ ({})", t_str)
                        }
                    } else if cell.pending_attempts > 0 {
                        if cell.wrong_attempts > 0 {
                            format!("-{} + {}?", cell.wrong_attempts, cell.pending_attempts)
                        } else {
                            format!("{}?", cell.pending_attempts)
                        }
                    } else if cell.wrong_attempts > 0 {
                        format!("-{}", cell.wrong_attempts)
                    } else {
                        String::new()
                    }
                }
                ScoringRule::Oi => {
                    if cell.pending_attempts > 0 && cell.score.is_none() {
                        format!("{}?", cell.pending_attempts)
                    } else {
                        cell.score.map(|s| format!("{:.1}", s)).unwrap_or_default()
                    }
                }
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
        ContestSubmissionsQuery
    ),
    responses((status = 200, body = PaginatedResponse<SubmissionSummary>))
)]
pub async fn get_contest_submissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<ContestSubmissionsQuery>,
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
            Some(uid) => {
                if let Some(req_uid) = query.user_id {
                    if req_uid != uid {
                        return Ok(Json(PaginatedResponse {
                            items: vec![],
                            total: 0,
                            page: 1,
                            page_size: 20,
                        }));
                    }
                }
                Some(uid)
            }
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
        query.user_id
    };

    let mut virtual_round_id = None;
    let mut user_filter = user_filter;
    if let Some(req_rid) = query.virtual_round_id {
        let round = hgoj_db::virtual_contests::get_virtual_round(&state.pool, req_rid, viewer_id)
            .await?
            .filter(|r| r.contest_id == id)
            .ok_or_else(|| AppError::not_found("虚拟赛场次不存在"))?;
        virtual_round_id = Some(round.id);
        let round_running = Utc::now() <= round.end_at;
        if round_running && !can_manage && !round.is_member {
            return Ok(Json(PaginatedResponse {
                items: vec![],
                total: 0,
                page: 1,
                page_size: 20,
            }));
        }
        if round_running && !can_manage {
            match viewer_id {
                Some(uid) => {
                    if let Some(req_uid) = query.user_id {
                        if req_uid != uid {
                            return Ok(Json(PaginatedResponse {
                                items: vec![],
                                total: 0,
                                page: 1,
                                page_size: 20,
                            }));
                        }
                    }
                    user_filter = Some(uid);
                }
                None => {
                    return Ok(Json(PaginatedResponse {
                        items: vec![],
                        total: 0,
                        page: 1,
                        page_size: 20,
                    }));
                }
            }
        }
    } else if let Some(uid) = viewer_id {
        if !can_manage {
            if let Some(round) =
                hgoj_db::virtual_contests::active_virtual_round_for_user(&state.pool, id, uid)
                    .await?
            {
                virtual_round_id = Some(round.id);
                user_filter = Some(uid);
            }
        }
    }

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    let (rows, total) = list_submissions(
        &state.pool,
        ListSubmissionsFilter {
            include_hidden_problems: true,
            viewer_user_id: viewer_id,
            user_id: user_filter,
            username: None,
            problem_id: query.problem_id,
            contest_id: Some(id),
            language_id: None,
            status: None,
            result: None,
            query: None,
            virtual_round_id,
            page,
            page_size,
        },
    )
    .await?;

    let now = Utc::now();
    let viewer = ctx.user.as_ref();
    let items = rows
        .into_iter()
        .map(|r| to_submission_summary(r, viewer, now))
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
    if req.is_rated && !user.role.is_admin() {
        return Err(AppError::forbidden("forbidden", "仅系统管理员可开启 Rated 全站积分赛").into());
    }

    let mut rule_config = req
        .rule_config
        .unwrap_or_else(|| ContestRuleConfig::defaults_for(req.scoring_rule));
    rule_config.validate()?;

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

    let fields = [("description_md", req.description_md.as_str())];
    let mut tx = state.pool.begin().await?;
    let contest_id = create_contest_tx(
        &mut tx,
        CreateContestInput {
            title: req.title.trim(),
            description_md: &req.description_md,
            start_at: req.start_at,
            end_at: req.end_at,
            scoring_rule: req.scoring_rule,
            rule_config: &rule_config,
            is_public,
            password_hash: pwd_hash.as_deref(),
            freeze_minutes: req.freeze_minutes,
            is_rated: req.is_rated,
            hide_other_submissions: req.hide_other_submissions,
            allowed_language_ids: allowed,
            is_visible: req.is_visible,
            created_by: user.id,
        },
    )
    .await?;
    let contest_is_public = req.is_visible && is_public && pwd_hash.is_none();
    let unbound_owner = if user.role.is_admin() {
        None
    } else {
        Some(user.id)
    };
    sync_content_references_with_owner_tx(
        &mut tx,
        "contest",
        contest_id,
        AssetScope::Contest,
        contest_is_public,
        true,
        unbound_owner,
        &fields,
    )
    .await?;
    tx.commit().await?;
    let contest = get_contest_by_id(&state.pool, contest_id, true, Some(user.id))
        .await?
        .ok_or_else(|| AppError::Internal("created contest missing".to_string()))?;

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

    if let Some(is_rated) = req.is_rated {
        if is_rated != existing.is_rated && !user.role.is_admin() {
            return Err(
                AppError::forbidden("forbidden", "仅系统管理员可修改 Rated 计分开关").into(),
            );
        }
    }

    let start = req.start_at.unwrap_or(existing.start_at);
    let end = req.end_at.unwrap_or(existing.end_at);
    if end <= start {
        return Err(AppError::validation("结束时间必须晚于开始时间", None).into());
    }
    if let Some(fm) = req.freeze_minutes {
        if fm < 0 {
            return Err(AppError::validation("封榜分钟数不能为负", None).into());
        }
    }

    let mut validated_rule_cfg = req.rule_config;
    if let Some(ref mut cfg) = validated_rule_cfg {
        cfg.validate()?;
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

    let next_visible = req.is_visible.unwrap_or(existing.is_visible);
    let next_public = req.is_public.unwrap_or(existing.is_public);
    let next_has_password = match &pwd_update {
        None => existing.has_password,
        Some(None) => false,
        Some(Some(_)) => true,
    };
    let contest_is_public = next_visible && next_public && !next_has_password;
    let next_description = req
        .description_md
        .clone()
        .unwrap_or_else(|| existing.description_md.clone());
    let fields = [("description_md", next_description.as_str())];
    let mut tx = state.pool.begin().await?;
    update_contest_tx(
        &mut tx,
        id,
        UpdateContestInput {
            title: req.title.as_deref().map(str::trim),
            description_md: req.description_md.as_deref(),
            start_at: req.start_at,
            end_at: req.end_at,
            scoring_rule: req.scoring_rule,
            rule_config: validated_rule_cfg.as_ref(),
            is_public: req.is_public,
            password_hash: pwd_ref,
            freeze_minutes: req.freeze_minutes,
            is_rated: req.is_rated,
            hide_other_submissions: req.hide_other_submissions,
            allowed_language_ids: langs_ref,
            is_visible: req.is_visible,
        },
    )
    .await?
    .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    let unbound_owner = if user.role.is_admin() {
        None
    } else {
        Some(user.id)
    };
    sync_content_references_with_owner_tx(
        &mut tx,
        "contest",
        id,
        AssetScope::Contest,
        contest_is_public,
        true,
        unbound_owner,
        &fields,
    )
    .await?;
    tx.commit().await?;
    let updated = get_contest_by_id(&state.pool, id, true, Some(user.id))
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    state.redis.invalidate_scoreboard(id).await;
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

    let mut tx = state.pool.begin().await?;
    cascade_content_delete_tx(&mut tx, "contest", id, user.id).await?;
    delete_contest_tx(&mut tx, id).await?;
    tx.commit().await?;
    state.redis.invalidate_scoreboard(id).await;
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
        if !(0..=10000).contains(&p.score) {
            return Err(AppError::validation("赛题分值须在 0 到 10000 之间", None).into());
        }
        if let Some(color) = p
            .balloon_color
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !is_valid_hex_color(color) {
                return Err(AppError::validation("气球颜色须为 #RRGGBB 十六进制格式", None).into());
            }
        }
    }

    let updated = replace_contest_problems(&state.pool, id, &req.problems).await?;
    state.redis.invalidate_scoreboard(id).await;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/contests/{id}/unfreeze",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = ContestRow))
)]
pub async fn admin_unfreeze_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ContestRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "仅管理员或比赛创建者可解榜").into());
    }

    let updated = set_contest_unfrozen_at(&state.pool, id, Some(Utc::now()))
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    state.redis.invalidate_scoreboard(id).await;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/contests/{id}/refreeze",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = ContestRow))
)]
pub async fn admin_refreeze_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ContestRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "仅管理员或比赛创建者可恢复封榜").into());
    }

    let updated = set_contest_unfrozen_at(&state.pool, id, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    state.redis.invalidate_scoreboard(id).await;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/contests/{id}/calculate-rating",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = CalculateRatingResponse))
)]
pub async fn admin_calculate_contest_rating(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<CalculateRatingResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let result = recalculate_all_rated_contests(&state.pool, id).await?;
    state.redis.invalidate_scoreboard(id).await;
    state.redis.invalidate_ranklists().await;
    Ok(Json(result))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/contests/{id}/participants",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = [ContestParticipantRow]))
)]
pub async fn admin_list_contest_participants(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<ContestParticipantRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "无权查看该比赛参赛者标记").into());
    }

    let items = list_contest_participants(&state.pool, id).await?;
    Ok(Json(items))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/contests/{id}/participants/{user_id}",
    tag = "Admin",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        ("user_id" = i64, Path, description = "User ID")
    ),
    request_body = UpsertContestParticipantRequest,
    responses((status = 200, body = ContestParticipantRow))
)]
pub async fn admin_upsert_contest_participant(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, user_id)): Path<(i64, i64)>,
    Json(req): Json<UpsertContestParticipantRequest>,
) -> ApiResult<Json<ContestParticipantRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(AppError::forbidden("forbidden", "仅管理员或比赛创建者可标记参赛者").into());
    }
    if find_user_by_id(&state.pool, user_id).await?.is_none() {
        return Err(AppError::not_found("目标用户不存在").into());
    }
    if req.remark.chars().count() > 200 {
        return Err(AppError::validation("备注不能超过 200 字符", None).into());
    }

    let row = upsert_contest_participant(
        &state.pool,
        id,
        user_id,
        req.is_starred,
        req.is_disqualified,
        &req.remark,
        user.id,
    )
    .await?;
    state.redis.invalidate_scoreboard(id).await;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/contests/{id}/participants/{user_id}",
    tag = "Admin",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        ("user_id" = i64, Path, description = "User ID")
    ),
    responses((status = 204))
)]
pub async fn admin_delete_contest_participant(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, user_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let existing = get_contest_by_id(&state.pool, id, true, None)
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !can_manage_contest(&existing, user) {
        return Err(
            AppError::forbidden("forbidden", "仅管理员或比赛创建者可移除参赛者标记").into(),
        );
    }

    delete_contest_participant(&state.pool, id, user_id).await?;
    state.redis.invalidate_scoreboard(id).await;
    Ok(StatusCode::NO_CONTENT)
}
