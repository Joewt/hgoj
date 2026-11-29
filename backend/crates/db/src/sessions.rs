use crate::models::SessionRow;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

pub const SESSION_TTL_DAYS: i64 = 7;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCaptcha {
    pub captcha_id: String,
    pub answer: String,
    pub expires_at: chrono::DateTime<Utc>,
}

fn random_token_32() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub async fn create_session(
    pool: &PgPool,
    user_id: Option<i64>,
) -> Result<SessionRow, sqlx::Error> {
    let id = random_token_32();
    let csrf_token = random_token_32();
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    sqlx::query_as::<_, SessionRow>(
        r#"
        INSERT INTO sessions (id, user_id, csrf_token, data, expires_at)
        VALUES ($1, $2, $3, '{}'::jsonb, $4)
        RETURNING id, user_id, csrf_token, data, expires_at, created_at
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(csrf_token)
    .bind(expires_at)
    .fetch_one(pool)
    .await
}

pub async fn find_valid_session(
    pool: &PgPool,
    session_id: &str,
) -> Result<Option<SessionRow>, sqlx::Error> {
    sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, user_id, csrf_token, data, expires_at, created_at
        FROM sessions
        WHERE id = $1 AND expires_at > now()
        "#,
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
}

/// Rotate session ID on login or password change to prevent session fixation.
pub async fn rotate_session_for_user(
    pool: &PgPool,
    old_session_id: Option<&str>,
    user_id: i64,
) -> Result<SessionRow, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if let Some(old_id) = old_session_id {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(old_id)
            .execute(&mut *tx)
            .await?;
    }

    let id = random_token_32();
    let csrf_token = random_token_32();
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    let row = sqlx::query_as::<_, SessionRow>(
        r#"
        INSERT INTO sessions (id, user_id, csrf_token, data, expires_at)
        VALUES ($1, $2, $3, '{}'::jsonb, $4)
        RETURNING id, user_id, csrf_token, data, expires_at, created_at
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(csrf_token)
    .bind(expires_at)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(row)
}

pub async fn delete_session(pool: &PgPool, session_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_all_user_sessions(pool: &PgPool, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn save_captcha(
    pool: &PgPool,
    session_id: &str,
    captcha: &StoredCaptcha,
) -> Result<(), sqlx::Error> {
    let payload = serde_json::json!({ "captcha": captcha });
    sqlx::query("UPDATE sessions SET data = data || $2::jsonb WHERE id = $1")
        .bind(session_id)
        .bind(payload)
        .execute(pool)
        .await?;
    Ok(())
}

/// Atomically consume a captcha from session data (one-time use).
pub async fn consume_captcha(
    pool: &PgPool,
    session_id: &str,
) -> Result<Option<StoredCaptcha>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let current: Option<(Option<serde_json::Value>,)> = sqlx::query_as(
        "SELECT data->'captcha' FROM sessions WHERE id = $1 AND expires_at > now() FOR UPDATE",
    )
    .bind(session_id)
    .fetch_optional(&mut *tx)
    .await?;

    sqlx::query("UPDATE sessions SET data = data - 'captcha' WHERE id = $1")
        .bind(session_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let Some((Some(val),)) = current else {
        return Ok(None);
    };
    Ok(serde_json::from_value(val).ok())
}

pub async fn purge_expired_sessions(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn grant_contest_access(
    pool: &PgPool,
    session_id: &str,
    contest_id: i64,
) -> Result<(), sqlx::Error> {
    let key = contest_id.to_string();
    let patch = serde_json::json!({ "joined_contests": { key: true } });
    sqlx::query(
        r#"
        UPDATE sessions
        SET data = jsonb_set(
            COALESCE(data, '{}'::jsonb),
            '{joined_contests}',
            COALESCE(data->'joined_contests', '{}'::jsonb) || ($2::jsonb -> 'joined_contests'),
            true
        )
        WHERE id = $1
        "#,
    )
    .bind(session_id)
    .bind(patch)
    .execute(pool)
    .await?;
    Ok(())
}

pub fn session_has_contest_access(session: &SessionRow, contest_id: i64) -> bool {
    session
        .data
        .0
        .get("joined_contests")
        .and_then(|v| v.get(&contest_id.to_string()))
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}
