use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ClarificationRow {
    pub id: i64,
    pub contest_id: i64,
    pub problem_id: Option<i64>,
    pub label: Option<String>,
    pub asker_id: i64,
    pub asker_username: String,
    pub asker_nickname: String,
    pub question_md: String,
    pub answer_md: Option<String>,
    pub answered_by: Option<i64>,
    pub answered_by_username: Option<String>,
    pub answered_at: Option<DateTime<Utc>>,
    pub is_private: bool,
    pub is_withdrawn: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List visible clarifications: public rows, the viewer's own private rows, and (for
/// contest managers) every non-withdrawn row.
pub async fn list_clarifications(
    pool: &PgPool,
    contest_id: i64,
    viewer_id: Option<i64>,
    viewer_is_manager: bool,
) -> Result<Vec<ClarificationRow>, sqlx::Error> {
    sqlx::query_as::<_, ClarificationRow>(
        r#"
        SELECT
            c.id, c.contest_id, c.problem_id, c.label,
            c.asker_id,
            asker.username::text AS asker_username,
            asker.nickname AS asker_nickname,
            c.question_md, c.answer_md,
            c.answered_by,
            answerer.username::text AS answered_by_username,
            c.answered_at, c.is_private, c.is_withdrawn,
            c.created_at, c.updated_at
        FROM contest_clarifications c
        JOIN users asker ON asker.id = c.asker_id
        LEFT JOIN users answerer ON answerer.id = c.answered_by
        WHERE c.contest_id = $1 AND c.is_withdrawn = false
          AND (c.is_private = false OR $3 OR c.asker_id = $2)
        ORDER BY c.id ASC
        "#,
    )
    .bind(contest_id)
    .bind(viewer_id)
    .bind(viewer_is_manager)
    .fetch_all(pool)
    .await
}

pub async fn get_clarification(
    pool: &PgPool,
    id: i64,
) -> Result<Option<ClarificationRow>, sqlx::Error> {
    sqlx::query_as::<_, ClarificationRow>(
        r#"
        SELECT
            c.id, c.contest_id, c.problem_id, c.label,
            c.asker_id,
            asker.username::text AS asker_username,
            asker.nickname AS asker_nickname,
            c.question_md, c.answer_md,
            c.answered_by,
            answerer.username::text AS answered_by_username,
            c.answered_at, c.is_private, c.is_withdrawn,
            c.created_at, c.updated_at
        FROM contest_clarifications c
        JOIN users asker ON asker.id = c.asker_id
        LEFT JOIN users answerer ON answerer.id = c.answered_by
        WHERE c.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub struct CreateClarificationInput<'a> {
    pub contest_id: i64,
    pub problem_id: Option<i64>,
    pub label: Option<&'a str>,
    pub asker_id: i64,
    pub question_md: &'a str,
    pub is_private: bool,
}

pub async fn create_clarification(
    pool: &PgPool,
    input: CreateClarificationInput<'_>,
) -> Result<i64, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO contest_clarifications
            (contest_id, problem_id, label, asker_id, question_md, is_private)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(input.contest_id)
    .bind(input.problem_id)
    .bind(input.label)
    .bind(input.asker_id)
    .bind(input.question_md)
    .bind(input.is_private)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn answer_clarification(
    pool: &PgPool,
    id: i64,
    answer_md: &str,
    answered_by: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE contest_clarifications
        SET answer_md = $2, answered_by = $3, answered_at = now(), updated_at = now()
        WHERE id = $1 AND is_withdrawn = false
        "#,
    )
    .bind(id)
    .bind(answer_md)
    .bind(answered_by)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn set_clarification_private(
    pool: &PgPool,
    id: i64,
    is_private: bool,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE contest_clarifications SET is_private = $2, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(is_private)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn withdraw_clarification(
    pool: &PgPool,
    id: i64,
    asker_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE contest_clarifications
        SET is_withdrawn = true, updated_at = now()
        WHERE id = $1 AND asker_id = $2 AND is_withdrawn = false
        "#,
    )
    .bind(id)
    .bind(asker_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

/// Return the current label of a problem mounted on the contest, if any.
pub async fn contest_problem_label(
    pool: &PgPool,
    contest_id: i64,
    problem_id: i64,
) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT label FROM contest_problems WHERE contest_id = $1 AND problem_id = $2",
    )
    .bind(contest_id)
    .bind(problem_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(label,)| label))
}

pub async fn contest_problem_id_by_label(
    pool: &PgPool,
    contest_id: i64,
    label: &str,
) -> Result<Option<i64>, sqlx::Error> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT problem_id FROM contest_problems WHERE contest_id = $1 AND label = $2",
    )
    .bind(contest_id)
    .bind(label)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id,)| id))
}

pub async fn count_pending_clarifications(
    pool: &PgPool,
    contest_id: i64,
) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*) FROM contest_clarifications
        WHERE contest_id = $1 AND answer_md IS NULL AND is_withdrawn = false
        "#,
    )
    .bind(contest_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// Count clarifications created by a user in a contest since `since` (rate limiting).
pub async fn count_recent_by_user(
    pool: &PgPool,
    contest_id: i64,
    user_id: i64,
    since: DateTime<Utc>,
) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*) FROM contest_clarifications
        WHERE contest_id = $1 AND asker_id = $2 AND created_at >= $3
        "#,
    )
    .bind(contest_id)
    .bind(user_id)
    .bind(since)
    .fetch_one(pool)
    .await?;
    Ok(count)
}
