use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CandidateSourceRow {
    pub submission_id: i64,
    pub user_id: i64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct PlagiarismMatchRow {
    pub submission_id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub matched_submission_id: i64,
    pub matched_user_id: i64,
    pub matched_username: String,
    pub matched_nickname: String,
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub similarity_pct: i16,
    pub created_at: DateTime<Utc>,
}

/// Fetch recent distinct-user AC sources for the same problem (and contest if applicable).
pub async fn fetch_candidate_ac_sources(
    pool: &PgPool,
    submission_id: i64,
    user_id: i64,
    problem_id: i64,
    contest_id: Option<i64>,
    limit: i64,
) -> Result<Vec<CandidateSourceRow>, sqlx::Error> {
    sqlx::query_as::<_, CandidateSourceRow>(
        r#"
        SELECT s.id AS submission_id, s.user_id, src.source
        FROM submissions s
        JOIN submission_sources src ON src.submission_id = s.id
        WHERE s.problem_id = $1
          AND s.virtual_round_id IS NULL
          AND s.user_id <> $2
          AND s.id < $3
          AND s.result = 'accepted'
          AND ($4::bigint IS NULL OR s.contest_id = $4)
        ORDER BY s.id DESC
        LIMIT $5
        "#,
    )
    .bind(problem_id)
    .bind(user_id)
    .bind(submission_id)
    .bind(contest_id)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn upsert_similarity_match(
    pool: &PgPool,
    submission_id: i64,
    matched_submission_id: i64,
    problem_id: i64,
    contest_id: Option<i64>,
    similarity_pct: i16,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO submission_similarities (
            submission_id, matched_submission_id, problem_id, contest_id, similarity_pct
        )
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (submission_id, matched_submission_id)
        DO UPDATE SET similarity_pct = GREATEST(submission_similarities.similarity_pct, EXCLUDED.similarity_pct)
        "#,
    )
    .bind(submission_id)
    .bind(matched_submission_id)
    .bind(problem_id)
    .bind(contest_id)
    .bind(similarity_pct)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_plagiarism_matches(
    pool: &PgPool,
    problem_id: Option<i64>,
    contest_id: Option<i64>,
    min_similarity: i16,
    limit: i64,
) -> Result<Vec<PlagiarismMatchRow>, sqlx::Error> {
    sqlx::query_as::<_, PlagiarismMatchRow>(
        r#"
        SELECT
            sim.submission_id,
            s1.user_id,
            u1.username::text AS username,
            u1.nickname,
            sim.matched_submission_id,
            s2.user_id AS matched_user_id,
            u2.username::text AS matched_username,
            u2.nickname AS matched_nickname,
            sim.problem_id,
            sim.contest_id,
            sim.similarity_pct,
            sim.created_at
        FROM submission_similarities sim
        JOIN submissions s1 ON s1.id = sim.submission_id
        JOIN users u1 ON u1.id = s1.user_id
        JOIN submissions s2 ON s2.id = sim.matched_submission_id
        JOIN users u2 ON u2.id = s2.user_id
        WHERE ($1::bigint IS NULL OR sim.problem_id = $1)
          AND ($2::bigint IS NULL OR sim.contest_id = $2)
          AND sim.similarity_pct >= $3
        ORDER BY sim.similarity_pct DESC, sim.created_at DESC
        LIMIT $4
        "#,
    )
    .bind(problem_id)
    .bind(contest_id)
    .bind(min_similarity)
    .bind(limit)
    .fetch_all(pool)
    .await
}
