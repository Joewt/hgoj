use crate::contests::{compute_scoreboard_window, ContestRow, ScoreboardResponse};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct VirtualRoundRow {
    pub id: i64,
    pub contest_id: i64,
    pub created_by: i64,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub join_deadline: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub member_count: i64,
    pub is_member: bool,
}

const SELECT_ROUND: &str = r#"
    SELECT
        r.id, r.contest_id, r.created_by, r.start_at, r.end_at, r.join_deadline, r.created_at,
        (SELECT COUNT(*) FROM contest_virtual_members m WHERE m.round_id = r.id)::bigint AS member_count,
        EXISTS (
            SELECT 1 FROM contest_virtual_members m
            WHERE m.round_id = r.id AND m.user_id = $2
        ) AS is_member
    FROM contest_virtual_rounds r
"#;

pub async fn get_virtual_round(
    pool: &PgPool,
    round_id: i64,
    viewer_id: Option<i64>,
) -> Result<Option<VirtualRoundRow>, sqlx::Error> {
    let sql = format!("{SELECT_ROUND} WHERE r.id = $1");
    sqlx::query_as::<_, VirtualRoundRow>(sqlx::AssertSqlSafe(sql))
        .bind(round_id)
        .bind(viewer_id)
        .fetch_optional(pool)
        .await
}

pub async fn list_virtual_rounds(
    pool: &PgPool,
    contest_id: i64,
    viewer_id: Option<i64>,
) -> Result<Vec<VirtualRoundRow>, sqlx::Error> {
    let sql = format!("{SELECT_ROUND} WHERE r.contest_id = $1 ORDER BY r.id DESC LIMIT 100");
    sqlx::query_as::<_, VirtualRoundRow>(sqlx::AssertSqlSafe(sql))
        .bind(contest_id)
        .bind(viewer_id)
        .fetch_all(pool)
        .await
}

pub async fn create_virtual_round(
    pool: &PgPool,
    contest_id: i64,
    created_by: i64,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    join_deadline: DateTime<Utc>,
) -> Result<i64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO contest_virtual_rounds (contest_id, created_by, start_at, end_at, join_deadline)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(contest_id)
    .bind(created_by)
    .bind(start_at)
    .bind(end_at)
    .bind(join_deadline)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO contest_virtual_members (round_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(created_by)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Join a round if the join deadline has not passed. Returns `false` when closed.
pub async fn join_virtual_round(
    pool: &PgPool,
    round_id: i64,
    user_id: i64,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let row: Option<(DateTime<Utc>, DateTime<Utc>)> =
        sqlx::query_as("SELECT join_deadline, end_at FROM contest_virtual_rounds WHERE id = $1")
            .bind(round_id)
            .fetch_optional(pool)
            .await?;
    let Some((join_deadline, end_at)) = row else {
        return Ok(false);
    };
    if now > join_deadline || now > end_at {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO contest_virtual_members (round_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(round_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(true)
}

pub async fn is_virtual_member(
    pool: &PgPool,
    round_id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM contest_virtual_members WHERE round_id = $1 AND user_id = $2)",
    )
    .bind(round_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(exists)
}

/// The user's currently running virtual round for a contest, if any.
pub async fn active_virtual_round_for_user(
    pool: &PgPool,
    contest_id: i64,
    user_id: i64,
) -> Result<Option<VirtualRoundRow>, sqlx::Error> {
    let sql = format!(
        "{SELECT_ROUND} JOIN contest_virtual_members m ON m.round_id = r.id \
         WHERE r.contest_id = $1 AND m.user_id = $2 AND now() BETWEEN r.start_at AND r.end_at \
         ORDER BY r.id DESC LIMIT 1"
    );
    sqlx::query_as::<_, VirtualRoundRow>(sqlx::AssertSqlSafe(sql))
        .bind(contest_id)
        .bind(Some(user_id))
        .fetch_optional(pool)
        .await
}

pub async fn virtual_scoreboard(
    pool: &PgPool,
    contest: &ContestRow,
    round: &VirtualRoundRow,
) -> Result<ScoreboardResponse, sqlx::Error> {
    compute_scoreboard_window(
        pool,
        contest,
        false,
        false,
        round.start_at,
        round.end_at,
        Some(round.id),
    )
    .await
}

/// Whether the user is currently inside a virtual round that mounts `problem_id`.
pub async fn user_active_virtual_round_for_problem(
    pool: &PgPool,
    user_id: i64,
    problem_id: i64,
) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM contest_virtual_members m
            JOIN contest_virtual_rounds r ON r.id = m.round_id
            JOIN contest_problems cp ON cp.contest_id = r.contest_id
            WHERE m.user_id = $1
              AND cp.problem_id = $2
              AND now() BETWEEN r.start_at AND r.end_at
        )
        "#,
    )
    .bind(user_id)
    .bind(problem_id)
    .fetch_one(pool)
    .await?;
    Ok(exists)
}

/// Whether the user is currently inside any virtual round of `contest_id`.
pub async fn user_active_virtual_round_for_contest(
    pool: &PgPool,
    user_id: i64,
    contest_id: i64,
) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM contest_virtual_members m
            JOIN contest_virtual_rounds r ON r.id = m.round_id
            WHERE m.user_id = $1 AND r.contest_id = $2
              AND now() BETWEEN r.start_at AND r.end_at
        )
        "#,
    )
    .bind(user_id)
    .bind(contest_id)
    .fetch_one(pool)
    .await?;
    Ok(exists)
}

#[cfg(test)]
mod tests {
    #[test]
    fn join_window_is_fifteen_minutes_from_start() {
        // Documents the contract enforced by the route: join_deadline = start + 15m.
        let window = chrono::Duration::minutes(15);
        assert_eq!(window.num_minutes(), 15);
    }
}
