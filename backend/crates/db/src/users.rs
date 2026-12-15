use crate::models::UserRow;
use crate::search::like_pattern;
use chrono::{DateTime, Utc};
use hgoj_domain::UserRole;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

pub struct CreateUserInput<'a> {
    pub username: &'a str,
    pub email: &'a str,
    pub email_verified: bool,
    pub password_hash: &'a str,
    pub nickname: &'a str,
    pub school: Option<&'a str>,
    pub role: UserRole,
}

/// Rich row for the admin user table (v3.13.0).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AdminUserListRow {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub email_verified: bool,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub is_active: bool,
    pub must_change_password: bool,
    pub points_balance: i32,
    pub lifetime_points: i32,
    pub rating: i32,
    pub max_rating: i32,
    pub rated_contest_count: i32,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub comment_muted_until: Option<DateTime<Utc>>,
    pub passkey_count: i64,
    pub submission_count: i64,
    pub solved_count: i64,
    pub problem_list_count: i64,
}

pub struct AdminUserListFilter<'a> {
    pub q: Option<&'a str>,
    pub role: Option<UserRole>,
    pub active: Option<bool>,
    pub email_verified: Option<bool>,
    /// Whitelisted column: id / created_at / last_login / points / lifetime / rating.
    pub sort: &'a str,
    pub desc: bool,
    pub page: i64,
    pub page_size: i64,
}

fn admin_user_order_column(sort: &str) -> &'static str {
    match sort {
        "created_at" => "created_at",
        "last_login" => "last_login_at",
        "points" => "points_balance",
        "lifetime" => "lifetime_points",
        "rating" => "rating",
        _ => "id",
    }
}

const ADMIN_USER_STATS_SELECT: &str = r#"
    COALESCE(pk.cnt, 0)::bigint AS passkey_count,
    COALESCE(sub.cnt, 0)::bigint AS submission_count,
    COALESCE(solved.cnt, 0)::bigint AS solved_count,
    COALESCE(pl.cnt, 0)::bigint AS problem_list_count
"#;

pub async fn list_admin_users(
    pool: &PgPool,
    filter: &AdminUserListFilter<'_>,
) -> Result<(Vec<AdminUserListRow>, i64), sqlx::Error> {
    let offset = (filter.page - 1).max(0) * filter.page_size;
    let pattern = filter
        .q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(like_pattern);
    let sort_col = admin_user_order_column(filter.sort);
    let direction = if filter.desc { "DESC" } else { "ASC" };

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM users u
        WHERE ($1::text IS NULL OR u.username::text ILIKE $1 OR u.email::text ILIKE $1 OR u.nickname ILIKE $1)
          AND ($2::user_role IS NULL OR u.role = $2)
          AND ($3::boolean IS NULL OR u.is_active = $3)
          AND ($4::boolean IS NULL OR u.email_verified = $4)
        "#,
    )
    .bind(pattern.as_deref())
    .bind(filter.role)
    .bind(filter.active)
    .bind(filter.email_verified)
    .fetch_one(pool)
    .await?;

    let sql = format!(
        r#"
        WITH page_users AS (
            SELECT u.*
            FROM users u
            WHERE ($1::text IS NULL OR u.username::text ILIKE $1 OR u.email::text ILIKE $1 OR u.nickname ILIKE $1)
              AND ($2::user_role IS NULL OR u.role = $2)
              AND ($3::boolean IS NULL OR u.is_active = $3)
              AND ($4::boolean IS NULL OR u.email_verified = $4)
            ORDER BY u.{sort_col} {direction} NULLS LAST, u.id {direction}
            LIMIT $5 OFFSET $6
        )
        SELECT
            p.id,
            p.username::text AS username,
            p.email::text AS email,
            p.email_verified,
            p.nickname,
            p.school,
            p.role,
            p.is_active,
            p.must_change_password,
            p.points_balance,
            p.lifetime_points,
            p.rating,
            p.max_rating,
            p.rated_contest_count,
            p.created_at,
            p.last_login_at,
            p.comment_muted_until,
            {ADMIN_USER_STATS_SELECT}
        FROM page_users p
        LEFT JOIN LATERAL (SELECT COUNT(*) AS cnt FROM user_passkeys WHERE user_id = p.id) pk ON true
        LEFT JOIN LATERAL (SELECT COUNT(*) AS cnt FROM submissions WHERE user_id = p.id AND virtual_round_id IS NULL) sub ON true
        LEFT JOIN LATERAL (
            SELECT COUNT(*) AS cnt
            FROM user_problem_status ups
            JOIN problems pr ON pr.id = ups.problem_id
            WHERE ups.user_id = p.id AND ups.status = 'solved' AND pr.is_visible = true
        ) solved ON true
        LEFT JOIN LATERAL (
            SELECT COUNT(*) AS cnt
            FROM problem_lists
            WHERE owner_id = p.id AND NOT is_default_favorite
        ) pl ON true
        ORDER BY p.{sort_col} {direction} NULLS LAST, p.id {direction}
        "#
    );

    let rows = sqlx::query_as::<_, AdminUserListRow>(sqlx::AssertSqlSafe(sql))
        .bind(pattern.as_deref())
        .bind(filter.role)
        .bind(filter.active)
        .bind(filter.email_verified)
        .bind(filter.page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;

    Ok((rows, total))
}

/// Load one enriched admin row (used after mutations to keep the UI in sync).
pub async fn get_admin_user_list_row(
    pool: &PgPool,
    user_id: i64,
) -> Result<Option<AdminUserListRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT
            u.id,
            u.username::text AS username,
            u.email::text AS email,
            u.email_verified,
            u.nickname,
            u.school,
            u.role,
            u.is_active,
            u.must_change_password,
            u.points_balance,
            u.lifetime_points,
            u.rating,
            u.max_rating,
            u.rated_contest_count,
            u.created_at,
            u.last_login_at,
            u.comment_muted_until,
            {ADMIN_USER_STATS_SELECT}
        FROM users u
        LEFT JOIN LATERAL (SELECT COUNT(*) AS cnt FROM user_passkeys WHERE user_id = u.id) pk ON true
        LEFT JOIN LATERAL (SELECT COUNT(*) AS cnt FROM submissions WHERE user_id = u.id AND virtual_round_id IS NULL) sub ON true
        LEFT JOIN LATERAL (
            SELECT COUNT(*) AS cnt
            FROM user_problem_status ups
            JOIN problems pr ON pr.id = ups.problem_id
            WHERE ups.user_id = u.id AND ups.status = 'solved' AND pr.is_visible = true
        ) solved ON true
        LEFT JOIN LATERAL (
            SELECT COUNT(*) AS cnt
            FROM problem_lists
            WHERE owner_id = u.id AND NOT is_default_favorite
        ) pl ON true
        WHERE u.id = $1
        "#
    );
    sqlx::query_as::<_, AdminUserListRow>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_optional(pool)
        .await
}
pub async fn create_user(
    pool: &PgPool,
    input: CreateUserInput<'_>,
) -> Result<UserRow, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        INSERT INTO users (
            username, email, email_verified, email_verified_at,
            password_hash, nickname, school, role
        )
        VALUES ($1, $2, $3, CASE WHEN $3 THEN now() ELSE NULL END, $4, $5, $6, $7)
        RETURNING
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        "#,
    )
    .bind(input.username)
    .bind(input.email)
    .bind(input.email_verified)
    .bind(input.password_hash)
    .bind(input.nickname)
    .bind(input.school)
    .bind(input.role)
    .fetch_one(pool)
    .await
}

pub async fn exists_by_email(pool: &PgPool, email: &str) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1::citext)")
            .bind(email)
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

pub async fn exists_by_email_excluding_user(
    pool: &PgPool,
    email: &str,
    exclude_user_id: i64,
) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1::citext AND id <> $2)")
            .bind(email)
            .bind(exclude_user_id)
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        SELECT
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        FROM users
        WHERE email = $1::citext
        LIMIT 1
        "#,
    )
    .bind(email)
    .fetch_optional(pool)
    .await
}

pub async fn mark_email_verified_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: i64,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE users
        SET email_verified = true, email_verified_at = now()
        WHERE id = $1 AND email_verified = false
        RETURNING
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        "#,
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
}

/// Atomically change a user's email inside an existing transaction and mark it verified.
/// Returns `(updated_user, was_previously_verified)`.
pub async fn change_user_email_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: i64,
    new_email: &str,
) -> Result<Option<(UserRow, bool)>, sqlx::Error> {
    let prev: Option<(bool,)> =
        sqlx::query_as("SELECT email_verified FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;
    let Some((was_verified,)) = prev else {
        return Ok(None);
    };

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE users
        SET email = $2::citext,
            email_verified = true,
            email_verified_at = now()
        WHERE id = $1
        RETURNING
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        "#,
    )
    .bind(user_id)
    .bind(new_email)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(updated.map(|u| (u, was_verified)))
}

pub async fn exists_by_username(pool: &PgPool, username: &str) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM users WHERE username = $1::citext)")
            .bind(username)
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

pub async fn find_by_id(pool: &PgPool, id: i64) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        SELECT
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn find_by_webauthn_user_id(
    pool: &PgPool,
    webauthn_user_id: Uuid,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        SELECT
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        FROM users
        WHERE webauthn_user_id = $1
        "#,
    )
    .bind(webauthn_user_id)
    .fetch_optional(pool)
    .await
}

pub async fn find_by_login(
    pool: &PgPool,
    identifier: &str,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        SELECT
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        FROM users
        WHERE username = $1::citext OR email = $1::citext
        LIMIT 1
        "#,
    )
    .bind(identifier)
    .fetch_optional(pool)
    .await
}

pub async fn touch_last_login(pool: &PgPool, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET last_login_at = now() WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_password(
    pool: &PgPool,
    user_id: i64,
    password_hash: &str,
    must_change_password: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET password_hash = $2, must_change_password = $3 WHERE id = $1")
        .bind(user_id)
        .bind(password_hash)
        .bind(must_change_password)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn count_admins(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE role = 'admin'")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn update_user_admin(
    pool: &PgPool,
    id: i64,
    role: Option<UserRole>,
    is_active: Option<bool>,
    email: Option<&str>,
    email_verified: Option<bool>,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE users
        SET
            role = COALESCE($2, role),
            is_active = COALESCE($3, is_active),
            email = COALESCE($4::citext, email),
            email_verified = CASE
                WHEN $5 IS NOT NULL THEN $5
                WHEN $4 IS NOT NULL THEN false
                ELSE email_verified
            END,
            email_verified_at = CASE
                WHEN $5 = true THEN now()
                WHEN $5 = false THEN NULL
                WHEN $4 IS NOT NULL THEN NULL
                ELSE email_verified_at
            END
        WHERE id = $1
        RETURNING
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        "#,
    )
    .bind(id)
    .bind(role)
    .bind(is_active)
    .bind(email)
    .bind(email_verified)
    .fetch_optional(pool)
    .await
}

pub async fn update_user_profile(
    pool: &PgPool,
    id: i64,
    nickname: &str,
    school: Option<&str>,
    bio: Option<&str>,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE users
        SET nickname = $2, school = $3, bio = $4
        WHERE id = $1
        RETURNING
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, avatar_asset_id, avatar_asset_public_id, created_at, last_login_at
        "#,
    )
    .bind(id)
    .bind(nickname)
    .bind(school)
    .bind(bio)
    .fetch_optional(pool)
    .await
}

pub async fn get_user_submission_stats(
    pool: &PgPool,
    user_id: i64,
) -> Result<(i64, i64, Vec<i64>), sqlx::Error> {
    let (total, accepted): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*),
            COUNT(*) FILTER (WHERE result = 'accepted')
        FROM submissions
        WHERE user_id = $1 AND virtual_round_id IS NULL
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    let solved_rows: Vec<(i64,)> = sqlx::query_as(
        r#"
        SELECT ups.problem_id
        FROM user_problem_status ups
        JOIN problems p ON p.id = ups.problem_id
        WHERE ups.user_id = $1 AND ups.status = 'solved' AND p.is_visible = true
        ORDER BY ups.problem_id ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok((
        total,
        accepted,
        solved_rows.into_iter().map(|(id,)| id).collect(),
    ))
}

/// Point a user at an approved custom avatar asset (same transaction as the review decision).
pub async fn set_user_avatar_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: i64,
    avatar_asset_id: i64,
    avatar_public_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET avatar_asset_id = $2, avatar_asset_public_id = $3 WHERE id = $1")
        .bind(user_id)
        .bind(avatar_asset_id)
        .bind(avatar_public_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Remove a user's custom avatar pointer.
pub async fn clear_user_avatar_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE users SET avatar_asset_id = NULL, avatar_asset_public_id = NULL WHERE id = $1",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn get_user_avatar(
    pool: &PgPool,
    user_id: i64,
) -> Result<Option<(Option<i64>, Option<Uuid>)>, sqlx::Error> {
    sqlx::query_as("SELECT avatar_asset_id, avatar_asset_public_id FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

#[cfg(test)]
mod tests {
    use super::admin_user_order_column;

    #[test]
    fn admin_user_sort_whitelist_blocks_arbitrary_input() {
        assert_eq!(admin_user_order_column("id"), "id");
        assert_eq!(admin_user_order_column("created_at"), "created_at");
        assert_eq!(admin_user_order_column("last_login"), "last_login_at");
        assert_eq!(admin_user_order_column("points"), "points_balance");
        assert_eq!(admin_user_order_column("lifetime"), "lifetime_points");
        assert_eq!(admin_user_order_column("rating"), "rating");
        // Untrusted / injection values must fall back to "id"
        assert_eq!(admin_user_order_column("id; DROP TABLE users;--"), "id");
        assert_eq!(admin_user_order_column("password_hash"), "id");
        assert_eq!(admin_user_order_column(""), "id");
    }
}
