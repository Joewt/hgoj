use crate::models::UserPasskeyRow;
use sqlx::PgPool;
use std::collections::HashMap;

pub struct CreatePasskeyInput<'a> {
    pub user_id: i64,
    pub credential_id: &'a str,
    pub passkey_json: &'a serde_json::Value,
    pub name: &'a str,
    pub aaguid: Option<&'a str>,
    pub provider_name: &'a str,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub transports: &'a [String],
    pub device_os: &'a str,
    pub device_browser: &'a str,
    pub created_ip: Option<&'a str>,
}

const PASSKEY_COLUMNS: &str = r#"
    id, user_id, credential_id, passkey_json, name, aaguid, provider_name,
    backup_eligible, backup_state, transports, device_os, device_browser,
    host(created_ip) AS created_ip, created_at, last_used_at
"#;

pub async fn create_passkey(
    pool: &PgPool,
    input: CreatePasskeyInput<'_>,
) -> Result<UserPasskeyRow, sqlx::Error> {
    let sql = format!(
        r#"
        INSERT INTO user_passkeys (
            user_id, credential_id, passkey_json, name, aaguid, provider_name,
            backup_eligible, backup_state, transports, device_os, device_browser, created_ip
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NULLIF($12, '')::inet)
        RETURNING {PASSKEY_COLUMNS}
        "#
    );
    sqlx::query_as::<_, UserPasskeyRow>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(input.user_id)
        .bind(input.credential_id)
        .bind(sqlx::types::Json(input.passkey_json))
        .bind(input.name)
        .bind(input.aaguid)
        .bind(input.provider_name)
        .bind(input.backup_eligible)
        .bind(input.backup_state)
        .bind(input.transports)
        .bind(input.device_os)
        .bind(input.device_browser)
        .bind(input.created_ip)
        .fetch_one(pool)
        .await
}

pub async fn list_user_passkeys(
    pool: &PgPool,
    user_id: i64,
) -> Result<Vec<UserPasskeyRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {PASSKEY_COLUMNS}
        FROM user_passkeys
        WHERE user_id = $1
        ORDER BY created_at DESC, id DESC
        "#
    );
    sqlx::query_as::<_, UserPasskeyRow>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(user_id)
        .fetch_all(pool)
        .await
}

pub async fn count_user_passkeys(pool: &PgPool, user_id: i64) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_passkeys WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn count_passkeys_by_user_ids(
    pool: &PgPool,
    user_ids: &[i64],
) -> Result<HashMap<i64, i64>, sqlx::Error> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        r#"
        SELECT user_id, COUNT(*)::bigint
        FROM user_passkeys
        WHERE user_id = ANY($1)
        GROUP BY user_id
        "#,
    )
    .bind(user_ids)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

pub async fn find_passkey_by_credential_id(
    pool: &PgPool,
    credential_id: &str,
) -> Result<Option<UserPasskeyRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {PASSKEY_COLUMNS}
        FROM user_passkeys
        WHERE credential_id = $1
        "#
    );
    sqlx::query_as::<_, UserPasskeyRow>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(credential_id)
        .fetch_optional(pool)
        .await
}

pub async fn update_passkey_after_auth(
    pool: &PgPool,
    id: i64,
    passkey_json: &serde_json::Value,
    backup_eligible: bool,
    backup_state: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE user_passkeys
        SET
            passkey_json = $2,
            backup_eligible = $3,
            backup_state = $4,
            last_used_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(sqlx::types::Json(passkey_json))
    .bind(backup_eligible)
    .bind(backup_state)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn rename_user_passkey(
    pool: &PgPool,
    id: i64,
    user_id: i64,
    name: &str,
) -> Result<Option<UserPasskeyRow>, sqlx::Error> {
    let sql = format!(
        r#"
        UPDATE user_passkeys
        SET name = $3
        WHERE id = $1 AND user_id = $2
        RETURNING {PASSKEY_COLUMNS}
        "#
    );
    sqlx::query_as::<_, UserPasskeyRow>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(id)
        .bind(user_id)
        .bind(name)
        .fetch_optional(pool)
        .await
}

pub async fn delete_user_passkey(
    pool: &PgPool,
    id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM user_passkeys WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_all_user_passkeys(pool: &PgPool, user_id: i64) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM user_passkeys WHERE user_id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
