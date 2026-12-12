use crate::models::SessionRow;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use hgoj_domain::SessionMeta;
use rand::Rng;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub const SESSION_TTL_DAYS: i64 = 7;

const SESSION_COLUMNS: &str = r#"
    id, public_id, user_id, csrf_token, data,
    ip, user_agent, auth_method, client_type, device_label,
    last_seen_at, expires_at, created_at
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCaptcha {
    pub captcha_id: String,
    pub answer: String,
    pub expires_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevokeSessionOutcome {
    Revoked,
    NotFound,
    CannotRevokeCurrent,
}

fn random_token_32() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub async fn create_session(
    pool: &PgPool,
    user_id: Option<i64>,
) -> Result<SessionRow, sqlx::Error> {
    create_session_with_meta(pool, user_id, &SessionMeta::default()).await
}

pub async fn create_session_with_meta(
    pool: &PgPool,
    user_id: Option<i64>,
    meta: &SessionMeta,
) -> Result<SessionRow, sqlx::Error> {
    let id = random_token_32();
    let csrf_token = random_token_32();
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    let sql = format!(
        r#"
        INSERT INTO sessions (
            id, user_id, csrf_token, data,
            ip, user_agent, auth_method, client_type, device_label,
            last_seen_at, expires_at
        )
        VALUES ($1, $2, $3, '{{}}'::jsonb, $4, $5, $6, $7, $8, now(), $9)
        RETURNING {SESSION_COLUMNS}
        "#
    );

    sqlx::query_as::<_, SessionRow>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(user_id)
        .bind(csrf_token)
        .bind(&meta.ip)
        .bind(&meta.user_agent)
        .bind(&meta.auth_method)
        .bind(&meta.client_type)
        .bind(&meta.device_label)
        .bind(expires_at)
        .fetch_one(pool)
        .await
}

pub async fn find_valid_session(
    pool: &PgPool,
    session_id: &str,
) -> Result<Option<SessionRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {SESSION_COLUMNS}
        FROM sessions
        WHERE id = $1 AND expires_at > now()
        "#
    );
    sqlx::query_as::<_, SessionRow>(sqlx::AssertSqlSafe(sql))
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
    rotate_session_for_user_with_meta(pool, old_session_id, user_id, &SessionMeta::default()).await
}

pub async fn rotate_session_for_user_with_meta(
    pool: &PgPool,
    old_session_id: Option<&str>,
    user_id: i64,
    meta: &SessionMeta,
) -> Result<SessionRow, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let row = rotate_session_for_user_tx(&mut tx, old_session_id, user_id, meta).await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn rotate_session_for_user_tx(
    tx: &mut Transaction<'_, Postgres>,
    old_session_id: Option<&str>,
    user_id: i64,
    meta: &SessionMeta,
) -> Result<SessionRow, sqlx::Error> {
    if let Some(old_id) = old_session_id {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(old_id)
            .execute(&mut **tx)
            .await?;
    }

    let id = random_token_32();
    let csrf_token = random_token_32();
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    let sql = format!(
        r#"
        INSERT INTO sessions (
            id, user_id, csrf_token, data,
            ip, user_agent, auth_method, client_type, device_label,
            last_seen_at, expires_at
        )
        VALUES ($1, $2, $3, '{{}}'::jsonb, $4, $5, $6, $7, $8, now(), $9)
        RETURNING {SESSION_COLUMNS}
        "#
    );

    sqlx::query_as::<_, SessionRow>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(user_id)
        .bind(csrf_token)
        .bind(&meta.ip)
        .bind(&meta.user_agent)
        .bind(&meta.auth_method)
        .bind(&meta.client_type)
        .bind(&meta.device_label)
        .bind(expires_at)
        .fetch_one(&mut **tx)
        .await
}

pub async fn list_user_sessions(
    pool: &PgPool,
    user_id: i64,
) -> Result<Vec<SessionRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {SESSION_COLUMNS}
        FROM sessions
        WHERE user_id = $1 AND expires_at > now()
        ORDER BY last_seen_at DESC, created_at DESC
        "#
    );
    sqlx::query_as::<_, SessionRow>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_all(pool)
        .await
}

/// Revoke a specific session belonging to `user_id` by its `public_id`.
/// Atomically enforces ownership (`user_id`) and prevents revoking the caller's current session.
pub async fn delete_session_by_public_id(
    pool: &PgPool,
    public_id: Uuid,
    user_id: i64,
    current_session_id: &str,
) -> Result<RevokeSessionOutcome, sqlx::Error> {
    let target: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM sessions WHERE public_id = $1 AND user_id = $2 AND expires_at > now()",
    )
    .bind(public_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    let Some((target_id,)) = target else {
        return Ok(RevokeSessionOutcome::NotFound);
    };
    if target_id == current_session_id {
        return Ok(RevokeSessionOutcome::CannotRevokeCurrent);
    }

    let res =
        sqlx::query("DELETE FROM sessions WHERE public_id = $1 AND user_id = $2 AND id <> $3")
            .bind(public_id)
            .bind(user_id)
            .bind(current_session_id)
            .execute(pool)
            .await?;

    if res.rows_affected() > 0 {
        Ok(RevokeSessionOutcome::Revoked)
    } else {
        Ok(RevokeSessionOutcome::NotFound)
    }
}

pub async fn delete_other_user_sessions(
    pool: &PgPool,
    user_id: i64,
    keep_session_id: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id <> $2")
        .bind(user_id)
        .bind(keep_session_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

pub async fn delete_other_user_sessions_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: i64,
    keep_session_id: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id <> $2")
        .bind(user_id)
        .bind(keep_session_id)
        .execute(&mut **tx)
        .await?;
    Ok(res.rows_affected())
}

pub async fn touch_session_activity(
    pool: &PgPool,
    session_id: &str,
    ip: Option<&str>,
) -> Result<(), sqlx::Error> {
    let clean_ip = ip.map(str::trim).filter(|s| !s.is_empty());
    sqlx::query(
        r#"
        UPDATE sessions
        SET last_seen_at = now(),
            ip = COALESCE($2, ip)
        WHERE id = $1
        "#,
    )
    .bind(session_id)
    .bind(clean_ip)
    .execute(pool)
    .await?;
    Ok(())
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
        .and_then(|v| v.get(contest_id.to_string()))
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}
