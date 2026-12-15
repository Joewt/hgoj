//! v3.9.0 public user home page aggregates (activity heatmap & language stats).

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct UserActivityDay {
    /// Local calendar date (site time zone), `YYYY-MM-DD`.
    pub date: NaiveDate,
    pub submissions: i64,
    pub accepted: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct UserLanguageStat {
    pub language_id: i16,
    pub name: String,
    /// Number of accepted submissions in this language (visible problems only for non-admin viewers).
    pub accepted: i64,
}

/// Daily submission counts for `user_id` within `[start, end)`, bucketed by local date in `tz`.
/// Only non-zero days are returned. Hidden problems are excluded unless `include_hidden`.
pub async fn get_user_activity_days(
    pool: &PgPool,
    user_id: i64,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    tz: &str,
    include_hidden: bool,
) -> Result<Vec<UserActivityDay>, sqlx::Error> {
    sqlx::query_as::<_, UserActivityDay>(
        r#"
        SELECT
            (s.queued_at AT TIME ZONE $4)::date AS date,
            COUNT(*) AS submissions,
            COUNT(*) FILTER (WHERE s.result = 'accepted' AND s.virtual_round_id IS NULL) AS accepted
        FROM submissions s
        JOIN problems p ON p.id = s.problem_id
        WHERE s.user_id = $1
          AND s.queued_at >= $2
          AND s.queued_at < $3
          AND s.virtual_round_id IS NULL
          AND ($5 OR p.is_visible = true)
        GROUP BY 1
        ORDER BY 1 ASC
        "#,
    )
    .bind(user_id)
    .bind(start)
    .bind(end)
    .bind(tz)
    .bind(include_hidden)
    .fetch_all(pool)
    .await
}

/// Top languages by accepted submissions.
pub async fn get_user_language_stats(
    pool: &PgPool,
    user_id: i64,
    include_hidden: bool,
    limit: i64,
) -> Result<Vec<UserLanguageStat>, sqlx::Error> {
    sqlx::query_as::<_, UserLanguageStat>(
        r#"
        SELECT l.id AS language_id, l.name, COUNT(*) AS accepted
        FROM submissions s
        JOIN problems p ON p.id = s.problem_id
        JOIN languages l ON l.id = s.language_id
        WHERE s.user_id = $1
          AND s.virtual_round_id IS NULL
          AND s.result = 'accepted'
          AND ($2 OR p.is_visible = true)
        GROUP BY l.id, l.name
        ORDER BY accepted DESC, l.id ASC
        LIMIT $3
        "#,
    )
    .bind(user_id)
    .bind(include_hidden)
    .bind(limit)
    .fetch_all(pool)
    .await
}
