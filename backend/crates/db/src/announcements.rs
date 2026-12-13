use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AnnouncementRow {
    pub id: i64,
    pub author_id: Option<i64>,
    pub author_nickname: Option<String>,
    pub title: String,
    pub content_md: String,
    pub is_pinned: bool,
    pub is_visible: bool,
    pub published_at: DateTime<Utc>,
}

pub async fn list_announcements(
    pool: &PgPool,
    include_hidden: bool,
    page: i64,
    page_size: i64,
) -> Result<(Vec<AnnouncementRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let (total,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM announcements WHERE ($1 OR is_visible = true)")
            .bind(include_hidden)
            .fetch_one(pool)
            .await?;

    let items = sqlx::query_as::<_, AnnouncementRow>(
        r#"
        SELECT
            a.id,
            a.author_id,
            u.nickname AS author_nickname,
            a.title,
            a.content_md,
            a.is_pinned,
            a.is_visible,
            a.published_at
        FROM announcements a
        LEFT JOIN users u ON u.id = a.author_id
        WHERE ($1 OR a.is_visible = true)
        ORDER BY a.is_pinned DESC, a.published_at DESC, a.id DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(include_hidden)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn get_announcement_by_id(
    pool: &PgPool,
    id: i64,
    include_hidden: bool,
) -> Result<Option<AnnouncementRow>, sqlx::Error> {
    sqlx::query_as::<_, AnnouncementRow>(
        r#"
        SELECT
            a.id,
            a.author_id,
            u.nickname AS author_nickname,
            a.title,
            a.content_md,
            a.is_pinned,
            a.is_visible,
            a.published_at
        FROM announcements a
        LEFT JOIN users u ON u.id = a.author_id
        WHERE a.id = $1 AND ($2 OR a.is_visible = true)
        "#,
    )
    .bind(id)
    .bind(include_hidden)
    .fetch_optional(pool)
    .await
}

pub async fn create_announcement(
    pool: &PgPool,
    author_id: i64,
    title: &str,
    content_md: &str,
    is_pinned: bool,
    is_visible: bool,
) -> Result<AnnouncementRow, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO announcements (author_id, title, content_md, is_pinned, is_visible)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(author_id)
    .bind(title)
    .bind(content_md)
    .bind(is_pinned)
    .bind(is_visible)
    .fetch_one(pool)
    .await?;

    get_announcement_by_id(pool, id, true)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn update_announcement(
    pool: &PgPool,
    id: i64,
    title: Option<&str>,
    content_md: Option<&str>,
    is_pinned: Option<bool>,
    is_visible: Option<bool>,
) -> Result<Option<AnnouncementRow>, sqlx::Error> {
    let Some(existing) = get_announcement_by_id(pool, id, true).await? else {
        return Ok(None);
    };

    sqlx::query(
        r#"
        UPDATE announcements
        SET title = $2, content_md = $3, is_pinned = $4, is_visible = $5
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(title.unwrap_or(&existing.title))
    .bind(content_md.unwrap_or(&existing.content_md))
    .bind(is_pinned.unwrap_or(existing.is_pinned))
    .bind(is_visible.unwrap_or(existing.is_visible))
    .execute(pool)
    .await?;

    get_announcement_by_id(pool, id, true).await
}

pub async fn delete_announcement(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM announcements WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Insert an announcement inside an existing transaction (for atomic asset reference sync).
pub async fn create_announcement_tx(
    tx: &mut Transaction<'_, Postgres>,
    author_id: i64,
    title: &str,
    content_md: &str,
    is_pinned: bool,
    is_visible: bool,
) -> Result<i64, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO announcements (author_id, title, content_md, is_pinned, is_visible)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(author_id)
    .bind(title)
    .bind(content_md)
    .bind(is_pinned)
    .bind(is_visible)
    .fetch_one(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn get_announcement_by_id_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
) -> Result<Option<AnnouncementRow>, sqlx::Error> {
    sqlx::query_as::<_, AnnouncementRow>(
        r#"
        SELECT a.id, a.author_id, u.nickname AS author_nickname, a.title, a.content_md,
               a.is_pinned, a.is_visible, a.published_at
        FROM announcements a
        LEFT JOIN users u ON u.id = a.author_id
        WHERE a.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
}

/// Update an announcement inside an existing transaction (for atomic asset reference sync).
pub async fn update_announcement_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
    title: Option<&str>,
    content_md: Option<&str>,
    is_pinned: Option<bool>,
    is_visible: Option<bool>,
) -> Result<Option<AnnouncementRow>, sqlx::Error> {
    let existing = get_announcement_by_id_tx(tx, id).await?;
    let Some(existing) = existing else {
        return Ok(None);
    };
    sqlx::query(
        r#"
        UPDATE announcements
        SET title = $2, content_md = $3, is_pinned = $4, is_visible = $5
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(title.unwrap_or(&existing.title))
    .bind(content_md.unwrap_or(&existing.content_md))
    .bind(is_pinned.unwrap_or(existing.is_pinned))
    .bind(is_visible.unwrap_or(existing.is_visible))
    .execute(&mut **tx)
    .await?;
    get_announcement_by_id_tx(tx, id).await
}

pub async fn delete_announcement_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM announcements WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(res.rows_affected() > 0)
}
