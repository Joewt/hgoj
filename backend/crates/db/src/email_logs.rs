use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct EmailSendLogRow {
    pub id: i64,
    pub email_masked: String,
    pub email_domain: String,
    pub purpose: String,
    pub provider_id: String,
    pub provider_kind: String,
    pub status: String,
    pub provider_msg_id: Option<String>,
    pub error_message: Option<String>,
    pub client_ip: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub struct InsertEmailSendLog<'a> {
    pub email_masked: &'a str,
    pub email_domain: &'a str,
    pub purpose: &'a str,
    pub provider_id: &'a str,
    pub provider_kind: &'a str,
    pub status: &'a str,
    pub provider_msg_id: Option<&'a str>,
    pub error_message: Option<&'a str>,
    pub client_ip: Option<&'a str>,
}

pub async fn insert_email_send_log(
    pool: &PgPool,
    input: InsertEmailSendLog<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO email_send_logs (
            email_masked, email_domain, purpose, provider_id, provider_kind,
            status, provider_msg_id, error_message, client_ip
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULLIF($9, '')::inet)
        "#,
    )
    .bind(input.email_masked)
    .bind(input.email_domain)
    .bind(input.purpose)
    .bind(input.provider_id)
    .bind(input.provider_kind)
    .bind(input.status)
    .bind(input.provider_msg_id)
    .bind(input.error_message)
    .bind(input.client_ip)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_email_send_logs(
    pool: &PgPool,
    status: Option<&str>,
    provider_id: Option<&str>,
    purpose: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<EmailSendLogRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM email_send_logs
        WHERE ($1::text IS NULL OR status = $1)
          AND ($2::text IS NULL OR provider_id = $2)
          AND ($3::text IS NULL OR purpose = $3)
        "#,
    )
    .bind(status)
    .bind(provider_id)
    .bind(purpose)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, EmailSendLogRow>(
        r#"
        SELECT
            id, email_masked, email_domain, purpose, provider_id, provider_kind,
            status, provider_msg_id, error_message,
            host(client_ip) AS client_ip,
            created_at
        FROM email_send_logs
        WHERE ($1::text IS NULL OR status = $1)
          AND ($2::text IS NULL OR provider_id = $2)
          AND ($3::text IS NULL OR purpose = $3)
        ORDER BY id DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(status)
    .bind(provider_id)
    .bind(purpose)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}
