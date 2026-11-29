use crate::models::{ProblemRow, ProblemSummaryRow};
use sqlx::PgPool;

pub struct CreateProblemInput<'a> {
    pub title: &'a str,
    pub statement_md: &'a str,
    pub input_md: &'a str,
    pub output_md: &'a str,
    pub sample_input: &'a str,
    pub sample_output: &'a str,
    pub hint_md: &'a str,
    pub source: Option<&'a str>,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub is_visible: bool,
    pub created_by: Option<i64>,
}

pub struct UpdateProblemInput<'a> {
    pub title: Option<&'a str>,
    pub statement_md: Option<&'a str>,
    pub input_md: Option<&'a str>,
    pub output_md: Option<&'a str>,
    pub sample_input: Option<&'a str>,
    pub sample_output: Option<&'a str>,
    pub hint_md: Option<&'a str>,
    pub source: Option<Option<&'a str>>,
    pub time_limit_ms: Option<i32>,
    pub memory_limit_kb: Option<i32>,
    pub is_special_judge: Option<bool>,
    pub is_visible: Option<bool>,
}

pub async fn list_problems(
    pool: &PgPool,
    include_hidden: bool,
    query: Option<&str>,
    viewer_user_id: Option<i64>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<ProblemSummaryRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let pattern = query.map(|q| format!("%{}%", q.trim()));

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM problems p
        WHERE ($1 OR p.is_visible = true)
          AND ($2::text IS NULL OR p.title ILIKE $2 OR CAST(p.id AS text) = $3)
        "#,
    )
    .bind(include_hidden)
    .bind(pattern.as_deref())
    .bind(query.map(|q| q.trim()))
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, ProblemSummaryRow>(
        r#"
        SELECT
            p.id,
            p.title,
            p.time_limit_ms,
            p.memory_limit_kb,
            p.is_special_judge,
            p.is_visible,
            p.test_case_count,
            p.accepted_count,
            p.submission_count,
            CASE
                WHEN $4::bigint IS NULL THEN 'none'
                WHEN EXISTS (
                    SELECT 1 FROM submissions s
                    WHERE s.problem_id = p.id AND s.user_id = $4 AND s.result = 'accepted'
                ) THEN 'solved'
                WHEN EXISTS (
                    SELECT 1 FROM submissions s
                    WHERE s.problem_id = p.id AND s.user_id = $4
                ) THEN 'attempted'
                ELSE 'none'
            END AS user_status
        FROM problems p
        WHERE ($1 OR p.is_visible = true)
          AND ($2::text IS NULL OR p.title ILIKE $2 OR CAST(p.id AS text) = $3)
        ORDER BY p.id ASC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(include_hidden)
    .bind(pattern.as_deref())
    .bind(query.map(|q| q.trim()))
    .bind(viewer_user_id)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn get_problem_by_id(
    pool: &PgPool,
    id: i64,
    include_hidden: bool,
) -> Result<Option<ProblemRow>, sqlx::Error> {
    sqlx::query_as::<_, ProblemRow>(
        r#"
        SELECT
            id, title, statement_md, input_md, output_md, sample_input, sample_output,
            hint_md, source, time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256,
            is_visible, test_case_count, data_updated_at, accepted_count, submission_count,
            created_by, created_at, updated_at
        FROM problems
        WHERE id = $1 AND ($2 OR is_visible = true)
        "#,
    )
    .bind(id)
    .bind(include_hidden)
    .fetch_optional(pool)
    .await
}

pub async fn create_problem(
    pool: &PgPool,
    input: CreateProblemInput<'_>,
) -> Result<ProblemRow, sqlx::Error> {
    let spj_type = if input.is_special_judge { "hustoj" } else { "none" };
    sqlx::query_as::<_, ProblemRow>(
        r#"
        INSERT INTO problems (
            title, statement_md, input_md, output_md, sample_input, sample_output,
            hint_md, source, time_limit_ms, memory_limit_kb, is_special_judge, spj_type,
            is_visible, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        RETURNING
            id, title, statement_md, input_md, output_md, sample_input, sample_output,
            hint_md, source, time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256,
            is_visible, test_case_count, data_updated_at, accepted_count, submission_count,
            created_by, created_at, updated_at
        "#,
    )
    .bind(input.title)
    .bind(input.statement_md)
    .bind(input.input_md)
    .bind(input.output_md)
    .bind(input.sample_input)
    .bind(input.sample_output)
    .bind(input.hint_md)
    .bind(input.source)
    .bind(input.time_limit_ms)
    .bind(input.memory_limit_kb)
    .bind(input.is_special_judge)
    .bind(spj_type)
    .bind(input.is_visible)
    .bind(input.created_by)
    .fetch_one(pool)
    .await
}

pub async fn update_problem(
    pool: &PgPool,
    id: i64,
    input: UpdateProblemInput<'_>,
) -> Result<Option<ProblemRow>, sqlx::Error> {
    let Some(existing) = get_problem_by_id(pool, id, true).await? else {
        return Ok(None);
    };

    let source = match input.source {
        Some(v) => v.map(str::to_string),
        None => existing.source,
    };

    let updated = sqlx::query_as::<_, ProblemRow>(
        r#"
        UPDATE problems
        SET
            title = $2,
            statement_md = $3,
            input_md = $4,
            output_md = $5,
            sample_input = $6,
            sample_output = $7,
            hint_md = $8,
            source = $9,
            time_limit_ms = $10,
            memory_limit_kb = $11,
            is_special_judge = $12,
            is_visible = $13,
            updated_at = now()
        WHERE id = $1
        RETURNING
            id, title, statement_md, input_md, output_md, sample_input, sample_output,
            hint_md, source, time_limit_ms, memory_limit_kb, is_special_judge, spj_type, spj_sha256,
            is_visible, test_case_count, data_updated_at, accepted_count, submission_count,
            created_by, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(input.title.unwrap_or(&existing.title))
    .bind(input.statement_md.unwrap_or(&existing.statement_md))
    .bind(input.input_md.unwrap_or(&existing.input_md))
    .bind(input.output_md.unwrap_or(&existing.output_md))
    .bind(input.sample_input.unwrap_or(&existing.sample_input))
    .bind(input.sample_output.unwrap_or(&existing.sample_output))
    .bind(input.hint_md.unwrap_or(&existing.hint_md))
    .bind(source)
    .bind(input.time_limit_ms.unwrap_or(existing.time_limit_ms))
    .bind(input.memory_limit_kb.unwrap_or(existing.memory_limit_kb))
    .bind(input.is_special_judge.unwrap_or(existing.is_special_judge))
    .bind(input.is_visible.unwrap_or(existing.is_visible))
    .fetch_optional(pool)
    .await?;

    Ok(updated)
}

pub async fn delete_problem(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM problems WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn count_problem_submissions(pool: &PgPool, problem_id: i64) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM submissions WHERE problem_id = $1")
            .bind(problem_id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

pub async fn update_testdata_metadata(
    pool: &PgPool,
    problem_id: i64,
    test_case_count: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE problems SET test_case_count = $2, data_updated_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(problem_id)
    .bind(test_case_count)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_spj_metadata(
    pool: &PgPool,
    problem_id: i64,
    spj_type: &str,
    spj_sha256: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE problems SET is_special_judge = true, spj_type = $2, spj_sha256 = $3, data_updated_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(problem_id)
    .bind(spj_type)
    .bind(spj_sha256)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn recalculate_problem_counts(pool: &PgPool, problem_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE problems p
        SET
            submission_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id),
            accepted_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id AND s.result = 'accepted')
        WHERE p.id = $1
        "#,
    )
    .bind(problem_id)
    .execute(pool)
    .await?;
    Ok(())
}
