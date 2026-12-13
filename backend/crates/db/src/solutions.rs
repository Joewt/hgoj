use crate::models::{SiteSettings, UserRow};
use crate::points::{apply_ledger_entry_tx, LedgerEntryInput};
use crate::problems::is_problem_in_active_contest;
use crate::search::like_pattern;
use chrono::{DateTime, Utc};
use hgoj_domain::{
    avatar_url, build_comment_excerpt, business_day_window_utc, evaluate_capabilities,
    growth_level_for, AppError, AvatarProvider, CommentModerationMode, CommentReportReason,
    CommentReportStatus, CommentStatus, PointReason, PointsConfig, SolutionConfig,
    SolutionEligibility, SolutionEligibilityReason, SolutionModerationAction, SolutionSort,
    UserRole,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SolutionAuthorView {
    pub id: i64,
    pub username: String,
    pub nickname: String,
    pub role: UserRole,
    pub growth_level: u8,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SolutionSummaryView {
    pub id: i64,
    pub problem_id: i64,
    pub language_id: Option<i16>,
    pub language_code: Option<String>,
    pub language_name: Option<String>,
    pub title: String,
    pub summary: String,
    pub excerpt: String,
    pub status: CommentStatus,
    pub is_pinned: bool,
    pub is_featured: bool,
    pub like_count: i32,
    pub tip_count: i32,
    pub tip_user_count: i64,
    pub tip_points_total: i32,
    pub liked_by_me: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub author: SolutionAuthorView,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SolutionTipItem {
    pub id: i64,
    pub solution_id: i64,
    pub amount: i32,
    pub message: String,
    pub tipper: SolutionAuthorView,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SolutionDetailView {
    pub id: i64,
    pub problem_id: i64,
    pub problem_title: String,
    pub language_id: Option<i16>,
    pub language_code: Option<String>,
    pub language_name: Option<String>,
    pub title: String,
    pub summary: String,
    pub content_md: String,
    pub status: CommentStatus,
    pub is_pinned: bool,
    pub is_featured: bool,
    pub like_count: i32,
    pub tip_count: i32,
    pub tip_user_count: i64,
    pub tip_points_total: i32,
    pub liked_by_me: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub moderation_reason: Option<String>,
    pub author: SolutionAuthorView,
    pub recent_tips: Vec<SolutionTipItem>,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MySolutionItem {
    pub id: i64,
    pub problem_id: i64,
    pub problem_title: String,
    pub language_id: Option<i16>,
    pub language_name: Option<String>,
    pub title: String,
    pub summary: String,
    pub status: CommentStatus,
    pub is_pinned: bool,
    pub is_featured: bool,
    pub like_count: i32,
    pub tip_count: i32,
    pub tip_points_total: i32,
    pub moderation_reason: Option<String>,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminSolutionItem {
    pub id: i64,
    pub problem_id: i64,
    pub problem_title: String,
    pub problem_is_visible: bool,
    pub author_id: i64,
    pub author_username: String,
    pub author_nickname: String,
    pub language_id: Option<i16>,
    pub language_name: Option<String>,
    pub title: String,
    pub summary: String,
    pub status: CommentStatus,
    pub is_pinned: bool,
    pub is_featured: bool,
    pub like_count: i32,
    pub report_count: i32,
    pub open_report_count: i64,
    pub tip_count: i32,
    pub tip_points_total: i32,
    pub moderation_reason: String,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminSolutionReportItem {
    pub id: i64,
    pub reporter_id: i64,
    pub reporter_username: String,
    pub reporter_nickname: String,
    pub reason: CommentReportReason,
    pub detail: String,
    pub status: CommentReportStatus,
    pub handled_note: String,
    pub handled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminSolutionDetail {
    pub item: AdminSolutionItem,
    pub content_md: String,
    pub client_ip: String,
    pub matched_rules: Vec<String>,
    pub reports: Vec<AdminSolutionReportItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminSolutionSummary {
    pub pending_review: i64,
    pub hidden_by_reports: i64,
    pub open_reports: i64,
    pub published_total: i64,
    pub featured_total: i64,
    pub total_tip_points: i64,
    pub total_tip_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TipSolutionResult {
    pub tip_id: i64,
    pub solution_id: i64,
    pub amount: i32,
    pub tipper_balance_after: i32,
    pub solution_tip_count: i32,
    pub solution_tip_user_count: i64,
    pub solution_tip_points_total: i32,
    pub idempotent_replay: bool,
    #[serde(skip)]
    pub author_id: i64,
    #[serde(skip)]
    pub problem_id: i64,
    #[serde(skip)]
    pub solution_title: String,
}

#[derive(Debug, Clone)]
pub struct ModeratedSolutionOutcome {
    pub solution_id: i64,
    pub problem_id: i64,
    pub author_id: i64,
    pub title: String,
    pub previous_status: CommentStatus,
    pub new_status: CommentStatus,
    pub was_featured: bool,
    pub is_featured: bool,
    pub is_pinned: bool,
}

#[derive(Debug, Clone)]
pub struct CreateSolutionInput<'a> {
    pub problem_id: i64,
    pub author_id: i64,
    pub language_id: Option<i16>,
    pub title: &'a str,
    pub summary: &'a str,
    pub content_md: &'a str,
    pub content_hash: &'a str,
    pub status: CommentStatus,
    pub client_ip: &'a str,
    pub matched_rules: &'a [String],
}

#[derive(Debug, Clone)]
pub struct ProblemSolutionGuard {
    pub exists: bool,
    pub visible: bool,
    pub in_active_contest: bool,
    pub solutions_locked: bool,
    pub title: String,
}

pub async fn get_solution_config(pool: &PgPool) -> Result<SolutionConfig, sqlx::Error> {
    let row: Option<(serde_json::Value,)> =
        sqlx::query_as("SELECT value FROM settings WHERE key = 'site.solution_config'")
            .fetch_optional(pool)
            .await?;
    Ok(match row {
        Some((val,)) => SolutionConfig::from_json_with_defaults(&val),
        None => SolutionConfig::default(),
    })
}

pub async fn update_solution_config(
    pool: &PgPool,
    cfg: &SolutionConfig,
) -> Result<SolutionConfig, sqlx::Error> {
    let val = serde_json::to_value(cfg).unwrap_or_else(|_| serde_json::json!({}));
    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES ('site.solution_config', $1, now())
        ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
        "#,
    )
    .bind(val)
    .execute(pool)
    .await?;
    get_solution_config(pool).await
}

pub async fn is_language_enabled(pool: &PgPool, language_id: i16) -> Result<bool, sqlx::Error> {
    let (enabled,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM languages WHERE id = $1 AND enabled = true)")
            .bind(language_id)
            .fetch_one(pool)
            .await?;
    Ok(enabled)
}

pub async fn set_problem_solutions_locked(
    pool: &PgPool,
    problem_id: i64,
    locked: bool,
) -> Result<bool, sqlx::Error> {
    let res =
        sqlx::query("UPDATE problems SET solutions_locked = $2, updated_at = now() WHERE id = $1")
            .bind(problem_id)
            .bind(locked)
            .execute(pool)
            .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn check_problem_solution_guard(
    pool: &PgPool,
    problem_id: i64,
    is_admin: bool,
) -> Result<ProblemSolutionGuard, sqlx::Error> {
    let row: Option<(String, bool, bool)> =
        sqlx::query_as("SELECT title, is_visible, solutions_locked FROM problems WHERE id = $1")
            .bind(problem_id)
            .fetch_optional(pool)
            .await?;

    let Some((title, is_visible, solutions_locked)) = row else {
        return Ok(ProblemSolutionGuard {
            exists: false,
            visible: false,
            in_active_contest: false,
            solutions_locked: true,
            title: String::new(),
        });
    };

    if !is_visible && !is_admin {
        return Ok(ProblemSolutionGuard {
            exists: true,
            visible: false,
            in_active_contest: false,
            solutions_locked: true,
            title,
        });
    }

    let in_active_contest = is_problem_in_active_contest(pool, problem_id).await?;
    Ok(ProblemSolutionGuard {
        exists: true,
        visible: true,
        in_active_contest,
        solutions_locked,
        title,
    })
}

pub async fn evaluate_solution_eligibility(
    pool: &PgPool,
    problem_id: i64,
    guard: &ProblemSolutionGuard,
    user: &UserRow,
    site: &SiteSettings,
    points_cfg: &PointsConfig,
    sol_cfg: &SolutionConfig,
) -> Result<SolutionEligibility, sqlx::Error> {
    let is_staff = user.role.is_teacher_or_admin();
    let now = Utc::now();
    let is_muted = !user.role.is_admin()
        && user
            .comment_muted_until
            .map(|until| until > now)
            .unwrap_or(false);

    let (has_solved,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM user_problem_status
            WHERE user_id = $1 AND problem_id = $2 AND status = 'solved'
        )
        "#,
    )
    .bind(user.id)
    .bind(problem_id)
    .fetch_one(pool)
    .await?;

    let (my_count,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM solutions
        WHERE problem_id = $1
          AND author_id = $2
          AND status IN ('published', 'pending_review')
        "#,
    )
    .bind(problem_id)
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    let email_restricted = site.email_verification_required && !user.email_verified && !is_staff;
    let caps = evaluate_capabilities(points_cfg, user.lifetime_points, user.role);

    let reason = if !sol_cfg.enabled {
        SolutionEligibilityReason::Disabled
    } else if !user.role.is_admin() && sol_cfg.moderation_mode == CommentModerationMode::Readonly {
        SolutionEligibilityReason::Readonly
    } else if !user.role.is_admin() && guard.in_active_contest {
        SolutionEligibilityReason::ActiveContest
    } else if !user.role.is_admin() && guard.solutions_locked {
        SolutionEligibilityReason::ProblemLocked
    } else if is_muted {
        SolutionEligibilityReason::Muted
    } else if email_restricted {
        SolutionEligibilityReason::EmailUnverified
    } else if !is_staff && !caps.can_post_solution {
        SolutionEligibilityReason::InsufficientPoints
    } else if !is_staff && sol_cfg.require_ac_to_post && !has_solved {
        SolutionEligibilityReason::AcRequired
    } else if !user.role.is_admin() && my_count >= sol_cfg.max_solutions_per_user_per_problem as i64
    {
        SolutionEligibilityReason::LimitReached
    } else {
        SolutionEligibilityReason::Ok
    };

    Ok(SolutionEligibility {
        can_post: reason == SolutionEligibilityReason::Ok,
        reason,
        mute_until: if is_muted {
            user.comment_muted_until
        } else {
            None
        },
        mute_reason: if is_muted && !user.comment_mute_reason.is_empty() {
            Some(user.comment_mute_reason.clone())
        } else {
            None
        },
        min_points_required: points_cfg.solution_min_lifetime_points,
        my_lifetime_points: user.lifetime_points,
        email_verified: user.email_verified,
        require_ac_to_post: sol_cfg.require_ac_to_post,
        has_solved_problem: has_solved,
        my_solution_count: my_count,
        max_solutions_per_problem: sol_cfg.max_solutions_per_user_per_problem,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_author(
    id: i64,
    username: String,
    nickname: String,
    email: &str,
    avatar_public_id: Option<uuid::Uuid>,
    role: UserRole,
    lifetime_points: i32,
    avatar_provider: AvatarProvider,
) -> SolutionAuthorView {
    SolutionAuthorView {
        id,
        username,
        nickname,
        role,
        growth_level: growth_level_for(lifetime_points).level,
        avatar_url: avatar_url(avatar_provider, email, avatar_public_id),
    }
}

#[derive(sqlx::FromRow)]
struct RawSolutionSummaryRow {
    id: i64,
    problem_id: i64,
    language_id: Option<i16>,
    language_code: Option<String>,
    language_name: Option<String>,
    title: String,
    summary: String,
    content_md: String,
    status: CommentStatus,
    is_pinned: bool,
    is_featured: bool,
    like_count: i32,
    tip_count: i32,
    tip_user_count: i64,
    tip_points_total: i32,
    liked_by_me: bool,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_email: String,
    author_avatar_public_id: Option<uuid::Uuid>,
    author_role: UserRole,
    author_lifetime_points: i32,
    edited_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[allow(clippy::too_many_arguments)]
pub async fn list_problem_solutions(
    pool: &PgPool,
    problem_id: i64,
    language_id: Option<i16>,
    featured_only: bool,
    sort: SolutionSort,
    viewer_user_id: Option<i64>,
    viewer_is_admin: bool,
    avatar_provider: AvatarProvider,
    page: i64,
    page_size: i64,
) -> Result<(Vec<SolutionSummaryView>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM solutions s
        WHERE s.problem_id = $1
          AND (
              s.status = 'published'
              OR ($2::bigint IS NOT NULL AND s.author_id = $2 AND s.status = 'pending_review')
          )
          AND ($3::smallint IS NULL OR s.language_id = $3)
          AND ($4 = false OR s.is_featured = true)
        "#,
    )
    .bind(problem_id)
    .bind(viewer_user_id)
    .bind(language_id)
    .bind(featured_only)
    .fetch_one(pool)
    .await?;

    let order_clause = match sort {
        SolutionSort::Recommended => {
            "s.is_pinned DESC, s.is_featured DESC, (s.like_count * 2 + s.tip_points_total) DESC, s.created_at DESC, s.id DESC"
        }
        SolutionSort::Newest => "s.is_pinned DESC, s.created_at DESC, s.id DESC",
        SolutionSort::MostLiked => "s.is_pinned DESC, s.like_count DESC, s.created_at DESC, s.id DESC",
        SolutionSort::MostTipped => {
            "s.is_pinned DESC, s.tip_points_total DESC, s.tip_count DESC, s.created_at DESC, s.id DESC"
        }
    };

    let sql = format!(
        r#"
        SELECT
            s.id,
            s.problem_id,
            s.language_id,
            l.code AS language_code,
            l.name AS language_name,
            s.title,
            s.summary,
            LEFT(s.content_md, 4096) AS content_md,
            s.status,
            s.is_pinned,
            s.is_featured,
            s.like_count,
            s.tip_count,
            COALESCE(tu.cnt, 0)::bigint AS tip_user_count,
            s.tip_points_total,
            CASE
                WHEN $2::bigint IS NOT NULL AND EXISTS(
                    SELECT 1 FROM solution_likes sl WHERE sl.solution_id = s.id AND sl.user_id = $2
                ) THEN true
                ELSE false
            END AS liked_by_me,
            u.id AS author_id,
            u.username::text AS author_username,
            u.nickname AS author_nickname,
            u.email::text AS author_email, u.avatar_asset_public_id AS author_avatar_public_id,
            u.role AS author_role,
            u.lifetime_points AS author_lifetime_points,
            s.edited_at,
            s.created_at
        FROM solutions s
        JOIN users u ON u.id = s.author_id
        LEFT JOIN languages l ON l.id = s.language_id
        LEFT JOIN LATERAL (
            SELECT COUNT(DISTINCT st.tipper_id) AS cnt
            FROM solution_tips st
            WHERE st.solution_id = s.id
        ) tu ON true
        WHERE s.problem_id = $1
          AND (
              s.status = 'published'
              OR ($2::bigint IS NOT NULL AND s.author_id = $2 AND s.status = 'pending_review')
          )
          AND ($3::smallint IS NULL OR s.language_id = $3)
          AND ($4 = false OR s.is_featured = true)
        ORDER BY {order_clause}
        LIMIT $5 OFFSET $6
        "#
    );

    let rows = sqlx::query_as::<_, RawSolutionSummaryRow>(sqlx::AssertSqlSafe(sql))
        .bind(problem_id)
        .bind(viewer_user_id)
        .bind(language_id)
        .bind(featured_only)
        .bind(page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;

    let items = rows
        .into_iter()
        .map(|r| {
            let is_author = viewer_user_id == Some(r.author_id);
            let excerpt = build_comment_excerpt(&r.content_md, false, 180);
            SolutionSummaryView {
                id: r.id,
                problem_id: r.problem_id,
                language_id: r.language_id,
                language_code: r.language_code,
                language_name: r.language_name,
                title: r.title,
                summary: r.summary,
                excerpt,
                status: r.status,
                is_pinned: r.is_pinned,
                is_featured: r.is_featured,
                like_count: r.like_count,
                tip_count: r.tip_count,
                tip_user_count: r.tip_user_count,
                tip_points_total: r.tip_points_total,
                liked_by_me: r.liked_by_me,
                can_edit: is_author || viewer_is_admin,
                can_delete: is_author || viewer_is_admin,
                author: build_author(
                    r.author_id,
                    r.author_username,
                    r.author_nickname,
                    &r.author_email,
                    r.author_avatar_public_id,
                    r.author_role,
                    r.author_lifetime_points,
                    avatar_provider,
                ),
                edited_at: r.edited_at,
                created_at: r.created_at,
            }
        })
        .collect();

    Ok((items, total))
}

#[derive(sqlx::FromRow)]
struct RawSolutionDetailRow {
    id: i64,
    problem_id: i64,
    problem_title: String,
    problem_is_visible: bool,
    language_id: Option<i16>,
    language_code: Option<String>,
    language_name: Option<String>,
    title: String,
    summary: String,
    content_md: String,
    status: CommentStatus,
    is_pinned: bool,
    is_featured: bool,
    like_count: i32,
    tip_count: i32,
    tip_user_count: i64,
    tip_points_total: i32,
    liked_by_me: bool,
    moderation_reason: String,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_email: String,
    author_avatar_public_id: Option<uuid::Uuid>,
    author_role: UserRole,
    author_lifetime_points: i32,
    edited_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct RawTipRow {
    id: i64,
    solution_id: i64,
    amount: i32,
    message: String,
    tipper_id: i64,
    tipper_username: String,
    tipper_nickname: String,
    tipper_email: String,
    tipper_avatar_public_id: Option<uuid::Uuid>,
    tipper_role: UserRole,
    tipper_lifetime_points: i32,
    created_at: DateTime<Utc>,
}

pub async fn list_solution_tips(
    pool: &PgPool,
    solution_id: i64,
    avatar_provider: AvatarProvider,
    page: i64,
    page_size: i64,
) -> Result<(Vec<SolutionTipItem>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let (total,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM solution_tips WHERE solution_id = $1")
            .bind(solution_id)
            .fetch_one(pool)
            .await?;

    let rows = sqlx::query_as::<_, RawTipRow>(
        r#"
        SELECT
            st.id,
            st.solution_id,
            st.amount,
            st.message,
            u.id AS tipper_id,
            u.username::text AS tipper_username,
            u.nickname AS tipper_nickname,
            u.email::text AS tipper_email, u.avatar_asset_public_id AS tipper_avatar_public_id,
            u.role AS tipper_role,
            u.lifetime_points AS tipper_lifetime_points,
            st.created_at
        FROM solution_tips st
        JOIN users u ON u.id = st.tipper_id
        WHERE st.solution_id = $1
        ORDER BY st.created_at DESC, st.id DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(solution_id)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| SolutionTipItem {
            id: r.id,
            solution_id: r.solution_id,
            amount: r.amount,
            message: r.message,
            tipper: build_author(
                r.tipper_id,
                r.tipper_username,
                r.tipper_nickname,
                &r.tipper_email,
                r.tipper_avatar_public_id,
                r.tipper_role,
                r.tipper_lifetime_points,
                avatar_provider,
            ),
            created_at: r.created_at,
        })
        .collect();

    Ok((items, total))
}

pub async fn get_solution_detail(
    pool: &PgPool,
    solution_id: i64,
    viewer_user_id: Option<i64>,
    viewer_is_admin: bool,
    avatar_provider: AvatarProvider,
) -> Result<SolutionDetailView, AppError> {
    let row = sqlx::query_as::<_, RawSolutionDetailRow>(
        r#"
        SELECT
            s.id,
            s.problem_id,
            p.title AS problem_title,
            p.is_visible AS problem_is_visible,
            s.language_id,
            l.code AS language_code,
            l.name AS language_name,
            s.title,
            s.summary,
            s.content_md,
            s.status,
            s.is_pinned,
            s.is_featured,
            s.like_count,
            s.tip_count,
            COALESCE(tu.cnt, 0)::bigint AS tip_user_count,
            s.tip_points_total,
            CASE
                WHEN $2::bigint IS NOT NULL AND EXISTS(
                    SELECT 1 FROM solution_likes sl WHERE sl.solution_id = s.id AND sl.user_id = $2
                ) THEN true
                ELSE false
            END AS liked_by_me,
            s.moderation_reason,
            u.id AS author_id,
            u.username::text AS author_username,
            u.nickname AS author_nickname,
            u.email::text AS author_email, u.avatar_asset_public_id AS author_avatar_public_id,
            u.role AS author_role,
            u.lifetime_points AS author_lifetime_points,
            s.edited_at,
            s.created_at
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        JOIN users u ON u.id = s.author_id
        LEFT JOIN languages l ON l.id = s.language_id
        LEFT JOIN LATERAL (
            SELECT COUNT(DISTINCT st.tipper_id) AS cnt
            FROM solution_tips st
            WHERE st.solution_id = s.id
        ) tu ON true
        WHERE s.id = $1
        "#,
    )
    .bind(solution_id)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("load solution detail: {e}")))?;

    let Some(r) = row else {
        return Err(AppError::not_found("题解不存在"));
    };

    if !r.problem_is_visible && !viewer_is_admin {
        return Err(AppError::not_found("题解不存在"));
    }

    if !viewer_is_admin {
        let in_active = is_problem_in_active_contest(pool, r.problem_id)
            .await
            .map_err(|e| AppError::Internal(format!("check active contest: {e}")))?;
        if in_active {
            return Err(AppError::forbidden(
                "problem_in_active_contest",
                "该题目正在进行中的比赛内，暂不可查看题解",
            ));
        }
    }

    let is_author = viewer_user_id == Some(r.author_id);
    let visible_status = match r.status {
        CommentStatus::Published => true,
        CommentStatus::PendingReview => is_author || viewer_is_admin,
        CommentStatus::HiddenByReports
        | CommentStatus::DeletedByAuthor
        | CommentStatus::DeletedByAdmin => viewer_is_admin,
    };
    if !visible_status {
        return Err(AppError::not_found("题解不存在"));
    }

    let (recent_tips, _) = list_solution_tips(pool, r.id, avatar_provider, 1, 10)
        .await
        .map_err(|e| AppError::Internal(format!("load recent tips: {e}")))?;

    let show_reason = (is_author || viewer_is_admin) && !r.moderation_reason.is_empty();

    Ok(SolutionDetailView {
        id: r.id,
        problem_id: r.problem_id,
        problem_title: r.problem_title,
        language_id: r.language_id,
        language_code: r.language_code,
        language_name: r.language_name,
        title: r.title,
        summary: r.summary,
        content_md: r.content_md,
        status: r.status,
        is_pinned: r.is_pinned,
        is_featured: r.is_featured,
        like_count: r.like_count,
        tip_count: r.tip_count,
        tip_user_count: r.tip_user_count,
        tip_points_total: r.tip_points_total,
        liked_by_me: r.liked_by_me,
        can_edit: is_author || viewer_is_admin,
        can_delete: is_author || viewer_is_admin,
        moderation_reason: if show_reason {
            Some(r.moderation_reason)
        } else {
            None
        },
        author: build_author(
            r.author_id,
            r.author_username,
            r.author_nickname,
            &r.author_email,
            r.author_avatar_public_id,
            r.author_role,
            r.author_lifetime_points,
            avatar_provider,
        ),
        recent_tips,
        edited_at: r.edited_at,
        created_at: r.created_at,
    })
}

pub async fn create_solution(
    pool: &PgPool,
    input: CreateSolutionInput<'_>,
) -> Result<i64, sqlx::Error> {
    let rules_json =
        serde_json::to_value(input.matched_rules).unwrap_or_else(|_| serde_json::json!([]));
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO solutions (
            problem_id, author_id, language_id, title, summary, content_md, content_hash,
            status, client_ip, matched_rules
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id
        "#,
    )
    .bind(input.problem_id)
    .bind(input.author_id)
    .bind(input.language_id)
    .bind(input.title)
    .bind(input.summary)
    .bind(input.content_md)
    .bind(input.content_hash)
    .bind(input.status)
    .bind(input.client_ip)
    .bind(rules_json)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

#[derive(sqlx::FromRow)]
pub struct SolutionOwnershipInfo {
    pub id: i64,
    pub problem_id: i64,
    pub author_id: i64,
    pub status: CommentStatus,
    pub title: String,
    pub summary: String,
    pub content_md: String,
    pub language_id: Option<i16>,
    pub problem_is_visible: bool,
}

pub async fn get_solution_for_mutation(
    pool: &PgPool,
    solution_id: i64,
) -> Result<Option<SolutionOwnershipInfo>, sqlx::Error> {
    sqlx::query_as::<_, SolutionOwnershipInfo>(
        r#"
        SELECT s.id, s.problem_id, s.author_id, s.status, s.title, s.summary, s.content_md, s.language_id, p.is_visible AS problem_is_visible
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        WHERE s.id = $1
        "#,
    )
    .bind(solution_id)
    .fetch_optional(pool)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn update_solution(
    pool: &PgPool,
    solution_id: i64,
    user_id: i64,
    is_staff: bool,
    is_admin: bool,
    language_id: Option<i16>,
    title: &str,
    summary: &str,
    content_md: &str,
    content_hash: &str,
    outcome_publish: bool,
    matched_rules: &[String],
) -> Result<(), AppError> {
    let rules_json = serde_json::to_value(matched_rules).unwrap_or_else(|_| serde_json::json!([]));
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("update solution tx begin: {e}")))?;

    let row: Option<(i64, CommentStatus)> =
        sqlx::query_as("SELECT author_id, status FROM solutions WHERE id = $1 FOR UPDATE")
            .bind(solution_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("lock solution for update: {e}")))?;

    let Some((author_id, current_status)) = row else {
        return Err(AppError::not_found("题解不存在"));
    };
    if author_id != user_id && !is_admin {
        return Err(AppError::forbidden(
            "forbidden",
            "仅作者或管理员可编辑此题解",
        ));
    }
    if current_status.is_deleted() {
        return Err(AppError::not_found("题解已删除"));
    }

    // Only an Admin moderation action may restore hidden/pending content. Authors may edit
    // their own published solutions, but editing must never un-hide reported content or
    // auto-approve a solution that is waiting for review.
    let next_status = if is_staff {
        current_status
    } else if current_status == CommentStatus::HiddenByReports {
        CommentStatus::HiddenByReports
    } else if current_status == CommentStatus::PendingReview {
        CommentStatus::PendingReview
    } else if outcome_publish {
        CommentStatus::Published
    } else {
        CommentStatus::PendingReview
    };

    sqlx::query(
        r#"
        UPDATE solutions
        SET language_id = $2,
            title = $3,
            summary = $4,
            content_md = $5,
            content_hash = $6,
            status = $7,
            matched_rules = $8,
            edited_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(solution_id)
    .bind(language_id)
    .bind(title)
    .bind(summary)
    .bind(content_md)
    .bind(content_hash)
    .bind(next_status)
    .bind(rules_json)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("update solution: {e}")))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("update solution tx commit: {e}")))?;
    Ok(())
}

pub async fn soft_delete_solution(
    pool: &PgPool,
    solution_id: i64,
    by_admin: bool,
    moderator_id: Option<i64>,
    reason: &str,
) -> Result<(), sqlx::Error> {
    let new_status = if by_admin {
        CommentStatus::DeletedByAdmin
    } else {
        CommentStatus::DeletedByAuthor
    };
    sqlx::query(
        r#"
        UPDATE solutions
        SET status = $2,
            is_pinned = false,
            is_featured = false,
            moderated_by = COALESCE($3, moderated_by),
            moderation_reason = CASE WHEN $4 <> '' THEN $4 ELSE moderation_reason END,
            moderated_at = CASE WHEN $3 IS NOT NULL THEN now() ELSE moderated_at END,
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(solution_id)
    .bind(new_status)
    .bind(moderator_id)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(())
}

/// Toggle like on a published solution. Disallows self-liking. Returns `(liked, like_count)`.
pub async fn toggle_solution_like(
    pool: &PgPool,
    solution_id: i64,
    user_id: i64,
    is_admin: bool,
) -> Result<(bool, i32), AppError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("like tx begin: {e}")))?;

    let row: Option<(i64, i64, CommentStatus, bool)> = sqlx::query_as(
        r#"
        SELECT s.problem_id, s.author_id, s.status, p.is_visible
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        WHERE s.id = $1
        FOR UPDATE OF s
        "#,
    )
    .bind(solution_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("load solution for like: {e}")))?;

    let Some((problem_id, author_id, status, is_visible)) = row else {
        return Err(AppError::not_found("题解不存在"));
    };
    if (!is_visible && !is_admin) || status != CommentStatus::Published {
        return Err(AppError::not_found("题解不存在"));
    }
    if !is_admin
        && is_problem_in_active_contest(pool, problem_id)
            .await
            .map_err(|e| AppError::Internal(format!("check active contest for like: {e}")))?
    {
        return Err(AppError::forbidden(
            "problem_in_active_contest",
            "该题目正在进行中的比赛内，暂不可互动",
        ));
    }
    if author_id == user_id {
        return Err(AppError::bad_request(
            "cannot_like_own_solution",
            "不能给自己的题解点赞",
        ));
    }

    let deleted = sqlx::query("DELETE FROM solution_likes WHERE solution_id = $1 AND user_id = $2")
        .bind(solution_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("unlike solution: {e}")))?;

    let (liked, new_count): (bool, i32) = if deleted.rows_affected() > 0 {
        let (cnt,): (i32,) = sqlx::query_as(
            "UPDATE solutions SET like_count = GREATEST(like_count - 1, 0) WHERE id = $1 RETURNING like_count",
        )
        .bind(solution_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("dec solution like: {e}")))?;
        (false, cnt)
    } else {
        sqlx::query("INSERT INTO solution_likes (solution_id, user_id) VALUES ($1, $2)")
            .bind(solution_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("like solution: {e}")))?;
        let (cnt,): (i32,) = sqlx::query_as(
            "UPDATE solutions SET like_count = like_count + 1 WHERE id = $1 RETURNING like_count",
        )
        .bind(solution_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("inc solution like: {e}")))?;
        (true, cnt)
    };

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("like tx commit: {e}")))?;
    Ok((liked, new_count))
}

#[allow(clippy::too_many_arguments)]
pub async fn report_solution(
    pool: &PgPool,
    solution_id: i64,
    reporter_id: i64,
    reason: CommentReportReason,
    detail: &str,
    auto_hide_threshold: i32,
    daily_report_limit: i32,
    is_admin: bool,
) -> Result<(bool, i32), AppError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("report tx begin: {e}")))?;

    let row: Option<(i64, i64, CommentStatus, bool)> = sqlx::query_as(
        r#"
        SELECT s.problem_id, s.author_id, s.status, p.is_visible
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        WHERE s.id = $1
        FOR UPDATE OF s
        "#,
    )
    .bind(solution_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("load solution for report: {e}")))?;

    let Some((problem_id, author_id, status, is_visible)) = row else {
        return Err(AppError::not_found("题解不存在"));
    };
    if (!is_visible && !is_admin) || status != CommentStatus::Published {
        return Err(AppError::not_found("题解不存在"));
    }
    if !is_admin
        && is_problem_in_active_contest(pool, problem_id)
            .await
            .map_err(|e| AppError::Internal(format!("check active contest for report: {e}")))?
    {
        return Err(AppError::forbidden(
            "problem_in_active_contest",
            "该题目正在进行中的比赛内，暂不可操作",
        ));
    }
    if author_id == reporter_id {
        return Err(AppError::bad_request(
            "validation_error",
            "不能举报自己的题解",
        ));
    }

    let (_, day_start_utc) = business_day_window_utc(Utc::now());
    let (today_reports,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM solution_reports WHERE reporter_id = $1 AND created_at >= $2",
    )
    .bind(reporter_id)
    .bind(day_start_utc)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("count daily solution reports: {e}")))?;
    if daily_report_limit > 0 && today_reports >= daily_report_limit as i64 {
        return Err(AppError::TooManyRequests {
            code: "report_rate_limited",
            message: "今日举报次数已达上限".into(),
        });
    }

    let inserted: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO solution_reports (solution_id, reporter_id, reason, detail)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (solution_id, reporter_id) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(solution_id)
    .bind(reporter_id)
    .bind(reason)
    .bind(detail.trim())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("insert solution report: {e}")))?;

    if inserted.is_none() {
        return Err(AppError::Conflict {
            code: "already_reported",
            message: "你已举报过该题解".into(),
        });
    }

    let (open_cnt,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM solution_reports WHERE solution_id = $1 AND status = 'open'",
    )
    .bind(solution_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("count open solution reports: {e}")))?;

    let should_hide = auto_hide_threshold > 0 && open_cnt >= auto_hide_threshold as i64;
    let (report_count,): (i32,) = sqlx::query_as(
        r#"
        UPDATE solutions
        SET report_count = report_count + 1,
            status = CASE WHEN $2 THEN 'hidden_by_reports'::comment_status ELSE status END,
            updated_at = now()
        WHERE id = $1
        RETURNING report_count
        "#,
    )
    .bind(solution_id)
    .bind(should_hide)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("update solution report_count: {e}")))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("report tx commit: {e}")))?;
    Ok((should_hide, report_count))
}

/// Atomic, deadlock-free solution tipping transaction:
/// 1. Locks `solutions` row `FOR UPDATE` (prevents lock-upgrade deadlocks on concurrent tips)
/// 2. Validates published/visible/non-active-contest/non-self-tip/config bounds
/// 3. Locks both `users` rows ordered by `id ASC FOR UPDATE`
/// 4. Handles per-tipper idempotency key `(tipper_id, idempotency_key)` with payload verification
/// 5. Enforces UTC+8 daily cap & per-solution cap
/// 6. Inserts `solution_tips`, appends two `point_ledger` rows (`delta_lifetime = 0`), updates solution totals
#[allow(clippy::too_many_arguments)]
pub async fn tip_solution(
    pool: &PgPool,
    solution_id: i64,
    tipper_id: i64,
    amount: i32,
    message: &str,
    client_request_id: Option<&str>,
    sol_cfg: &SolutionConfig,
    is_admin: bool,
) -> Result<TipSolutionResult, AppError> {
    if !sol_cfg.enabled || !sol_cfg.tip_enabled {
        return Err(AppError::bad_request(
            "tips_disabled",
            "全站题解打赏功能暂未开启",
        ));
    }
    if amount < sol_cfg.tip_min_amount || amount > sol_cfg.tip_max_single {
        return Err(AppError::validation(
            format!(
                "单次打赏积分须在 {} 到 {} 之间",
                sol_cfg.tip_min_amount, sol_cfg.tip_max_single
            ),
            None,
        ));
    }

    let clean_msg = message.trim();
    if clean_msg.chars().count() > hgoj_domain::SOLUTION_TIP_MESSAGE_MAX_CHARS {
        return Err(AppError::validation(
            format!(
                "打赏留言不能超过 {} 个字符",
                hgoj_domain::SOLUTION_TIP_MESSAGE_MAX_CHARS
            ),
            None,
        ));
    }

    let idem_key = client_request_id.map(str::trim).filter(|s| !s.is_empty());
    if let Some(k) = idem_key {
        if k.len() > 80 {
            return Err(AppError::validation("client_request_id 过长", None));
        }
    }

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("tip tx begin: {e}")))?;

    // 1. Lock solution row first
    let sol_row: Option<(i64, i64, String, CommentStatus, i32, i32, bool)> = sqlx::query_as(
        r#"
        SELECT s.problem_id, s.author_id, s.title, s.status, s.tip_count, s.tip_points_total, p.is_visible
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        WHERE s.id = $1
        FOR UPDATE OF s
        "#,
    )
    .bind(solution_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("lock solution for tip: {e}")))?;

    let Some((
        problem_id,
        author_id,
        solution_title,
        status,
        cur_tip_count,
        cur_tip_total,
        is_visible,
    )) = sol_row
    else {
        return Err(AppError::not_found("题解不存在"));
    };

    if (!is_visible && !is_admin) || status != CommentStatus::Published {
        return Err(AppError::not_found("题解不存在或未发布"));
    }

    if !is_admin {
        let (in_active,): (bool,) = sqlx::query_as(
            r#"
            SELECT EXISTS(
              SELECT 1
              FROM contest_problems cp
              JOIN contests c ON c.id = cp.contest_id
              WHERE cp.problem_id = $1
                AND c.start_at <= now()
                AND c.end_at >= now()
            )
            "#,
        )
        .bind(problem_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("check active contest for tip: {e}")))?;
        if in_active {
            return Err(AppError::forbidden(
                "problem_in_active_contest",
                "该题目正在进行中的比赛内，暂不可打赏",
            ));
        }
    }

    // 2. Forbid self-tipping
    if tipper_id == author_id {
        return Err(AppError::bad_request(
            "cannot_tip_self",
            "不能给自己的题解打赏",
        ));
    }

    // 3. Lock both user rows in ascending user_id order to eliminate AB-BA deadlocks
    let (first_id, second_id) = if tipper_id < author_id {
        (tipper_id, author_id)
    } else {
        (author_id, tipper_id)
    };
    let locked_users: Vec<(i64, bool, i32)> = sqlx::query_as(
        "SELECT id, is_active, points_balance FROM users WHERE id IN ($1, $2) ORDER BY id ASC FOR UPDATE",
    )
    .bind(first_id)
    .bind(second_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("lock users for tip: {e}")))?;

    let tipper_bal = locked_users
        .iter()
        .find(|(id, _, _)| *id == tipper_id)
        .map(|(_, _, bal)| *bal)
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    let author_active = locked_users
        .iter()
        .find(|(id, _, _)| *id == author_id)
        .map(|(_, active, _)| *active)
        .unwrap_or(false);
    if !author_active {
        return Err(AppError::bad_request(
            "account_disabled",
            "题解作者账号已禁用，暂不可打赏",
        ));
    }

    // 4. Per-tipper idempotency check before checking caps/balance (so replays succeed cleanly)
    if let Some(key) = idem_key {
        let existing: Option<(i64, i64, i32)> = sqlx::query_as(
            "SELECT id, solution_id, amount FROM solution_tips WHERE tipper_id = $1 AND idempotency_key = $2",
        )
        .bind(tipper_id)
        .bind(key)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("check tip idempotency: {e}")))?;

        if let Some((existing_id, existing_sol_id, existing_amount)) = existing {
            if existing_sol_id != solution_id || existing_amount != amount {
                return Err(AppError::conflict("重复的请求标识与原打赏参数不一致"));
            }
            let (tip_user_count,): (i64,) = sqlx::query_as(
                "SELECT COUNT(DISTINCT tipper_id) FROM solution_tips WHERE solution_id = $1",
            )
            .bind(solution_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("count distinct tippers: {e}")))?;
            tx.commit()
                .await
                .map_err(|e| AppError::Internal(format!("tip replay commit: {e}")))?;
            return Ok(TipSolutionResult {
                tip_id: existing_id,
                solution_id,
                amount: existing_amount,
                tipper_balance_after: tipper_bal,
                solution_tip_count: cur_tip_count,
                solution_tip_user_count: tip_user_count,
                solution_tip_points_total: cur_tip_total,
                idempotent_replay: true,
                author_id,
                problem_id,
                solution_title,
            });
        }
    }

    // 5. Balance & anti-abuse cap checks
    if tipper_bal < amount {
        return Err(AppError::bad_request(
            "insufficient_points",
            "可用积分余额不足",
        ));
    }

    let (_, day_start_utc) = business_day_window_utc(Utc::now());
    let (daily_spent,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM solution_tips WHERE tipper_id = $1 AND created_at >= $2",
    )
    .bind(tipper_id)
    .bind(day_start_utc)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("sum daily tips: {e}")))?;
    if daily_spent + amount as i64 > sol_cfg.tip_daily_cap_per_user as i64 {
        return Err(AppError::bad_request(
            "tip_limit_exceeded",
            format!(
                "已超出每日打赏上限（{} 积分）",
                sol_cfg.tip_daily_cap_per_user
            ),
        ));
    }

    let (sol_spent,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM solution_tips WHERE tipper_id = $1 AND solution_id = $2",
    )
    .bind(tipper_id)
    .bind(solution_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("sum per-solution tips: {e}")))?;
    if sol_spent + amount as i64 > sol_cfg.tip_max_per_solution_per_user as i64 {
        return Err(AppError::bad_request(
            "tip_limit_exceeded",
            format!(
                "单人对单篇题解累计打赏不能超过 {} 积分",
                sol_cfg.tip_max_per_solution_per_user
            ),
        ));
    }

    // 6. Insert solution_tips. `ON CONFLICT` makes the idempotency key atomic under
    // concurrent retries: a second request that raced past the pre-check gets no row.
    let inserted: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO solution_tips (solution_id, tipper_id, recipient_id, amount, message, idempotency_key)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (tipper_id, idempotency_key) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(solution_id)
    .bind(tipper_id)
    .bind(author_id)
    .bind(amount)
    .bind(clean_msg)
    .bind(idem_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("insert solution tip: {e}")))?;

    let tip_id = if let Some((id,)) = inserted {
        id
    } else {
        let key = idem_key.ok_or_else(|| {
            AppError::Internal("solution tip conflict without idempotency key".to_string())
        })?;
        let existing: Option<(i64, i64, i32)> = sqlx::query_as(
            "SELECT id, solution_id, amount FROM solution_tips WHERE tipper_id = $1 AND idempotency_key = $2",
        )
        .bind(tipper_id)
        .bind(key)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("reload tip after conflict: {e}")))?;

        let Some((existing_id, existing_sol_id, existing_amount)) = existing else {
            return Err(AppError::Internal(
                "solution tip conflict but original record is missing".to_string(),
            ));
        };
        if existing_sol_id != solution_id || existing_amount != amount {
            return Err(AppError::conflict("重复的请求标识与原打赏参数不一致"));
        }

        let (tip_user_count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(DISTINCT tipper_id) FROM solution_tips WHERE solution_id = $1",
        )
        .bind(solution_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("count distinct tippers: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| AppError::Internal(format!("tip replay commit: {e}")))?;
        return Ok(TipSolutionResult {
            tip_id: existing_id,
            solution_id,
            amount: existing_amount,
            tipper_balance_after: tipper_bal,
            solution_tip_count: cur_tip_count,
            solution_tip_user_count: tip_user_count,
            solution_tip_points_total: cur_tip_total,
            idempotent_replay: true,
            author_id,
            problem_id,
            solution_title,
        });
    };

    // 7. Dual-entry point ledger (balance only, delta_lifetime = 0)
    let sent_key = format!("solution_tip:{}:sent", tip_id);
    let sent_res = apply_ledger_entry_tx(
        &mut tx,
        LedgerEntryInput {
            user_id: tipper_id,
            delta_balance: -amount,
            delta_lifetime: 0,
            reason: PointReason::SolutionTipSent,
            ref_type: Some("solution"),
            ref_id: Some(solution_id),
            idempotency_key: Some(&sent_key),
            operator_id: Some(tipper_id),
            note: &solution_title,
            strict_balance_check: true,
        },
    )
    .await?
    .ok_or_else(|| AppError::Internal("expected tip debit ledger row".to_string()))?;

    let recv_key = format!("solution_tip:{}:received", tip_id);
    let _ = apply_ledger_entry_tx(
        &mut tx,
        LedgerEntryInput {
            user_id: author_id,
            delta_balance: amount,
            delta_lifetime: 0,
            reason: PointReason::SolutionTipReceived,
            ref_type: Some("solution"),
            ref_id: Some(solution_id),
            idempotency_key: Some(&recv_key),
            operator_id: Some(tipper_id),
            note: &solution_title,
            strict_balance_check: false,
        },
    )
    .await?;

    // 8. Update solution aggregates
    let (new_tip_count, new_tip_total): (i32, i32) = sqlx::query_as(
        r#"
        UPDATE solutions
        SET tip_count = tip_count + 1,
            tip_points_total = tip_points_total + $2,
            updated_at = now()
        WHERE id = $1
        RETURNING tip_count, tip_points_total
        "#,
    )
    .bind(solution_id)
    .bind(amount)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("update solution tip totals: {e}")))?;

    let (tip_user_count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(DISTINCT tipper_id) FROM solution_tips WHERE solution_id = $1",
    )
    .bind(solution_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("count distinct tippers: {e}")))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("tip tx commit: {e}")))?;

    Ok(TipSolutionResult {
        tip_id,
        solution_id,
        amount,
        tipper_balance_after: sent_res.balance_after,
        solution_tip_count: new_tip_count,
        solution_tip_user_count: tip_user_count,
        solution_tip_points_total: new_tip_total,
        idempotent_replay: false,
        author_id,
        problem_id,
        solution_title,
    })
}

pub async fn list_my_solutions(
    pool: &PgPool,
    author_id: i64,
    status: Option<CommentStatus>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<MySolutionItem>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM solutions
        WHERE author_id = $1
          AND ($2::comment_status IS NULL OR status = $2)
        "#,
    )
    .bind(author_id)
    .bind(status)
    .fetch_one(pool)
    .await?;

    #[derive(sqlx::FromRow)]
    struct Row {
        id: i64,
        problem_id: i64,
        problem_title: String,
        language_id: Option<i16>,
        language_name: Option<String>,
        title: String,
        summary: String,
        status: CommentStatus,
        is_pinned: bool,
        is_featured: bool,
        like_count: i32,
        tip_count: i32,
        tip_points_total: i32,
        moderation_reason: String,
        edited_at: Option<DateTime<Utc>>,
        created_at: DateTime<Utc>,
    }

    let rows = sqlx::query_as::<_, Row>(
        r#"
        SELECT
            s.id, s.problem_id, p.title AS problem_title,
            s.language_id, l.name AS language_name,
            s.title, s.summary, s.status, s.is_pinned, s.is_featured,
            s.like_count, s.tip_count, s.tip_points_total, s.moderation_reason,
            s.edited_at, s.created_at
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        LEFT JOIN languages l ON l.id = s.language_id
        WHERE s.author_id = $1
          AND ($2::comment_status IS NULL OR s.status = $2)
        ORDER BY s.created_at DESC, s.id DESC
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(author_id)
    .bind(status)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| MySolutionItem {
            id: r.id,
            problem_id: r.problem_id,
            problem_title: r.problem_title,
            language_id: r.language_id,
            language_name: r.language_name,
            title: r.title,
            summary: r.summary,
            status: r.status,
            is_pinned: r.is_pinned,
            is_featured: r.is_featured,
            like_count: r.like_count,
            tip_count: r.tip_count,
            tip_points_total: r.tip_points_total,
            moderation_reason: if r.moderation_reason.is_empty() {
                None
            } else {
                Some(r.moderation_reason)
            },
            edited_at: r.edited_at,
            created_at: r.created_at,
        })
        .collect();

    Ok((items, total))
}

#[derive(Debug, Default)]
pub struct AdminSolutionListFilter<'a> {
    pub status: Option<CommentStatus>,
    pub problem_id: Option<i64>,
    pub author_id: Option<i64>,
    pub featured_only: bool,
    pub only_actionable: bool,
    pub q: Option<&'a str>,
    pub page: i64,
    pub page_size: i64,
}

#[derive(sqlx::FromRow)]
struct RawAdminSolutionRow {
    id: i64,
    problem_id: i64,
    problem_title: String,
    problem_is_visible: bool,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    language_id: Option<i16>,
    language_name: Option<String>,
    title: String,
    summary: String,
    status: CommentStatus,
    is_pinned: bool,
    is_featured: bool,
    like_count: i32,
    report_count: i32,
    open_report_count: i64,
    tip_count: i32,
    tip_points_total: i32,
    moderation_reason: String,
    edited_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<RawAdminSolutionRow> for AdminSolutionItem {
    fn from(r: RawAdminSolutionRow) -> Self {
        Self {
            id: r.id,
            problem_id: r.problem_id,
            problem_title: r.problem_title,
            problem_is_visible: r.problem_is_visible,
            author_id: r.author_id,
            author_username: r.author_username,
            author_nickname: r.author_nickname,
            language_id: r.language_id,
            language_name: r.language_name,
            title: r.title,
            summary: r.summary,
            status: r.status,
            is_pinned: r.is_pinned,
            is_featured: r.is_featured,
            like_count: r.like_count,
            report_count: r.report_count,
            open_report_count: r.open_report_count,
            tip_count: r.tip_count,
            tip_points_total: r.tip_points_total,
            moderation_reason: r.moderation_reason,
            edited_at: r.edited_at,
            created_at: r.created_at,
        }
    }
}

pub async fn admin_list_solutions(
    pool: &PgPool,
    filter: &AdminSolutionListFilter<'_>,
) -> Result<(Vec<AdminSolutionItem>, i64), sqlx::Error> {
    let offset = (filter.page - 1).max(0) * filter.page_size;
    let pattern = filter
        .q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(like_pattern);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        JOIN users u ON u.id = s.author_id
        WHERE ($1::comment_status IS NULL OR s.status = $1)
          AND ($2::bigint IS NULL OR s.problem_id = $2)
          AND ($3::bigint IS NULL OR s.author_id = $3)
          AND ($4 = false OR s.is_featured = true)
          AND (
              $5 = false
              OR s.status IN ('pending_review', 'hidden_by_reports')
              OR EXISTS(SELECT 1 FROM solution_reports sr WHERE sr.solution_id = s.id AND sr.status = 'open')
          )
          AND (
              $6::text IS NULL
              OR s.title ILIKE $6
              OR p.title ILIKE $6
              OR u.username::text ILIKE $6
              OR u.nickname ILIKE $6
          )
        "#,
    )
    .bind(filter.status)
    .bind(filter.problem_id)
    .bind(filter.author_id)
    .bind(filter.featured_only)
    .bind(filter.only_actionable)
    .bind(pattern.as_deref())
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as::<_, RawAdminSolutionRow>(
        r#"
        SELECT
            s.id, s.problem_id, p.title AS problem_title, p.is_visible AS problem_is_visible,
            s.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
            s.language_id, l.name AS language_name,
            s.title, s.summary, s.status, s.is_pinned, s.is_featured,
            s.like_count, s.report_count,
            COALESCE(r_open.cnt, 0)::bigint AS open_report_count,
            s.tip_count, s.tip_points_total, s.moderation_reason,
            s.edited_at, s.created_at
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        JOIN users u ON u.id = s.author_id
        LEFT JOIN languages l ON l.id = s.language_id
        LEFT JOIN LATERAL (
            SELECT COUNT(*) AS cnt FROM solution_reports sr
            WHERE sr.solution_id = s.id AND sr.status = 'open'
        ) r_open ON true
        WHERE ($1::comment_status IS NULL OR s.status = $1)
          AND ($2::bigint IS NULL OR s.problem_id = $2)
          AND ($3::bigint IS NULL OR s.author_id = $3)
          AND ($4 = false OR s.is_featured = true)
          AND (
              $5 = false
              OR s.status IN ('pending_review', 'hidden_by_reports')
              OR EXISTS(SELECT 1 FROM solution_reports sr WHERE sr.solution_id = s.id AND sr.status = 'open')
          )
          AND (
              $6::text IS NULL
              OR s.title ILIKE $6
              OR p.title ILIKE $6
              OR u.username::text ILIKE $6
              OR u.nickname ILIKE $6
          )
        ORDER BY s.created_at DESC, s.id DESC
        LIMIT $7 OFFSET $8
        "#,
    )
    .bind(filter.status)
    .bind(filter.problem_id)
    .bind(filter.author_id)
    .bind(filter.featured_only)
    .bind(filter.only_actionable)
    .bind(pattern.as_deref())
    .bind(filter.page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((rows.into_iter().map(Into::into).collect(), total))
}

pub async fn admin_solution_summary(pool: &PgPool) -> Result<AdminSolutionSummary, sqlx::Error> {
    let (
        pending_review,
        hidden_by_reports,
        published_total,
        featured_total,
        total_tip_points,
        total_tip_count,
    ): (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status = 'pending_review'),
            COUNT(*) FILTER (WHERE status = 'hidden_by_reports'),
            COUNT(*) FILTER (WHERE status = 'published'),
            COUNT(*) FILTER (WHERE status = 'published' AND is_featured = true),
            COALESCE(SUM(tip_points_total), 0)::bigint,
            COALESCE(SUM(tip_count), 0)::bigint
        FROM solutions
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (open_reports,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM solution_reports WHERE status = 'open'")
            .fetch_one(pool)
            .await?;

    Ok(AdminSolutionSummary {
        pending_review,
        hidden_by_reports,
        open_reports,
        published_total,
        featured_total,
        total_tip_points,
        total_tip_count,
    })
}

pub async fn admin_get_solution_detail(
    pool: &PgPool,
    solution_id: i64,
) -> Result<Option<AdminSolutionDetail>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct DetailRow {
        id: i64,
        problem_id: i64,
        problem_title: String,
        problem_is_visible: bool,
        author_id: i64,
        author_username: String,
        author_nickname: String,
        language_id: Option<i16>,
        language_name: Option<String>,
        title: String,
        summary: String,
        content_md: String,
        status: CommentStatus,
        is_pinned: bool,
        is_featured: bool,
        like_count: i32,
        report_count: i32,
        open_report_count: i64,
        tip_count: i32,
        tip_points_total: i32,
        client_ip: String,
        matched_rules: serde_json::Value,
        moderation_reason: String,
        edited_at: Option<DateTime<Utc>>,
        created_at: DateTime<Utc>,
    }

    let Some(r) = sqlx::query_as::<_, DetailRow>(
        r#"
        SELECT
            s.id, s.problem_id, p.title AS problem_title, p.is_visible AS problem_is_visible,
            s.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
            s.language_id, l.name AS language_name,
            s.title, s.summary, s.content_md, s.status, s.is_pinned, s.is_featured,
            s.like_count, s.report_count,
            COALESCE(r_open.cnt, 0)::bigint AS open_report_count,
            s.tip_count, s.tip_points_total, s.client_ip, s.matched_rules, s.moderation_reason,
            s.edited_at, s.created_at
        FROM solutions s
        JOIN problems p ON p.id = s.problem_id
        JOIN users u ON u.id = s.author_id
        LEFT JOIN languages l ON l.id = s.language_id
        LEFT JOIN LATERAL (
            SELECT COUNT(*) AS cnt FROM solution_reports sr
            WHERE sr.solution_id = s.id AND sr.status = 'open'
        ) r_open ON true
        WHERE s.id = $1
        "#,
    )
    .bind(solution_id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };

    #[derive(sqlx::FromRow)]
    struct ReportRow {
        id: i64,
        reporter_id: i64,
        reporter_username: String,
        reporter_nickname: String,
        reason: CommentReportReason,
        detail: String,
        status: CommentReportStatus,
        handled_note: String,
        handled_at: Option<DateTime<Utc>>,
        created_at: DateTime<Utc>,
    }

    let reports = sqlx::query_as::<_, ReportRow>(
        r#"
        SELECT
            sr.id, sr.reporter_id, u.username::text AS reporter_username, u.nickname AS reporter_nickname,
            sr.reason, sr.detail, sr.status, sr.handled_note, sr.handled_at, sr.created_at
        FROM solution_reports sr
        JOIN users u ON u.id = sr.reporter_id
        WHERE sr.solution_id = $1
        ORDER BY sr.created_at DESC, sr.id DESC
        "#,
    )
    .bind(solution_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|rep| AdminSolutionReportItem {
        id: rep.id,
        reporter_id: rep.reporter_id,
        reporter_username: rep.reporter_username,
        reporter_nickname: rep.reporter_nickname,
        reason: rep.reason,
        detail: rep.detail,
        status: rep.status,
        handled_note: rep.handled_note,
        handled_at: rep.handled_at,
        created_at: rep.created_at,
    })
    .collect();

    let matched_rules = serde_json::from_value::<Vec<String>>(r.matched_rules).unwrap_or_default();

    Ok(Some(AdminSolutionDetail {
        item: AdminSolutionItem {
            id: r.id,
            problem_id: r.problem_id,
            problem_title: r.problem_title,
            problem_is_visible: r.problem_is_visible,
            author_id: r.author_id,
            author_username: r.author_username,
            author_nickname: r.author_nickname,
            language_id: r.language_id,
            language_name: r.language_name,
            title: r.title,
            summary: r.summary,
            status: r.status,
            is_pinned: r.is_pinned,
            is_featured: r.is_featured,
            like_count: r.like_count,
            report_count: r.report_count,
            open_report_count: r.open_report_count,
            tip_count: r.tip_count,
            tip_points_total: r.tip_points_total,
            moderation_reason: r.moderation_reason,
            edited_at: r.edited_at,
            created_at: r.created_at,
        },
        content_md: r.content_md,
        client_ip: r.client_ip,
        matched_rules,
        reports,
    }))
}

pub async fn admin_moderate_solution(
    pool: &PgPool,
    solution_id: i64,
    action: SolutionModerationAction,
    moderator_id: i64,
    reason: &str,
) -> Result<ModeratedSolutionOutcome, AppError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("moderate solution tx begin: {e}")))?;

    let row: Option<(i64, i64, String, CommentStatus, bool, bool)> = sqlx::query_as(
        "SELECT problem_id, author_id, title, status, is_featured, is_pinned FROM solutions WHERE id = $1 FOR UPDATE",
    )
    .bind(solution_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("load solution for moderate: {e}")))?;

    let Some((problem_id, author_id, title, cur_status, cur_featured, cur_pinned)) = row else {
        return Err(AppError::not_found("题解不存在"));
    };

    let clean_reason = reason.trim();
    let (next_status, next_featured, next_pinned, resolve_reports_as) = match action {
        SolutionModerationAction::Approve | SolutionModerationAction::Restore => (
            CommentStatus::Published,
            cur_featured,
            cur_pinned,
            Some(CommentReportStatus::Dismissed),
        ),
        SolutionModerationAction::Delete => (
            CommentStatus::DeletedByAdmin,
            false,
            false,
            Some(CommentReportStatus::Resolved),
        ),
        SolutionModerationAction::Feature => (cur_status, true, cur_pinned, None),
        SolutionModerationAction::Unfeature => (cur_status, false, cur_pinned, None),
        SolutionModerationAction::Pin => (cur_status, cur_featured, true, None),
        SolutionModerationAction::Unpin => (cur_status, cur_featured, false, None),
    };

    sqlx::query(
        r#"
        UPDATE solutions
        SET status = $2,
            is_featured = $3,
            is_pinned = $4,
            moderated_by = $5,
            moderation_reason = CASE WHEN $6 <> '' THEN $6 ELSE moderation_reason END,
            moderated_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(solution_id)
    .bind(next_status)
    .bind(next_featured)
    .bind(next_pinned)
    .bind(moderator_id)
    .bind(clean_reason)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("update solution moderation: {e}")))?;

    if let Some(report_status) = resolve_reports_as {
        sqlx::query(
            r#"
            UPDATE solution_reports
            SET status = $2,
                handled_by = $3,
                handled_note = $4,
                handled_at = now()
            WHERE solution_id = $1 AND status = 'open'
            "#,
        )
        .bind(solution_id)
        .bind(report_status)
        .bind(moderator_id)
        .bind(clean_reason)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("resolve solution reports: {e}")))?;
    }

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("moderate solution tx commit: {e}")))?;

    Ok(ModeratedSolutionOutcome {
        solution_id,
        problem_id,
        author_id,
        title,
        previous_status: cur_status,
        new_status: next_status,
        was_featured: cur_featured,
        is_featured: next_featured,
        is_pinned: next_pinned,
    })
}
