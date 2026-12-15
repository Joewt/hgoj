use crate::auth_extract::load_session_context;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::models::{
    ProblemBankRow, ProblemRow, ProblemStatsResponse, ProblemSummaryRow, TagRow,
};
use hgoj_db::problem_lists::get_problem_list_summary;
use hgoj_db::problems::{
    get_problem_by_id_for_viewer, get_user_problem_stats, list_problems, pick_random_problem,
    ProblemListFilter,
};
use hgoj_db::taxonomy::{list_problem_banks, list_tags};
use hgoj_domain::{parse_difficulty_token, AppError, PaginatedResponse, ProblemListVisibility};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListProblemsQuery {
    pub q: Option<String>,
    /// Problem bank slug (e.g. "main", "intro", "contest").
    pub bank: Option<String>,
    /// Comma-separated difficulty codes or values (e.g. "intro,easy" or "100,200").
    pub difficulty: Option<String>,
    /// Comma-separated tag slugs (e.g. "dp,knapsack").
    pub tags: Option<String>,
    /// Multi-tag match mode: "and" (default) or "or".
    pub tag_mode: Option<String>,
    /// Viewer solve status filter: "todo", "attempted", or "solved".
    pub status: Option<String>,
    /// Filter problems belonging to a specific problem list ID.
    pub list_id: Option<i64>,
    /// When true, only return problems in the viewer's default favorites list.
    pub favorite_only: Option<bool>,
    /// Sort column: "id" (default), "difficulty", "ac_rate", "submissions", "accepted".
    pub sort: Option<String>,
    /// Sort direction: "asc" (default) or "desc".
    pub order: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct RandomProblemQuery {
    pub q: Option<String>,
    pub bank: Option<String>,
    pub difficulty: Option<String>,
    pub tags: Option<String>,
    pub tag_mode: Option<String>,
    pub status: Option<String>,
    pub list_id: Option<i64>,
    pub favorite_only: Option<bool>,
    /// Exclude problems already solved by the current user (default true).
    pub exclude_solved: Option<bool>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct BankScopeQuery {
    pub bank: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RandomProblemResponse {
    pub problem_id: i64,
}

pub fn parse_difficulties(raw: Option<&str>) -> Vec<i16> {
    let mut out = Vec::new();
    if let Some(s) = raw {
        for part in s.split(',') {
            if let Some(d) = parse_difficulty_token(part) {
                if !out.contains(&d) {
                    out.push(d);
                }
            }
        }
    }
    out
}

pub fn parse_slug_list(raw: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(s) = raw {
        for part in s.split(',') {
            let slug = part.trim().to_ascii_lowercase();
            if !slug.is_empty() && !out.contains(&slug) {
                out.push(slug);
            }
        }
    }
    out
}

pub fn normalize_status_filter(raw: Option<&str>) -> Option<&'static str> {
    match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("todo") | Some("none") => Some("todo"),
        Some("attempted") => Some("attempted"),
        Some("solved") => Some("solved"),
        _ => None,
    }
}

pub fn normalize_sort(raw: Option<&str>) -> &'static str {
    match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("difficulty") => "difficulty",
        Some("ac_rate") => "ac_rate",
        Some("submissions") => "submissions",
        Some("accepted") => "accepted",
        _ => "id",
    }
}

async fn check_list_readable(
    state: &AppState,
    list_id: i64,
    viewer_id: Option<i64>,
    is_admin: bool,
) -> Result<(), AppError> {
    let list = get_problem_list_summary(&state.pool, list_id, viewer_id, is_admin)
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;
    if list.visibility == ProblemListVisibility::Private && !is_admin && list.owner_id != viewer_id
    {
        return Err(AppError::forbidden("forbidden", "无权访问该私有题单"));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/problems",
    tag = "Problems",
    params(ListProblemsQuery),
    responses((status = 200, body = PaginatedResponse<ProblemSummaryRow>))
)]
pub async fn list_public_problems(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListProblemsQuery>,
) -> ApiResult<Json<PaginatedResponse<ProblemSummaryRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);

    if let Some(lid) = query.list_id {
        check_list_readable(&state, lid, viewer_id, is_admin).await?;
    }

    let filter = ProblemListFilter {
        include_hidden: false,
        query: query.q.as_deref().filter(|s| !s.trim().is_empty()),
        bank_slug: query
            .bank
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
        difficulties: parse_difficulties(query.difficulty.as_deref()),
        tag_slugs: parse_slug_list(query.tags.as_deref()),
        tag_mode_or: query
            .tag_mode
            .as_deref()
            .map(|m| m.eq_ignore_ascii_case("or"))
            .unwrap_or(false),
        status: normalize_status_filter(query.status.as_deref()),
        list_id: query.list_id,
        favorite_only: query.favorite_only.unwrap_or(false),
        sort: normalize_sort(query.sort.as_deref()),
        order_desc: query
            .order
            .as_deref()
            .map(|o| o.eq_ignore_ascii_case("desc"))
            .unwrap_or(false),
        created_by: None,
        viewer_user_id: viewer_id,
        page,
        page_size,
    };

    let (items, total) = list_problems(&state.pool, &filter).await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/problems/random",
    tag = "Problems",
    params(RandomProblemQuery),
    responses((status = 200, body = RandomProblemResponse))
)]
pub async fn pick_random_public_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RandomProblemQuery>,
) -> ApiResult<Json<RandomProblemResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);

    if let Some(lid) = query.list_id {
        check_list_readable(&state, lid, viewer_id, is_admin).await?;
    }

    let filter = ProblemListFilter {
        include_hidden: false,
        query: query.q.as_deref().filter(|s| !s.trim().is_empty()),
        bank_slug: query
            .bank
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
        difficulties: parse_difficulties(query.difficulty.as_deref()),
        tag_slugs: parse_slug_list(query.tags.as_deref()),
        tag_mode_or: query
            .tag_mode
            .as_deref()
            .map(|m| m.eq_ignore_ascii_case("or"))
            .unwrap_or(false),
        status: normalize_status_filter(query.status.as_deref()),
        list_id: query.list_id,
        favorite_only: query.favorite_only.unwrap_or(false),
        sort: "id",
        order_desc: false,
        created_by: None,
        viewer_user_id: viewer_id,
        page: 1,
        page_size: 1,
    };

    let exclude_solved = query.exclude_solved.unwrap_or(true);
    let pid = pick_random_problem(&state.pool, &filter, exclude_solved)
        .await?
        .ok_or_else(|| AppError::not_found("当前筛选条件下没有符合条件的题目"))?;

    Ok(Json(RandomProblemResponse { problem_id: pid }))
}

#[utoipa::path(
    get,
    path = "/api/v1/problems/stats",
    tag = "Problems",
    params(BankScopeQuery),
    responses((status = 200, body = ProblemStatsResponse))
)]
pub async fn get_public_problem_stats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<BankScopeQuery>,
) -> ApiResult<Json<ProblemStatsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let bank = query
        .bank
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let stats = get_user_problem_stats(&state.pool, bank, viewer_id, false).await?;
    Ok(Json(stats))
}

#[utoipa::path(
    get,
    path = "/api/v1/problem-banks",
    tag = "Problems",
    responses((status = 200, body = [ProblemBankRow]))
)]
pub async fn list_public_problem_banks(
    State(state): State<AppState>,
) -> ApiResult<Json<Vec<ProblemBankRow>>> {
    let banks = list_problem_banks(&state.pool, false, false).await?;
    Ok(Json(banks))
}

#[utoipa::path(
    get,
    path = "/api/v1/tags",
    tag = "Problems",
    params(BankScopeQuery),
    responses((status = 200, body = [TagRow]))
)]
pub async fn list_public_tags(
    State(state): State<AppState>,
    Query(query): Query<BankScopeQuery>,
) -> ApiResult<Json<Vec<TagRow>>> {
    let bank = query
        .bank
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let tags = list_tags(&state.pool, bank, false).await?;
    Ok(Json(tags))
}

#[utoipa::path(
    get,
    path = "/api/v1/problems/{id}",
    tag = "Problems",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = ProblemRow))
)]
pub async fn get_public_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ProblemRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);

    let mut problem = get_problem_by_id_for_viewer(&state.pool, id, is_admin, viewer_id)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;

    if let Some(uid) = viewer_id {
        if !is_admin
            && hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                &state.pool,
                uid,
                id,
            )
            .await?
        {
            problem.solutions_locked = true;
        }
    }

    Ok(Json(problem))
}
