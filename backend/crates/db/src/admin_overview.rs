//! Admin operations dashboard aggregates (v3.13.0).
//!
//! Read-only queries backing `GET /api/v1/admin/overview`. No schema changes.

use chrono::{DateTime, Utc};
use hgoj_domain::UserRole;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminOverviewResponse {
    pub generated_at: DateTime<Utc>,
    pub users: AdminUserMetrics,
    pub points: AdminPointsMetrics,
    pub content: AdminContentMetrics,
    pub judging: AdminJudgingMetrics,
    pub level_distribution: Vec<AdminLevelBucket>,
    pub trend: Vec<AdminTrendPoint>,
    pub recent_users: Vec<AdminRecentUser>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminUserMetrics {
    pub total: i64,
    pub new_today: i64,
    pub new_7d: i64,
    pub new_30d: i64,
    pub active_7d: i64,
    pub active_30d: i64,
    pub disabled: i64,
    pub email_unverified: i64,
    pub muted: i64,
    pub passkey_users: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminPointsMetrics {
    pub total_balance: i64,
    pub total_lifetime: i64,
    pub today_earned: i64,
    pub today_spent: i64,
    pub ledger_entries_today: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminContentMetrics {
    pub visible_problems: i64,
    pub hidden_problems: i64,
    pub total_lists: i64,
    pub personal_lists: i64,
    pub public_lists: i64,
    pub contests_ongoing: i64,
    pub contests_upcoming: i64,
    pub comments_pending: i64,
    pub comments_open_reports: i64,
    pub comments_today: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminJudgingMetrics {
    pub queued: i64,
    pub judging: i64,
    pub nodes_online: i64,
    pub nodes_total: i64,
    pub oldest_queue_secs: i64,
    pub today_submissions: i64,
    pub today_accepted: i64,
    pub today_acceptance_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminLevelBucket {
    pub level: i16,
    pub users: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AdminTrendPoint {
    pub date: String,
    pub submissions: i64,
    pub accepted: i64,
    pub registrations: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AdminRecentUser {
    pub id: i64,
    pub username: String,
    pub nickname: String,
    pub role: UserRole,
    pub school: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Aggregates the admin dashboard in a handful of read-only queries.
pub async fn get_admin_overview(pool: &PgPool) -> Result<AdminOverviewResponse, sqlx::Error> {
    let users = load_user_metrics(pool).await?;
    let points = load_points_metrics(pool).await?;
    let content = load_content_metrics(pool).await?;
    let judging = load_judging_metrics(pool).await?;
    let level_distribution = load_level_distribution(pool).await?;
    let trend = load_trend(pool).await?;
    let recent_users = load_recent_users(pool).await?;

    Ok(AdminOverviewResponse {
        generated_at: Utc::now(),
        users,
        points,
        content,
        judging,
        level_distribution,
        trend,
        recent_users,
    })
}

async fn load_user_metrics(pool: &PgPool) -> Result<AdminUserMetrics, sqlx::Error> {
    let row: (i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*)::bigint,
            COUNT(*) FILTER (WHERE created_at >= date_trunc('day', now()))::bigint,
            COUNT(*) FILTER (WHERE created_at >= now() - interval '7 days')::bigint,
            COUNT(*) FILTER (WHERE created_at >= now() - interval '30 days')::bigint,
            COUNT(*) FILTER (WHERE last_login_at >= now() - interval '7 days')::bigint,
            COUNT(*) FILTER (WHERE last_login_at >= now() - interval '30 days')::bigint,
            COUNT(*) FILTER (WHERE NOT is_active)::bigint,
            COUNT(*) FILTER (WHERE NOT email_verified)::bigint,
            COUNT(*) FILTER (WHERE comment_muted_until IS NOT NULL AND comment_muted_until > now())::bigint
        FROM users
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (passkey_users,): (i64,) =
        sqlx::query_as("SELECT COUNT(DISTINCT user_id)::bigint FROM user_passkeys")
            .fetch_one(pool)
            .await?;

    Ok(AdminUserMetrics {
        total: row.0,
        new_today: row.1,
        new_7d: row.2,
        new_30d: row.3,
        active_7d: row.4,
        active_30d: row.5,
        disabled: row.6,
        email_unverified: row.7,
        muted: row.8,
        passkey_users,
    })
}

async fn load_points_metrics(pool: &PgPool) -> Result<AdminPointsMetrics, sqlx::Error> {
    let (total_balance, total_lifetime): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(points_balance), 0)::bigint, COALESCE(SUM(lifetime_points), 0)::bigint FROM users",
    )
    .fetch_one(pool)
    .await?;

    let (today_earned, today_spent, ledger_entries_today): (i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COALESCE(SUM(delta_balance) FILTER (WHERE delta_balance > 0), 0)::bigint,
            COALESCE(-SUM(delta_balance) FILTER (WHERE delta_balance < 0), 0)::bigint,
            COUNT(*)::bigint
        FROM point_ledger
        WHERE created_at >= date_trunc('day', now())
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(AdminPointsMetrics {
        total_balance,
        total_lifetime,
        today_earned,
        today_spent,
        ledger_entries_today,
    })
}

async fn load_content_metrics(pool: &PgPool) -> Result<AdminContentMetrics, sqlx::Error> {
    let (visible_problems, hidden_problems): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE is_visible)::bigint,
            COUNT(*) FILTER (WHERE NOT is_visible)::bigint
        FROM problems
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (total_lists, personal_lists, public_lists): (i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE NOT is_default_favorite)::bigint,
            COUNT(*) FILTER (WHERE kind = 'personal' AND NOT is_default_favorite)::bigint,
            COUNT(*) FILTER (WHERE visibility = 'public' AND NOT is_default_favorite)::bigint
        FROM problem_lists
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (contests_ongoing, contests_upcoming): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE is_visible AND start_at <= now() AND end_at > now())::bigint,
            COUNT(*) FILTER (WHERE is_visible AND start_at > now())::bigint
        FROM contests
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (comments_pending, comments_open_reports, comments_today): (i64, i64, i64) =
        sqlx::query_as(
            r#"
            SELECT
                (SELECT COUNT(*) FROM comments WHERE status = 'pending_review')::bigint,
                (SELECT COUNT(*) FROM comment_reports WHERE status = 'open')::bigint,
                (SELECT COUNT(*) FROM comments WHERE created_at >= date_trunc('day', now()))::bigint
            "#,
        )
        .fetch_one(pool)
        .await?;

    Ok(AdminContentMetrics {
        visible_problems,
        hidden_problems,
        total_lists,
        personal_lists,
        public_lists,
        contests_ongoing,
        contests_upcoming,
        comments_pending,
        comments_open_reports,
        comments_today,
    })
}

async fn load_judging_metrics(pool: &PgPool) -> Result<AdminJudgingMetrics, sqlx::Error> {
    let (queued, judging, today_submissions, today_accepted, oldest_queue_secs): (
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status = 'queued')::bigint,
            COUNT(*) FILTER (WHERE status = 'judging')::bigint,
            COUNT(*) FILTER (WHERE queued_at >= date_trunc('day', now()))::bigint,
            COUNT(*) FILTER (WHERE queued_at >= date_trunc('day', now()) AND result = 'accepted')::bigint,
            COALESCE(EXTRACT(EPOCH FROM (now() - MIN(queued_at) FILTER (WHERE status = 'queued')))::bigint, 0)
        FROM submissions
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (nodes_online, nodes_total): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*) FILTER (WHERE status = 'online')::bigint, COUNT(*)::bigint FROM judge_nodes",
    )
    .fetch_one(pool)
    .await?;

    let today_acceptance_rate = if today_submissions > 0 {
        today_accepted as f64 / today_submissions as f64
    } else {
        0.0
    };

    Ok(AdminJudgingMetrics {
        queued,
        judging,
        nodes_online,
        nodes_total,
        oldest_queue_secs,
        today_submissions,
        today_accepted,
        today_acceptance_rate,
    })
}

async fn load_level_distribution(pool: &PgPool) -> Result<Vec<AdminLevelBucket>, sqlx::Error> {
    let row: (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE lifetime_points < 150)::bigint,
            COUNT(*) FILTER (WHERE lifetime_points >= 150 AND lifetime_points < 600)::bigint,
            COUNT(*) FILTER (WHERE lifetime_points >= 600 AND lifetime_points < 2000)::bigint,
            COUNT(*) FILTER (WHERE lifetime_points >= 2000 AND lifetime_points < 5500)::bigint,
            COUNT(*) FILTER (WHERE lifetime_points >= 5500 AND lifetime_points < 14000)::bigint,
            COUNT(*) FILTER (WHERE lifetime_points >= 14000 AND lifetime_points < 36000)::bigint,
            COUNT(*) FILTER (WHERE lifetime_points >= 36000)::bigint
        FROM users
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(vec![
        AdminLevelBucket {
            level: 0,
            users: row.0,
        },
        AdminLevelBucket {
            level: 1,
            users: row.1,
        },
        AdminLevelBucket {
            level: 2,
            users: row.2,
        },
        AdminLevelBucket {
            level: 3,
            users: row.3,
        },
        AdminLevelBucket {
            level: 4,
            users: row.4,
        },
        AdminLevelBucket {
            level: 5,
            users: row.5,
        },
        AdminLevelBucket {
            level: 6,
            users: row.6,
        },
    ])
}

async fn load_trend(pool: &PgPool) -> Result<Vec<AdminTrendPoint>, sqlx::Error> {
    sqlx::query_as::<_, AdminTrendPoint>(
        r#"
        WITH dates AS (
            SELECT generate_series(current_date - 13, current_date, interval '1 day')::date AS d
        ),
        subs AS (
            SELECT
                queued_at::date AS d,
                COUNT(*)::bigint AS submissions,
                COUNT(*) FILTER (WHERE result = 'accepted')::bigint AS accepted
            FROM submissions
            WHERE queued_at >= current_date - 13
            GROUP BY 1
        ),
        regs AS (
            SELECT created_at::date AS d, COUNT(*)::bigint AS registrations
            FROM users
            WHERE created_at >= current_date - 13
            GROUP BY 1
        )
        SELECT
            to_char(dates.d, 'YYYY-MM-DD') AS date,
            COALESCE(subs.submissions, 0)::bigint AS submissions,
            COALESCE(subs.accepted, 0)::bigint AS accepted,
            COALESCE(regs.registrations, 0)::bigint AS registrations
        FROM dates
        LEFT JOIN subs ON subs.d = dates.d
        LEFT JOIN regs ON regs.d = dates.d
        ORDER BY dates.d ASC
        "#,
    )
    .fetch_all(pool)
    .await
}

async fn load_recent_users(pool: &PgPool) -> Result<Vec<AdminRecentUser>, sqlx::Error> {
    sqlx::query_as::<_, AdminRecentUser>(
        r#"
        SELECT id, username::text AS username, nickname, role, school, created_at
        FROM users
        ORDER BY created_at DESC, id DESC
        LIMIT 8
        "#,
    )
    .fetch_all(pool)
    .await
}
