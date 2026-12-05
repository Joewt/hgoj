use crate::points::{apply_ledger_entry_tx, LedgerEntryInput};
use crate::search::like_pattern;
use chrono::{DateTime, Duration, Utc};
use hgoj_domain::{
    build_comment_excerpt, normalize_sensitive_word, AdminCommentSort, AppError, AvatarProvider,
    CommentConfig, CommentModerationMode, CommentReportReason, CommentReportStatus, CommentSort,
    CommentStatus, CommentTargetType, PointReason, SensitiveWordAction, SensitiveWordRule,
    UserRole,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CommentAuthorView {
    pub id: i64,
    pub username: String,
    pub nickname: String,
    pub role: UserRole,
    pub lifetime_points: i32,
    pub solved_problem: bool,
    /// Gravatar-compatible avatar resolved server-side; never exposes the email itself.
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CommentItem {
    pub id: i64,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub root_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub reply_to_user_id: Option<i64>,
    pub reply_to_nickname: Option<String>,
    pub author: CommentAuthorView,
    pub content_md: String,
    pub contains_spoiler: bool,
    pub is_pinned: bool,
    pub status: CommentStatus,
    pub like_count: i32,
    pub reply_count: i32,
    pub liked_by_me: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[schema(no_recursion)]
    pub replies: Vec<CommentItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CommentListResponse {
    pub items: Vec<CommentItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub enabled: bool,
    pub moderation_mode: CommentModerationMode,
    pub target_locked: bool,
    pub lock_reason: Option<String>,
    pub can_comment: bool,
    pub can_manage: bool,
    pub min_points_required: i32,
    pub user_lifetime_points: i32,
    pub mute_until: Option<DateTime<Utc>>,
    pub mute_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ToggleLikeResponse {
    pub liked: bool,
    pub like_count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReportCommentResponse {
    pub report_id: i64,
    pub auto_hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct CommentReportItem {
    pub id: i64,
    pub comment_id: i64,
    pub reporter_id: i64,
    pub reporter_username: String,
    pub reporter_nickname: String,
    pub reason: CommentReportReason,
    pub detail: String,
    pub status: CommentReportStatus,
    pub handled_by: Option<i64>,
    pub handled_note: String,
    pub handled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminCommentItem {
    pub id: i64,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub target_title: Option<String>,
    pub target_slug: Option<String>,
    pub root_id: Option<i64>,
    pub author_id: i64,
    pub author_username: String,
    pub author_nickname: String,
    pub author_role: UserRole,
    pub content_excerpt: String,
    pub contains_spoiler: bool,
    pub is_pinned: bool,
    pub status: CommentStatus,
    pub like_count: i32,
    pub reply_count: i32,
    pub report_count: i32,
    pub open_report_count: i64,
    pub reply_to_nickname: Option<String>,
    pub parent_excerpt: Option<String>,
    pub client_ip: String,
    pub matched_rules: Vec<String>,
    pub moderation_reason: String,
    pub moderated_at: Option<DateTime<Utc>>,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub open_reports: Vec<CommentReportItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct SensitiveWordRow {
    pub id: i64,
    pub word: String,
    pub normalized: String,
    pub action: SensitiveWordAction,
    pub category: String,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct MutedUserItem {
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub role: UserRole,
    pub comment_muted_until: DateTime<Utc>,
    pub comment_mute_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BatchDeleteCommentsResponse {
    pub deleted_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BatchModerateResponse {
    pub approved_count: i64,
    pub deleted_count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModerateCommentAction {
    Approve,
    Delete,
    DismissReports,
}

#[derive(Debug, Clone)]
pub struct CommentTargetState {
    pub exists: bool,
    pub visible: bool,
    pub locked: bool,
    pub lock_reason: Option<String>,
    pub can_manage: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CommentMetaRow {
    pub id: i64,
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub root_id: Option<i64>,
    pub author_id: i64,
    pub status: CommentStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct RawCommentRow {
    id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    root_id: Option<i64>,
    parent_id: Option<i64>,
    reply_to_user_id: Option<i64>,
    reply_to_nickname: Option<String>,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_role: UserRole,
    author_lifetime_points: i32,
    author_email: String,
    content_md: String,
    contains_spoiler: bool,
    is_pinned: bool,
    status: CommentStatus,
    like_count: i32,
    reply_count: i32,
    edited_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct RawAdminCommentRow {
    id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    target_title: Option<String>,
    target_slug: Option<String>,
    root_id: Option<i64>,
    author_id: i64,
    author_username: String,
    author_nickname: String,
    author_role: UserRole,
    content_md: String,
    reply_to_nickname: Option<String>,
    parent_content_md: Option<String>,
    parent_contains_spoiler: Option<bool>,
    edited_at: Option<DateTime<Utc>>,
    contains_spoiler: bool,
    is_pinned: bool,
    status: CommentStatus,
    like_count: i32,
    reply_count: i32,
    report_count: i32,
    open_report_count: i64,
    client_ip: String,
    matched_rules: serde_json::Value,
    moderation_reason: String,
    moderated_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

pub async fn get_comment_config(pool: &PgPool) -> Result<CommentConfig, sqlx::Error> {
    let row: Option<(serde_json::Value,)> =
        sqlx::query_as("SELECT value FROM settings WHERE key = 'site.comment_config'")
            .fetch_optional(pool)
            .await?;
    Ok(match row {
        Some((val,)) => CommentConfig::from_json_with_defaults(&val),
        None => CommentConfig::default(),
    })
}

pub async fn update_comment_config(
    pool: &PgPool,
    cfg: &CommentConfig,
) -> Result<CommentConfig, sqlx::Error> {
    let val = serde_json::to_value(cfg).unwrap_or_else(|_| serde_json::json!({}));
    sqlx::query(
        r#"
        INSERT INTO settings (key, value)
        VALUES ('site.comment_config', $1)
        ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
        "#,
    )
    .bind(val)
    .execute(pool)
    .await?;
    Ok(cfg.clone())
}

pub async fn list_enabled_sensitive_word_rules(
    pool: &PgPool,
) -> Result<Vec<SensitiveWordRule>, sqlx::Error> {
    let rows: Vec<(String, String, SensitiveWordAction)> = sqlx::query_as(
        r#"
        SELECT word, normalized, action
        FROM sensitive_words
        WHERE is_enabled = true
        ORDER BY id ASC
        "#,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(word, normalized, action)| SensitiveWordRule {
            word,
            normalized,
            action,
        })
        .collect())
}

pub async fn inspect_comment_target(
    pool: &PgPool,
    cfg: &CommentConfig,
    target_type: CommentTargetType,
    target_id: i64,
    viewer_id: Option<i64>,
    viewer_role: Option<UserRole>,
    has_contest_password_access: bool,
) -> Result<CommentTargetState, sqlx::Error> {
    let is_admin = viewer_role == Some(UserRole::Admin);
    match target_type {
        CommentTargetType::Problem => {
            let row: Option<(bool, bool)> =
                sqlx::query_as("SELECT is_visible, comments_locked FROM problems WHERE id = $1")
                    .bind(target_id)
                    .fetch_optional(pool)
                    .await?;
            let Some((is_visible, comments_locked)) = row else {
                return Ok(CommentTargetState {
                    exists: false,
                    visible: false,
                    locked: true,
                    lock_reason: None,
                    can_manage: false,
                });
            };
            if !is_visible && !is_admin {
                return Ok(CommentTargetState {
                    exists: true,
                    visible: false,
                    locked: true,
                    lock_reason: None,
                    can_manage: false,
                });
            }
            let active_contest = if cfg.lock_during_active_contest {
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
                .bind(target_id)
                .fetch_one(pool)
                .await?;
                in_active
            } else {
                false
            };

            let (locked, lock_reason) = if active_contest {
                (true, Some("active_contest".to_string()))
            } else if comments_locked {
                (true, Some("locked_by_staff".to_string()))
            } else {
                (false, None)
            };

            Ok(CommentTargetState {
                exists: true,
                visible: true,
                locked,
                lock_reason,
                can_manage: is_admin,
            })
        }
        CommentTargetType::Global => {
            let row: Option<(bool, bool)> = sqlx::query_as(
                "SELECT is_visible, comments_locked FROM discussion_channels WHERE id = $1",
            )
            .bind(target_id)
            .fetch_optional(pool)
            .await?;
            let Some((is_visible, comments_locked)) = row else {
                return Ok(CommentTargetState {
                    exists: false,
                    visible: false,
                    locked: true,
                    lock_reason: None,
                    can_manage: false,
                });
            };
            if !is_visible && !is_admin {
                return Ok(CommentTargetState {
                    exists: true,
                    visible: false,
                    locked: true,
                    lock_reason: None,
                    can_manage: false,
                });
            }
            Ok(CommentTargetState {
                exists: true,
                visible: true,
                locked: comments_locked,
                lock_reason: comments_locked.then(|| "locked_by_staff".to_string()),
                can_manage: is_admin,
            })
        }
        CommentTargetType::Contest => {
            #[derive(sqlx::FromRow)]
            struct ContestCommentMeta {
                is_visible: bool,
                password_hash: Option<String>,
                created_by: Option<i64>,
                end_at: DateTime<Utc>,
                unfrozen_at: Option<DateTime<Utc>>,
                rule_config: serde_json::Value,
                comments_locked: bool,
            }
            let row: Option<ContestCommentMeta> = sqlx::query_as(
                r#"
                SELECT is_visible, password_hash, created_by, end_at, unfrozen_at, rule_config, comments_locked
                FROM contests
                WHERE id = $1
                "#,
            )
            .bind(target_id)
            .fetch_optional(pool)
            .await?;
            let Some(c) = row else {
                return Ok(CommentTargetState {
                    exists: false,
                    visible: false,
                    locked: true,
                    lock_reason: None,
                    can_manage: false,
                });
            };
            let is_owner_teacher = viewer_role == Some(UserRole::Teacher)
                && viewer_id.is_some()
                && c.created_by == viewer_id;
            let can_manage = is_admin || is_owner_teacher;
            if !c.is_visible && !can_manage {
                return Ok(CommentTargetState {
                    exists: true,
                    visible: false,
                    locked: true,
                    lock_reason: None,
                    can_manage: false,
                });
            }
            if c.password_hash.is_some() && !can_manage && !has_contest_password_access {
                return Ok(CommentTargetState {
                    exists: true,
                    visible: false,
                    locked: true,
                    lock_reason: Some("password_required".to_string()),
                    can_manage: false,
                });
            }

            let now = Utc::now();
            let freeze_after_end = c
                .rule_config
                .get("freeze_after_end")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let ended_and_unfrozen =
                now > c.end_at && (!freeze_after_end || c.unfrozen_at.is_some());

            let (locked, lock_reason) = if !ended_and_unfrozen {
                (true, Some("contest_not_ended".to_string()))
            } else if c.comments_locked {
                (true, Some("locked_by_staff".to_string()))
            } else {
                (false, None)
            };

            Ok(CommentTargetState {
                exists: true,
                visible: true,
                locked,
                lock_reason,
                can_manage,
            })
        }
    }
}

pub async fn check_duplicate_fingerprint(
    pool: &PgPool,
    author_id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    content_hash: &str,
) -> Result<bool, sqlx::Error> {
    let (self_dup,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS(
          SELECT 1
          FROM comments
          WHERE author_id = $1
            AND content_hash = $2
            AND created_at >= now() - interval '10 minutes'
            AND status NOT IN ('deleted_by_author', 'deleted_by_admin')
        )
        "#,
    )
    .bind(author_id)
    .bind(content_hash)
    .fetch_one(pool)
    .await?;
    if self_dup {
        return Ok(true);
    }

    let (target_spam_count,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM comments
        WHERE target_type = $1
          AND target_id = $2
          AND content_hash = $3
          AND created_at >= now() - interval '5 minutes'
          AND status NOT IN ('deleted_by_author', 'deleted_by_admin')
        "#,
    )
    .bind(target_type)
    .bind(target_id)
    .bind(content_hash)
    .fetch_one(pool)
    .await?;

    Ok(target_spam_count >= 3)
}

pub struct CreateCommentInput<'a> {
    pub target_type: CommentTargetType,
    pub target_id: i64,
    pub parent_id: Option<i64>,
    pub author_id: i64,
    pub content_md: &'a str,
    pub content_hash: &'a str,
    pub contains_spoiler: bool,
    pub status: CommentStatus,
    pub client_ip: &'a str,
    pub matched_rules: &'a [String],
}

pub async fn create_comment(pool: &PgPool, input: CreateCommentInput<'_>) -> Result<i64, AppError> {
    let mut tx = pool.begin().await?;

    let (root_id, resolved_parent_id, reply_to_user_id) = if let Some(pid) = input.parent_id {
        let parent: Option<CommentMetaRow> = sqlx::query_as(
            r#"
            SELECT id, target_type, target_id, root_id, author_id, status, created_at
            FROM comments
            WHERE id = $1
            "#,
        )
        .bind(pid)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(p) = parent else {
            return Err(AppError::not_found("被回复的评论不存在"));
        };
        if p.target_type != input.target_type || p.target_id != input.target_id {
            return Err(AppError::validation("回复目标不匹配", None));
        }
        if p.status != CommentStatus::Published {
            return Err(AppError::validation("无法回复未公开或已删除的评论", None));
        }
        let r_id = p.root_id.unwrap_or(p.id);
        (Some(r_id), Some(p.id), Some(p.author_id))
    } else {
        (None, None, None)
    };

    let matched_json =
        serde_json::to_value(input.matched_rules).unwrap_or_else(|_| serde_json::json!([]));

    let (new_id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO comments (
          target_type, target_id, root_id, parent_id, reply_to_user_id,
          author_id, content_md, content_hash, contains_spoiler, status,
          client_ip, matched_rules
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        RETURNING id
        "#,
    )
    .bind(input.target_type)
    .bind(input.target_id)
    .bind(root_id)
    .bind(resolved_parent_id)
    .bind(reply_to_user_id)
    .bind(input.author_id)
    .bind(input.content_md)
    .bind(input.content_hash)
    .bind(input.contains_spoiler)
    .bind(input.status)
    .bind(input.client_ip)
    .bind(matched_json)
    .fetch_one(&mut *tx)
    .await?;

    if let Some(r_id) = root_id {
        if input.status == CommentStatus::Published {
            sqlx::query("UPDATE comments SET reply_count = reply_count + 1 WHERE id = $1")
                .bind(r_id)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(new_id)
}

#[allow(clippy::too_many_arguments)]
async fn hydrate_comment_items(
    pool: &PgPool,
    rows: Vec<RawCommentRow>,
    target_type: CommentTargetType,
    target_id: i64,
    viewer_id: Option<i64>,
    viewer_role: Option<UserRole>,
    can_manage: bool,
    edit_window_minutes: i32,
    avatar_provider: AvatarProvider,
) -> Result<Vec<CommentItem>, sqlx::Error> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let comment_ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let liked_set: HashSet<i64> = if let Some(uid) = viewer_id {
        let liked: Vec<(i64,)> = sqlx::query_as(
            "SELECT comment_id FROM comment_likes WHERE user_id = $1 AND comment_id = ANY($2)",
        )
        .bind(uid)
        .bind(&comment_ids)
        .fetch_all(pool)
        .await?;
        liked.into_iter().map(|(id,)| id).collect()
    } else {
        HashSet::new()
    };

    let solved_authors: HashSet<i64> = if target_type == CommentTargetType::Problem {
        let author_ids: Vec<i64> = rows.iter().map(|r| r.author_id).collect();
        let solved: Vec<(i64,)> = sqlx::query_as(
            r#"
            SELECT user_id
            FROM user_problem_status
            WHERE problem_id = $1
              AND status = 'solved'
              AND user_id = ANY($2)
            "#,
        )
        .bind(target_id)
        .bind(&author_ids)
        .fetch_all(pool)
        .await?;
        solved.into_iter().map(|(id,)| id).collect()
    } else {
        HashSet::new()
    };

    let is_admin = viewer_role == Some(UserRole::Admin);
    let now = Utc::now();

    let items = rows
        .into_iter()
        .map(|r| {
            let is_author = viewer_id == Some(r.author_id);
            let within_edit_window = edit_window_minutes > 0
                && (now - r.created_at) <= Duration::minutes(edit_window_minutes as i64);
            let can_edit = matches!(
                r.status,
                CommentStatus::Published | CommentStatus::PendingReview
            ) && (is_admin || (is_author && within_edit_window));
            let can_delete = !r.status.is_deleted() && (is_admin || can_manage || is_author);
            let content_md = match r.status {
                CommentStatus::Published | CommentStatus::PendingReview => r.content_md,
                CommentStatus::HiddenByReports
                | CommentStatus::DeletedByAuthor
                | CommentStatus::DeletedByAdmin => String::new(),
            };

            CommentItem {
                id: r.id,
                target_type: r.target_type,
                target_id: r.target_id,
                root_id: r.root_id,
                parent_id: r.parent_id,
                reply_to_user_id: r.reply_to_user_id,
                reply_to_nickname: r.reply_to_nickname,
                author: CommentAuthorView {
                    id: r.author_id,
                    username: r.author_username,
                    nickname: r.author_nickname,
                    role: r.author_role,
                    lifetime_points: r.author_lifetime_points,
                    solved_problem: solved_authors.contains(&r.author_id),
                    avatar_url: hgoj_domain::avatar_url(avatar_provider, &r.author_email),
                },
                content_md,
                contains_spoiler: r.contains_spoiler,
                is_pinned: r.is_pinned,
                status: r.status,
                like_count: r.like_count,
                reply_count: r.reply_count,
                liked_by_me: liked_set.contains(&r.id),
                can_edit,
                can_delete,
                edited_at: r.edited_at,
                created_at: r.created_at,
                replies: Vec::new(),
            }
        })
        .collect();

    Ok(items)
}

#[allow(clippy::too_many_arguments)]
pub async fn list_target_comments(
    pool: &PgPool,
    target_type: CommentTargetType,
    target_id: i64,
    sort: CommentSort,
    page: i64,
    page_size: i64,
    viewer_id: Option<i64>,
    viewer_role: Option<UserRole>,
    can_manage: bool,
    edit_window_minutes: i32,
    avatar_provider: AvatarProvider,
) -> Result<(Vec<CommentItem>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let is_admin = viewer_role == Some(UserRole::Admin);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM comments c
        WHERE c.target_type = $1
          AND c.target_id = $2
          AND c.root_id IS NULL
          AND (
            c.status = 'published'
            OR (c.status = 'pending_review' AND ($3::boolean OR c.author_id = $4))
            OR (c.status IN ('hidden_by_reports', 'deleted_by_author', 'deleted_by_admin') AND c.reply_count > 0)
          )
        "#,
    )
    .bind(target_type)
    .bind(target_id)
    .bind(is_admin)
    .bind(viewer_id)
    .fetch_one(pool)
    .await?;

    let order_clause = match sort {
        CommentSort::Hot => "c.is_pinned DESC, c.like_count DESC, c.created_at DESC, c.id DESC",
        CommentSort::Newest => "c.is_pinned DESC, c.created_at DESC, c.id DESC",
        CommentSort::Oldest => "c.is_pinned DESC, c.created_at ASC, c.id ASC",
    };

    let sql = format!(
        r#"
        SELECT
          c.id, c.target_type, c.target_id, c.root_id, c.parent_id, c.reply_to_user_id,
          ru.nickname AS reply_to_nickname,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role, u.lifetime_points AS author_lifetime_points, u.email AS author_email,
          c.content_md, c.contains_spoiler, c.is_pinned, c.status,
          c.like_count, c.reply_count, c.edited_at, c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN users ru ON ru.id = c.reply_to_user_id
        WHERE c.target_type = $1
          AND c.target_id = $2
          AND c.root_id IS NULL
          AND (
            c.status = 'published'
            OR (c.status = 'pending_review' AND ($3::boolean OR c.author_id = $4))
            OR (c.status IN ('hidden_by_reports', 'deleted_by_author', 'deleted_by_admin') AND c.reply_count > 0)
          )
        ORDER BY {order_clause}
        LIMIT $5 OFFSET $6
        "#
    );

    // 动态片段仅来自静态常量/白名单分支，已人工审计无注入风险（sqlx 0.9 的 SqlSafeStr 要求显式声明）。
    let root_rows = sqlx::query_as::<_, RawCommentRow>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(target_type)
        .bind(target_id)
        .bind(is_admin)
        .bind(viewer_id)
        .bind(page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;

    let mut roots = hydrate_comment_items(
        pool,
        root_rows,
        target_type,
        target_id,
        viewer_id,
        viewer_role,
        can_manage,
        edit_window_minutes,
        avatar_provider,
    )
    .await?;

    if !roots.is_empty() {
        let root_ids: Vec<i64> = roots.iter().map(|r| r.id).collect();
        // Fetch up to 3 preview replies per root comment
        let reply_rows = sqlx::query_as::<_, RawCommentRow>(
            r#"
            SELECT
              sub.id, sub.target_type, sub.target_id, sub.root_id, sub.parent_id, sub.reply_to_user_id,
              sub.reply_to_nickname, sub.author_id, sub.author_username, sub.author_nickname,
              sub.author_role, sub.author_lifetime_points, sub.author_email, sub.content_md, sub.contains_spoiler,
              sub.is_pinned, sub.status, sub.like_count, sub.reply_count, sub.edited_at, sub.created_at
            FROM (
              SELECT
                c.id, c.target_type, c.target_id, c.root_id, c.parent_id, c.reply_to_user_id,
                ru.nickname AS reply_to_nickname,
                c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
                u.role AS author_role, u.lifetime_points AS author_lifetime_points, u.email AS author_email,
                c.content_md, c.contains_spoiler, c.is_pinned, c.status,
                c.like_count, c.reply_count, c.edited_at, c.created_at,
                ROW_NUMBER() OVER (PARTITION BY c.root_id ORDER BY c.created_at ASC, c.id ASC) AS rn
              FROM comments c
              JOIN users u ON u.id = c.author_id
              LEFT JOIN users ru ON ru.id = c.reply_to_user_id
              WHERE c.root_id = ANY($1)
                AND (
                  c.status = 'published'
                  OR (c.status = 'pending_review' AND ($2::boolean OR c.author_id = $3))
                )
            ) sub
            WHERE sub.rn <= 3
            ORDER BY sub.root_id ASC, sub.created_at ASC, sub.id ASC
            "#,
        )
        .bind(&root_ids)
        .bind(is_admin)
        .bind(viewer_id)
        .fetch_all(pool)
        .await?;

        let hydrated_replies = hydrate_comment_items(
            pool,
            reply_rows,
            target_type,
            target_id,
            viewer_id,
            viewer_role,
            can_manage,
            edit_window_minutes,
            avatar_provider,
        )
        .await?;

        let mut map: HashMap<i64, Vec<CommentItem>> = HashMap::new();
        for rep in hydrated_replies {
            if let Some(rid) = rep.root_id {
                map.entry(rid).or_default().push(rep);
            }
        }
        for root in &mut roots {
            if let Some(list) = map.remove(&root.id) {
                root.replies = list;
            }
        }
    }

    Ok((roots, total))
}

#[allow(clippy::too_many_arguments)]
pub async fn list_comment_replies(
    pool: &PgPool,
    root_id: i64,
    target_type: CommentTargetType,
    target_id: i64,
    page: i64,
    page_size: i64,
    viewer_id: Option<i64>,
    viewer_role: Option<UserRole>,
    can_manage: bool,
    edit_window_minutes: i32,
    avatar_provider: AvatarProvider,
) -> Result<(Vec<CommentItem>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let is_admin = viewer_role == Some(UserRole::Admin);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM comments c
        WHERE c.root_id = $1
          AND (
            c.status = 'published'
            OR (c.status = 'pending_review' AND ($2::boolean OR c.author_id = $3))
          )
        "#,
    )
    .bind(root_id)
    .bind(is_admin)
    .bind(viewer_id)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as::<_, RawCommentRow>(
        r#"
        SELECT
          c.id, c.target_type, c.target_id, c.root_id, c.parent_id, c.reply_to_user_id,
          ru.nickname AS reply_to_nickname,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role, u.lifetime_points AS author_lifetime_points, u.email AS author_email,
          c.content_md, c.contains_spoiler, c.is_pinned, c.status,
          c.like_count, c.reply_count, c.edited_at, c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN users ru ON ru.id = c.reply_to_user_id
        WHERE c.root_id = $1
          AND (
            c.status = 'published'
            OR (c.status = 'pending_review' AND ($2::boolean OR c.author_id = $3))
          )
        ORDER BY c.created_at ASC, c.id ASC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(root_id)
    .bind(is_admin)
    .bind(viewer_id)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let items = hydrate_comment_items(
        pool,
        rows,
        target_type,
        target_id,
        viewer_id,
        viewer_role,
        can_manage,
        edit_window_minutes,
        avatar_provider,
    )
    .await?;

    Ok((items, total))
}

pub async fn get_comment_by_id(
    pool: &PgPool,
    comment_id: i64,
    viewer_id: Option<i64>,
    viewer_role: Option<UserRole>,
    can_manage: bool,
    edit_window_minutes: i32,
    avatar_provider: AvatarProvider,
) -> Result<Option<CommentItem>, sqlx::Error> {
    let row = sqlx::query_as::<_, RawCommentRow>(
        r#"
        SELECT
          c.id, c.target_type, c.target_id, c.root_id, c.parent_id, c.reply_to_user_id,
          ru.nickname AS reply_to_nickname,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role, u.lifetime_points AS author_lifetime_points, u.email AS author_email,
          c.content_md, c.contains_spoiler, c.is_pinned, c.status,
          c.like_count, c.reply_count, c.edited_at, c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN users ru ON ru.id = c.reply_to_user_id
        WHERE c.id = $1
        "#,
    )
    .bind(comment_id)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let target_type = r.target_type;
    let target_id = r.target_id;
    let mut items = hydrate_comment_items(
        pool,
        vec![r],
        target_type,
        target_id,
        viewer_id,
        viewer_role,
        can_manage,
        edit_window_minutes,
        avatar_provider,
    )
    .await?;
    Ok(items.pop())
}

pub async fn get_comment_meta(
    pool: &PgPool,
    comment_id: i64,
) -> Result<Option<CommentMetaRow>, sqlx::Error> {
    sqlx::query_as::<_, CommentMetaRow>(
        r#"
        SELECT id, target_type, target_id, root_id, author_id, status, created_at
        FROM comments
        WHERE id = $1
        "#,
    )
    .bind(comment_id)
    .fetch_optional(pool)
    .await
}

pub async fn edit_comment(
    pool: &PgPool,
    comment_id: i64,
    content_md: &str,
    content_hash: &str,
    contains_spoiler: bool,
    new_status: CommentStatus,
    matched_rules: &[String],
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let meta: Option<CommentMetaRow> = sqlx::query_as(
        "SELECT id, target_type, target_id, root_id, author_id, status, created_at FROM comments WHERE id = $1 FOR UPDATE",
    )
    .bind(comment_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = meta else {
        return Err(AppError::not_found("评论不存在"));
    };

    let matched_json =
        serde_json::to_value(matched_rules).unwrap_or_else(|_| serde_json::json!([]));
    sqlx::query(
        r#"
        UPDATE comments
        SET content_md = $2,
            content_hash = $3,
            contains_spoiler = $4,
            status = $5,
            matched_rules = $6,
            edited_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(comment_id)
    .bind(content_md)
    .bind(content_hash)
    .bind(contains_spoiler)
    .bind(new_status)
    .bind(matched_json)
    .execute(&mut *tx)
    .await?;

    if let Some(root_id) = m.root_id {
        if m.status == CommentStatus::Published && new_status != CommentStatus::Published {
            sqlx::query(
                "UPDATE comments SET reply_count = GREATEST(0, reply_count - 1) WHERE id = $1",
            )
            .bind(root_id)
            .execute(&mut *tx)
            .await?;
        } else if m.status != CommentStatus::Published && new_status == CommentStatus::Published {
            sqlx::query("UPDATE comments SET reply_count = reply_count + 1 WHERE id = $1")
                .bind(root_id)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(())
}

pub async fn soft_delete_comment(
    pool: &PgPool,
    comment_id: i64,
    new_status: CommentStatus,
    operator_id: i64,
    reason: &str,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let meta: Option<CommentMetaRow> = sqlx::query_as(
        "SELECT id, target_type, target_id, root_id, author_id, status, created_at FROM comments WHERE id = $1 FOR UPDATE",
    )
    .bind(comment_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = meta else {
        return Err(AppError::not_found("评论不存在"));
    };

    sqlx::query(
        r#"
        UPDATE comments
        SET status = $2,
            is_pinned = false,
            moderated_by = $3,
            moderation_reason = $4,
            moderated_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(comment_id)
    .bind(new_status)
    .bind(operator_id)
    .bind(reason)
    .execute(&mut *tx)
    .await?;

    if let Some(root_id) = m.root_id {
        if m.status == CommentStatus::Published {
            sqlx::query(
                "UPDATE comments SET reply_count = GREATEST(0, reply_count - 1) WHERE id = $1",
            )
            .bind(root_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(())
}

pub async fn toggle_comment_like(
    pool: &PgPool,
    comment_id: i64,
    user_id: i64,
) -> Result<ToggleLikeResponse, AppError> {
    let mut tx = pool.begin().await?;
    let row: Option<(CommentStatus, i32)> =
        sqlx::query_as("SELECT status, like_count FROM comments WHERE id = $1 FOR UPDATE")
            .bind(comment_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((status, _)) = row else {
        return Err(AppError::not_found("评论不存在"));
    };
    if status != CommentStatus::Published {
        return Err(AppError::validation("仅可对公开评论点赞", None));
    }

    let deleted = sqlx::query("DELETE FROM comment_likes WHERE comment_id = $1 AND user_id = $2")
        .bind(comment_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();

    let (liked, new_count) = if deleted > 0 {
        let (cnt,): (i32,) = sqlx::query_as(
            "UPDATE comments SET like_count = GREATEST(0, like_count - 1) WHERE id = $1 RETURNING like_count",
        )
        .bind(comment_id)
        .fetch_one(&mut *tx)
        .await?;
        (false, cnt)
    } else {
        sqlx::query(
            "INSERT INTO comment_likes (comment_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(comment_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        let (cnt,): (i32,) = sqlx::query_as(
            "UPDATE comments SET like_count = like_count + 1 WHERE id = $1 RETURNING like_count",
        )
        .bind(comment_id)
        .fetch_one(&mut *tx)
        .await?;
        (true, cnt)
    };

    tx.commit().await?;
    Ok(ToggleLikeResponse {
        liked,
        like_count: new_count,
    })
}

pub async fn set_comment_pinned(
    pool: &PgPool,
    comment_id: i64,
    pinned: bool,
) -> Result<bool, AppError> {
    let meta = get_comment_meta(pool, comment_id)
        .await?
        .ok_or_else(|| AppError::not_found("评论不存在"))?;
    if meta.root_id.is_some() {
        return Err(AppError::validation("仅支持置顶顶层评论", None));
    }
    if meta.status != CommentStatus::Published && pinned {
        return Err(AppError::validation("仅可置顶已公开评论", None));
    }
    sqlx::query("UPDATE comments SET is_pinned = $2, updated_at = now() WHERE id = $1")
        .bind(comment_id)
        .bind(pinned)
        .execute(pool)
        .await?;
    Ok(pinned)
}

pub async fn set_target_comments_locked(
    pool: &PgPool,
    target_type: CommentTargetType,
    target_id: i64,
    locked: bool,
) -> Result<(), AppError> {
    let affected = match target_type {
        CommentTargetType::Problem => {
            sqlx::query("UPDATE problems SET comments_locked = $2 WHERE id = $1")
                .bind(target_id)
                .bind(locked)
                .execute(pool)
                .await?
                .rows_affected()
        }
        CommentTargetType::Contest => {
            sqlx::query("UPDATE contests SET comments_locked = $2 WHERE id = $1")
                .bind(target_id)
                .bind(locked)
                .execute(pool)
                .await?
                .rows_affected()
        }
        CommentTargetType::Global => sqlx::query(
            "UPDATE discussion_channels SET comments_locked = $2, updated_at = now() WHERE id = $1",
        )
        .bind(target_id)
        .bind(locked)
        .execute(pool)
        .await?
        .rows_affected(),
    };
    if affected == 0 {
        return Err(AppError::not_found("目标不存在"));
    }
    Ok(())
}

pub async fn report_comment(
    pool: &PgPool,
    cfg: &CommentConfig,
    comment_id: i64,
    reporter_id: i64,
    reason: CommentReportReason,
    detail: &str,
) -> Result<ReportCommentResponse, AppError> {
    let mut tx = pool.begin().await?;
    let meta: Option<CommentMetaRow> = sqlx::query_as(
        "SELECT id, target_type, target_id, root_id, author_id, status, created_at FROM comments WHERE id = $1 FOR UPDATE",
    )
    .bind(comment_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = meta else {
        return Err(AppError::not_found("评论不存在"));
    };
    if m.status != CommentStatus::Published {
        return Err(AppError::validation("该评论当前不可举报", None));
    }
    if m.author_id == reporter_id {
        return Err(AppError::validation("不能举报自己的评论", None));
    }

    let inserted: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO comment_reports (comment_id, reporter_id, reason, detail)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (comment_id, reporter_id) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(comment_id)
    .bind(reporter_id)
    .bind(reason)
    .bind(detail.trim())
    .fetch_optional(&mut *tx)
    .await?;

    let Some((report_id,)) = inserted else {
        return Err(AppError::Conflict {
            code: "already_reported",
            message: "你已举报过该评论".to_string(),
        });
    };

    let (open_reporters,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM comment_reports WHERE comment_id = $1 AND status = 'open'",
    )
    .bind(comment_id)
    .fetch_one(&mut *tx)
    .await?;

    let auto_hidden = cfg.auto_hide_report_threshold > 0
        && open_reporters >= cfg.auto_hide_report_threshold as i64;

    if auto_hidden {
        sqlx::query(
            r#"
            UPDATE comments
            SET report_count = report_count + 1,
                status = 'hidden_by_reports',
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(comment_id)
        .execute(&mut *tx)
        .await?;

        if let Some(root_id) = m.root_id {
            sqlx::query(
                "UPDATE comments SET reply_count = GREATEST(0, reply_count - 1) WHERE id = $1",
            )
            .bind(root_id)
            .execute(&mut *tx)
            .await?;
        }
    } else {
        sqlx::query("UPDATE comments SET report_count = report_count + 1 WHERE id = $1")
            .bind(comment_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(ReportCommentResponse {
        report_id,
        auto_hidden,
    })
}

pub struct AdminCommentsFilter<'a> {
    pub status: Option<CommentStatus>,
    pub has_open_reports: Option<bool>,
    pub target_type: Option<CommentTargetType>,
    pub target_id: Option<i64>,
    pub author_id: Option<i64>,
    pub client_ip: Option<&'a str>,
    pub q: Option<&'a str>,
    pub only_actionable: Option<bool>,
    pub sort: AdminCommentSort,
    pub page: i64,
    pub page_size: i64,
}

pub async fn admin_list_comments(
    pool: &PgPool,
    filter: AdminCommentsFilter<'_>,
) -> Result<(Vec<AdminCommentItem>, i64), sqlx::Error> {
    let offset = (filter.page - 1).max(0) * filter.page_size;
    let q_pattern = filter
        .q
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(like_pattern);
    let ip_exact = filter.client_ip.map(|s| s.trim()).filter(|s| !s.is_empty());
    let sort_str = match filter.sort {
        AdminCommentSort::Newest => "newest",
        AdminCommentSort::MostLiked => "most_liked",
        AdminCommentSort::MostReported => "most_reported",
    };

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM comments c
        JOIN users u ON u.id = c.author_id
        WHERE ($1::comment_status IS NULL OR c.status = $1)
          AND (
            $2::boolean IS NULL
            OR ($2 = true AND EXISTS (SELECT 1 FROM comment_reports cr WHERE cr.comment_id = c.id AND cr.status = 'open'))
            OR ($2 = false AND NOT EXISTS (SELECT 1 FROM comment_reports cr WHERE cr.comment_id = c.id AND cr.status = 'open'))
          )
          AND ($3::comment_target_type IS NULL OR c.target_type = $3)
          AND ($4::bigint IS NULL OR c.target_id = $4)
          AND ($5::bigint IS NULL OR c.author_id = $5)
          AND ($6::text IS NULL OR c.client_ip = $6)
          AND ($7::text IS NULL OR c.content_md ILIKE $7 OR u.username::text ILIKE $7 OR u.nickname ILIKE $7)
          AND (
            $8::boolean IS NULL OR $8 = false
            OR ($8 = true AND (
              c.status IN ('pending_review', 'hidden_by_reports')
              OR EXISTS (SELECT 1 FROM comment_reports cr2 WHERE cr2.comment_id = c.id AND cr2.status = 'open')
            ))
          )
        "#,
    )
    .bind(filter.status)
    .bind(filter.has_open_reports)
    .bind(filter.target_type)
    .bind(filter.target_id)
    .bind(filter.author_id)
    .bind(ip_exact)
    .bind(q_pattern.as_deref())
    .bind(filter.only_actionable)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as::<_, RawAdminCommentRow>(
        r#"
        SELECT
          c.id, c.target_type, c.target_id,
          CASE c.target_type
            WHEN 'problem' THEN p.title
            WHEN 'contest' THEN ct.title
            ELSE dc.name
          END AS target_title,
          dc.slug AS target_slug,
          c.root_id,
          c.author_id, u.username::text AS author_username, u.nickname AS author_nickname,
          u.role AS author_role, c.content_md, c.contains_spoiler, c.is_pinned, c.status,
          c.like_count, c.reply_count, c.report_count,
          (SELECT COUNT(*) FROM comment_reports cr WHERE cr.comment_id = c.id AND cr.status = 'open') AS open_report_count,
          ru.nickname AS reply_to_nickname,
          parent.content_md AS parent_content_md,
          parent.contains_spoiler AS parent_contains_spoiler,
          c.client_ip, c.matched_rules, c.moderation_reason, c.moderated_at, c.edited_at, c.created_at
        FROM comments c
        JOIN users u ON u.id = c.author_id
        LEFT JOIN users ru ON ru.id = c.reply_to_user_id
        LEFT JOIN comments parent ON parent.id = c.parent_id
        LEFT JOIN problems p ON c.target_type = 'problem' AND p.id = c.target_id
        LEFT JOIN contests ct ON c.target_type = 'contest' AND ct.id = c.target_id
        LEFT JOIN discussion_channels dc ON c.target_type = 'global' AND dc.id = c.target_id
        WHERE ($1::comment_status IS NULL OR c.status = $1)
          AND (
            $2::boolean IS NULL
            OR ($2 = true AND EXISTS (SELECT 1 FROM comment_reports cr WHERE cr.comment_id = c.id AND cr.status = 'open'))
            OR ($2 = false AND NOT EXISTS (SELECT 1 FROM comment_reports cr WHERE cr.comment_id = c.id AND cr.status = 'open'))
          )
          AND ($3::comment_target_type IS NULL OR c.target_type = $3)
          AND ($4::bigint IS NULL OR c.target_id = $4)
          AND ($5::bigint IS NULL OR c.author_id = $5)
          AND ($6::text IS NULL OR c.client_ip = $6)
          AND ($7::text IS NULL OR c.content_md ILIKE $7 OR u.username::text ILIKE $7 OR u.nickname ILIKE $7)
        ORDER BY
          CASE $9::text WHEN 'most_liked' THEN c.like_count ELSE 0 END DESC,
          CASE $9::text WHEN 'most_reported' THEN (
            SELECT COUNT(*) FROM comment_reports cr2
            WHERE cr2.comment_id = c.id AND cr2.status = 'open'
          ) ELSE 0 END DESC,
          c.created_at DESC, c.id DESC
        LIMIT $10 OFFSET $11
        "#,
    )
    .bind(filter.status)
    .bind(filter.has_open_reports)
    .bind(filter.target_type)
    .bind(filter.target_id)
    .bind(filter.author_id)
    .bind(ip_exact)
    .bind(q_pattern.as_deref())
    .bind(filter.only_actionable)
    .bind(sort_str)
    .bind(filter.page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let comment_ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let mut reports_map: HashMap<i64, Vec<CommentReportItem>> = HashMap::new();
    if !comment_ids.is_empty() {
        let report_rows = sqlx::query_as::<_, CommentReportItem>(
            r#"
            SELECT
              cr.id, cr.comment_id, cr.reporter_id,
              u.username::text AS reporter_username, u.nickname AS reporter_nickname,
              cr.reason, cr.detail, cr.status, cr.handled_by, cr.handled_note, cr.handled_at, cr.created_at
            FROM comment_reports cr
            JOIN users u ON u.id = cr.reporter_id
            WHERE cr.comment_id = ANY($1) AND cr.status = 'open'
            ORDER BY cr.created_at ASC
            "#,
        )
        .bind(&comment_ids)
        .fetch_all(pool)
        .await?;
        for rep in report_rows {
            reports_map.entry(rep.comment_id).or_default().push(rep);
        }
    }

    let items = rows
        .into_iter()
        .map(|r| {
            let matched_rules =
                serde_json::from_value::<Vec<String>>(r.matched_rules).unwrap_or_default();
            let open_reports = reports_map.remove(&r.id).unwrap_or_default();
            AdminCommentItem {
                id: r.id,
                target_type: r.target_type,
                target_id: r.target_id,
                target_title: r.target_title,
                target_slug: r.target_slug,
                root_id: r.root_id,
                author_id: r.author_id,
                author_username: r.author_username,
                author_nickname: r.author_nickname,
                author_role: r.author_role,
                content_excerpt: build_comment_excerpt(&r.content_md, r.contains_spoiler, 280),
                contains_spoiler: r.contains_spoiler,
                is_pinned: r.is_pinned,
                status: r.status,
                like_count: r.like_count,
                reply_count: r.reply_count,
                report_count: r.report_count,
                open_report_count: r.open_report_count,
                reply_to_nickname: r.reply_to_nickname,
                parent_excerpt: r.parent_content_md.map(|md| {
                    build_comment_excerpt(&md, r.parent_contains_spoiler.unwrap_or(false), 160)
                }),
                client_ip: r.client_ip,
                matched_rules,
                moderation_reason: r.moderation_reason,
                moderated_at: r.moderated_at,
                edited_at: r.edited_at,
                created_at: r.created_at,
                open_reports,
            }
        })
        .collect();

    Ok((items, total))
}

pub struct ModerateCommentInput<'a> {
    pub comment_id: i64,
    pub operator_id: i64,
    pub action: ModerateCommentAction,
    pub reason: &'a str,
    pub mute_hours: Option<i32>,
    pub permanent_mute: bool,
    pub penalty_points: i32,
}

async fn apply_mute_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: i64,
    until: DateTime<Utc>,
    reason: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE users SET comment_muted_until = $2, comment_mute_reason = $3 WHERE id = $1",
    )
    .bind(user_id)
    .bind(until)
    .bind(reason)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub fn permanent_mute_timestamp() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("9999-12-31T23:59:59Z")
        .expect("valid permanent mute timestamp")
        .with_timezone(&Utc)
}

pub async fn admin_moderate_comment(
    pool: &PgPool,
    input: ModerateCommentInput<'_>,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let meta: Option<CommentMetaRow> = sqlx::query_as(
        "SELECT id, target_type, target_id, root_id, author_id, status, created_at FROM comments WHERE id = $1 FOR UPDATE",
    )
    .bind(input.comment_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = meta else {
        return Err(AppError::not_found("评论不存在"));
    };

    let reason = input.reason.trim();

    match input.action {
        ModerateCommentAction::Approve => {
            sqlx::query(
                r#"
                UPDATE comments
                SET status = 'published',
                    moderated_by = $2,
                    moderation_reason = $3,
                    moderated_at = now(),
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(input.comment_id)
            .bind(input.operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;

            if let Some(root_id) = m.root_id {
                if m.status != CommentStatus::Published {
                    sqlx::query("UPDATE comments SET reply_count = reply_count + 1 WHERE id = $1")
                        .bind(root_id)
                        .execute(&mut *tx)
                        .await?;
                }
            }

            sqlx::query(
                r#"
                UPDATE comment_reports
                SET status = 'dismissed',
                    handled_by = $2,
                    handled_note = $3,
                    handled_at = now()
                WHERE comment_id = $1 AND status = 'open'
                "#,
            )
            .bind(input.comment_id)
            .bind(input.operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
        }
        ModerateCommentAction::DismissReports => {
            if m.status == CommentStatus::HiddenByReports {
                sqlx::query(
                    r#"
                    UPDATE comments
                    SET status = 'published',
                        moderated_by = $2,
                        moderation_reason = $3,
                        moderated_at = now(),
                        updated_at = now()
                    WHERE id = $1
                    "#,
                )
                .bind(input.comment_id)
                .bind(input.operator_id)
                .bind(reason)
                .execute(&mut *tx)
                .await?;

                if let Some(root_id) = m.root_id {
                    sqlx::query("UPDATE comments SET reply_count = reply_count + 1 WHERE id = $1")
                        .bind(root_id)
                        .execute(&mut *tx)
                        .await?;
                }
            }

            sqlx::query(
                r#"
                UPDATE comment_reports
                SET status = 'dismissed',
                    handled_by = $2,
                    handled_note = $3,
                    handled_at = now()
                WHERE comment_id = $1 AND status = 'open'
                "#,
            )
            .bind(input.comment_id)
            .bind(input.operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
        }
        ModerateCommentAction::Delete => {
            sqlx::query(
                r#"
                UPDATE comments
                SET status = 'deleted_by_admin',
                    is_pinned = false,
                    moderated_by = $2,
                    moderation_reason = $3,
                    moderated_at = now(),
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(input.comment_id)
            .bind(input.operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;

            if let Some(root_id) = m.root_id {
                if m.status == CommentStatus::Published {
                    sqlx::query(
                        "UPDATE comments SET reply_count = GREATEST(0, reply_count - 1) WHERE id = $1",
                    )
                    .bind(root_id)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            sqlx::query(
                r#"
                UPDATE comment_reports
                SET status = 'resolved',
                    handled_by = $2,
                    handled_note = $3,
                    handled_at = now()
                WHERE comment_id = $1 AND status = 'open'
                "#,
            )
            .bind(input.comment_id)
            .bind(input.operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;

            // Optional linked mute
            if input.permanent_mute {
                let mute_note = if reason.is_empty() {
                    "违规评论永久禁言"
                } else {
                    reason
                };
                apply_mute_tx(&mut tx, m.author_id, permanent_mute_timestamp(), mute_note).await?;
            } else if let Some(hours) = input.mute_hours {
                if hours > 0 {
                    let until = Utc::now() + Duration::hours(hours as i64);
                    let mute_note = if reason.is_empty() {
                        "违规评论限时禁言"
                    } else {
                        reason
                    };
                    apply_mute_tx(&mut tx, m.author_id, until, mute_note).await?;
                }
            }

            // Optional linked v3.6.0 points penalty (deducts both balance and lifetime points)
            if input.penalty_points > 0 {
                let note = if reason.is_empty() {
                    format!("违规评论处罚 #{}", input.comment_id)
                } else {
                    format!("违规评论处罚 #{}: {}", input.comment_id, reason)
                };
                let idem_key = format!("comment_penalty:{}", input.comment_id);
                let _ = apply_ledger_entry_tx(
                    &mut tx,
                    LedgerEntryInput {
                        user_id: m.author_id,
                        delta_balance: -input.penalty_points,
                        delta_lifetime: -input.penalty_points,
                        reason: PointReason::AdminPenalty,
                        ref_type: Some("comment"),
                        ref_id: Some(input.comment_id),
                        idempotency_key: Some(&idem_key),
                        operator_id: Some(input.operator_id),
                        note: &note,
                        strict_balance_check: false,
                    },
                )
                .await?;
            }
        }
    }

    tx.commit().await?;
    Ok(())
}

pub async fn admin_batch_delete_comments(
    pool: &PgPool,
    operator_id: i64,
    comment_ids: Option<&[i64]>,
    author_id: Option<i64>,
    client_ip: Option<&str>,
    hours: Option<i32>,
    reason: &str,
) -> Result<BatchDeleteCommentsResponse, AppError> {
    let ip_clean = client_ip.map(|s| s.trim()).filter(|s| !s.is_empty());
    let has_ids = comment_ids.is_some_and(|ids| !ids.is_empty());
    if !has_ids && author_id.is_none() && ip_clean.is_none() {
        return Err(AppError::validation(
            "请至少指定评论 ID 列表、作者 ID 或客户端 IP 之一",
            None,
        ));
    }

    let hours_val = hours.unwrap_or(24).clamp(1, 24 * 365);
    let cutoff = Utc::now() - Duration::hours(hours_val as i64);

    let mut tx = pool.begin().await?;
    let targets: Vec<(i64, Option<i64>, CommentStatus)> =
        if let Some(ids) = comment_ids.filter(|i| !i.is_empty()) {
            sqlx::query_as(
                r#"
            SELECT id, root_id, status
            FROM comments
            WHERE id = ANY($1)
              AND status <> 'deleted_by_admin'
            FOR UPDATE
            "#,
            )
            .bind(ids)
            .fetch_all(&mut *tx)
            .await?
        } else {
            sqlx::query_as(
                r#"
            SELECT id, root_id, status
            FROM comments
            WHERE ($1::bigint IS NULL OR author_id = $1)
              AND ($2::text IS NULL OR client_ip = $2)
              AND created_at >= $3
              AND status <> 'deleted_by_admin'
            FOR UPDATE
            "#,
            )
            .bind(author_id)
            .bind(ip_clean)
            .bind(cutoff)
            .fetch_all(&mut *tx)
            .await?
        };

    if targets.is_empty() {
        tx.commit().await?;
        return Ok(BatchDeleteCommentsResponse { deleted_count: 0 });
    }

    let del_ids: Vec<i64> = targets.iter().map(|(id, _, _)| *id).collect();
    sqlx::query(
        r#"
        UPDATE comments
        SET status = 'deleted_by_admin',
            is_pinned = false,
            moderated_by = $2,
            moderation_reason = $3,
            moderated_at = now(),
            updated_at = now()
        WHERE id = ANY($1)
        "#,
    )
    .bind(&del_ids)
    .bind(operator_id)
    .bind(reason.trim())
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE comment_reports
        SET status = 'resolved',
            handled_by = $2,
            handled_note = $3,
            handled_at = now()
        WHERE comment_id = ANY($1) AND status = 'open'
        "#,
    )
    .bind(&del_ids)
    .bind(operator_id)
    .bind(reason.trim())
    .execute(&mut *tx)
    .await?;

    let mut root_decrements: HashMap<i64, i32> = HashMap::new();
    for (_, root_id, old_status) in &targets {
        if let Some(rid) = root_id {
            if *old_status == CommentStatus::Published {
                *root_decrements.entry(*rid).or_insert(0) += 1;
            }
        }
    }
    for (rid, dec) in root_decrements {
        sqlx::query(
            "UPDATE comments SET reply_count = GREATEST(0, reply_count - $2) WHERE id = $1",
        )
        .bind(rid)
        .bind(dec)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(BatchDeleteCommentsResponse {
        deleted_count: del_ids.len() as i64,
    })
}

/// Batch approve or delete selected comments (admin workbench).
/// `delete` delegates to [`admin_batch_delete_comments`] so `reply_count` and report handling
/// stay in one place; `approve` mirrors `admin_moderate_comment` and restores non-published replies.
pub async fn admin_batch_moderate_comments(
    pool: &PgPool,
    operator_id: i64,
    comment_ids: &[i64],
    action: ModerateCommentAction,
    reason: &str,
) -> Result<BatchModerateResponse, AppError> {
    let mut unique: Vec<i64> = comment_ids.to_vec();
    unique.sort_unstable();
    unique.dedup();
    if unique.is_empty() {
        return Err(AppError::validation("请至少选择一条评论", None));
    }
    if unique.len() > 100 {
        return Err(AppError::validation("单次批量处置最多 100 条评论", None));
    }
    let reason = reason.trim();
    match action {
        ModerateCommentAction::Delete => {
            if reason.is_empty() {
                return Err(AppError::validation("批量删除必须填写原因", None));
            }
            let res = admin_batch_delete_comments(
                pool,
                operator_id,
                Some(&unique),
                None,
                None,
                None,
                reason,
            )
            .await?;
            Ok(BatchModerateResponse {
                approved_count: 0,
                deleted_count: res.deleted_count,
            })
        }
        ModerateCommentAction::Approve => {
            let mut tx = pool.begin().await?;
            let targets: Vec<(i64, Option<i64>, CommentStatus)> = sqlx::query_as(
                r#"
                SELECT id, root_id, status
                FROM comments
                WHERE id = ANY($1)
                FOR UPDATE
                "#,
            )
            .bind(&unique)
            .fetch_all(&mut *tx)
            .await?;
            if targets.is_empty() {
                tx.commit().await?;
                return Ok(BatchModerateResponse {
                    approved_count: 0,
                    deleted_count: 0,
                });
            }
            let ids: Vec<i64> = targets.iter().map(|(id, _, _)| *id).collect();
            sqlx::query(
                r#"
                UPDATE comments
                SET status = 'published',
                    moderated_by = $2,
                    moderation_reason = $3,
                    moderated_at = now(),
                    updated_at = now()
                WHERE id = ANY($1)
                "#,
            )
            .bind(&ids)
            .bind(operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
            let mut root_increments: HashMap<i64, i32> = HashMap::new();
            for (_, root_id, old_status) in &targets {
                if *old_status != CommentStatus::Published {
                    if let Some(rid) = root_id {
                        *root_increments.entry(*rid).or_insert(0) += 1;
                    }
                }
            }
            for (rid, inc) in root_increments {
                sqlx::query("UPDATE comments SET reply_count = reply_count + $2 WHERE id = $1")
                    .bind(rid)
                    .bind(inc)
                    .execute(&mut *tx)
                    .await?;
            }
            sqlx::query(
                r#"
                UPDATE comment_reports
                SET status = 'dismissed',
                    handled_by = $2,
                    handled_note = $3,
                    handled_at = now()
                WHERE comment_id = ANY($1) AND status = 'open'
                "#,
            )
            .bind(&ids)
            .bind(operator_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
            let approved_count = targets
                .iter()
                .filter(|(_, _, old)| *old != CommentStatus::Published)
                .count() as i64;
            tx.commit().await?;
            Ok(BatchModerateResponse {
                approved_count,
                deleted_count: 0,
            })
        }
        ModerateCommentAction::DismissReports => Err(AppError::validation(
            "不支持的批量操作（仅支持 approve / delete）",
            None,
        )),
    }
}

pub async fn list_sensitive_words(
    pool: &PgPool,
    q: Option<&str>,
) -> Result<Vec<SensitiveWordRow>, sqlx::Error> {
    let pattern = q
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(like_pattern);
    sqlx::query_as::<_, SensitiveWordRow>(
        r#"
        SELECT id, word, normalized, action, category, is_enabled, created_at
        FROM sensitive_words
        WHERE ($1::text IS NULL OR word ILIKE $1 OR category ILIKE $1)
        ORDER BY id DESC
        "#,
    )
    .bind(pattern.as_deref())
    .fetch_all(pool)
    .await
}

pub async fn upsert_sensitive_words_batch(
    pool: &PgPool,
    words: &[String],
    action: SensitiveWordAction,
    category: &str,
    operator_id: i64,
) -> Result<usize, AppError> {
    let cat = if category.trim().is_empty() {
        "general"
    } else {
        category.trim()
    };
    let mut tx = pool.begin().await?;
    let mut count = 0usize;
    for raw in words {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 64 {
            continue;
        }
        let normalized = normalize_sensitive_word(trimmed);
        if normalized.is_empty() {
            continue;
        }
        sqlx::query(
            r#"
            INSERT INTO sensitive_words (word, normalized, action, category, is_enabled, created_by)
            VALUES ($1, $2, $3, $4, true, $5)
            ON CONFLICT (normalized) DO UPDATE
            SET word = EXCLUDED.word,
                action = EXCLUDED.action,
                category = EXCLUDED.category,
                is_enabled = true
            "#,
        )
        .bind(trimmed)
        .bind(&normalized)
        .bind(action)
        .bind(cat)
        .bind(operator_id)
        .execute(&mut *tx)
        .await?;
        count += 1;
    }
    tx.commit().await?;
    Ok(count)
}

pub async fn update_sensitive_word(
    pool: &PgPool,
    id: i64,
    action: Option<SensitiveWordAction>,
    category: Option<&str>,
    is_enabled: Option<bool>,
) -> Result<Option<SensitiveWordRow>, sqlx::Error> {
    sqlx::query_as::<_, SensitiveWordRow>(
        r#"
        UPDATE sensitive_words
        SET action = COALESCE($2, action),
            category = COALESCE($3, category),
            is_enabled = COALESCE($4, is_enabled)
        WHERE id = $1
        RETURNING id, word, normalized, action, category, is_enabled, created_at
        "#,
    )
    .bind(id)
    .bind(action)
    .bind(category.map(|s| s.trim()))
    .bind(is_enabled)
    .fetch_optional(pool)
    .await
}

pub async fn delete_sensitive_word(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query("DELETE FROM sensitive_words WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected();
    Ok(rows > 0)
}

pub async fn list_muted_users(pool: &PgPool) -> Result<Vec<MutedUserItem>, sqlx::Error> {
    sqlx::query_as::<_, MutedUserItem>(
        r#"
        SELECT
          id AS user_id,
          username::text AS username,
          nickname,
          role,
          comment_muted_until,
          comment_mute_reason
        FROM users
        WHERE comment_muted_until IS NOT NULL
          AND comment_muted_until > now()
        ORDER BY comment_muted_until DESC
        "#,
    )
    .fetch_all(pool)
    .await
}

pub async fn mute_user(
    pool: &PgPool,
    user_id: i64,
    until: DateTime<Utc>,
    reason: &str,
) -> Result<(), AppError> {
    let rows = sqlx::query(
        "UPDATE users SET comment_muted_until = $2, comment_mute_reason = $3 WHERE id = $1",
    )
    .bind(user_id)
    .bind(until)
    .bind(reason.trim())
    .execute(pool)
    .await?
    .rows_affected();
    if rows == 0 {
        return Err(AppError::not_found("用户不存在"));
    }
    Ok(())
}

pub async fn unmute_user(pool: &PgPool, user_id: i64) -> Result<(), AppError> {
    let rows = sqlx::query(
        "UPDATE users SET comment_muted_until = NULL, comment_mute_reason = '' WHERE id = $1",
    )
    .bind(user_id)
    .execute(pool)
    .await?
    .rows_affected();
    if rows == 0 {
        return Err(AppError::not_found("用户不存在"));
    }
    Ok(())
}
