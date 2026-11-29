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
    pub dispatch_token: String,
    pub created_at: DateTime<Utc>,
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
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn get_custom_run(pool: &PgPool, id: i64) -> Result<Option<CustomRunRow>, sqlx::Error> {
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
    api_instance_id: &str,
    dispatch_token: &str,
    supported_languages: &[i16],
) -> Result<Option<ClaimedCustomRun>, sqlx::Error> {
    sqlx::query_as::<_, ClaimedCustomRun>(
        r#"
        WITH next AS (
            SELECT id FROM custom_runs
            WHERE status = 'queued'
              AND ($4::smallint[] = '{}' OR language_id = ANY($4))
            ORDER BY id ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE custom_runs c
        SET
            status = 'judging',
            started_at = now(),
            judge_worker = $1,
            api_instance_id = $2,
            dispatch_token = $3,
            judge_attempts = judge_attempts + 1
        FROM next
        WHERE c.id = next.id
        RETURNING c.id, c.user_id, c.language_id, c.source, c.input_text, $3::text AS dispatch_token, c.created_at
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .bind(dispatch_token)
    .bind(supported_languages)
    .fetch_optional(pool)
    .await
}

pub async fn requeue_custom_run_by_token(
    pool: &PgPool,
    id: i64,
    dispatch_token: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'queued',
            judge_worker = NULL,
            api_instance_id = NULL,
            dispatch_token = NULL,
            started_at = NULL,
            judge_attempts = GREATEST(judge_attempts - 1, 0)
        WHERE id = $1
          AND status = 'judging'
          AND dispatch_token = $2
        "#,
    )
    .bind(id)
    .bind(dispatch_token)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn reclaim_custom_runs_for_node(
    pool: &PgPool,
    worker_id: &str,
    api_instance_id: &str,
    max_attempts: i32,
) -> Result<(u64, u64), sqlx::Error> {
    let requeued = sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'queued',
            judge_worker = NULL,
            api_instance_id = NULL,
            dispatch_token = NULL,
            started_at = NULL
        WHERE status = 'judging'
          AND judge_worker = $1
          AND api_instance_id = $2
          AND judge_attempts < $3
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    let failed = sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = '判题节点断开连接且达到最大重试次数',
            dispatch_token = NULL,
            finished_at = now()
        WHERE status = 'judging'
          AND judge_worker = $1
          AND api_instance_id = $2
          AND judge_attempts >= $3
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    Ok((requeued, failed))
}

pub async fn reclaim_orphaned_custom_runs(
    pool: &PgPool,
    alive_api_instances: &[String],
    alive_nodes: &[String],
    lease_seconds: i32,
    max_attempts: i32,
) -> Result<(u64, u64), sqlx::Error> {
    let requeued = sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'queued',
            judge_worker = NULL,
            api_instance_id = NULL,
            dispatch_token = NULL,
            started_at = NULL
        WHERE status = 'judging'
          AND judge_attempts < $4
          AND (
              started_at < now() - make_interval(secs => $3)
              OR (api_instance_id IS NOT NULL AND NOT (api_instance_id = ANY($1)) AND started_at < now() - interval '15 seconds')
              OR (judge_worker IS NOT NULL AND NOT (judge_worker = ANY($2)) AND started_at < now() - interval '25 seconds')
          )
        "#,
    )
    .bind(alive_api_instances)
    .bind(alive_nodes)
    .bind(lease_seconds)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    let failed = sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = '判题节点超时或离线且达到最大重试次数',
            dispatch_token = NULL,
            finished_at = now()
        WHERE status = 'judging'
          AND judge_attempts >= $4
          AND (
              started_at < now() - make_interval(secs => $3)
              OR (api_instance_id IS NOT NULL AND NOT (api_instance_id = ANY($1)) AND started_at < now() - interval '15 seconds')
              OR (judge_worker IS NOT NULL AND NOT (judge_worker = ANY($2)) AND started_at < now() - interval '25 seconds')
          )
        "#,
    )
    .bind(alive_api_instances)
    .bind(alive_nodes)
    .bind(lease_seconds)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    Ok((requeued, failed))
}

pub async fn has_queued_custom_runs(pool: &PgPool) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM custom_runs WHERE status = 'queued')")
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

pub async fn finish_custom_run(
    pool: &PgPool,
    input: FinishCustomRunInput,
    dispatch_token: &str,
) -> Result<Option<(DateTime<Utc>, Option<DateTime<Utc>>)>, sqlx::Error> {
    sqlx::query_as::<_, (DateTime<Utc>, Option<DateTime<Utc>>)>(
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
            dispatch_token = NULL,
            finished_at = now()
        WHERE id = $1
          AND status = 'judging'
          AND dispatch_token = $9
        RETURNING created_at, started_at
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
    .bind(dispatch_token)
    .fetch_optional(pool)
    .await
}

pub async fn fail_custom_run(
    pool: &PgPool,
    id: i64,
    dispatch_token: Option<&str>,
    error_message: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE custom_runs
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = $2,
            dispatch_token = NULL,
            finished_at = now()
        WHERE id = $1
          AND ($3::text IS NULL OR (status = 'judging' AND dispatch_token = $3))
        "#,
    )
    .bind(id)
    .bind(error_message)
    .bind(dispatch_token)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}
