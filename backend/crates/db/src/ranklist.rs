use chrono::{DateTime, Utc};
use hgoj_domain::{
    calculate_contest_ratings, compute_scoreboard_pure, AppError, ContestRuleConfig,
    ContestVisibilityState, JudgeResult, RatingParticipantInput, ScoreboardComputeParams,
    ScoreboardParticipantOverride, ScoreboardProblemMeta, ScoreboardSubmissionInput, ScoringRule,
    SubmissionStatus, UserRole, DEFAULT_INITIAL_RATING,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::PgPool;
use std::collections::{BTreeSet, HashMap};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PracticeRankScope {
    #[default]
    All,
    Day,
    Week,
    Month,
    Year,
}

impl PracticeRankScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    pub fn window_days(self) -> Option<i32> {
        match self {
            Self::All => None,
            Self::Day => Some(1),
            Self::Week => Some(7),
            Self::Month => Some(30),
            Self::Year => Some(365),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PracticeRankSort {
    #[default]
    Solved,
    Weighted,
}

impl PracticeRankSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solved => "solved",
            Self::Weighted => "weighted",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct PracticeRanklistItem {
    pub rank: i32,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub rating: i32,
    pub rated_contest_count: i32,
    pub lifetime_points: i32,
    pub solved_count: i64,
    pub weighted_score: i64,
    pub intro_count: i64,
    pub easy_count: i64,
    pub medium_count: i64,
    pub hard_count: i64,
    pub submission_count: i64,
    pub accepted_submissions: i64,
    pub last_ac_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PracticeRanklistResponse {
    pub scope: PracticeRankScope,
    pub sort: PracticeRankSort,
    pub items: Vec<PracticeRanklistItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub my_row: Option<PracticeRanklistItem>,
    pub schools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct RatingRanklistItem {
    pub rank: i32,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub rating: i32,
    pub max_rating: i32,
    pub rated_contest_count: i32,
    pub lifetime_points: i32,
    pub last_delta: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RatingRanklistResponse {
    pub items: Vec<RatingRanklistItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub my_row: Option<RatingRanklistItem>,
    pub schools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct UserRatingHistoryItem {
    pub contest_id: i64,
    pub contest_title: String,
    pub rank: i32,
    pub old_rating: i32,
    pub new_rating: i32,
    pub delta: i32,
    pub calculated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CalculateRatingResponse {
    pub contest_id: i64,
    pub affected_users: usize,
    pub recalculated_contests: usize,
    pub calculated_at: DateTime<Utc>,
}

/// Fetch full unfiltered global practice ranklist (for short-TTL caching + in-memory filtering/paging).
pub async fn fetch_full_practice_ranklist(
    pool: &PgPool,
    scope: PracticeRankScope,
    sort: PracticeRankSort,
    exclude_staff: bool,
) -> Result<Vec<PracticeRanklistItem>, sqlx::Error> {
    let window_days = scope.window_days();
    let use_weighted = sort == PracticeRankSort::Weighted;

    sqlx::query_as::<_, PracticeRanklistItem>(
        r#"
        WITH solved_agg AS (
            SELECT
                ups.user_id,
                COUNT(*)::bigint AS solved_count,
                COALESCE(SUM(
                    CASE
                        WHEN p.difficulty >= 350 THEN 8
                        WHEN p.difficulty >= 250 THEN 4
                        WHEN p.difficulty >= 150 THEN 2
                        ELSE 1
                    END
                ), 0)::bigint AS weighted_score,
                COUNT(*) FILTER (WHERE p.difficulty > 0 AND p.difficulty < 150)::bigint AS intro_count,
                COUNT(*) FILTER (WHERE p.difficulty >= 150 AND p.difficulty < 250)::bigint AS easy_count,
                COUNT(*) FILTER (WHERE p.difficulty >= 250 AND p.difficulty < 350)::bigint AS medium_count,
                COUNT(*) FILTER (WHERE p.difficulty >= 350)::bigint AS hard_count,
                MAX(ups.first_ac_at) AS last_ac_at
            FROM user_problem_status ups
            JOIN problems p ON p.id = ups.problem_id
            WHERE ups.status = 'solved'
              AND p.is_visible = true
              AND ($1::int IS NULL OR ups.first_ac_at >= now() - make_interval(days => $1))
            GROUP BY ups.user_id
        ),
        sub_agg AS (
            SELECT
                s.user_id,
                COUNT(*)::bigint AS submission_count,
                COUNT(*) FILTER (WHERE s.result = 'accepted')::bigint AS accepted_submissions
            FROM submissions s
            JOIN problems p ON p.id = s.problem_id
            WHERE s.virtual_round_id IS NULL
              AND p.is_visible = true
              AND ($1::int IS NULL OR s.queued_at >= now() - make_interval(days => $1))
            GROUP BY s.user_id
        ),
        combined AS (
            SELECT
                u.id AS user_id,
                u.username::text AS username,
                u.nickname,
                u.school,
                u.rating,
                u.rated_contest_count,
                u.lifetime_points,
                COALESCE(sa.solved_count, 0)::bigint AS solved_count,
                COALESCE(sa.weighted_score, 0)::bigint AS weighted_score,
                COALESCE(sa.intro_count, 0)::bigint AS intro_count,
                COALESCE(sa.easy_count, 0)::bigint AS easy_count,
                COALESCE(sa.medium_count, 0)::bigint AS medium_count,
                COALESCE(sa.hard_count, 0)::bigint AS hard_count,
                COALESCE(sub.submission_count, 0)::bigint AS submission_count,
                COALESCE(sub.accepted_submissions, 0)::bigint AS accepted_submissions,
                sa.last_ac_at
            FROM users u
            LEFT JOIN solved_agg sa ON sa.user_id = u.id
            LEFT JOIN sub_agg sub ON sub.user_id = u.id
            WHERE u.is_active = true
              AND (NOT $2 OR u.role = 'user')
              AND (
                  ($1::int IS NOT NULL AND COALESCE(sa.solved_count, 0) > 0)
                  OR ($1::int IS NULL AND (COALESCE(sa.solved_count, 0) > 0 OR COALESCE(sub.submission_count, 0) > 0))
              )
        )
        SELECT
            CASE WHEN $3 THEN
                RANK() OVER (ORDER BY weighted_score DESC, solved_count DESC, submission_count ASC)::int
            ELSE
                RANK() OVER (ORDER BY solved_count DESC, submission_count ASC, weighted_score DESC)::int
            END AS rank,
            user_id,
            username,
            nickname,
            school,
            rating,
            rated_contest_count,
            lifetime_points,
            solved_count,
            weighted_score,
            intro_count,
            easy_count,
            medium_count,
            hard_count,
            submission_count,
            accepted_submissions,
            last_ac_at
        FROM combined
        ORDER BY
            rank ASC,
            COALESCE(last_ac_at, '9999-12-31'::timestamptz) ASC,
            user_id ASC
        "#,
    )
    .bind(window_days)
    .bind(exclude_staff)
    .bind(use_weighted)
    .fetch_all(pool)
    .await
}

pub struct RanklistSliceParams<'a> {
    pub viewer_user_id: Option<i64>,
    pub q: Option<&'a str>,
    pub school: Option<&'a str>,
    pub page: i64,
    pub page_size: i64,
}

/// Filter & paginate a cached full practice ranklist while preserving global ranks and extracting `my_row`.
pub fn slice_practice_ranklist(
    all_rows: Vec<PracticeRanklistItem>,
    scope: PracticeRankScope,
    sort: PracticeRankSort,
    params: RanklistSliceParams<'_>,
) -> PracticeRanklistResponse {
    let RanklistSliceParams {
        viewer_user_id,
        q,
        school,
        page,
        page_size,
    } = params;
    let my_row = viewer_user_id.and_then(|uid| all_rows.iter().find(|r| r.user_id == uid).cloned());
    let schools: Vec<String> = all_rows
        .iter()
        .filter_map(|r| r.school.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let q_lower = q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());
    let school_trimmed = school.map(str::trim).filter(|s| !s.is_empty());

    let filtered: Vec<PracticeRanklistItem> = all_rows
        .into_iter()
        .filter(|row| {
            if let Some(target_school) = school_trimmed {
                let row_school = row.school.as_deref().map(str::trim).unwrap_or("");
                if !row_school.eq_ignore_ascii_case(target_school) {
                    return false;
                }
            }
            if let Some(ref kw) = q_lower {
                let in_user = row.username.to_lowercase().contains(kw);
                let in_nick = row.nickname.to_lowercase().contains(kw);
                let in_school = row
                    .school
                    .as_deref()
                    .map(|s| s.to_lowercase().contains(kw))
                    .unwrap_or(false);
                if !in_user && !in_nick && !in_school {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len() as i64;
    let start = ((page - 1).max(0) * page_size) as usize;
    let items = filtered
        .into_iter()
        .skip(start)
        .take(page_size.max(1) as usize)
        .collect();

    PracticeRanklistResponse {
        scope,
        sort,
        items,
        total,
        page,
        page_size,
        my_row,
        schools,
    }
}

/// Fetch full unfiltered global contest Rating ranklist.
pub async fn fetch_full_rating_ranklist(
    pool: &PgPool,
    exclude_staff: bool,
) -> Result<Vec<RatingRanklistItem>, sqlx::Error> {
    sqlx::query_as::<_, RatingRanklistItem>(
        r#"
        WITH latest_delta AS (
            SELECT DISTINCT ON (user_id)
                user_id,
                delta
            FROM user_rating_history
            ORDER BY user_id, calculated_at DESC, contest_id DESC
        )
        SELECT
            RANK() OVER (ORDER BY u.rating DESC)::int AS rank,
            u.id AS user_id,
            u.username::text AS username,
            u.nickname,
            u.school,
            u.rating,
            u.max_rating,
            u.rated_contest_count,
            u.lifetime_points,
            ld.delta AS last_delta
        FROM users u
        LEFT JOIN latest_delta ld ON ld.user_id = u.id
        WHERE u.is_active = true
          AND u.rated_contest_count > 0
          AND (NOT $1 OR u.role = 'user')
        ORDER BY rank ASC, u.max_rating DESC, u.rated_contest_count DESC, u.id ASC
        "#,
    )
    .bind(exclude_staff)
    .fetch_all(pool)
    .await
}

pub fn slice_rating_ranklist(
    all_rows: Vec<RatingRanklistItem>,
    viewer_user_id: Option<i64>,
    q: Option<&str>,
    school: Option<&str>,
    page: i64,
    page_size: i64,
) -> RatingRanklistResponse {
    let my_row = viewer_user_id.and_then(|uid| all_rows.iter().find(|r| r.user_id == uid).cloned());
    let schools: Vec<String> = all_rows
        .iter()
        .filter_map(|r| r.school.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let q_lower = q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());
    let school_trimmed = school.map(str::trim).filter(|s| !s.is_empty());

    let filtered: Vec<RatingRanklistItem> = all_rows
        .into_iter()
        .filter(|row| {
            if let Some(target_school) = school_trimmed {
                let row_school = row.school.as_deref().map(str::trim).unwrap_or("");
                if !row_school.eq_ignore_ascii_case(target_school) {
                    return false;
                }
            }
            if let Some(ref kw) = q_lower {
                let in_user = row.username.to_lowercase().contains(kw);
                let in_nick = row.nickname.to_lowercase().contains(kw);
                let in_school = row
                    .school
                    .as_deref()
                    .map(|s| s.to_lowercase().contains(kw))
                    .unwrap_or(false);
                if !in_user && !in_nick && !in_school {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len() as i64;
    let start = ((page - 1).max(0) * page_size) as usize;
    let items = filtered
        .into_iter()
        .skip(start)
        .take(page_size.max(1) as usize)
        .collect();

    RatingRanklistResponse {
        items,
        total,
        page,
        page_size,
        my_row,
        schools,
    }
}

pub async fn get_user_rating_history(
    pool: &PgPool,
    user_id: i64,
) -> Result<Vec<UserRatingHistoryItem>, sqlx::Error> {
    sqlx::query_as::<_, UserRatingHistoryItem>(
        r#"
        SELECT
            h.contest_id,
            c.title AS contest_title,
            h.rank,
            h.old_rating,
            h.new_rating,
            h.delta,
            h.calculated_at
        FROM user_rating_history h
        JOIN contests c ON c.id = h.contest_id
        WHERE h.user_id = $1
        ORDER BY c.end_at ASC, h.contest_id ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

/// Compute a single user's current global solved rank & rating rank for their profile header.
pub async fn get_user_global_ranks(
    pool: &PgPool,
    user_id: i64,
    exclude_staff: bool,
) -> Result<(Option<i32>, Option<i32>), sqlx::Error> {
    let solved_rank: Option<(i32,)> = sqlx::query_as(
        r#"
        WITH solved_agg AS (
            SELECT ups.user_id, COUNT(*)::bigint AS solved_count
            FROM user_problem_status ups
            JOIN problems p ON p.id = ups.problem_id
            WHERE ups.status = 'solved' AND p.is_visible = true
            GROUP BY ups.user_id
        ),
        sub_agg AS (
            SELECT s.user_id, COUNT(*)::bigint AS submission_count
            FROM submissions s
            JOIN problems p ON p.id = s.problem_id
            WHERE p.is_visible = true AND s.virtual_round_id IS NULL
            GROUP BY s.user_id
        ),
        ranked AS (
            SELECT
                u.id AS user_id,
                RANK() OVER (
                    ORDER BY COALESCE(sa.solved_count, 0) DESC, COALESCE(sub.submission_count, 0) ASC
                )::int AS rank
            FROM users u
            LEFT JOIN solved_agg sa ON sa.user_id = u.id
            LEFT JOIN sub_agg sub ON sub.user_id = u.id
            WHERE u.is_active = true
              AND (NOT $2 OR u.role = 'user')
              AND (COALESCE(sa.solved_count, 0) > 0 OR COALESCE(sub.submission_count, 0) > 0)
        )
        SELECT rank FROM ranked WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .bind(exclude_staff)
    .fetch_optional(pool)
    .await?;

    let rating_rank: Option<(i32,)> = sqlx::query_as(
        r#"
        WITH ranked AS (
            SELECT
                u.id AS user_id,
                RANK() OVER (ORDER BY u.rating DESC)::int AS rank
            FROM users u
            WHERE u.is_active = true
              AND u.rated_contest_count > 0
              AND (NOT $2 OR u.role = 'user')
        )
        SELECT rank FROM ranked WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .bind(exclude_staff)
    .fetch_optional(pool)
    .await?;

    Ok((solved_rank.map(|(r,)| r), rating_rank.map(|(r,)| r)))
}

/// Compute `(user_id, global_solved_rank, global_rating_rank)` for every active ranked user in one
/// pass so the API layer can populate a Redis hash cache (`hgoj:ranklist:global_ranks:{ex}`) and
/// serve `GET /api/v1/users/{id}` in O(1) without rescanning `submissions` per request.
pub async fn get_all_user_global_ranks(
    pool: &PgPool,
    exclude_staff: bool,
) -> Result<Vec<(i64, Option<i32>, Option<i32>)>, sqlx::Error> {
    sqlx::query_as(
        r#"
        WITH solved_agg AS (
            SELECT ups.user_id, COUNT(*)::bigint AS solved_count
            FROM user_problem_status ups
            JOIN problems p ON p.id = ups.problem_id
            WHERE ups.status = 'solved' AND p.is_visible = true
            GROUP BY ups.user_id
        ),
        sub_agg AS (
            SELECT s.user_id, COUNT(*)::bigint AS submission_count
            FROM submissions s
            JOIN problems p ON p.id = s.problem_id
            WHERE p.is_visible = true AND s.virtual_round_id IS NULL
            GROUP BY s.user_id
        ),
        solved_ranked AS (
            SELECT
                u.id AS user_id,
                RANK() OVER (
                    ORDER BY COALESCE(sa.solved_count, 0) DESC, COALESCE(sub.submission_count, 0) ASC
                )::int AS rank
            FROM users u
            LEFT JOIN solved_agg sa ON sa.user_id = u.id
            LEFT JOIN sub_agg sub ON sub.user_id = u.id
            WHERE u.is_active = true
              AND (NOT $1 OR u.role = 'user')
              AND (COALESCE(sa.solved_count, 0) > 0 OR COALESCE(sub.submission_count, 0) > 0)
        ),
        rating_ranked AS (
            SELECT
                u.id AS user_id,
                RANK() OVER (ORDER BY u.rating DESC)::int AS rank
            FROM users u
            WHERE u.is_active = true
              AND u.rated_contest_count > 0
              AND (NOT $1 OR u.role = 'user')
        )
        SELECT
            COALESCE(sr.user_id, rr.user_id) AS user_id,
            sr.rank AS solved_rank,
            rr.rank AS rating_rank
        FROM solved_ranked sr
        FULL OUTER JOIN rating_ranked rr ON rr.user_id = sr.user_id
        "#,
    )
    .bind(exclude_staff)
    .fetch_all(pool)
    .await
}

#[derive(Debug, sqlx::FromRow)]
struct RatedContestReplayRow {
    id: i64,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    scoring_rule: ScoringRule,
    rule_config: Json<serde_json::Value>,
    freeze_minutes: i32,
    unfrozen_at: Option<DateTime<Utc>>,
    created_by: Option<i64>,
    is_rated: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct ReplayProblemRow {
    problem_id: i64,
    label: String,
    score: i32,
}

#[derive(Debug, sqlx::FromRow)]
struct ReplayOverrideRow {
    user_id: i64,
    is_starred: bool,
    is_disqualified: bool,
    remark: String,
}

#[derive(Debug, sqlx::FromRow)]
struct ReplaySubRow {
    user_id: i64,
    username: String,
    nickname: String,
    school: Option<String>,
    user_role: UserRole,
    problem_id: i64,
    status: SubmissionStatus,
    result: Option<JudgeResult>,
    pass_rate: Option<f64>,
    score: Option<f64>,
    score_max: Option<i32>,
    queued_at: DateTime<Utc>,
}

/// Transactionally calculate (or replay-recalculate) all global Ratings including `target_contest_id`.
pub async fn recalculate_all_rated_contests(
    pool: &PgPool,
    target_contest_id: i64,
) -> Result<CalculateRatingResponse, AppError> {
    let now = Utc::now();
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("db tx begin: {e}")))?;

    let target: Option<RatedContestReplayRow> = sqlx::query_as(
        r#"
        SELECT id, start_at, end_at, scoring_rule, rule_config, freeze_minutes, unfrozen_at, created_by, is_rated
        FROM contests
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(target_contest_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("db load target contest: {e}")))?;

    let target = target.ok_or_else(|| AppError::not_found("比赛不存在"))?;
    if !target.is_rated {
        return Err(AppError::bad_request(
            "contest_not_rated",
            "该比赛未开启 Rated 计分，请先在比赛设置中开启",
        ));
    }
    if now <= target.end_at {
        return Err(AppError::bad_request(
            "contest_not_ended",
            "比赛尚未结束，暂不可结算 Rating",
        ));
    }
    let target_cfg =
        ContestRuleConfig::from_json_with_defaults(target.scoring_rule, &target.rule_config.0);
    let target_vis = ContestVisibilityState::evaluate(
        target.scoring_rule,
        &target_cfg,
        target.start_at,
        target.end_at,
        target.freeze_minutes,
        target.unfrozen_at,
        now,
    );
    if target_vis.is_contest_frozen {
        return Err(AppError::bad_request(
            "contest_still_frozen",
            "该比赛仍处于封榜状态，请先解榜后再结算 Rating",
        ));
    }

    // Mark target contest as calculated so it is included in chronological replay
    sqlx::query("UPDATE contests SET rating_calculated_at = $2 WHERE id = $1")
        .bind(target_contest_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db mark rating_calculated_at: {e}")))?;

    let contests: Vec<RatedContestReplayRow> = sqlx::query_as(
        r#"
        SELECT id, start_at, end_at, scoring_rule, rule_config, freeze_minutes, unfrozen_at, created_by, is_rated
        FROM contests
        WHERE is_rated = true
          AND rating_calculated_at IS NOT NULL
        ORDER BY end_at ASC, id ASC
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("db list rated contests: {e}")))?;

    // Reset all ratings & history before deterministic chronological replay
    sqlx::query("UPDATE users SET rating = $1, max_rating = $1, rated_contest_count = 0")
        .bind(DEFAULT_INITIAL_RATING)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db reset users rating: {e}")))?;

    sqlx::query("DELETE FROM user_rating_history")
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db clear rating history: {e}")))?;

    // user_id -> (current_rating, max_rating, rated_contest_count)
    let mut user_states: HashMap<i64, (i32, i32, i32)> = HashMap::new();
    let mut target_affected_users: usize = 0;

    for c in &contests {
        let cfg = ContestRuleConfig::from_json_with_defaults(c.scoring_rule, &c.rule_config.0);
        let probs: Vec<ReplayProblemRow> = sqlx::query_as(
            "SELECT problem_id, label, score FROM contest_problems WHERE contest_id = $1 ORDER BY ordinal ASC, label ASC",
        )
        .bind(c.id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db replay problems: {e}")))?;

        let ovs: Vec<ReplayOverrideRow> = sqlx::query_as(
            "SELECT user_id, is_starred, is_disqualified, remark FROM contest_participants WHERE contest_id = $1",
        )
        .bind(c.id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db replay overrides: {e}")))?;

        let subs: Vec<ReplaySubRow> = sqlx::query_as(
            r#"
            SELECT
                s.user_id,
                u.username::text AS username,
                u.nickname,
                u.school,
                u.role AS user_role,
                s.problem_id,
                s.status,
                s.result,
                s.pass_rate::float8 AS pass_rate,
                s.score::float8 AS score,
                s.score_max,
                s.queued_at
            FROM submissions s
            JOIN users u ON u.id = s.user_id
            WHERE s.contest_id = $1
              AND s.virtual_round_id IS NULL
              AND s.status <> 'failed'
              AND s.queued_at >= $2
              AND s.queued_at <= $3
            ORDER BY s.queued_at ASC, s.id ASC
            "#,
        )
        .bind(c.id)
        .bind(c.start_at)
        .bind(c.end_at)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db replay subs: {e}")))?;

        let prob_metas: Vec<ScoreboardProblemMeta> = probs
            .into_iter()
            .map(|p| ScoreboardProblemMeta {
                problem_id: p.problem_id,
                label: p.label,
                score: p.score,
            })
            .collect();
        let ov_map: HashMap<i64, ScoreboardParticipantOverride> = ovs
            .into_iter()
            .map(|o| {
                (
                    o.user_id,
                    ScoreboardParticipantOverride {
                        is_starred: o.is_starred,
                        is_disqualified: o.is_disqualified,
                        remark: o.remark,
                    },
                )
            })
            .collect();
        let sub_inputs: Vec<ScoreboardSubmissionInput> = subs
            .into_iter()
            .map(|s| ScoreboardSubmissionInput {
                user_id: s.user_id,
                username: s.username,
                nickname: s.nickname,
                school: s.school,
                user_role: s.user_role,
                problem_id: s.problem_id,
                status: s.status,
                result: s.result,
                pass_rate: s.pass_rate,
                score: s.score,
                score_max: s.score_max,
                queued_at: s.queued_at,
            })
            .collect();

        let board = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: c.scoring_rule,
            rule_config: &cfg,
            start_at: c.start_at,
            end_at: c.end_at,
            freeze_minutes: c.freeze_minutes,
            unfrozen_at: c.unfrozen_at,
            created_by: c.created_by,
            now,
            viewer_is_manager: true,
            preview_frozen: false,
            is_virtual: false,
            problems: &prob_metas,
            overrides: &ov_map,
            submissions: &sub_inputs,
        });

        let official_inputs: Vec<RatingParticipantInput> = board
            .rows
            .iter()
            .filter(|r| !r.is_starred && !r.is_disqualified && r.rank > 0)
            .map(|r| {
                let old_rating = user_states
                    .get(&r.user_id)
                    .map(|(cur, _, _)| *cur)
                    .unwrap_or(DEFAULT_INITIAL_RATING);
                RatingParticipantInput {
                    user_id: r.user_id,
                    rank: r.rank,
                    old_rating,
                }
            })
            .collect();

        if official_inputs.len() < 2 {
            if c.id == target_contest_id {
                return Err(AppError::bad_request(
                    "insufficient_rated_participants",
                    "至少需要 2 名正式参赛选手（非打星、非 DQ）才能结算 Rating",
                ));
            }
            continue;
        }

        let updates = calculate_contest_ratings(&official_inputs);
        if c.id == target_contest_id {
            target_affected_users = updates.len();
        }

        for u in updates {
            let entry = user_states.entry(u.user_id).or_insert((
                DEFAULT_INITIAL_RATING,
                DEFAULT_INITIAL_RATING,
                0,
            ));
            entry.0 = u.new_rating;
            if u.new_rating > entry.1 || entry.2 == 0 {
                entry.1 = u
                    .new_rating
                    .max(if entry.2 == 0 { u.new_rating } else { entry.1 });
            }
            entry.2 += 1;

            sqlx::query(
                r#"
                INSERT INTO user_rating_history (
                    contest_id, user_id, rank, old_rating, new_rating, delta, calculated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
            )
            .bind(c.id)
            .bind(u.user_id)
            .bind(u.rank)
            .bind(u.old_rating)
            .bind(u.new_rating)
            .bind(u.delta)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("db insert rating history: {e}")))?;
        }
    }

    for (uid, (rating, max_rating, cnt)) in user_states {
        sqlx::query(
            "UPDATE users SET rating = $2, max_rating = $3, rated_contest_count = $4 WHERE id = $1",
        )
        .bind(uid)
        .bind(rating)
        .bind(max_rating)
        .bind(cnt)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("db update user rating: {e}")))?;
    }

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("db commit rating tx: {e}")))?;

    Ok(CalculateRatingResponse {
        contest_id: target_contest_id,
        affected_users: target_affected_users,
        recalculated_contests: contests.len(),
        calculated_at: now,
    })
}
