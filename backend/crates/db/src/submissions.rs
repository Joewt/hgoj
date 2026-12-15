use crate::models::{ClaimedJudgeJob, SubmissionDetailRow};
use crate::search::like_pattern;
use chrono::{DateTime, Utc};
use hgoj_domain::{
    JudgeCaseDetail, JudgeResult, ScoringMode, ScoringRule, SubmissionStatus, SubtaskResult,
    SubtaskSpec,
};
use sqlx::types::Json;
use sqlx::PgPool;

/// Columns returned by `claim_next_submission` when a queued submission is claimed.
type ClaimedSubmissionRow = (
    i64,
    i64,
    i64,
    Option<i64>,
    i16,
    i32,
    DateTime<Utc>,
    Option<i64>,
);

/// Columns returned by `finish_submission` before the job is re-assembled.
type FinishedSubmissionRow = (
    i64,
    i64,
    Option<i64>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<i64>,
);

pub struct CreateSubmissionInput<'a> {
    pub user_id: i64,
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub language_id: i16,
    pub source: &'a str,
    pub ip: Option<&'a str>,
    pub priority: i16,
    pub virtual_round_id: Option<i64>,
    pub homework_id: Option<i64>,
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
    pub query: Option<&'a str>,
    /// `None` hides every virtual submission; `Some(round)` selects one virtual round only.
    pub virtual_round_id: Option<i64>,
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
    pub score: f64,
    pub score_max: i32,
    pub subtask_scores: Vec<SubtaskResult>,
    pub compile_output: Option<String>,
    pub runtime_output: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FinishedSubmissionMeta {
    pub user_id: i64,
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub queued_at: DateTime<Utc>,
    pub judge_started_at: Option<DateTime<Utc>>,
    pub newly_solved: bool,
    pub virtual_round_id: Option<i64>,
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
            user_id, problem_id, contest_id, language_id, status, code_length, ip, priority,
            virtual_round_id, homework_id
        )
        VALUES ($1, $2, $3, $4, 'queued', $5, $6::inet, $7, $8, $9)
        RETURNING id
        "#,
    )
    .bind(input.user_id)
    .bind(input.problem_id)
    .bind(input.contest_id)
    .bind(input.language_id)
    .bind(code_length)
    .bind(input.ip)
    .bind(input.priority)
    .bind(input.virtual_round_id)
    .bind(input.homework_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO submission_sources (submission_id, source) VALUES ($1, $2)")
        .bind(id)
        .bind(input.source)
        .execute(&mut *tx)
        .await?;

    if input.virtual_round_id.is_none() {
        sqlx::query("UPDATE problems SET submission_count = submission_count + 1 WHERE id = $1")
            .bind(input.problem_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO user_problem_status (user_id, problem_id, status, attempt_count, last_submitted_at)
            VALUES ($1, $2, 'attempted', 1, now())
            ON CONFLICT (user_id, problem_id) DO UPDATE
            SET
                attempt_count = user_problem_status.attempt_count + 1,
                last_submitted_at = now()
            "#,
        )
        .bind(input.user_id)
        .bind(input.problem_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(id)
}

/// Atomically claim the next queued submission using PostgreSQL FOR UPDATE SKIP LOCKED,
/// preferring problems already cached on the target judge node.
pub async fn claim_next_submission(
    pool: &PgPool,
    worker_id: &str,
    api_instance_id: &str,
    dispatch_token: &str,
    supported_languages: &[i16],
    preferred_problem_ids: &[i64],
) -> Result<Option<ClaimedJudgeJob>, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let claimed: Option<ClaimedSubmissionRow> = sqlx::query_as(
        r#"
        WITH next AS (
            SELECT id
            FROM submissions
            WHERE status = 'queued'
              AND ($4::smallint[] = '{}' OR language_id = ANY($4))
            ORDER BY
                priority DESC,
                CASE WHEN problem_id = ANY($5) THEN 0 ELSE 1 END ASC,
                id ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE submissions s
        SET
            status = 'judging',
            judge_started_at = now(),
            judge_worker = $1,
            api_instance_id = $2,
            dispatch_token = $3,
            judge_attempts = judge_attempts + 1
        FROM next
        WHERE s.id = next.id
        RETURNING s.id, s.user_id, s.problem_id, s.contest_id, s.language_id, s.judge_attempts, s.queued_at, s.virtual_round_id
        "#,
    )
    .bind(worker_id)
    .bind(api_instance_id)
    .bind(dispatch_token)
    .bind(supported_languages)
    .bind(preferred_problem_ids)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((
        id,
        user_id,
        problem_id,
        contest_id,
        language_id,
        judge_attempts,
        queued_at,
        virtual_round_id,
    )) = claimed
    else {
        tx.commit().await?;
        return Ok(None);
    };

    let (source,): (String,) =
        sqlx::query_as("SELECT source FROM submission_sources WHERE submission_id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;

    let (time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256, testdata_sha256): (
        i32,
        i32,
        bool,
        String,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256, testdata_sha256 FROM problems WHERE id = $1",
    )
    .bind(problem_id)
    .fetch_one(&mut *tx)
    .await?;

    let subtask_rows: Vec<(String, i32, Vec<String>)> = sqlx::query_as(
        "SELECT key, points, depends_on FROM problem_subtasks WHERE problem_id = $1 ORDER BY ordinal ASC, key ASC",
    )
    .bind(problem_id)
    .fetch_all(&mut *tx)
    .await?;
    let case_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT subtask_key, case_name FROM problem_subtask_cases WHERE problem_id = $1 ORDER BY case_name ASC",
    )
    .bind(problem_id)
    .fetch_all(&mut *tx)
    .await?;
    let subtasks: Vec<SubtaskSpec> = subtask_rows
        .into_iter()
        .map(|(key, points, depends_on)| SubtaskSpec {
            cases: case_rows
                .iter()
                .filter(|(sub, _)| *sub == key)
                .map(|(_, case)| case.clone())
                .collect(),
            key,
            points,
            depends_on,
        })
        .collect();

    let contest_scoring_rule: Option<ScoringRule> = match contest_id {
        Some(cid) => {
            sqlx::query_scalar("SELECT scoring_rule FROM contests WHERE id = $1")
                .bind(cid)
                .fetch_optional(&mut *tx)
                .await?
        }
        None => None,
    };
    let scoring_mode = if !subtasks.is_empty() {
        Some(ScoringMode::Subtask)
    } else {
        contest_scoring_rule.map(|rule| match rule {
            ScoringRule::Acm => ScoringMode::Acm,
            ScoringRule::Oi => ScoringMode::Oi,
            ScoringRule::Leetcode => ScoringMode::Leetcode,
        })
    };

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
        testdata_sha256,
        judge_attempts,
        dispatch_token: dispatch_token.to_string(),
        queued_at,
        scoring_mode,
        subtasks,
        virtual_round_id,
    }))
}

/// Immediately requeue a claimed submission if WS dispatch failed or node rejected it.
pub async fn requeue_submission_by_token(
    pool: &PgPool,
    submission_id: i64,
    dispatch_token: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'queued',
            judge_worker = NULL,
            api_instance_id = NULL,
            dispatch_token = NULL,
            judge_started_at = NULL,
            judge_attempts = GREATEST(judge_attempts - 1, 0)
        WHERE id = $1
          AND status = 'judging'
          AND dispatch_token = $2
        "#,
    )
    .bind(submission_id)
    .bind(dispatch_token)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// Reclaim in-flight submissions belonging to a specific disconnected judge node.
pub async fn reclaim_submissions_for_node(
    pool: &PgPool,
    worker_id: &str,
    api_instance_id: &str,
    max_attempts: i32,
) -> Result<(u64, u64), sqlx::Error> {
    let requeued = sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'queued',
            judge_worker = NULL,
            api_instance_id = NULL,
            dispatch_token = NULL,
            judge_started_at = NULL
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
        UPDATE submissions
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = '判题节点断开连接且达到最大重试次数',
            dispatch_token = NULL,
            judged_at = now()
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

/// Reclaim orphaned judging submissions whose owning API replica or judge node died, or exceeded lease timeout.
pub async fn reclaim_orphaned_submissions(
    pool: &PgPool,
    alive_api_instances: &[String],
    alive_nodes: &[String],
    lease_seconds: i32,
    max_attempts: i32,
) -> Result<(u64, u64), sqlx::Error> {
    let requeued = sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'queued',
            judge_worker = NULL,
            api_instance_id = NULL,
            dispatch_token = NULL,
            judge_started_at = NULL
        WHERE status = 'judging'
          AND judge_attempts < $4
          AND (
              judge_started_at < now() - make_interval(secs => $3)
              OR (api_instance_id IS NOT NULL AND NOT (api_instance_id = ANY($1)) AND judge_started_at < now() - interval '15 seconds')
              OR (judge_worker IS NOT NULL AND NOT (judge_worker = ANY($2)) AND judge_started_at < now() - interval '25 seconds')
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
        UPDATE submissions
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = '判题节点超时或离线且达到最大重试次数',
            dispatch_token = NULL,
            judged_at = now()
        WHERE status = 'judging'
          AND judge_attempts >= $4
          AND (
              judge_started_at < now() - make_interval(secs => $3)
              OR (api_instance_id IS NOT NULL AND NOT (api_instance_id = ANY($1)) AND judge_started_at < now() - interval '15 seconds')
              OR (judge_worker IS NOT NULL AND NOT (judge_worker = ANY($2)) AND judge_started_at < now() - interval '25 seconds')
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

pub async fn has_queued_submissions(pool: &PgPool) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM submissions WHERE status = 'queued')")
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

/// Persist final judge results with Fencing Token idempotency & lock-free incremental counter update.
/// Returns `Ok(None)` if the dispatch_token is stale (already reassigned or finished).
pub async fn finish_submission(
    pool: &PgPool,
    input: FinishSubmissionInput,
    dispatch_token: &str,
) -> Result<Option<FinishedSubmissionMeta>, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let updated: Option<FinishedSubmissionRow> = sqlx::query_as(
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
                score = $10::numeric(7,2),
                score_max = $11,
                subtask_scores = $12,
                dispatch_token = NULL,
                judged_at = now()
            WHERE id = $1
              AND status = 'judging'
              AND dispatch_token = $13
            RETURNING user_id, problem_id, contest_id, queued_at, judge_started_at, virtual_round_id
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
    .bind(input.score)
    .bind(input.score_max)
    .bind(Json(&input.subtask_scores))
    .bind(dispatch_token)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((user_id, problem_id, contest_id, queued_at, judge_started_at, virtual_round_id)) =
        updated
    else {
        tx.commit().await?;
        return Ok(None);
    };

    let mut newly_solved = false;
    let full_score = input.score_max > 0 && input.score >= input.score_max as f64 - 1e-9;
    if virtual_round_id.is_none() && (input.result == JudgeResult::Accepted || full_score) {
        sqlx::query("UPDATE problems SET accepted_count = accepted_count + 1 WHERE id = $1")
            .bind(problem_id)
            .execute(&mut *tx)
            .await?;

        let prev_status: Option<(hgoj_domain::UserProblemSolveStatus,)> = sqlx::query_as(
            "SELECT status FROM user_problem_status WHERE user_id = $1 AND problem_id = $2 FOR UPDATE",
        )
        .bind(user_id)
        .bind(problem_id)
        .fetch_optional(&mut *tx)
        .await?;

        newly_solved = prev_status
            .map(|(st,)| st != hgoj_domain::UserProblemSolveStatus::Solved)
            .unwrap_or(true);

        sqlx::query(
            r#"
            INSERT INTO user_problem_status (user_id, problem_id, status, attempt_count, first_ac_at, last_submitted_at)
            VALUES ($1, $2, 'solved', 1, now(), now())
            ON CONFLICT (user_id, problem_id) DO UPDATE
            SET
                status = 'solved',
                first_ac_at = COALESCE(user_problem_status.first_ac_at, now())
            "#,
        )
        .bind(user_id)
        .bind(problem_id)
        .execute(&mut *tx)
        .await?;
    } else if virtual_round_id.is_none() {
        sqlx::query(
            r#"
            INSERT INTO user_problem_status (user_id, problem_id, status, attempt_count, last_submitted_at)
            VALUES ($1, $2, 'attempted', 1, now())
            ON CONFLICT (user_id, problem_id) DO NOTHING
            "#,
        )
        .bind(user_id)
        .bind(problem_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(Some(FinishedSubmissionMeta {
        user_id,
        problem_id,
        contest_id,
        queued_at,
        judge_started_at,
        newly_solved,
        virtual_round_id,
    }))
}

pub async fn fail_submission(
    pool: &PgPool,
    submission_id: i64,
    dispatch_token: Option<&str>,
    error_message: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE submissions
        SET
            status = 'failed',
            result = 'internal_error',
            error_message = $2,
            dispatch_token = NULL,
            judged_at = now()
        WHERE id = $1
          AND ($3::text IS NULL OR (status = 'judging' AND dispatch_token = $3))
        "#,
    )
    .bind(submission_id)
    .bind(error_message)
    .bind(dispatch_token)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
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
            c.scoring_rule AS contest_scoring_rule,
            c.start_at AS contest_start_at,
            c.end_at AS contest_end_at,
            c.freeze_minutes AS contest_freeze_minutes,
            c.unfrozen_at AS contest_unfrozen_at,
            c.rule_config AS contest_rule_config,
            s.language_id,
            l.code AS language_code,
            l.name AS language_name,
            s.status,
            s.result,
            s.time_ms,
            s.memory_kb,
            s.pass_rate::float8 AS pass_rate,
            s.score::float8 AS score,
            s.score_max,
            s.subtask_scores,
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
    let trimmed_q = filter.query.map(str::trim).filter(|s| !s.is_empty());
    let exact_id = trimmed_q.and_then(|q| {
        q.trim_start_matches('#')
            .parse::<i64>()
            .ok()
            .filter(|&id| id > 0)
    });
    // Pure numeric input uses primary-key fast path only, avoiding full scans on large submission tables.
    let pattern = if exact_id.is_some() {
        None
    } else {
        trimmed_q.map(like_pattern)
    };
    // Username box accepts partial usernames or nicknames, matching the UI expectation.
    let username_pattern = filter
        .username
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(like_pattern);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM submissions s
        JOIN users u ON u.id = s.user_id
        JOIN problems p ON p.id = s.problem_id
        WHERE s.virtual_round_id IS NOT DISTINCT FROM $12
          AND ($1 OR p.is_visible = true OR s.user_id = $2)
          AND ($3::bigint IS NULL OR s.user_id = $3)
          AND ($4::text IS NULL OR u.username::text ILIKE $4 OR u.nickname ILIKE $4)
          AND ($5::bigint IS NULL OR s.problem_id = $5)
          AND ($6::bigint IS NULL OR s.contest_id = $6)
          AND ($7::smallint IS NULL OR s.language_id = $7)
          AND ($8::submission_status IS NULL OR s.status = $8)
          AND ($9::judge_result IS NULL OR s.result = $9)
          AND ($10::bigint IS NULL OR s.id = $10)
          AND (
              $11::text IS NULL
              OR u.username::text ILIKE $11
              OR u.nickname ILIKE $11
              OR p.title ILIKE $11
          )
        "#,
    )
    .bind(filter.include_hidden_problems)
    .bind(filter.viewer_user_id)
    .bind(filter.user_id)
    .bind(username_pattern.as_deref())
    .bind(filter.problem_id)
    .bind(filter.contest_id)
    .bind(filter.language_id)
    .bind(filter.status)
    .bind(filter.result)
    .bind(exact_id)
    .bind(pattern.as_deref())
    .bind(filter.virtual_round_id)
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
            c.scoring_rule AS contest_scoring_rule,
            c.start_at AS contest_start_at,
            c.end_at AS contest_end_at,
            c.freeze_minutes AS contest_freeze_minutes,
            c.unfrozen_at AS contest_unfrozen_at,
            c.rule_config AS contest_rule_config,
            s.language_id,
            l.code AS language_code,
            l.name AS language_name,
            s.status,
            s.result,
            s.time_ms,
            s.memory_kb,
            s.pass_rate::float8 AS pass_rate,
            s.score::float8 AS score,
            s.score_max,
            s.subtask_scores,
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
        WHERE s.virtual_round_id IS NOT DISTINCT FROM $12
          AND ($1 OR p.is_visible = true OR s.user_id = $2)
          AND ($3::bigint IS NULL OR s.user_id = $3)
          AND ($4::text IS NULL OR u.username::text ILIKE $4 OR u.nickname ILIKE $4)
          AND ($5::bigint IS NULL OR s.problem_id = $5)
          AND ($6::bigint IS NULL OR s.contest_id = $6)
          AND ($7::smallint IS NULL OR s.language_id = $7)
          AND ($8::submission_status IS NULL OR s.status = $8)
          AND ($9::judge_result IS NULL OR s.result = $9)
          AND ($10::bigint IS NULL OR s.id = $10)
          AND (
              $11::text IS NULL
              OR u.username::text ILIKE $11
              OR u.nickname ILIKE $11
              OR p.title ILIKE $11
          )
        ORDER BY s.id DESC
        LIMIT $13 OFFSET $14
        "#,
    )
    .bind(filter.include_hidden_problems)
    .bind(filter.viewer_user_id)
    .bind(filter.user_id)
    .bind(username_pattern.as_deref())
    .bind(filter.problem_id)
    .bind(filter.contest_id)
    .bind(filter.language_id)
    .bind(filter.status)
    .bind(filter.result)
    .bind(exact_id)
    .bind(pattern.as_deref())
    .bind(filter.virtual_round_id)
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
    let affected: Vec<(i64, i64)> = match scope {
        "submission" => {
            sqlx::query_as(
                r#"
            UPDATE submissions
            SET status = 'queued', result = NULL, time_ms = NULL, memory_kb = NULL,
                pass_rate = NULL, score = NULL, score_max = NULL, subtask_scores = NULL, judge_detail = '[]'::jsonb, compile_output = NULL,
                runtime_output = NULL, error_message = NULL, judge_worker = NULL,
                api_instance_id = NULL, dispatch_token = NULL,
                judge_started_at = NULL, judged_at = NULL, priority = 10, judge_attempts = 0
            WHERE id = $1 AND virtual_round_id IS NULL
            RETURNING user_id, problem_id
            "#,
            )
            .bind(target_id)
            .fetch_all(&mut *tx)
            .await?
        }
        "problem" => {
            sqlx::query_as(
                r#"
            UPDATE submissions
            SET status = 'queued', result = NULL, time_ms = NULL, memory_kb = NULL,
                pass_rate = NULL, score = NULL, score_max = NULL, subtask_scores = NULL, judge_detail = '[]'::jsonb, compile_output = NULL,
                runtime_output = NULL, error_message = NULL, judge_worker = NULL,
                api_instance_id = NULL, dispatch_token = NULL,
                judge_started_at = NULL, judged_at = NULL, priority = 0, judge_attempts = 0
            WHERE problem_id = $1 AND virtual_round_id IS NULL
            RETURNING user_id, problem_id
            "#,
            )
            .bind(target_id)
            .fetch_all(&mut *tx)
            .await?
        }
        "contest" => {
            sqlx::query_as(
                r#"
            UPDATE submissions
            SET status = 'queued', result = NULL, time_ms = NULL, memory_kb = NULL,
                pass_rate = NULL, score = NULL, score_max = NULL, subtask_scores = NULL, judge_detail = '[]'::jsonb, compile_output = NULL,
                runtime_output = NULL, error_message = NULL, judge_worker = NULL,
                api_instance_id = NULL, dispatch_token = NULL,
                judge_started_at = NULL, judged_at = NULL, priority = 0, judge_attempts = 0
            WHERE contest_id = $1 AND virtual_round_id IS NULL
            RETURNING user_id, problem_id
            "#,
            )
            .bind(target_id)
            .fetch_all(&mut *tx)
            .await?
        }
        _ => Vec::new(),
    };

    let rows = affected.len() as u64;
    if rows > 0 {
        let mut unique_pids: Vec<i64> = affected.iter().map(|(_, p)| *p).collect();
        unique_pids.sort_unstable();
        unique_pids.dedup();
        sqlx::query(
            r#"
            UPDATE problems p
            SET
                submission_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id AND s.virtual_round_id IS NULL),
                accepted_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id AND s.result = 'accepted' AND s.virtual_round_id IS NULL)
            WHERE p.id = ANY($1)
            "#,
        )
        .bind(&unique_pids)
        .execute(&mut *tx)
        .await?;

        let mut unique_pairs: Vec<(i64, i64)> = affected;
        unique_pairs.sort_unstable();
        unique_pairs.dedup();
        let pair_users: Vec<i64> = unique_pairs.iter().map(|(u, _)| *u).collect();
        let pair_problems: Vec<i64> = unique_pairs.iter().map(|(_, p)| *p).collect();

        // Recalculate user_problem_status for all affected (user_id, problem_id) pairs so
        // rejudging an AC submission downgrades status to 'attempted' unless another AC remains.
        sqlx::query(
            r#"
            INSERT INTO user_problem_status (user_id, problem_id, status, attempt_count, first_ac_at, last_submitted_at)
            SELECT
                s.user_id,
                s.problem_id,
                CASE WHEN bool_or(s.result = 'accepted' AND s.virtual_round_id IS NULL) THEN 'solved'::user_problem_solve_status
                     ELSE 'attempted'::user_problem_solve_status
                END AS status,
                COUNT(*)::int AS attempt_count,
                MIN(COALESCE(s.judged_at, s.queued_at)) FILTER (WHERE s.result = 'accepted' AND s.virtual_round_id IS NULL) AS first_ac_at,
                MAX(s.queued_at) AS last_submitted_at
            FROM submissions s
            JOIN unnest($1::bigint[], $2::bigint[]) AS pairs(u_id, p_id)
              ON s.user_id = pairs.u_id AND s.problem_id = pairs.p_id
            WHERE s.virtual_round_id IS NULL
            GROUP BY s.user_id, s.problem_id
            ON CONFLICT (user_id, problem_id) DO UPDATE
            SET
                status = EXCLUDED.status,
                attempt_count = EXCLUDED.attempt_count,
                first_ac_at = EXCLUDED.first_ac_at,
                last_submitted_at = EXCLUDED.last_submitted_at
            "#,
        )
        .bind(&pair_users)
        .bind(&pair_problems)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(rows)
}
