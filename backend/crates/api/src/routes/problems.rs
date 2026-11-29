use crate::auth_extract::load_session_context;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::models::{ProblemRow, ProblemSummaryRow};
use hgoj_db::problems::{get_problem_by_id, list_problems};
use hgoj_domain::{AppError, PaginatedResponse};
use serde::Deserialize;
use utoipa::IntoParams;

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListProblemsQuery {
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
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

    let (items, total) = list_problems(
        &state.pool,
        false,
        query.q.as_deref().filter(|s| !s.trim().is_empty()),
        viewer_id,
        page,
        page_size,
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
    let is_admin = ctx.user.as_ref().map(|u| u.role.is_admin()).unwrap_or(false);

    let problem = get_problem_by_id(&state.pool, id, is_admin)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;

    Ok(Json(problem))
}
