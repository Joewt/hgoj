use crate::models::UserRow;
use crate::search::like_pattern;
use hgoj_domain::UserRole;
use sqlx::{PgPool, Postgres, Transaction};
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
        "#,
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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

pub async fn list_users(
    pool: &PgPool,
    q: Option<&str>,
    role: Option<UserRole>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<UserRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let pattern = q.map(|s| like_pattern(s.trim()));

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM users
        WHERE ($1::text IS NULL OR username::text ILIKE $1 OR email::text ILIKE $1 OR nickname ILIKE $1)
          AND ($2::user_role IS NULL OR role = $2)
        "#,
    )
    .bind(pattern.as_deref())
    .bind(role)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT
            id, webauthn_user_id, username::text AS username, email::text AS email,
            email_verified, email_verified_at, password_hash,
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
        FROM users
        WHERE ($1::text IS NULL OR username::text ILIKE $1 OR email::text ILIKE $1 OR nickname ILIKE $1)
          AND ($2::user_role IS NULL OR role = $2)
        ORDER BY id DESC
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(pattern.as_deref())
    .bind(role)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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
            nickname, school, role, is_active, must_change_password, rating, max_rating, rated_contest_count, points_balance, lifetime_points, comment_muted_until, comment_mute_reason, bio, created_at, last_login_at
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
        WHERE user_id = $1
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
