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

/// Level thresholds mirrored from `hgoj_domain::growth_level_for` (verified by unit test).
const LEVEL_THRESHOLDS: [i32; 6] = [150, 600, 2000, 5500, 14000, 36000];

#[derive(sqlx::FromRow)]
struct UsersAggregateRow {
    total: i64,
    new_today: i64,
    new_7d: i64,
    new_30d: i64,
    active_7d: i64,
    active_30d: i64,
    disabled: i64,
    email_unverified: i64,
    muted: i64,
    total_balance: i64,
    total_lifetime: i64,
    lv0: i64,
    lv1: i64,
    lv2: i64,
    lv3: i64,
    lv4: i64,
    lv5: i64,
    lv6: i64,
}

/// Aggregates the admin dashboard concurrently with minimal full-table scans.
pub async fn get_admin_overview(pool: &PgPool) -> Result<AdminOverviewResponse, sqlx::Error> {
    let (
        users_agg,
        passkey_users,
        (today_earned, today_spent, ledger_entries_today),
        content,
        (queued, judging, oldest_queue_secs, nodes_online, nodes_total),
        trend,
        recent_users,
    ) = tokio::try_join!(
        load_users_aggregate(pool),
        load_passkey_user_count(pool),
        load_today_ledger_metrics(pool),
        load_content_metrics(pool),
        load_queue_and_nodes(pool),
        load_trend(pool),
        load_recent_users(pool),
    )?;

    // Reuse today's bucket from the 14-day trend so submissions are not scanned twice
    // and KPI totals always match the rightmost bar of the chart.
    let (today_submissions, today_accepted) = trend
        .last()
        .map(|p| (p.submissions, p.accepted))
        .unwrap_or((0, 0));
    let today_acceptance_rate = if today_submissions > 0 {
        today_accepted as f64 / today_submissions as f64
    } else {
        0.0
    };

    let users = AdminUserMetrics {
        total: users_agg.total,
        new_today: users_agg.new_today,
        new_7d: users_agg.new_7d,
        new_30d: users_agg.new_30d,
        active_7d: users_agg.active_7d,
        active_30d: users_agg.active_30d,
        disabled: users_agg.disabled,
        email_unverified: users_agg.email_unverified,
        muted: users_agg.muted,
        passkey_users,
    };

    let points = AdminPointsMetrics {
        total_balance: users_agg.total_balance,
        total_lifetime: users_agg.total_lifetime,
        today_earned,
        today_spent,
        ledger_entries_today,
    };

    let level_distribution = vec![
        AdminLevelBucket {
            level: 0,
            users: users_agg.lv0,
        },
        AdminLevelBucket {
            level: 1,
            users: users_agg.lv1,
        },
        AdminLevelBucket {
            level: 2,
            users: users_agg.lv2,
        },
        AdminLevelBucket {
            level: 3,
            users: users_agg.lv3,
        },
        AdminLevelBucket {
            level: 4,
            users: users_agg.lv4,
        },
        AdminLevelBucket {
            level: 5,
            users: users_agg.lv5,
        },
        AdminLevelBucket {
            level: 6,
            users: users_agg.lv6,
        },
    ];

    let judging_metrics = AdminJudgingMetrics {
        queued,
        judging,
        nodes_online,
        nodes_total,
        oldest_queue_secs,
        today_submissions,
        today_accepted,
        today_acceptance_rate,
    };

    Ok(AdminOverviewResponse {
        generated_at: Utc::now(),
        users,
        points,
        content,
        judging: judging_metrics,
        level_distribution,
        trend,
        recent_users,
    })
}

/// Single scan of `users` covering user growth, point totals, and growth-level buckets.
async fn load_users_aggregate(pool: &PgPool) -> Result<UsersAggregateRow, sqlx::Error> {
    let [t1, t2, t3, t4, t5, t6] = LEVEL_THRESHOLDS;
    sqlx::query_as::<_, UsersAggregateRow>(
        r#"
        SELECT
            COUNT(*)::bigint AS total,
            COUNT(*) FILTER (WHERE created_at >= date_trunc('day', now()))::bigint AS new_today,
            COUNT(*) FILTER (WHERE created_at >= now() - interval '7 days')::bigint AS new_7d,
            COUNT(*) FILTER (WHERE created_at >= now() - interval '30 days')::bigint AS new_30d,
            COUNT(*) FILTER (WHERE last_login_at >= now() - interval '7 days')::bigint AS active_7d,
            COUNT(*) FILTER (WHERE last_login_at >= now() - interval '30 days')::bigint AS active_30d,
            COUNT(*) FILTER (WHERE NOT is_active)::bigint AS disabled,
            COUNT(*) FILTER (WHERE NOT email_verified)::bigint AS email_unverified,
            COUNT(*) FILTER (WHERE comment_muted_until IS NOT NULL AND comment_muted_until > now())::bigint AS muted,
            COALESCE(SUM(points_balance), 0)::bigint AS total_balance,
            COALESCE(SUM(lifetime_points), 0)::bigint AS total_lifetime,
            COUNT(*) FILTER (WHERE lifetime_points < $1)::bigint AS lv0,
            COUNT(*) FILTER (WHERE lifetime_points >= $1 AND lifetime_points < $2)::bigint AS lv1,
            COUNT(*) FILTER (WHERE lifetime_points >= $2 AND lifetime_points < $3)::bigint AS lv2,
            COUNT(*) FILTER (WHERE lifetime_points >= $3 AND lifetime_points < $4)::bigint AS lv3,
            COUNT(*) FILTER (WHERE lifetime_points >= $4 AND lifetime_points < $5)::bigint AS lv4,
            COUNT(*) FILTER (WHERE lifetime_points >= $5 AND lifetime_points < $6)::bigint AS lv5,
            COUNT(*) FILTER (WHERE lifetime_points >= $6)::bigint AS lv6
        FROM users
        "#,
    )
    .bind(t1)
    .bind(t2)
    .bind(t3)
    .bind(t4)
    .bind(t5)
    .bind(t6)
    .fetch_one(pool)
    .await
}

async fn load_passkey_user_count(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let (passkey_users,): (i64,) =
        sqlx::query_as("SELECT COUNT(DISTINCT user_id)::bigint FROM user_passkeys")
            .fetch_one(pool)
            .await?;
    Ok(passkey_users)
}

async fn load_today_ledger_metrics(pool: &PgPool) -> Result<(i64, i64, i64), sqlx::Error> {
    sqlx::query_as(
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
    .await
}

async fn load_content_metrics(pool: &PgPool) -> Result<AdminContentMetrics, sqlx::Error> {
    let (
        (visible_problems, hidden_problems),
        (total_lists, personal_lists, public_lists),
        (contests_ongoing, contests_upcoming),
        (comments_pending, comments_open_reports, comments_today),
    ) = tokio::try_join!(
        sqlx::query_as::<_, (i64, i64)>(
            r#"
            SELECT
                COUNT(*) FILTER (WHERE is_visible)::bigint,
                COUNT(*) FILTER (WHERE NOT is_visible)::bigint
            FROM problems
            "#,
        )
        .fetch_one(pool),
        sqlx::query_as::<_, (i64, i64, i64)>(
            r#"
            SELECT
                COUNT(*) FILTER (WHERE NOT is_default_favorite)::bigint,
                COUNT(*) FILTER (WHERE kind = 'personal' AND NOT is_default_favorite)::bigint,
                COUNT(*) FILTER (WHERE visibility = 'public' AND NOT is_default_favorite)::bigint
            FROM problem_lists
            "#,
        )
        .fetch_one(pool),
        sqlx::query_as::<_, (i64, i64)>(
            r#"
            SELECT
                COUNT(*) FILTER (WHERE is_visible AND start_at <= now() AND end_at > now())::bigint,
                COUNT(*) FILTER (WHERE is_visible AND start_at > now())::bigint
            FROM contests
            "#,
        )
        .fetch_one(pool),
        sqlx::query_as::<_, (i64, i64, i64)>(
            r#"
            SELECT
                (SELECT COUNT(*) FROM comments WHERE status = 'pending_review')::bigint,
                (SELECT COUNT(*) FROM comment_reports WHERE status = 'open')::bigint,
                (SELECT COUNT(*) FROM comments WHERE created_at >= date_trunc('day', now()))::bigint
            "#,
        )
        .fetch_one(pool),
    )?;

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

/// Separate scalar subqueries let PostgreSQL use partial indexes
/// `submissions_queue_idx` (`status = 'queued'`) and `submissions_judging_idx` (`status = 'judging'`).
async fn load_queue_and_nodes(pool: &PgPool) -> Result<(i64, i64, i64, i64, i64), sqlx::Error> {
    let ((queued, judging, oldest_queue_secs), (nodes_online, nodes_total)) = tokio::try_join!(
        sqlx::query_as::<_, (i64, i64, i64)>(
            r#"
            SELECT
                (SELECT COUNT(*) FROM submissions WHERE status = 'queued')::bigint,
                (SELECT COUNT(*) FROM submissions WHERE status = 'judging')::bigint,
                COALESCE(
                    GREATEST(
                        EXTRACT(EPOCH FROM (now() - (SELECT MIN(queued_at) FROM submissions WHERE status = 'queued')))::bigint,
                        0
                    ),
                    0
                )
            "#,
        )
        .fetch_one(pool),
        sqlx::query_as::<_, (i64, i64)>(
            "SELECT COUNT(*) FILTER (WHERE status = 'online')::bigint, COUNT(*)::bigint FROM judge_nodes",
        )
        .fetch_one(pool),
    )?;

    Ok((
        queued,
        judging,
        oldest_queue_secs,
        nodes_online,
        nodes_total,
    ))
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
              AND virtual_round_id IS NULL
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

#[cfg(test)]
mod tests {
    use super::*;
    use hgoj_domain::growth_level_for;

    #[test]
    fn level_thresholds_match_domain_growth_curve() {
        for (idx, &threshold) in LEVEL_THRESHOLDS.iter().enumerate() {
            let prev = growth_level_for(threshold - 1);
            let curr = growth_level_for(threshold);
            assert_eq!(prev.level as usize, idx);
            assert_eq!(curr.level as usize, idx + 1);
            assert_eq!(curr.min_points, threshold);
        }
        assert_eq!(
            growth_level_for(*LEVEL_THRESHOLDS.last().unwrap()).next_level_points,
            None
        );
    }
}
