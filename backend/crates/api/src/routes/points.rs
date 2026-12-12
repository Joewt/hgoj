use crate::auth_extract::{load_session_context, require_admin, require_user, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::points::{
    admin_adjust_user_points, admin_list_point_ledger, backfill_historical_ac_points,
    clawback_contest_points, clawback_problem_ac_points, get_points_config,
    get_user_points_summary, grant_contest_points_with_awards, list_user_point_ledger,
    update_points_config, AdminAdjustMode, AdminPointLedgerItem, BackfillPointsResponse,
    ClawbackPointsResponse, GrantContestPointsResponse, MyPointsSummaryResponse, PointLedgerItem,
};
use hgoj_domain::{PaginatedResponse, PointReason, PointsConfig};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct MyLedgerQuery {
    pub reason: Option<PointReason>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminLedgerQuery {
    pub user_id: Option<i64>,
    pub q: Option<String>,
    pub reason: Option<PointReason>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminAdjustPointsRequest {
    pub user_id: i64,
    pub mode: AdminAdjustMode,
    pub amount: i32,
    pub note: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClawbackProblemRequest {
    pub user_id: i64,
    pub problem_id: i64,
    #[serde(default)]
    pub extra_penalty: i32,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ClawbackContestRequest {
    pub contest_id: i64,
    pub user_id: i64,
    #[serde(default)]
    pub extra_penalty: i32,
    #[serde(default)]
    pub note: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/points/me",
    tag = "Points",
    responses((status = 200, body = MyPointsSummaryResponse))
)]
pub async fn get_my_points_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<MyPointsSummaryResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;
    let summary = get_user_points_summary(&state.pool, user.id, user.role).await?;
    Ok(Json(summary))
}

#[utoipa::path(
    get,
    path = "/api/v1/points/ledger",
    tag = "Points",
    params(MyLedgerQuery),
    responses((status = 200, body = PaginatedResponse<PointLedgerItem>))
)]
pub async fn get_my_point_ledger(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MyLedgerQuery>,
) -> ApiResult<Json<PaginatedResponse<PointLedgerItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (items, total) =
        list_user_point_ledger(&state.pool, user.id, query.reason, page, page_size).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/points/config",
    tag = "Admin",
    responses((status = 200, body = PointsConfig))
)]
pub async fn admin_get_points_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<PointsConfig>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let cfg = get_points_config(&state.pool).await?;
    Ok(Json(cfg))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/points/config",
    tag = "Admin",
    request_body = PointsConfig,
    responses((status = 200, body = PointsConfig))
)]
pub async fn admin_update_points_config(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PointsConfig>,
) -> ApiResult<Json<PointsConfig>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    req.validate()?;
    let updated = update_points_config(&state.pool, &req).await?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/points/ledger",
    tag = "Admin",
    params(AdminLedgerQuery),
    responses((status = 200, body = PaginatedResponse<AdminPointLedgerItem>))
)]
pub async fn admin_get_point_ledger(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminLedgerQuery>,
) -> ApiResult<Json<PaginatedResponse<AdminPointLedgerItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (items, total) = admin_list_point_ledger(
        &state.pool,
        query.user_id,
        query.q.as_deref(),
        query.reason,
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
    post,
    path = "/api/v1/admin/points/adjust",
    tag = "Admin",
    request_body = AdminAdjustPointsRequest,
    responses((status = 200, body = AdminPointLedgerItem))
)]
pub async fn admin_adjust_points(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AdminAdjustPointsRequest>,
) -> ApiResult<Json<AdminPointLedgerItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let item = admin_adjust_user_points(
        &state.pool,
        req.user_id,
        req.mode,
        req.amount,
        &req.note,
        admin.id,
    )
    .await?;
    state.redis.invalidate_ranklists().await;
    crate::routes::notifications::notify_best_effort(
        &state.pool,
        hgoj_db::notifications::CreateNotificationInput {
            user_id: req.user_id,
            kind: hgoj_domain::notification_kind::POINTS_CHANGED,
            i18n_key: "notifications.events.pointsAdjusted",
            payload: serde_json::json!({
                "delta": item.delta_balance,
                "note": item.note,
            }),
            actor_id: None,
            actor_nickname: "",
            actor_avatar_url: None,
            link_path: Some("/profile/points"),
            dedupe_key: None,
        },
    )
    .await;
    Ok(Json(item))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/points/clawback/problem",
    tag = "Admin",
    request_body = ClawbackProblemRequest,
    responses((status = 200, body = ClawbackPointsResponse))
)]
pub async fn admin_clawback_problem_points(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ClawbackProblemRequest>,
) -> ApiResult<Json<ClawbackPointsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let res = clawback_problem_ac_points(
        &state.pool,
        req.user_id,
        req.problem_id,
        req.extra_penalty,
        &req.note,
        admin.id,
    )
    .await?;
    state.redis.invalidate_ranklists().await;
    crate::routes::notifications::notify_best_effort(
        &state.pool,
        hgoj_db::notifications::CreateNotificationInput {
            user_id: req.user_id,
            kind: hgoj_domain::notification_kind::POINTS_CHANGED,
            i18n_key: "notifications.events.pointsClawedBack",
            payload: serde_json::json!({
                "delta": -res.clawed_balance,
                "note": req.note.trim(),
            }),
            actor_id: None,
            actor_nickname: "",
            actor_avatar_url: None,
            link_path: Some("/profile/points"),
            dedupe_key: None,
        },
    )
    .await;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/points/clawback/contest",
    tag = "Admin",
    request_body = ClawbackContestRequest,
    responses((status = 200, body = ClawbackPointsResponse))
)]
pub async fn admin_clawback_contest_points(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ClawbackContestRequest>,
) -> ApiResult<Json<ClawbackPointsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let res = clawback_contest_points(
        &state.pool,
        req.contest_id,
        req.user_id,
        req.extra_penalty,
        &req.note,
        admin.id,
    )
    .await?;
    state.redis.invalidate_ranklists().await;
    crate::routes::notifications::notify_best_effort(
        &state.pool,
        hgoj_db::notifications::CreateNotificationInput {
            user_id: req.user_id,
            kind: hgoj_domain::notification_kind::POINTS_CHANGED,
            i18n_key: "notifications.events.pointsClawedBack",
            payload: serde_json::json!({
                "delta": -res.clawed_balance,
                "note": req.note.trim(),
            }),
            actor_id: None,
            actor_nickname: "",
            actor_avatar_url: None,
            link_path: Some("/profile/points"),
            dedupe_key: None,
        },
    )
    .await;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/points/backfill",
    tag = "Admin",
    responses((status = 200, body = BackfillPointsResponse))
)]
pub async fn admin_backfill_points(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<BackfillPointsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let res = backfill_historical_ac_points(&state.pool, admin.id).await?;
    state.redis.invalidate_ranklists().await;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/contests/{id}/grant-points",
    tag = "Admin",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = GrantContestPointsResponse))
)]
pub async fn admin_grant_contest_points(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<GrantContestPointsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let outcome = grant_contest_points_with_awards(&state.pool, id, admin.id).await?;
    state.redis.invalidate_ranklists().await;

    // Contest point grants can fan out to thousands of users. Keep the admin request fast and
    // let notifications settle in the background; failures are already best-effort.
    let pool = state.pool.clone();
    let contest_link = format!("/contests/{}", id);
    let contest_title = outcome.contest_title;
    let awards = outcome.awards;
    tokio::spawn(async move {
        for award in awards {
            crate::routes::notifications::notify_best_effort(
                &pool,
                hgoj_db::notifications::CreateNotificationInput {
                    user_id: award.user_id,
                    kind: hgoj_domain::notification_kind::POINTS_CHANGED,
                    i18n_key: "notifications.events.contestPointsGranted",
                    payload: serde_json::json!({
                        "delta": award.total_points,
                        "contestTitle": contest_title,
                    }),
                    actor_id: None,
                    actor_nickname: "",
                    actor_avatar_url: None,
                    link_path: Some(&contest_link),
                    dedupe_key: Some(&format!("contest_points:{}:{}", id, award.user_id)),
                },
            )
            .await;
        }
    });

    Ok(Json(outcome.response))
}
