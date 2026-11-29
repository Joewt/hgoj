use chrono::{DateTime, Utc};
use hgoj_domain::{JudgeResult, SubmissionStatus};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct CustomRunRow {
    pub id: i64,
    pub user_id: i64,
    pub language_id: i16,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub stdout_text: Option<String>,
    pub stderr_text: Option<String>,
    pub compile_output: Option<String>,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ClaimedCustomRun {
    pub id: i64,
    pub user_id: i64,
    pub language_id: i16,
    pub source: String,
    pub input_text: String,
}

pub struct FinishCustomRunInput {
    pub id: i64,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
    pub stdout_text: Option<String>,
    pub stderr_text: Option<String>,
    pub compile_output: Option<String>,
    pub error_message: Option<String>,
}

pub async fn create_custom_run(
    pool: &PgPool,
    user_id: i64,
    language_id: i16,
    source: &str,
    input_text: &str,
) -> Result<i64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO custom_runs (user_id, language_id, source, input_text, status)
        VALUES ($1, $2, $3, $4, 'queued')
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(language_id)
    .bind(source)
    .bind(input_text)
    .fetch_one(&mut *tx)
    .await?;

    let _ = sqlx::query("SELECT pg_notify('new_submission', $1)")
        .bind(format!("custom:{}", id))
        .execute(&mut *tx)
        .await;

    tx.commit().await?;
    Ok(id)
}

pub async fn get_custom_run(
    pool: &PgPool,
    id: i64,
) -> Result<Option<CustomRunRow>, sqlx::Error> {
    sqlx::query_as::<_, CustomRunRow>(
        r#"
        SELECT
            id, user_id, language_id, status, result, time_ms, memory_kb,
            stdout_text, stderr_text, compile_output, error_message,
            created_at, finished_at
        FROM custom_runs
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn claim_next_custom_run(
    pool: &PgPool,
    worker_id: &str,
) -> Result<Option<ClaimedCustomRun>, sqlx::Error> {
    sqlx::query_as::<_, ClaimedCustomRun>(
        r#"
        WITH next AS (
            SELECT id FROM custom_runs
            WHERE status = 'queued'
            ORDER BY id ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE custom_runs c
        SET status = 'judging', started_at = now(), judge_worker = $1
        FROM next
        WHERE c.id = next.id
        RETURNING c.id, c.user_id, c.language_id, c.source, c.input_text
        "#,
    )
    .bind(worker_id)
    .fetch_optional(pool)
    .await
}

pub async fn finish_custom_run(
    pool: &PgPool,
    input: FinishCustomRunInput,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'finished',
            result = $2,
            time_ms = $3,
            memory_kb = $4,
            stdout_text = $5,
            stderr_text = $6,
            compile_output = $7,
            error_message = $8,
            finished_at = now()
        WHERE id = $1
        "#,
    )
    .bind(input.id)
    .bind(input.result)
    .bind(input.time_ms)
    .bind(input.memory_kb)
    .bind(input.stdout_text.as_deref())
    .bind(input.stderr_text.as_deref())
    .bind(input.compile_output.as_deref())
    .bind(input.error_message.as_deref())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn fail_custom_run(
    pool: &PgPool,
    id: i64,
    error_message: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE custom_runs
        SET status = 'failed', result = 'internal_error', error_message = $2, finished_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(error_message)
    .execute(pool)
    .await?;
    Ok(())
}
