use crate::models::{ClaimedJudgeJob, SubmissionDetailRow};
use hgoj_domain::{JudgeCaseDetail, JudgeResult, SubmissionEvent, SubmissionStatus};
use sqlx::types::Json;
use sqlx::PgPool;

pub struct CreateSubmissionInput<'a> {
    pub user_id: i64,
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub language_id: i16,
    pub source: &'a str,
    pub ip: Option<&'a str>,
}

pub struct ListSubmissionsFilter<'a> {
    pub include_hidden_problems: bool,
    pub viewer_user_id: Option<i64>,
    pub user_id: Option<i64>,
    pub username: Option<&'a str>,
    pub problem_id: Option<i64>,
    pub contest_id: Option<i64>,
    pub language_id: Option<i16>,
    pub status: Option<SubmissionStatus>,
    pub result: Option<JudgeResult>,
    pub page: i64,
    pub page_size: i64,
}

pub struct FinishSubmissionInput {
    pub submission_id: i64,
    pub problem_id: i64,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
    pub pass_rate: Option<f64>,
    pub judge_detail: Vec<JudgeCaseDetail>,
    pub compile_output: Option<String>,
    pub runtime_output: Option<String>,
    pub error_message: Option<String>,
}

pub async fn create_submission(
    pool: &PgPool,
    input: CreateSubmissionInput<'_>,
) -> Result<i64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let code_length = input.source.len() as i32;

    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO submissions (
            user_id, problem_id, contest_id, language_id, status, code_length, ip
        )
        VALUES ($1, $2, $3, $4, 'queued', $5, $6::inet)
        RETURNING id
        "#,
    )
    .bind(input.user_id)
    .bind(input.problem_id)
    .bind(input.contest_id)
    .bind(input.language_id)
    .bind(code_length)
    .bind(input.ip)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO submission_sources (submission_id, source) VALUES ($1, $2)")
        .bind(id)
        .bind(input.source)
        .execute(&mut *tx)
        .await?;

    sqlx::query("UPDATE problems SET submission_count = submission_count + 1 WHERE id = $1")
        .bind(input.problem_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("SELECT pg_notify('new_submission', $1)")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(id)
}

/// Atomically claim the next queued submission using PostgreSQL FOR UPDATE SKIP LOCKED.
pub async fn claim_next_submission(
    pool: &PgPool,
    worker_id: &str,
) -> Result<Option<ClaimedJudgeJob>, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let claimed: Option<(i64, i64, i64, Option<i64>, i16, i32)> = sqlx::query_as(
        r#"
        WITH next AS (
            SELECT id
            FROM submissions
            WHERE status = 'queued'
            ORDER BY priority DESC, id ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE submissions s
        SET
            status = 'judging',
            judge_started_at = now(),
            judge_worker = $1,
            judge_attempts = judge_attempts + 1
        FROM next
        WHERE s.id = next.id
        RETURNING s.id, s.user_id, s.problem_id, s.contest_id, s.language_id, s.judge_attempts
        "#,
    )
    .bind(worker_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((id, user_id, problem_id, contest_id, language_id, judge_attempts)) = claimed else {
        tx.commit().await?;
        return Ok(None);
    };

    let (source,): (String,) =
        sqlx::query_as("SELECT source FROM submission_sources WHERE submission_id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;

    let (time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256): (
        i32,
        i32,
        bool,
        String,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256 FROM problems WHERE id = $1",
    )
    .bind(problem_id)
    .fetch_one(&mut *tx)
    .await?;

    let event = SubmissionEvent {
        id,
        status: SubmissionStatus::Judging,
        result: None,
        time_ms: None,
        memory_kb: None,
        pass_rate: None,
        judge_detail: vec![],
        compile_output: None,
        runtime_output: None,
        error_message: None,
    };
    if let Ok(payload) = serde_json::to_string(&event) {
        let _ = sqlx::query("SELECT pg_notify('submission_events', $1)")
            .bind(payload)
            .execute(&mut *tx)
            .await;
    }

    tx.commit().await?;

    Ok(Some(ClaimedJudgeJob {
        id,
        user_id,
        problem_id,
        contest_id,
        language_id,
        source,
        time_limit_ms,
        memory_limit_kb,
        is_special_judge,
        spj_type,
        spj_sha256,
        judge_attempts,
    }))
}

/// Reclaim stale judging jobs whose worker crashed or timed out.
pub async fn reclaim_stale_submissions(
    pool: &PgPool,
    lease_minutes: i32,
    max_attempts: i32,
) -> Result<(u64, u64), sqlx::Error> {
    let requeued = sqlx::query(
        r#"
        UPDATE submissions
        SET status = 'queued', judge_worker = NULL, judge_started_at = NULL
        WHERE status = 'judging'
          AND judge_started_at < now() - make_interval(mins => $1)
          AND judge_attempts < $2
        "#,
    )
    .bind(lease_minutes)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    let failed = sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = '判题节点超时且达到最大重试次数',
            judged_at = now()
        WHERE status = 'judging'
          AND judge_started_at < now() - make_interval(mins => $1)
          AND judge_attempts >= $2
        "#,
    )
    .bind(lease_minutes)
    .bind(max_attempts)
    .execute(pool)
    .await?
    .rows_affected();

    Ok((requeued, failed))
}

/// Persist final judge results, keep problem counters consistent, and notify SSE subscribers.
pub async fn finish_submission(
    pool: &PgPool,
    input: FinishSubmissionInput,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'finished',
            result = $2,
            time_ms = $3,
            memory_kb = $4,
            pass_rate = $5::numeric(5,4),
            judge_detail = $6,
            compile_output = $7,
            runtime_output = $8,
            error_message = $9,
            judged_at = now()
        WHERE id = $1
        "#,
    )
    .bind(input.submission_id)
    .bind(input.result)
    .bind(input.time_ms)
    .bind(input.memory_kb)
    .bind(input.pass_rate)
    .bind(Json(&input.judge_detail))
    .bind(input.compile_output.as_deref())
    .bind(input.runtime_output.as_deref())
    .bind(input.error_message.as_deref())
    .execute(&mut *tx)
    .await?;

    // Recompute accepted_count accurately for this problem (handles rejudge cleanly too).
    sqlx::query(
        r#"
        UPDATE problems p
        SET
            submission_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id),
            accepted_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id AND s.result = 'accepted')
        WHERE p.id = $1
        "#,
    )
    .bind(input.problem_id)
    .execute(&mut *tx)
    .await?;

    let event = SubmissionEvent {
        id: input.submission_id,
        status: SubmissionStatus::Finished,
        result: Some(input.result),
        time_ms: Some(input.time_ms),
        memory_kb: Some(input.memory_kb),
        pass_rate: input.pass_rate,
        judge_detail: input.judge_detail,
        compile_output: input.compile_output,
        runtime_output: input.runtime_output,
        error_message: input.error_message,
    };

    // PostgreSQL NOTIFY payload limit is 8000 bytes; send compact event if detail is large.
    let payload = match serde_json::to_string(&event) {
        Ok(s) if s.len() <= 7500 => s,
        _ => serde_json::to_string(&SubmissionEvent {
            id: event.id,
            status: event.status,
            result: event.result,
            time_ms: event.time_ms,
            memory_kb: event.memory_kb,
            pass_rate: event.pass_rate,
            judge_detail: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: event.error_message,
        })
        .unwrap_or_default(),
    };

    if !payload.is_empty() {
        let _ = sqlx::query("SELECT pg_notify('submission_events', $1)")
            .bind(payload)
            .execute(&mut *tx)
            .await;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn fail_submission(
    pool: &PgPool,
    submission_id: i64,
    error_message: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = $2,
            judged_at = now()
        WHERE id = $1
        "#,
    )
    .bind(submission_id)
    .bind(error_message)
    .execute(&mut *tx)
    .await?;

    let event = SubmissionEvent {
        id: submission_id,
        status: SubmissionStatus::Failed,
        result: Some(JudgeResult::InternalError),
        time_ms: None,
        memory_kb: None,
        pass_rate: None,
        judge_detail: vec![],
        compile_output: None,
        runtime_output: None,
        error_message: Some(error_message.to_string()),
    };
    if let Ok(payload) = serde_json::to_string(&event) {
        if payload.len() <= 7500 {
            let _ = sqlx::query("SELECT pg_notify('submission_events', $1)")
                .bind(payload)
                .execute(&mut *tx)
                .await;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub async fn get_submission_detail(
    pool: &PgPool,
    id: i64,
) -> Result<Option<SubmissionDetailRow>, sqlx::Error> {
    sqlx::query_as::<_, SubmissionDetailRow>(
        r#"
        SELECT
            s.id,
            s.user_id,
            u.username::text AS username,
            u.nickname,
            s.problem_id,
            p.title AS problem_title,
            p.is_visible AS problem_is_visible,
            s.contest_id,
            c.created_by AS contest_created_by,
            s.language_id,
            l.code AS language_code,
            l.name AS language_name,
            s.status,
            s.result,
            s.time_ms,
            s.memory_kb,
            s.pass_rate::float8 AS pass_rate,
            s.code_length,
            s.judge_detail,
            s.compile_output,
            s.runtime_output,
            s.error_message,
            s.queued_at,
            s.judge_started_at,
            s.judged_at
        FROM submissions s
        JOIN users u ON u.id = s.user_id
        JOIN problems p ON p.id = s.problem_id
        JOIN languages l ON l.id = s.language_id
        LEFT JOIN contests c ON c.id = s.contest_id
        WHERE s.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn get_submission_source(
    pool: &PgPool,
    submission_id: i64,
) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT source FROM submission_sources WHERE submission_id = $1")
            .bind(submission_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(s,)| s))
}

pub async fn list_submissions(
    pool: &PgPool,
    filter: ListSubmissionsFilter<'_>,
) -> Result<(Vec<SubmissionDetailRow>, i64), sqlx::Error> {
    let offset = (filter.page - 1).max(0) * filter.page_size;

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM submissions s
        JOIN users u ON u.id = s.user_id
        JOIN problems p ON p.id = s.problem_id
        WHERE ($1 OR p.is_visible = true OR s.user_id = $2)
          AND ($3::bigint IS NULL OR s.user_id = $3)
          AND ($4::text IS NULL OR u.username = $4::citext)
          AND ($5::bigint IS NULL OR s.problem_id = $5)
          AND ($6::bigint IS NULL OR s.contest_id = $6)
          AND ($7::smallint IS NULL OR s.language_id = $7)
          AND ($8::submission_status IS NULL OR s.status = $8)
          AND ($9::judge_result IS NULL OR s.result = $9)
        "#,
    )
    .bind(filter.include_hidden_problems)
    .bind(filter.viewer_user_id)
    .bind(filter.user_id)
    .bind(filter.username)
    .bind(filter.problem_id)
    .bind(filter.contest_id)
    .bind(filter.language_id)
    .bind(filter.status)
    .bind(filter.result)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, SubmissionDetailRow>(
        r#"
        SELECT
            s.id,
            s.user_id,
            u.username::text AS username,
            u.nickname,
            s.problem_id,
            p.title AS problem_title,
            p.is_visible AS problem_is_visible,
            s.contest_id,
            c.created_by AS contest_created_by,
            s.language_id,
            l.code AS language_code,
            l.name AS language_name,
            s.status,
            s.result,
            s.time_ms,
            s.memory_kb,
            s.pass_rate::float8 AS pass_rate,
            s.code_length,
            '[]'::jsonb AS judge_detail,
            NULL::text AS compile_output,
            NULL::text AS runtime_output,
            NULL::text AS error_message,
            s.queued_at,
            s.judge_started_at,
            s.judged_at
        FROM submissions s
        JOIN users u ON u.id = s.user_id
        JOIN problems p ON p.id = s.problem_id
        JOIN languages l ON l.id = s.language_id
        LEFT JOIN contests c ON c.id = s.contest_id
        WHERE ($1 OR p.is_visible = true OR s.user_id = $2)
          AND ($3::bigint IS NULL OR s.user_id = $3)
          AND ($4::text IS NULL OR u.username = $4::citext)
          AND ($5::bigint IS NULL OR s.problem_id = $5)
          AND ($6::bigint IS NULL OR s.contest_id = $6)
          AND ($7::smallint IS NULL OR s.language_id = $7)
          AND ($8::submission_status IS NULL OR s.status = $8)
          AND ($9::judge_result IS NULL OR s.result = $9)
        ORDER BY s.id DESC
        LIMIT $10 OFFSET $11
        "#,
    )
    .bind(filter.include_hidden_problems)
    .bind(filter.viewer_user_id)
    .bind(filter.user_id)
    .bind(filter.username)
    .bind(filter.problem_id)
    .bind(filter.contest_id)
    .bind(filter.language_id)
    .bind(filter.status)
    .bind(filter.result)
    .bind(filter.page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn rejudge_by_scope(
    pool: &PgPool,
    scope: &str,
    target_id: i64,
) -> Result<u64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let rows = match scope {
        "submission" => sqlx::query(
            r#"
            UPDATE submissions
            SET status = 'queued', result = NULL, time_ms = NULL, memory_kb = NULL,
                pass_rate = NULL, judge_detail = '[]'::jsonb, compile_output = NULL,
                runtime_output = NULL, error_message = NULL, judge_worker = NULL,
                judge_started_at = NULL, judged_at = NULL
            WHERE id = $1
            "#,
        )
        .bind(target_id)
        .execute(&mut *tx)
        .await?
        .rows_affected(),
        "problem" => sqlx::query(
            r#"
            UPDATE submissions
            SET status = 'queued', result = NULL, time_ms = NULL, memory_kb = NULL,
                pass_rate = NULL, judge_detail = '[]'::jsonb, compile_output = NULL,
                runtime_output = NULL, error_message = NULL, judge_worker = NULL,
                judge_started_at = NULL, judged_at = NULL
            WHERE problem_id = $1
            "#,
        )
        .bind(target_id)
        .execute(&mut *tx)
        .await?
        .rows_affected(),
        "contest" => sqlx::query(
            r#"
            UPDATE submissions
            SET status = 'queued', result = NULL, time_ms = NULL, memory_kb = NULL,
                pass_rate = NULL, judge_detail = '[]'::jsonb, compile_output = NULL,
                runtime_output = NULL, error_message = NULL, judge_worker = NULL,
                judge_started_at = NULL, judged_at = NULL
            WHERE contest_id = $1
            "#,
        )
        .bind(target_id)
        .execute(&mut *tx)
        .await?
        .rows_affected(),
        _ => 0,
    };

    if rows > 0 {
        let _ = sqlx::query("SELECT pg_notify('new_submission', 'rejudge')")
            .execute(&mut *tx)
            .await;
    }

    tx.commit().await?;
    Ok(rows)
}
