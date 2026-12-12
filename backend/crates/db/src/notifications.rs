use chrono::{DateTime, Utc};
use hgoj_domain::sanitize_link_path;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct NotificationRow {
    pub id: i64,
    pub user_id: i64,
    pub kind: String,
    pub i18n_key: String,
    pub payload: serde_json::Value,
    pub actor_id: Option<i64>,
    pub actor_nickname: String,
    pub actor_avatar_url: Option<String>,
    pub link_path: Option<String>,
    pub is_read: bool,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub struct CreateNotificationInput<'a> {
    pub user_id: i64,
    pub kind: &'a str,
    pub i18n_key: &'a str,
    pub payload: serde_json::Value,
    pub actor_id: Option<i64>,
    pub actor_nickname: &'a str,
    pub actor_avatar_url: Option<&'a str>,
    pub link_path: Option<&'a str>,
    pub dedupe_key: Option<&'a str>,
}

/// Insert a notification (idempotent when `dedupe_key` is set).
/// Returns `Ok(Some(id))` if created, or `Ok(None)` if deduplicated.
pub async fn create_notification(
    pool: &PgPool,
    input: CreateNotificationInput<'_>,
) -> Result<Option<i64>, sqlx::Error> {
    let safe_link = sanitize_link_path(input.link_path);
    let dedupe = input.dedupe_key.map(str::trim).filter(|s| !s.is_empty());

    let row: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO notifications (
            user_id, kind, i18n_key, payload,
            actor_id, actor_nickname, actor_avatar_url,
            link_path, dedupe_key
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (user_id, dedupe_key) WHERE dedupe_key IS NOT NULL
        DO NOTHING
        RETURNING id
        "#,
    )
    .bind(input.user_id)
    .bind(input.kind)
    .bind(input.i18n_key)
    .bind(input.payload)
    .bind(input.actor_id)
    .bind(input.actor_nickname)
    .bind(input.actor_avatar_url)
    .bind(safe_link)
    .bind(dedupe)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(id,)| id))
}

pub async fn count_unread_notifications(pool: &PgPool, user_id: i64) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND is_read = false")
            .bind(user_id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

pub async fn list_notifications(
    pool: &PgPool,
    user_id: i64,
    unread_only: bool,
    kind: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<NotificationRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let kind_filter = kind.map(str::trim).filter(|s| !s.is_empty());

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM notifications
        WHERE user_id = $1
          AND ($2 = false OR is_read = false)
          AND ($3::text IS NULL OR kind = $3)
        "#,
    )
    .bind(user_id)
    .bind(unread_only)
    .bind(kind_filter)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, NotificationRow>(
        r#"
        SELECT
            id, user_id, kind, i18n_key, payload,
            actor_id, actor_nickname, actor_avatar_url,
            link_path, is_read, read_at, created_at
        FROM notifications
        WHERE user_id = $1
          AND ($2 = false OR is_read = false)
          AND ($3::text IS NULL OR kind = $3)
        ORDER BY created_at DESC, id DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(user_id)
    .bind(unread_only)
    .bind(kind_filter)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn mark_notification_read(
    pool: &PgPool,
    user_id: i64,
    notification_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE notifications
        SET is_read = true, read_at = COALESCE(read_at, now())
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(notification_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn mark_all_notifications_read(
    pool: &PgPool,
    user_id: i64,
    kind: Option<&str>,
) -> Result<u64, sqlx::Error> {
    let kind_filter = kind.map(str::trim).filter(|s| !s.is_empty());
    let res = sqlx::query(
        r#"
        UPDATE notifications
        SET is_read = true, read_at = COALESCE(read_at, now())
        WHERE user_id = $1
          AND is_read = false
          AND ($2::text IS NULL OR kind = $2)
        "#,
    )
    .bind(user_id)
    .bind(kind_filter)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

pub async fn delete_notification(
    pool: &PgPool,
    user_id: i64,
    notification_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM notifications WHERE id = $1 AND user_id = $2")
        .bind(notification_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn prune_old_notifications(
    pool: &PgPool,
    retention_days: u32,
) -> Result<u64, sqlx::Error> {
    if retention_days == 0 {
        return Ok(0);
    }
    let res = sqlx::query(
        "DELETE FROM notifications WHERE created_at < now() - make_interval(days => $1)",
    )
    .bind(retention_days as i32)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}
