use crate::auth_extract::{load_session_context, require_user, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::notifications::{
    count_unread_notifications, create_notification, delete_notification, list_notifications,
    mark_all_notifications_read, mark_notification_read, CreateNotificationInput, NotificationRow,
};
use hgoj_domain::{AppError, PaginatedResponse, NOTIFICATION_PAGE_SIZE_MAX};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::warn;
use utoipa::{IntoParams, ToSchema};

/// Best-effort helper for writing notifications without ever failing the primary business request.
pub async fn notify_best_effort(pool: &PgPool, input: CreateNotificationInput<'_>) {
    if let Err(err) = create_notification(pool, input).await {
        warn!(error = %err, "Failed to persist in-app notification");
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnreadCountResponse {
    pub unread_count: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListNotificationsQuery {
    pub unread_only: Option<bool>,
    pub kind: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ReadAllNotificationsRequest {
    pub kind: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReadAllNotificationsResponse {
    pub marked_count: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationActionResponse {
    pub ok: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications/unread-count",
    tag = "Notifications",
    responses((status = 200, body = UnreadCountResponse))
)]
pub async fn get_unread_count(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<UnreadCountResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, true)?;
    let unread_count = count_unread_notifications(&state.pool, user.id).await?;
    Ok(Json(UnreadCountResponse { unread_count }))
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    tag = "Notifications",
    params(ListNotificationsQuery),
    responses((status = 200, body = PaginatedResponse<NotificationRow>))
)]
pub async fn list_my_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListNotificationsQuery>,
) -> ApiResult<Json<PaginatedResponse<NotificationRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, true)?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(20)
        .clamp(1, NOTIFICATION_PAGE_SIZE_MAX);
    let unread_only = query.unread_only.unwrap_or(false);

    let (items, total) = list_notifications(
        &state.pool,
        user.id,
        unread_only,
        query.kind.as_deref(),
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
    path = "/api/v1/notifications/{id}/read",
    tag = "Notifications",
    params(("id" = i64, Path, description = "Notification ID")),
    responses((status = 200, body = NotificationActionResponse))
)]
pub async fn mark_one_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<NotificationActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;

    if !mark_notification_read(&state.pool, user.id, id).await? {
        return Err(AppError::not_found("通知不存在").into());
    }
    Ok(Json(NotificationActionResponse { ok: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/read-all",
    tag = "Notifications",
    request_body = ReadAllNotificationsRequest,
    responses((status = 200, body = ReadAllNotificationsResponse))
)]
pub async fn mark_all_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ReadAllNotificationsRequest>,
) -> ApiResult<Json<ReadAllNotificationsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;

    let marked_count =
        mark_all_notifications_read(&state.pool, user.id, req.kind.as_deref()).await?;
    Ok(Json(ReadAllNotificationsResponse { marked_count }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/notifications/{id}",
    tag = "Notifications",
    params(("id" = i64, Path, description = "Notification ID")),
    responses((status = 200, body = NotificationActionResponse))
)]
pub async fn delete_one_notification(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<NotificationActionResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, true)?;
    verify_csrf(&headers, session)?;

    if !delete_notification(&state.pool, user.id, id).await? {
        return Err(AppError::not_found("通知不存在").into());
    }
    Ok(Json(NotificationActionResponse { ok: true }))
}
