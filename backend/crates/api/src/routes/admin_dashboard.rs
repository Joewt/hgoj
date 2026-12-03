use crate::auth_extract::{load_session_context, require_admin};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::admin_overview::{get_admin_overview, AdminOverviewResponse};

#[utoipa::path(
    get,
    path = "/api/v1/admin/overview",
    tag = "Admin",
    responses((status = 200, body = AdminOverviewResponse))
)]
pub async fn admin_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AdminOverviewResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    Ok(Json(get_admin_overview(&state.pool).await?))
}
