//! v3.14.0 global discussion channels, public feed, user comment management,
//! and admin governance aggregates. All visibility rules for public surfaces are
//! centralized in [`visibility_predicate`].

use crate::search::like_pattern;
use chrono::{DateTime, Duration, Utc};
use hgoj_domain::{
    build_comment_excerpt, validate_channel_accent, validate_channel_name, validate_channel_slug,
    AppError, AvatarProvider, CommentConfig, CommentFeedScope, CommentFeedSort,
    CommentModerationMode, CommentStatus, CommentTargetType, UserRole, COMMENT_FEED_PAGE_SIZE_MAX,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

const FEED_HOT_WINDOW_DAYS: i64 = 30;
const FEED_EXCERPT_CHARS: usize = 220;
const QUOTED_EXCERPT_CHARS: usize = 140;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
pub struct DiscussionChannelItem {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub name_en: String,
    pub description: String,
    pub description_en: String,
    pub accent: String,
    pub sort_order: i32,
    pub is_visible: bool,
    pub comments_locked: bool,
    pub comment_count: i64,
    pub today_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscussionChannelListResponse {
    pub items: Vec<DiscussionChannelItem>,
    pub enabled: bool,
    pub moderation_mode: CommentModerationMode,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateDiscussionChannelInput {
    pub slug: String,
    pub name: String,
    pub name_en: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_en: String,
    pub accent: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default = "default_true")]
    pub is_visible: bool,
    #[serde(default)]
    pub comments_locked: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateDiscussionChannelInput {
    pub name: Option<String>,
    pub name_en: Option<String>,
    pub description: Option<String>,
    pub description_en: Option<String>,
    pub accent: Option<String>,
    pub sort_order: Option<i32>,
    pub is_visible: Option<bool>,
    pub comments_locked: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CommentFeedItem {
    pub id: i64,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub target_title: String,
    pub target_slug: Option<String>,
    pub target_accent: Option<String>,
    pub author: crate::comments::CommentAuthorView,
    pub excerpt: String,
    pub contains_spoiler: bool,
    pub like_count: i32,
    pub reply_count: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct RawFeedRow {
    id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    target_title: String,
    target_slug: Option<String>,
    target_accent: Option<String>,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_role: UserRole,
    author_lifetime_points: i32,
    author_email: String,
    author_avatar_public_id: Option<uuid::Uuid>,
    content_md: String,
    contains_spoiler: bool,
    like_count: i32,
    reply_count: i32,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MyCommentItem {
    pub id: i64,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub target_title: Option<String>,
    pub target_slug: Option<String>,
    pub target_accent: Option<String>,
    pub target_accessible: bool,
    pub root_id: Option<i64>,
    pub reply_to_nickname: Option<String>,
    pub content_md: String,
    pub contains_spoiler: bool,
    pub is_pinned: bool,
    pub status: CommentStatus,
    pub moderation_reason: Option<String>,
    pub like_count: i32,
    pub reply_count: i32,
    pub can_edit: bool,
    pub can_delete: bool,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum MyCommentStatusFilter {
    #[default]
    All,
    Published,
    Pending,
    HiddenOrDeleted,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct MyCommentSummary {
    pub total_comments: i64,
    pub published_count: i64,
    pub pending_count: i64,
    pub total_likes: i64,
    pub received_replies_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReceivedReplyItem {
    pub id: i64,
    pub author: crate::comments::CommentAuthorView,
    pub excerpt: String,
    pub contains_spoiler: bool,
    pub quoted_excerpt: String,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub target_title: String,
    pub target_accessible: bool,
    pub target_slug: Option<String>,
    pub target_accent: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct RawReceivedRow {
    id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    target_title: Option<String>,
    target_slug: Option<String>,
    target_accent: Option<String>,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_role: UserRole,
    author_lifetime_points: i32,
    author_email: String,
    author_avatar_public_id: Option<uuid::Uuid>,
    content_md: String,
    contains_spoiler: bool,
    quoted_md: Option<String>,
    quoted_spoiler: Option<bool>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminCommentSummary {
    pub pending_review_count: i64,
    pub open_reports_count: i64,
    pub hidden_by_reports_count: i64,
    pub actionable_count: i64,
    pub today_count: i64,
    pub muted_users_count: i64,
    pub total_channels: i64,
    pub enabled: bool,
    pub moderation_mode: CommentModerationMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminCommentDetail {
    pub id: i64,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub target_title: Option<String>,
    pub target_slug: Option<String>,
    pub root_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub parent_excerpt: Option<String>,
    pub author_id: i64,
    pub author_username: String,
    pub author_nickname: String,
    pub author_role: UserRole,
    pub content_md: String,
    pub contains_spoiler: bool,
    pub is_pinned: bool,
    pub status: CommentStatus,
    pub like_count: i32,
    pub reply_count: i32,
    pub report_count: i32,
    pub client_ip: String,
    pub matched_rules: Vec<String>,
    pub moderation_reason: String,
    pub moderated_at: Option<DateTime<Utc>>,
    pub moderated_by: Option<i64>,
    pub moderated_by_nickname: Option<String>,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub reports: Vec<crate::comments::CommentReportItem>,
}

/// Shared public-surface visibility predicate.
/// `lock_bind` is the `$n` placeholder carrying `cfg.lock_during_active_contest`.
fn visibility_predicate(lock_bind: &str) -> String {
    format!(
        r#"
          AND (
            (c.target_type = 'global' AND EXISTS (
              SELECT 1 FROM discussion_channels dc WHERE dc.id = c.target_id AND dc.is_visible
            ))
            OR (c.target_type = 'problem' AND EXISTS (
              SELECT 1 FROM problems p WHERE p.id = c.target_id AND p.is_visible
            ) AND ({lock_bind}::boolean = false OR NOT EXISTS (
              SELECT 1 FROM contest_problems cp
              JOIN contests ac ON ac.id = cp.contest_id
              WHERE cp.problem_id = c.target_id AND ac.start_at <= now() AND ac.end_at >= now()
            )))
            OR (c.target_type = 'contest' AND EXISTS (
              SELECT 1 FROM contests ct
              WHERE ct.id = c.target_id
                AND ct.is_visible AND ct.is_public AND ct.password_hash IS NULL
                AND ct.end_at < now()
                AND (ct.rule_config->>'freeze_after_end' IS DISTINCT FROM 'true' OR ct.unfrozen_at IS NOT NULL)
            ))
          )
        "#
    )
}

fn feed_order_clause(sort: CommentFeedSort) -> &'static str {
    match sort {
        CommentFeedSort::Newest => "c.created_at DESC, c.id DESC",
        CommentFeedSort::Hot => "c.like_count DESC, c.created_at DESC, c.id DESC",
    }
}

fn feed_window_clause(sort: CommentFeedSort) -> String {
    match sort {
        CommentFeedSort::Newest => String::new(),
        CommentFeedSort::Hot => {
            format!("AND c.created_at >= now() - interval '{FEED_HOT_WINDOW_DAYS} days'")
        }
    }
}

// ---------------------------------------------------------------------------
// Discussion channels
// ---------------------------------------------------------------------------

const CHANNEL_SELECT_BASE: &str = r#"
    SELECT dc.id, dc.slug, dc.name, dc.name_en, dc.description, dc.description_en,
           dc.accent, dc.sort_order, dc.is_visible, dc.comments_locked,
           COALESCE(stats.comment_count, 0)::bigint AS comment_count,
           COALESCE(stats.today_count, 0)::bigint AS today_count
    FROM discussion_channels dc
    LEFT JOIN (
      SELECT target_id,
             COUNT(*) AS comment_count,
             COUNT(*) FILTER (WHERE created_at >= date_trunc('day', now())) AS today_count
      FROM comments
      WHERE target_type = 'global' AND status = 'published' AND root_id IS NULL
      GROUP BY target_id
    ) stats ON stats.target_id = dc.id
"#;

pub async fn list_discussion_channels(
    pool: &PgPool,
    include_hidden: bool,
) -> Result<Vec<DiscussionChannelItem>, sqlx::Error> {
    let sql = format!(
        "{CHANNEL_SELECT_BASE} WHERE ($1::boolean OR dc.is_visible) ORDER BY dc.sort_order ASC, dc.id ASC"
    );
    sqlx::query_as::<_, DiscussionChannelItem>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(include_hidden)
        .fetch_all(pool)
        .await
}

pub async fn get_discussion_channel(
    pool: &PgPool,
    id: i64,
) -> Result<Option<DiscussionChannelItem>, sqlx::Error> {
    let sql = format!("{CHANNEL_SELECT_BASE} WHERE dc.id = $1");
    sqlx::query_as::<_, DiscussionChannelItem>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn create_discussion_channel(
    pool: &PgPool,
    input: &CreateDiscussionChannelInput,
) -> Result<DiscussionChannelItem, AppError> {
    let slug = validate_channel_slug(&input.slug)?;
    let accent = validate_channel_accent(&input.accent)?;
    let (name, name_en) = validate_channel_name(&input.name, &input.name_en)?;
    let mut tx = pool.begin().await?;
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM discussion_channels")
        .fetch_one(&mut *tx)
        .await?;
    if count >= hgoj_domain::MAX_DISCUSSION_CHANNELS {
        return Err(AppError::conflict("讨论频道数量已达上限（20 个）"));
    }
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO discussion_channels
          (slug, name, name_en, description, description_en, accent, sort_order, is_visible, comments_locked)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id
        "#,
    )
    .bind(&slug)
    .bind(&name)
    .bind(&name_en)
    .bind(input.description.trim())
    .bind(input.description_en.trim())
    .bind(&accent)
    .bind(input.sort_order)
    .bind(input.is_visible)
    .bind(input.comments_locked)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    get_discussion_channel(pool, id)
        .await?
        .ok_or_else(|| AppError::Internal("频道创建失败".into()))
}

pub async fn update_discussion_channel(
    pool: &PgPool,
    id: i64,
    input: &UpdateDiscussionChannelInput,
) -> Result<DiscussionChannelItem, AppError> {
    let current = get_discussion_channel(pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("讨论频道不存在"))?;
    let name = input.name.as_deref().unwrap_or(&current.name);
    let name_en = input.name_en.as_deref().unwrap_or(&current.name_en);
    let (name, name_en) = validate_channel_name(name, name_en)?;
    let accent = validate_channel_accent(input.accent.as_deref().unwrap_or(&current.accent))?;
    sqlx::query(
        r#"
        UPDATE discussion_channels
        SET name = $2, name_en = $3,
            description = COALESCE($4, description),
            description_en = COALESCE($5, description_en),
            accent = $6,
            sort_order = COALESCE($7, sort_order),
            is_visible = COALESCE($8, is_visible),
            comments_locked = COALESCE($9, comments_locked),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(&name)
    .bind(&name_en)
    .bind(input.description.as_deref().map(str::trim))
    .bind(input.description_en.as_deref().map(str::trim))
    .bind(&accent)
    .bind(input.sort_order)
    .bind(input.is_visible)
    .bind(input.comments_locked)
    .execute(pool)
    .await?;
    get_discussion_channel(pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("讨论频道不存在"))
}

// ---------------------------------------------------------------------------
// Public feed
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub async fn list_public_comment_feed(
    pool: &PgPool,
    scope: CommentFeedScope,
    sort: CommentFeedSort,
    q: Option<&str>,
    page: i64,
    page_size: i64,
    avatar_provider: AvatarProvider,
    lock_during_active_contest: bool,
) -> Result<(Vec<CommentFeedItem>, i64), sqlx::Error> {
    let page_size = page_size.clamp(1, COMMENT_FEED_PAGE_SIZE_MAX);
    let offset = (page.max(1) - 1) * page_size;
    let q_pattern = q.map(str::trim).filter(|s| !s.is_empty()).map(like_pattern);
    let target_type = scope.to_target_type();
    let predicate = visibility_predicate("$3");
    let window = feed_window_clause(sort);
    let order = feed_order_clause(sort);

    let count_sql = format!(
        r#"
        SELECT COUNT(*)
        FROM comments c
        JOIN users u ON u.id = c.author_id
        WHERE c.root_id IS NULL AND c.status = 'published'
          {predicate}
          {window}
          AND ($1::comment_target_type IS NULL OR c.target_type = $1)
          AND ($2::text IS NULL OR c.content_md ILIKE $2 OR u.username::text ILIKE $2 OR u.nickname ILIKE $2)
        "#
    );
    let (total,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(count_sql.as_str()))
        .bind(target_type)
        .bind(q_pattern.as_deref())
        .bind(lock_during_active_contest)
        .fetch_one(pool)
        .await?;

    let list_sql = format!(
        r#"
        SELECT
          c.id, c.target_type, c.target_id,
          COALESCE(p.title, ct.title, dc.name, '') AS target_title,
          dc.slug AS target_slug,
          dc.accent AS target_accent,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role, u.lifetime_points AS author_lifetime_points, u.email AS author_email, u.avatar_asset_public_id AS author_avatar_public_id,
          c.content_md, c.contains_spoiler, c.like_count, c.reply_count, c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN problems p ON c.target_type = 'problem' AND p.id = c.target_id
        LEFT JOIN contests ct ON c.target_type = 'contest' AND ct.id = c.target_id
        LEFT JOIN discussion_channels dc ON c.target_type = 'global' AND dc.id = c.target_id
        WHERE c.root_id IS NULL AND c.status = 'published'
          {predicate}
          {window}
          AND ($1::comment_target_type IS NULL OR c.target_type = $1)
          AND ($2::text IS NULL OR c.content_md ILIKE $2 OR u.username::text ILIKE $2 OR u.nickname ILIKE $2)
        ORDER BY {order}
        LIMIT $4 OFFSET $5
        "#
    );
    let rows = sqlx::query_as::<_, RawFeedRow>(sqlx::AssertSqlSafe(list_sql.as_str()))
        .bind(target_type)
        .bind(q_pattern.as_deref())
        .bind(lock_during_active_contest)
        .bind(page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;
    let items = rows
        .into_iter()
        .map(|r| CommentFeedItem {
            id: r.id,
            target_type: r.target_type,
            target_id: r.target_id,
            target_title: r.target_title,
            target_slug: r.target_slug,
            target_accent: r.target_accent,
            author: crate::comments::CommentAuthorView {
                id: r.author_id,
                username: r.author_username,
                nickname: r.author_nickname,
                role: r.author_role,
                lifetime_points: r.author_lifetime_points,
                solved_problem: false,
                avatar_url: hgoj_domain::avatar_url(
                    avatar_provider,
                    &r.author_email,
                    r.author_avatar_public_id,
                ),
            },
            excerpt: build_comment_excerpt(&r.content_md, r.contains_spoiler, FEED_EXCERPT_CHARS),
            contains_spoiler: r.contains_spoiler,
            like_count: r.like_count,
            reply_count: r.reply_count,
            created_at: r.created_at,
        })
        .collect();
    Ok((items, total))
}

// ---------------------------------------------------------------------------
// User-side comment management
// ---------------------------------------------------------------------------

#[derive(Debug, FromRow)]
struct RawMyCommentRow {
    id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    root_id: Option<i64>,
    reply_to_nickname: Option<String>,
    content_md: String,
    contains_spoiler: bool,
    is_pinned: bool,
    status: CommentStatus,
    moderation_reason: String,
    like_count: i32,
    reply_count: i32,
    edited_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    p_title: Option<String>,
    p_visible: Option<bool>,
    ct_title: Option<String>,
    ct_visible: Option<bool>,
    ct_public: Option<bool>,
    ct_has_password: Option<bool>,
    ct_end_at: Option<DateTime<Utc>>,
    ct_unfrozen_at: Option<DateTime<Utc>>,
    ct_freeze: Option<String>,
    dc_name: Option<String>,
    dc_slug: Option<String>,
    dc_accent: Option<String>,
    dc_visible: Option<bool>,
}

fn my_status_bind(filter: MyCommentStatusFilter) -> Option<&'static str> {
    match filter {
        MyCommentStatusFilter::All => None,
        MyCommentStatusFilter::Published => Some("published"),
        MyCommentStatusFilter::Pending => Some("pending"),
        MyCommentStatusFilter::HiddenOrDeleted => Some("hidden_or_deleted"),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn list_my_comments(
    pool: &PgPool,
    user_id: i64,
    status_filter: MyCommentStatusFilter,
    target_type: Option<CommentTargetType>,
    q: Option<&str>,
    page: i64,
    page_size: i64,
    viewer_role: UserRole,
    muted: bool,
    cfg: &CommentConfig,
) -> Result<(Vec<MyCommentItem>, i64), sqlx::Error> {
    let page_size = page_size.clamp(1, hgoj_domain::COMMENT_ME_PAGE_SIZE_MAX);
    let offset = (page.max(1) - 1) * page_size;
    let q_pattern = q.map(str::trim).filter(|s| !s.is_empty()).map(like_pattern);
    let status_bind = my_status_bind(status_filter);
    let is_admin = viewer_role == UserRole::Admin;
    let is_staff = viewer_role.is_teacher_or_admin();

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM comments c
        JOIN users u ON u.id = c.author_id
        WHERE c.author_id = $1
          AND (
            $2::text IS NULL
            OR ($2 = 'published' AND c.status = 'published')
            OR ($2 = 'pending' AND c.status = 'pending_review')
            OR ($2 = 'hidden_or_deleted' AND c.status IN ('hidden_by_reports', 'deleted_by_author', 'deleted_by_admin'))
          )
          AND ($4::text IS NULL OR c.content_md ILIKE $4)
          AND ($3::comment_target_type IS NULL OR c.target_type = $3)
        "#,
    )
    .bind(user_id)
    .bind(status_bind)
    .bind(target_type)
    .bind(q_pattern.as_deref())
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as::<_, RawMyCommentRow>(
        r#"
        SELECT
          c.id, c.target_type, c.target_id, c.root_id, ru.nickname AS reply_to_nickname,
          c.content_md, c.contains_spoiler, c.is_pinned, c.status, c.moderation_reason,
          c.like_count, c.reply_count, c.edited_at, c.created_at,
          p.title AS p_title, p.is_visible AS p_visible,
          ct.title AS ct_title, ct.is_visible AS ct_visible, ct.is_public AS ct_public,
          (ct.password_hash IS NOT NULL) AS ct_has_password,
          ct.end_at AS ct_end_at, ct.unfrozen_at AS ct_unfrozen_at,
          (ct.rule_config->>'freeze_after_end') AS ct_freeze,
          dc.name AS dc_name, dc.slug AS dc_slug, dc.accent AS dc_accent, dc.is_visible AS dc_visible
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN users ru ON ru.id = c.reply_to_user_id
        LEFT JOIN problems p ON c.target_type = 'problem' AND p.id = c.target_id
        LEFT JOIN contests ct ON c.target_type = 'contest' AND ct.id = c.target_id
        LEFT JOIN discussion_channels dc ON c.target_type = 'global' AND dc.id = c.target_id
        WHERE c.author_id = $1
          AND (
            $2::text IS NULL
            OR ($2 = 'published' AND c.status = 'published')
            OR ($2 = 'pending' AND c.status = 'pending_review')
            OR ($2 = 'hidden_or_deleted' AND c.status IN ('hidden_by_reports', 'deleted_by_author', 'deleted_by_admin'))
          )
          AND ($4::text IS NULL OR c.content_md ILIKE $4)
          AND ($3::comment_target_type IS NULL OR c.target_type = $3)
        ORDER BY c.created_at DESC, c.id DESC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(user_id)
    .bind(status_bind)
    .bind(target_type)
    .bind(q_pattern.as_deref())
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let now = Utc::now();
    let items = rows
        .into_iter()
        .map(|r| {
            let (accessible, title, slug, accent) = match r.target_type {
                CommentTargetType::Problem => {
                    let visible = r.p_visible.unwrap_or(false) || is_admin;
                    (
                        visible,
                        if visible { r.p_title.clone() } else { None },
                        None,
                        None,
                    )
                }
                CommentTargetType::Contest => {
                    let freeze = r.ct_freeze.as_deref() == Some("true");
                    let ended = r.ct_end_at.map(|e| now > e).unwrap_or(false);
                    let accessible = r.ct_visible.unwrap_or(false)
                        && r.ct_public.unwrap_or(false)
                        && !r.ct_has_password.unwrap_or(false)
                        && ended
                        && (!freeze || r.ct_unfrozen_at.is_some());
                    let accessible = accessible || is_admin;
                    (
                        accessible,
                        if accessible { r.ct_title.clone() } else { None },
                        None,
                        None,
                    )
                }
                CommentTargetType::Global => {
                    let accessible = r.dc_visible.unwrap_or(false) || is_admin;
                    (
                        accessible,
                        if accessible { r.dc_name.clone() } else { None },
                        r.dc_slug.clone(),
                        r.dc_accent.clone(),
                    )
                }
            };
            let status_ok = matches!(
                r.status,
                CommentStatus::Published | CommentStatus::PendingReview
            );
            let within_window = cfg.edit_window_minutes > 0
                && (now - r.created_at) <= Duration::minutes(cfg.edit_window_minutes as i64);
            let can_edit = status_ok
                && cfg.enabled
                && (is_staff || cfg.moderation_mode != CommentModerationMode::Readonly)
                && !muted
                && (is_admin || within_window);
            MyCommentItem {
                id: r.id,
                target_type: r.target_type,
                target_id: r.target_id,
                target_title: title,
                target_slug: slug,
                target_accent: accent,
                target_accessible: accessible,
                root_id: r.root_id,
                reply_to_nickname: r.reply_to_nickname,
                content_md: r.content_md,
                contains_spoiler: r.contains_spoiler,
                is_pinned: r.is_pinned,
                status: r.status,
                moderation_reason: if r.status == CommentStatus::DeletedByAdmin
                    && !r.moderation_reason.trim().is_empty()
                {
                    Some(r.moderation_reason)
                } else {
                    None
                },
                like_count: r.like_count,
                reply_count: r.reply_count,
                can_edit,
                can_delete: !r.status.is_deleted(),
                edited_at: r.edited_at,
                created_at: r.created_at,
            }
        })
        .collect();
    Ok((items, total))
}

pub async fn get_my_comment_summary(
    pool: &PgPool,
    user_id: i64,
    lock_during_active_contest: bool,
) -> Result<MyCommentSummary, sqlx::Error> {
    let (total_comments, published_count, pending_count, total_likes): (i64, i64, i64, i64) =
        sqlx::query_as(
            r#"
            SELECT
              COUNT(*) FILTER (WHERE status NOT IN ('deleted_by_author', 'deleted_by_admin'))::bigint,
              COUNT(*) FILTER (WHERE status = 'published')::bigint,
              COUNT(*) FILTER (WHERE status = 'pending_review')::bigint,
              COALESCE(SUM(like_count) FILTER (WHERE status NOT IN ('deleted_by_author', 'deleted_by_admin')), 0)::bigint
            FROM comments
            WHERE author_id = $1
            "#,
        )
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    let predicate = visibility_predicate("$2");
    let count_sql = format!(
        r#"
        SELECT COUNT(*)
        FROM comments c
        JOIN comments root ON root.id = c.root_id AND root.status = 'published'
        LEFT JOIN comments parent ON parent.id = c.parent_id
        WHERE c.status = 'published'
          AND c.author_id <> $1
          AND (c.reply_to_user_id = $1 OR parent.author_id = $1)
          {predicate}
        "#
    );
    let (received_replies_count,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(count_sql.as_str()))
        .bind(user_id)
        .bind(lock_during_active_contest)
        .fetch_one(pool)
        .await?;
    Ok(MyCommentSummary {
        total_comments,
        published_count,
        pending_count,
        total_likes,
        received_replies_count,
    })
}

pub async fn list_received_replies(
    pool: &PgPool,
    user_id: i64,
    page: i64,
    page_size: i64,
    avatar_provider: AvatarProvider,
    lock_during_active_contest: bool,
) -> Result<(Vec<ReceivedReplyItem>, i64), sqlx::Error> {
    let page_size = page_size.clamp(1, hgoj_domain::COMMENT_ME_PAGE_SIZE_MAX);
    let offset = (page.max(1) - 1) * page_size;
    let predicate = visibility_predicate("$2");
    let count_sql = format!(
        r#"
        SELECT COUNT(*)
        FROM comments c
        JOIN comments root ON root.id = c.root_id AND root.status = 'published'
        LEFT JOIN comments parent ON parent.id = c.parent_id
        WHERE c.status = 'published'
          AND c.author_id <> $1
          AND (c.reply_to_user_id = $1 OR parent.author_id = $1)
          {predicate}
        "#
    );
    let (total,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(count_sql.as_str()))
        .bind(user_id)
        .bind(lock_during_active_contest)
        .fetch_one(pool)
        .await?;

    let list_sql = format!(
        r#"
        SELECT
          c.id, c.target_type, c.target_id,
          COALESCE(p.title, ct.title, dc.name) AS target_title,
          dc.slug AS target_slug, dc.accent AS target_accent,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role, u.lifetime_points AS author_lifetime_points, u.email AS author_email, u.avatar_asset_public_id AS author_avatar_public_id,
          c.content_md, c.contains_spoiler,
          CASE WHEN parent.author_id = $1 THEN parent.content_md ELSE root.content_md END AS quoted_md,
          CASE WHEN parent.author_id = $1 THEN parent.contains_spoiler ELSE root.contains_spoiler END AS quoted_spoiler,
          c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        JOIN comments root ON root.id = c.root_id AND root.status = 'published'
        LEFT JOIN comments parent ON parent.id = c.parent_id
        LEFT JOIN problems p ON c.target_type = 'problem' AND p.id = c.target_id
        LEFT JOIN contests ct ON c.target_type = 'contest' AND ct.id = c.target_id
        LEFT JOIN discussion_channels dc ON c.target_type = 'global' AND dc.id = c.target_id
        WHERE c.status = 'published'
          AND c.author_id <> $1
          AND (c.reply_to_user_id = $1 OR parent.author_id = $1)
          {predicate}
        ORDER BY c.created_at DESC, c.id DESC
        LIMIT $3 OFFSET $4
        "#
    );
    let rows = sqlx::query_as::<_, RawReceivedRow>(sqlx::AssertSqlSafe(list_sql.as_str()))
        .bind(user_id)
        .bind(lock_during_active_contest)
        .bind(page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;
    let items = rows
        .into_iter()
        .map(|r| ReceivedReplyItem {
            id: r.id,
            author: crate::comments::CommentAuthorView {
                id: r.author_id,
                username: r.author_username,
                nickname: r.author_nickname,
                role: r.author_role,
                lifetime_points: r.author_lifetime_points,
                solved_problem: false,
                avatar_url: hgoj_domain::avatar_url(
                    avatar_provider,
                    &r.author_email,
                    r.author_avatar_public_id,
                ),
            },
            excerpt: build_comment_excerpt(&r.content_md, r.contains_spoiler, FEED_EXCERPT_CHARS),
            contains_spoiler: r.contains_spoiler,
            quoted_excerpt: r
                .quoted_md
                .as_deref()
                .map(|md| {
                    build_comment_excerpt(
                        md,
                        r.quoted_spoiler.unwrap_or(false),
                        QUOTED_EXCERPT_CHARS,
                    )
                })
                .unwrap_or_default(),
            target_type: r.target_type,
            target_id: r.target_id,
            target_title: r.target_title.unwrap_or_default(),
            target_accessible: true,
            target_slug: r.target_slug,
            target_accent: r.target_accent,
            created_at: r.created_at,
        })
        .collect();
    Ok((items, total))
}

// ---------------------------------------------------------------------------
// Admin governance aggregates
// ---------------------------------------------------------------------------

#[derive(Debug, FromRow)]
struct RawAdminSummaryRow {
    pending_review_count: i64,
    open_reports_count: i64,
    hidden_by_reports_count: i64,
    actionable_count: i64,
    today_count: i64,
    muted_users_count: i64,
    total_channels: i64,
}

pub async fn get_admin_comment_summary(
    pool: &PgPool,
    cfg: &CommentConfig,
) -> Result<AdminCommentSummary, sqlx::Error> {
    let row: RawAdminSummaryRow = sqlx::query_as(
        r#"
        SELECT
          COUNT(*) FILTER (WHERE c.status = 'pending_review')::bigint AS pending_review_count,
          (SELECT COUNT(*) FROM comment_reports WHERE status = 'open')::bigint AS open_reports_count,
          COUNT(*) FILTER (WHERE c.status = 'hidden_by_reports')::bigint AS hidden_by_reports_count,
          COUNT(DISTINCT c.id) FILTER (
            WHERE c.status IN ('pending_review', 'hidden_by_reports')
               OR EXISTS (SELECT 1 FROM comment_reports cr WHERE cr.comment_id = c.id AND cr.status = 'open')
          )::bigint AS actionable_count,
          COUNT(*) FILTER (WHERE c.created_at >= date_trunc('day', now()))::bigint AS today_count,
          (SELECT COUNT(*) FROM users WHERE comment_muted_until IS NOT NULL AND comment_muted_until > now())::bigint AS muted_users_count,
          (SELECT COUNT(*) FROM discussion_channels)::bigint AS total_channels
        FROM comments c
        "#,
    )
    .fetch_one(pool)
    .await?;
    Ok(AdminCommentSummary {
        pending_review_count: row.pending_review_count,
        open_reports_count: row.open_reports_count,
        hidden_by_reports_count: row.hidden_by_reports_count,
        actionable_count: row.actionable_count,
        today_count: row.today_count,
        muted_users_count: row.muted_users_count,
        total_channels: row.total_channels,
        enabled: cfg.enabled,
        moderation_mode: cfg.moderation_mode,
    })
}

#[derive(Debug, FromRow)]
struct RawAdminDetailRow {
    id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    target_title: Option<String>,
    target_slug: Option<String>,
    root_id: Option<i64>,
    parent_id: Option<i64>,
    parent_content_md: Option<String>,
    parent_contains_spoiler: Option<bool>,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_role: UserRole,
    content_md: String,
    contains_spoiler: bool,
    is_pinned: bool,
    status: CommentStatus,
    like_count: i32,
    reply_count: i32,
    report_count: i32,
    client_ip: String,
    matched_rules: serde_json::Value,
    moderation_reason: String,
    moderated_at: Option<DateTime<Utc>>,
    moderated_by: Option<i64>,
    moderated_by_nickname: Option<String>,
    edited_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

pub async fn get_admin_comment_detail(
    pool: &PgPool,
    comment_id: i64,
) -> Result<Option<AdminCommentDetail>, AppError> {
    let row: Option<RawAdminDetailRow> = sqlx::query_as(
        r#"
        SELECT
          c.id, c.target_type, c.target_id,
          COALESCE(p.title, ct.title, dc.name) AS target_title,
          dc.slug AS target_slug,
          c.root_id, c.parent_id,
          parent.content_md AS parent_content_md,
          parent.contains_spoiler AS parent_contains_spoiler,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role,
          c.content_md, c.contains_spoiler, c.is_pinned, c.status,
          c.like_count, c.reply_count, c.report_count, c.client_ip, c.matched_rules,
          c.moderation_reason, c.moderated_at, c.moderated_by,
          mb.nickname AS moderated_by_nickname,
          c.edited_at, c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN users mb ON mb.id = c.moderated_by
        LEFT JOIN comments parent ON parent.id = c.parent_id
        LEFT JOIN problems p ON c.target_type = 'problem' AND p.id = c.target_id
        LEFT JOIN contests ct ON c.target_type = 'contest' AND ct.id = c.target_id
        LEFT JOIN discussion_channels dc ON c.target_type = 'global' AND dc.id = c.target_id
        WHERE c.id = $1
        "#,
    )
    .bind(comment_id)
    .fetch_optional(pool)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    let reports = sqlx::query_as::<_, crate::comments::CommentReportItem>(
        r#"
        SELECT
          cr.id, cr.comment_id, cr.reporter_id,
          u.username::text AS reporter_username, u.nickname AS reporter_nickname,
          cr.reason, cr.detail, cr.status, cr.handled_by, cr.handled_note, cr.handled_at, cr.created_at
        FROM comment_reports cr
        JOIN users u ON u.id = cr.reporter_id
        WHERE cr.comment_id = $1
        ORDER BY cr.created_at ASC
        "#,
    )
    .bind(comment_id)
    .fetch_all(pool)
    .await?;
    let matched_rules: Vec<String> = serde_json::from_value(r.matched_rules).unwrap_or_default();
    Ok(Some(AdminCommentDetail {
        id: r.id,
        target_type: r.target_type,
        target_id: r.target_id,
        target_title: r.target_title,
        target_slug: r.target_slug,
        root_id: r.root_id,
        parent_id: r.parent_id,
        parent_excerpt: r.parent_content_md.map(|md| {
            build_comment_excerpt(
                &md,
                r.parent_contains_spoiler.unwrap_or(false),
                QUOTED_EXCERPT_CHARS,
            )
        }),
        author_id: r.author_id,
        author_username: r.author_username,
        author_nickname: r.author_nickname,
        author_role: r.author_role,
        content_md: r.content_md,
        contains_spoiler: r.contains_spoiler,
        is_pinned: r.is_pinned,
        status: r.status,
        like_count: r.like_count,
        reply_count: r.reply_count,
        report_count: r.report_count,
        client_ip: r.client_ip,
        matched_rules,
        moderation_reason: r.moderation_reason,
        moderated_at: r.moderated_at,
        moderated_by: r.moderated_by,
        moderated_by_nickname: r.moderated_by_nickname,
        edited_at: r.edited_at,
        created_at: r.created_at,
        reports,
    }))
}
