use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ModelSolutionRow {
    pub problem_id: i64,
    pub tag: String,
    pub language_id: i16,
    pub language_code: String,
    pub source: String,
    pub source_sha256: String,
    pub is_primary: bool,
    pub updated_by: Option<i64>,
    pub updated_at: DateTime<Utc>,
}

pub async fn list_model_solutions(
    pool: &PgPool,
    problem_id: i64,
) -> Result<Vec<ModelSolutionRow>, sqlx::Error> {
    sqlx::query_as::<_, ModelSolutionRow>(
        r#"
        SELECT ms.problem_id, ms.tag, ms.language_id, l.code AS language_code,
               ms.source, ms.source_sha256, ms.is_primary, ms.updated_by, ms.updated_at
        FROM problem_model_solutions ms
        JOIN languages l ON l.id = ms.language_id
        WHERE ms.problem_id = $1
        ORDER BY ms.is_primary DESC, ms.tag ASC
        "#,
    )
    .bind(problem_id)
    .fetch_all(pool)
    .await
}

pub async fn get_model_solution(
    pool: &PgPool,
    problem_id: i64,
    tag: &str,
) -> Result<Option<ModelSolutionRow>, sqlx::Error> {
    sqlx::query_as::<_, ModelSolutionRow>(
        r#"
        SELECT ms.problem_id, ms.tag, ms.language_id, l.code AS language_code,
               ms.source, ms.source_sha256, ms.is_primary, ms.updated_by, ms.updated_at
        FROM problem_model_solutions ms
        JOIN languages l ON l.id = ms.language_id
        WHERE ms.problem_id = $1 AND ms.tag = $2
        "#,
    )
    .bind(problem_id)
    .bind(tag)
    .fetch_optional(pool)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_model_solution(
    pool: &PgPool,
    problem_id: i64,
    tag: &str,
    language_id: i16,
    source: &str,
    source_sha256: &str,
    is_primary: bool,
    updated_by: i64,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    if is_primary {
        sqlx::query("UPDATE problem_model_solutions SET is_primary = false WHERE problem_id = $1")
            .bind(problem_id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        r#"
        INSERT INTO problem_model_solutions
            (problem_id, tag, language_id, source, source_sha256, is_primary, updated_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (problem_id, tag) DO UPDATE
        SET language_id = EXCLUDED.language_id,
            source = EXCLUDED.source,
            source_sha256 = EXCLUDED.source_sha256,
            is_primary = EXCLUDED.is_primary,
            updated_by = EXCLUDED.updated_by,
            updated_at = now()
        "#,
    )
    .bind(problem_id)
    .bind(tag)
    .bind(language_id)
    .bind(source)
    .bind(source_sha256)
    .bind(is_primary)
    .bind(updated_by)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn delete_model_solution(
    pool: &PgPool,
    problem_id: i64,
    tag: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM problem_model_solutions WHERE problem_id = $1 AND tag = $2")
        .bind(problem_id)
        .bind(tag)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct RegenJobRow {
    pub id: i64,
    pub problem_id: i64,
    pub input_name: String,
    pub language_id: i16,
    pub status: String,
    pub result: Option<hgoj_domain::JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub output: Option<String>,
    pub error_message: Option<String>,
    pub testdata_sha256: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[allow(clippy::too_many_arguments)]
pub async fn create_regen_job(
    pool: &PgPool,
    problem_id: i64,
    input_name: &str,
    language_id: i16,
    source: &str,
    source_sha256: &str,
    testdata_sha256: Option<&str>,
    created_by: i64,
) -> Result<i64, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO testdata_regen_jobs
            (problem_id, input_name, language_id, source, source_sha256, testdata_sha256, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(problem_id)
    .bind(input_name)
    .bind(language_id)
    .bind(source)
    .bind(source_sha256)
    .bind(testdata_sha256)
    .bind(created_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn get_regen_job(pool: &PgPool, id: i64) -> Result<Option<RegenJobRow>, sqlx::Error> {
    sqlx::query_as::<_, RegenJobRow>(
        "SELECT id, problem_id, input_name, language_id, status, result, time_ms, memory_kb, output, error_message, testdata_sha256, created_by, created_at, started_at, finished_at FROM testdata_regen_jobs WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list_regen_jobs(
    pool: &PgPool,
    problem_id: i64,
) -> Result<Vec<RegenJobRow>, sqlx::Error> {
    sqlx::query_as::<_, RegenJobRow>(
        "SELECT id, problem_id, input_name, language_id, status, result, time_ms, memory_kb, output, error_message, testdata_sha256, created_by, created_at, started_at, finished_at FROM testdata_regen_jobs WHERE problem_id = $1 ORDER BY id DESC LIMIT 50",
    )
    .bind(problem_id)
    .fetch_all(pool)
    .await
}

type RegenClaimRow = (i64, i64, String, i16, String, Option<String>, i32, i32, i32);

pub struct ClaimedRegenJob {
    pub id: i64,
    pub problem_id: i64,
    pub input_name: String,
    pub language_id: i16,
    pub source: String,
    pub testdata_sha256: Option<String>,
    pub judge_attempts: i32,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub dispatch_token: String,
}

pub async fn claim_next_regen_job(
    pool: &PgPool,
    worker_id: &str,
    api_instance_id: &str,
    dispatch_token: &str,
    supported_languages: &[i16],
) -> Result<Option<ClaimedRegenJob>, sqlx::Error> {
    let row: Option<RegenClaimRow> = sqlx::query_as(
        r#"
        WITH next AS (
            SELECT id FROM testdata_regen_jobs
            WHERE status = 'queued'
              AND ($4::smallint[] = '{}' OR language_id = ANY($4))
            ORDER BY id ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE testdata_regen_jobs j
        SET status = 'judging', judge_worker = $1, api_instance_id = $2,
            dispatch_token = $3, judge_attempts = judge_attempts + 1, started_at = now()
        FROM next, problems p
        WHERE j.id = next.id AND p.id = j.problem_id
        RETURNING j.id, j.problem_id, j.input_name, j.language_id, j.source,
                  j.testdata_sha256, j.judge_attempts, p.time_limit_ms, p.memory_limit_kb
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .bind(dispatch_token)
    .bind(supported_languages)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(
        |(
            id,
            problem_id,
            input_name,
            language_id,
            source,
            testdata_sha256,
            judge_attempts,
            time_limit_ms,
            memory_limit_kb,
        )| ClaimedRegenJob {
            id,
            problem_id,
            input_name,
            language_id,
            source,
            testdata_sha256,
            judge_attempts,
            time_limit_ms,
            memory_limit_kb,
            dispatch_token: dispatch_token.to_string(),
        },
    ))
}

pub async fn requeue_regen_by_token(
    pool: &PgPool,
    id: i64,
    dispatch_token: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE testdata_regen_jobs SET status = 'queued', judge_worker = NULL, api_instance_id = NULL, dispatch_token = NULL, started_at = NULL, judge_attempts = GREATEST(judge_attempts - 1, 0) WHERE id = $1 AND status = 'judging' AND dispatch_token = $2",
    )
    .bind(id)
    .bind(dispatch_token)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn reclaim_regen_jobs_for_node(
    pool: &PgPool,
    worker_id: &str,
    api_instance_id: &str,
    max_attempts: i32,
) -> Result<(u64, u64), sqlx::Error> {
    let failed = sqlx::query(
        r#"
        UPDATE testdata_regen_jobs
        SET status = 'failed', result = 'internal_error',
            error_message = '判题节点多次中断，造数据失败',
            dispatch_token = NULL, finished_at = now()
        WHERE status = 'judging' AND judge_worker = $1 AND api_instance_id = $2
          AND judge_attempts >= $3
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    let requeued = sqlx::query(
        r#"
        UPDATE testdata_regen_jobs
        SET status = 'queued', judge_worker = NULL, api_instance_id = NULL,
            dispatch_token = NULL, started_at = NULL
        WHERE status = 'judging' AND judge_worker = $1 AND api_instance_id = $2
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .execute(pool)
    .await?
    .rows_affected();

    Ok((requeued, failed))
}

pub async fn recover_stale_regen_jobs(
    pool: &PgPool,
    alive_nodes: &[String],
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE testdata_regen_jobs SET status = 'queued', judge_worker = NULL, api_instance_id = NULL, dispatch_token = NULL, started_at = NULL WHERE status = 'judging' AND (judge_worker IS NULL OR NOT (judge_worker = ANY($1)))",
    )
    .bind(alive_nodes)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

#[allow(clippy::too_many_arguments)]
pub async fn finish_regen_job(
    pool: &PgPool,
    id: i64,
    dispatch_token: &str,
    result: hgoj_domain::JudgeResult,
    time_ms: i32,
    memory_kb: i32,
    output: Option<&str>,
    error_message: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE testdata_regen_jobs SET status = 'finished', result = $3, time_ms = $4, memory_kb = $5, output = $6, error_message = $7, dispatch_token = NULL, finished_at = now() WHERE id = $1 AND status = 'judging' AND dispatch_token = $2",
    )
    .bind(id)
    .bind(dispatch_token)
    .bind(result)
    .bind(time_ms)
    .bind(memory_kb)
    .bind(output)
    .bind(error_message)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn fail_regen_job(
    pool: &PgPool,
    id: i64,
    dispatch_token: Option<&str>,
    message: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE testdata_regen_jobs SET status = 'failed', result = 'internal_error', error_message = $2, dispatch_token = NULL, finished_at = now() WHERE id = $1 AND ($3::text IS NULL OR (status = 'judging' AND dispatch_token = $3))",
    )
    .bind(id)
    .bind(message)
    .bind(dispatch_token)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}
