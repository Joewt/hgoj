use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ClassRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub owner_id: i64,
    pub owner_nickname: String,
    pub invite_code: String,
    pub is_archived: bool,
    pub member_count: i64,
    pub homework_count: i64,
    pub my_role: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ClassMemberRow {
    pub class_id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub student_no: Option<String>,
    pub real_name: Option<String>,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ClassCoTeacherRow {
    pub class_id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ClassInviteLinkRow {
    pub id: i64,
    pub class_id: i64,
    pub token: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub max_uses: Option<i32>,
    pub used_count: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct HomeworkRow {
    pub id: i64,
    pub class_id: i64,
    pub title: String,
    pub description_md: String,
    pub start_at: DateTime<Utc>,
    pub due_at: DateTime<Utc>,
    pub allow_late: bool,
    pub created_by: Option<i64>,
    pub problem_count: i64,
    pub total_points: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct HomeworkProblemRow {
    pub homework_id: i64,
    pub problem_id: i64,
    pub title: String,
    pub difficulty: i16,
    pub is_visible: bool,
    pub ordinal: i32,
    pub points: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct HomeworkExtensionRow {
    pub homework_id: i64,
    pub user_id: i64,
    pub extended_due_at: DateTime<Utc>,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

fn role_case(admin: bool) -> &'static str {
    if admin {
        "'admin'"
    } else {
        "CASE
            WHEN c.owner_id = $1 THEN 'owner'
            WHEN EXISTS (SELECT 1 FROM class_co_teachers ct WHERE ct.class_id = c.id AND ct.user_id = $1) THEN 'co_teacher'
            WHEN EXISTS (SELECT 1 FROM class_members cm WHERE cm.class_id = c.id AND cm.user_id = $1) THEN 'member'
            ELSE 'none'
        END"
    }
}

/// `$1` = viewer user id, `$2` = include all (admin).
fn class_select_sql(admin: bool) -> String {
    let invite_expr = if admin {
        "c.invite_code"
    } else {
        "CASE WHEN c.owner_id = $1 OR EXISTS (SELECT 1 FROM class_co_teachers ct WHERE ct.class_id = c.id AND ct.user_id = $1) THEN c.invite_code ELSE '' END"
    };
    format!(
        r#"
        SELECT
            c.id, c.slug::text AS slug, c.name, c.description, c.owner_id,
            owner.nickname AS owner_nickname,
            {invite} AS invite_code, c.is_archived,
            (SELECT COUNT(*) FROM class_members cm WHERE cm.class_id = c.id)::bigint AS member_count,
            (SELECT COUNT(*) FROM class_homeworks h WHERE h.class_id = c.id)::bigint AS homework_count,
            {role} AS my_role,
            c.created_at, c.updated_at
        FROM class_groups c
        JOIN users owner ON owner.id = c.owner_id
        "#,
        invite = invite_expr,
        role = role_case(admin)
    )
}

pub async fn list_classes(
    pool: &PgPool,
    viewer_id: i64,
    is_admin: bool,
) -> Result<Vec<ClassRow>, sqlx::Error> {
    if is_admin {
        let mut sql = class_select_sql(true);
        sql.push_str(" ORDER BY c.updated_at DESC");
        return sqlx::query_as::<_, ClassRow>(sqlx::AssertSqlSafe(sql))
            .fetch_all(pool)
            .await;
    }
    let mut sql = class_select_sql(false);
    sql.push_str(
        " WHERE c.owner_id = $1
            OR EXISTS (SELECT 1 FROM class_co_teachers ct WHERE ct.class_id = c.id AND ct.user_id = $1)
            OR EXISTS (SELECT 1 FROM class_members cm WHERE cm.class_id = c.id AND cm.user_id = $1)
          ORDER BY c.updated_at DESC",
    );
    sqlx::query_as::<_, ClassRow>(sqlx::AssertSqlSafe(sql))
        .bind(viewer_id)
        .fetch_all(pool)
        .await
}

pub async fn get_class(
    pool: &PgPool,
    id: i64,
    viewer_id: i64,
    is_admin: bool,
) -> Result<Option<ClassRow>, sqlx::Error> {
    if is_admin {
        let mut sql = class_select_sql(true);
        sql.push_str(" WHERE c.id = $1");
        return sqlx::query_as::<_, ClassRow>(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(pool)
            .await;
    }
    let mut sql = class_select_sql(false);
    sql.push_str(" WHERE c.id = $2");
    sqlx::query_as::<_, ClassRow>(sqlx::AssertSqlSafe(sql))
        .bind(viewer_id)
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn class_manageable(
    pool: &PgPool,
    class_id: i64,
    user_id: i64,
    is_admin: bool,
) -> Result<bool, sqlx::Error> {
    if is_admin {
        return Ok(true);
    }
    let (ok,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM class_groups c WHERE c.id = $1 AND c.owner_id = $2
        ) OR EXISTS (
            SELECT 1 FROM class_co_teachers ct WHERE ct.class_id = $1 AND ct.user_id = $2
        )
        "#,
    )
    .bind(class_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(ok)
}

pub async fn class_member(pool: &PgPool, class_id: i64, user_id: i64) -> Result<bool, sqlx::Error> {
    let (ok,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM class_members WHERE class_id = $1 AND user_id = $2)",
    )
    .bind(class_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(ok)
}

fn random_code(len: usize) -> String {
    Uuid::new_v4()
        .simple()
        .to_string()
        .to_uppercase()
        .chars()
        .take(len)
        .collect()
}

pub async fn create_class(
    pool: &PgPool,
    slug: &str,
    name: &str,
    description: &str,
    owner_id: i64,
) -> Result<i64, sqlx::Error> {
    let invite_code = format!("C{}", random_code(9));
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO class_groups (slug, name, description, owner_id, invite_code)
        VALUES ($1::citext, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(slug)
    .bind(name)
    .bind(description)
    .bind(owner_id)
    .bind(&invite_code)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn update_class(
    pool: &PgPool,
    id: i64,
    name: Option<&str>,
    description: Option<&str>,
    is_archived: Option<bool>,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE class_groups
        SET name = COALESCE($2, name),
            description = COALESCE($3, description),
            is_archived = COALESCE($4, is_archived),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(name)
    .bind(description)
    .bind(is_archived)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_class(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM class_groups WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn reset_invite_code(pool: &PgPool, id: i64) -> Result<String, sqlx::Error> {
    let code = format!("C{}", random_code(9));
    sqlx::query("UPDATE class_groups SET invite_code = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(&code)
        .execute(pool)
        .await?;
    Ok(code)
}

pub async fn class_by_invite_code(
    pool: &PgPool,
    code: &str,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT id, slug::text FROM class_groups WHERE invite_code = $1 AND NOT is_archived",
    )
    .bind(code.trim())
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn class_by_invite_token(
    pool: &PgPool,
    token: &str,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    let row: Option<(i64, String)> = sqlx::query_as(
        r#"
        SELECT c.id, c.slug::text
        FROM class_invite_links l
        JOIN class_groups c ON c.id = l.class_id
        WHERE l.token = $1
          AND NOT c.is_archived
          AND (l.expires_at IS NULL OR l.expires_at > now())
          AND (l.max_uses IS NULL OR l.used_count < l.max_uses)
        "#,
    )
    .bind(token.trim())
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn join_class(
    pool: &PgPool,
    class_id: i64,
    user_id: i64,
    student_no: Option<&str>,
    real_name: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO class_members (class_id, user_id, student_no, real_name)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (class_id, user_id) DO UPDATE
        SET student_no = COALESCE(EXCLUDED.student_no, class_members.student_no),
            real_name = COALESCE(EXCLUDED.real_name, class_members.real_name)
        "#,
    )
    .bind(class_id)
    .bind(user_id)
    .bind(student_no.map(str::trim).filter(|s| !s.is_empty()))
    .bind(real_name.map(str::trim).filter(|s| !s.is_empty()))
    .execute(pool)
    .await?;
    Ok(())
}

type InviteLinkLockRow = (i64, i64, Option<DateTime<Utc>>, Option<i32>, i32);

pub async fn join_class_by_token(
    pool: &PgPool,
    token: &str,
    user_id: i64,
    student_no: Option<&str>,
    real_name: Option<&str>,
) -> Result<Option<i64>, sqlx::Error> {
    let trimmed = token.trim();
    let mut tx = pool.begin().await?;
    let link: Option<InviteLinkLockRow> = sqlx::query_as(
        r#"
        SELECT l.id, l.class_id, l.expires_at, l.max_uses, l.used_count
        FROM class_invite_links l
        JOIN class_groups c ON c.id = l.class_id
        WHERE l.token = $1
          AND NOT c.is_archived
        FOR UPDATE OF l
        "#,
    )
    .bind(trimmed)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((link_id, class_id, expires_at, max_uses, used_count)) = link else {
        return Ok(None);
    };
    if let Some(exp) = expires_at {
        if exp <= Utc::now() {
            return Ok(None);
        }
    }

    let already_member: (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM class_members WHERE class_id = $1 AND user_id = $2)",
    )
    .bind(class_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;

    if !already_member.0 {
        if let Some(max) = max_uses {
            if used_count >= max {
                return Ok(None);
            }
        }
        sqlx::query("UPDATE class_invite_links SET used_count = used_count + 1 WHERE id = $1")
            .bind(link_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO class_members (class_id, user_id, student_no, real_name)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (class_id, user_id) DO UPDATE
        SET student_no = COALESCE(EXCLUDED.student_no, class_members.student_no),
            real_name = COALESCE(EXCLUDED.real_name, class_members.real_name)
        "#,
    )
    .bind(class_id)
    .bind(user_id)
    .bind(student_no.map(str::trim).filter(|s| !s.is_empty()))
    .bind(real_name.map(str::trim).filter(|s| !s.is_empty()))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Some(class_id))
}

/// Atomically create a class-owned student account (`must_change_password = true`,
/// `owning_class_id = class_id`) and enroll it into `class_members` inside one transaction.
#[allow(clippy::too_many_arguments)]
pub async fn create_class_student_account(
    pool: &PgPool,
    class_id: i64,
    username: &str,
    email: &str,
    password_hash: &str,
    nickname: &str,
    student_no: &str,
    real_name: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (user_id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO users (
            username, email, email_verified, email_verified_at,
            password_hash, nickname, school, role, must_change_password, owning_class_id
        )
        VALUES ($1, $2, false, NULL, $3, $4, NULL, 'user', true, $5)
        RETURNING id
        "#,
    )
    .bind(username)
    .bind(email)
    .bind(password_hash)
    .bind(nickname)
    .bind(class_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO class_members (class_id, user_id, student_no, real_name)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (class_id, user_id) DO UPDATE
        SET student_no = COALESCE(EXCLUDED.student_no, class_members.student_no),
            real_name = COALESCE(EXCLUDED.real_name, class_members.real_name)
        "#,
    )
    .bind(class_id)
    .bind(user_id)
    .bind(Some(student_no.trim()).filter(|s| !s.is_empty()))
    .bind(real_name.map(str::trim).filter(|s| !s.is_empty()))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(user_id)
}

pub async fn list_members(
    pool: &PgPool,
    class_id: i64,
) -> Result<Vec<ClassMemberRow>, sqlx::Error> {
    sqlx::query_as::<_, ClassMemberRow>(
        r#"
        SELECT cm.class_id, cm.user_id, u.username::text AS username, u.nickname,
               cm.student_no, cm.real_name, cm.joined_at
        FROM class_members cm
        JOIN users u ON u.id = cm.user_id
        WHERE cm.class_id = $1
        ORDER BY COALESCE(cm.student_no, '~'), u.username::text
        "#,
    )
    .bind(class_id)
    .fetch_all(pool)
    .await
}

pub async fn remove_member(
    pool: &PgPool,
    class_id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM class_members WHERE class_id = $1 AND user_id = $2")
        .bind(class_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn update_member_profile(
    pool: &PgPool,
    class_id: i64,
    user_id: i64,
    student_no: Option<&str>,
    real_name: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE class_members
        SET student_no = COALESCE($3, student_no), real_name = COALESCE($4, real_name)
        WHERE class_id = $1 AND user_id = $2
        "#,
    )
    .bind(class_id)
    .bind(user_id)
    .bind(student_no.map(str::trim).filter(|s| !s.is_empty()))
    .bind(real_name.map(str::trim).filter(|s| !s.is_empty()))
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_co_teachers(
    pool: &PgPool,
    class_id: i64,
) -> Result<Vec<ClassCoTeacherRow>, sqlx::Error> {
    sqlx::query_as::<_, ClassCoTeacherRow>(
        r#"
        SELECT ct.class_id, ct.user_id, u.username::text AS username, u.nickname, ct.added_at
        FROM class_co_teachers ct
        JOIN users u ON u.id = ct.user_id
        WHERE ct.class_id = $1
        ORDER BY ct.added_at ASC
        "#,
    )
    .bind(class_id)
    .fetch_all(pool)
    .await
}

pub async fn add_co_teacher(
    pool: &PgPool,
    class_id: i64,
    user_id: i64,
    added_by: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO class_co_teachers (class_id, user_id, added_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(class_id)
    .bind(user_id)
    .bind(added_by)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_co_teacher(
    pool: &PgPool,
    class_id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM class_co_teachers WHERE class_id = $1 AND user_id = $2")
        .bind(class_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_invite_links(
    pool: &PgPool,
    class_id: i64,
) -> Result<Vec<ClassInviteLinkRow>, sqlx::Error> {
    sqlx::query_as::<_, ClassInviteLinkRow>(
        r#"
        SELECT id, class_id, token, expires_at, max_uses, used_count, created_at
        FROM class_invite_links
        WHERE class_id = $1
        ORDER BY id DESC
        "#,
    )
    .bind(class_id)
    .fetch_all(pool)
    .await
}

pub async fn create_invite_link(
    pool: &PgPool,
    class_id: i64,
    expires_at: Option<DateTime<Utc>>,
    max_uses: Option<i32>,
    created_by: i64,
) -> Result<ClassInviteLinkRow, sqlx::Error> {
    let token = Uuid::new_v4().simple().to_string();
    sqlx::query_as::<_, ClassInviteLinkRow>(
        r#"
        INSERT INTO class_invite_links (class_id, token, expires_at, max_uses, created_by)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, class_id, token, expires_at, max_uses, used_count, created_at
        "#,
    )
    .bind(class_id)
    .bind(&token)
    .bind(expires_at)
    .bind(max_uses)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

pub async fn revoke_invite_link(
    pool: &PgPool,
    class_id: i64,
    link_id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM class_invite_links WHERE class_id = $1 AND id = $2")
        .bind(class_id)
        .bind(link_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_homeworks(pool: &PgPool, class_id: i64) -> Result<Vec<HomeworkRow>, sqlx::Error> {
    sqlx::query_as::<_, HomeworkRow>(
        r#"
        SELECT h.id, h.class_id, h.title, h.description_md, h.start_at, h.due_at, h.allow_late,
               h.created_by,
               (SELECT COUNT(*) FROM homework_problems hp WHERE hp.homework_id = h.id)::bigint AS problem_count,
               COALESCE((SELECT SUM(hp.points) FROM homework_problems hp WHERE hp.homework_id = h.id), 0)::bigint AS total_points,
               h.created_at, h.updated_at
        FROM class_homeworks h
        WHERE h.class_id = $1
        ORDER BY h.due_at DESC, h.id DESC
        "#,
    )
    .bind(class_id)
    .fetch_all(pool)
    .await
}

pub async fn get_homework(
    pool: &PgPool,
    homework_id: i64,
) -> Result<Option<HomeworkRow>, sqlx::Error> {
    sqlx::query_as::<_, HomeworkRow>(
        r#"
        SELECT h.id, h.class_id, h.title, h.description_md, h.start_at, h.due_at, h.allow_late,
               h.created_by,
               (SELECT COUNT(*) FROM homework_problems hp WHERE hp.homework_id = h.id)::bigint AS problem_count,
               COALESCE((SELECT SUM(hp.points) FROM homework_problems hp WHERE hp.homework_id = h.id), 0)::bigint AS total_points,
               h.created_at, h.updated_at
        FROM class_homeworks h
        WHERE h.id = $1
        "#,
    )
    .bind(homework_id)
    .fetch_optional(pool)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn create_homework(
    pool: &PgPool,
    class_id: i64,
    title: &str,
    description_md: &str,
    start_at: DateTime<Utc>,
    due_at: DateTime<Utc>,
    allow_late: bool,
    created_by: i64,
) -> Result<i64, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO class_homeworks
            (class_id, title, description_md, start_at, due_at, allow_late, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(class_id)
    .bind(title)
    .bind(description_md)
    .bind(start_at)
    .bind(due_at)
    .bind(allow_late)
    .bind(created_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn update_homework(
    pool: &PgPool,
    homework_id: i64,
    title: Option<&str>,
    description_md: Option<&str>,
    start_at: Option<DateTime<Utc>>,
    due_at: Option<DateTime<Utc>>,
    allow_late: Option<bool>,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE class_homeworks
        SET title = COALESCE($2, title),
            description_md = COALESCE($3, description_md),
            start_at = COALESCE($4, start_at),
            due_at = COALESCE($5, due_at),
            allow_late = COALESCE($6, allow_late),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(homework_id)
    .bind(title)
    .bind(description_md)
    .bind(start_at)
    .bind(due_at)
    .bind(allow_late)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_homework(pool: &PgPool, homework_id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM class_homeworks WHERE id = $1")
        .bind(homework_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_homework_problems(
    pool: &PgPool,
    homework_id: i64,
) -> Result<Vec<HomeworkProblemRow>, sqlx::Error> {
    sqlx::query_as::<_, HomeworkProblemRow>(
        r#"
        SELECT hp.homework_id, hp.problem_id, p.title, p.difficulty, p.is_visible,
               hp.ordinal, hp.points
        FROM homework_problems hp
        JOIN problems p ON p.id = hp.problem_id
        WHERE hp.homework_id = $1
        ORDER BY hp.ordinal ASC, hp.problem_id ASC
        "#,
    )
    .bind(homework_id)
    .fetch_all(pool)
    .await
}

pub struct HomeworkProblemInput {
    pub problem_id: i64,
    pub ordinal: i32,
    pub points: i32,
}

pub async fn set_homework_problems(
    pool: &PgPool,
    homework_id: i64,
    items: &[HomeworkProblemInput],
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM homework_problems WHERE homework_id = $1")
        .bind(homework_id)
        .execute(&mut *tx)
        .await?;
    for item in items {
        sqlx::query(
            "INSERT INTO homework_problems (homework_id, problem_id, ordinal, points) VALUES ($1, $2, $3, $4)",
        )
        .bind(homework_id)
        .bind(item.problem_id)
        .bind(item.ordinal)
        .bind(item.points)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn get_extension(
    pool: &PgPool,
    homework_id: i64,
    user_id: i64,
) -> Result<Option<HomeworkExtensionRow>, sqlx::Error> {
    sqlx::query_as::<_, HomeworkExtensionRow>(
        "SELECT homework_id, user_id, extended_due_at, note, created_at FROM homework_extensions WHERE homework_id = $1 AND user_id = $2",
    )
    .bind(homework_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn set_extension(
    pool: &PgPool,
    homework_id: i64,
    user_id: i64,
    extended_due_at: DateTime<Utc>,
    note: Option<&str>,
    created_by: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO homework_extensions (homework_id, user_id, extended_due_at, note, created_by)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (homework_id, user_id) DO UPDATE
        SET extended_due_at = EXCLUDED.extended_due_at,
            note = EXCLUDED.note,
            created_by = EXCLUDED.created_by,
            created_at = now()
        "#,
    )
    .bind(homework_id)
    .bind(user_id)
    .bind(extended_due_at)
    .bind(note)
    .bind(created_by)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_extension(
    pool: &PgPool,
    homework_id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    let res =
        sqlx::query("DELETE FROM homework_extensions WHERE homework_id = $1 AND user_id = $2")
            .bind(homework_id)
            .bind(user_id)
            .execute(pool)
            .await?;
    Ok(res.rows_affected() > 0)
}

/// Whether the problem is attached to a homework of a class the user belongs to.
pub async fn user_can_read_homework_problem(
    pool: &PgPool,
    user_id: i64,
    problem_id: i64,
) -> Result<bool, sqlx::Error> {
    let (ok,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM homework_problems hp
            JOIN class_homeworks h ON h.id = hp.homework_id
            JOIN class_members cm ON cm.class_id = h.class_id
            WHERE hp.problem_id = $2 AND cm.user_id = $1
        )
        "#,
    )
    .bind(user_id)
    .bind(problem_id)
    .fetch_one(pool)
    .await?;
    Ok(ok)
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HomeworkCell {
    pub problem_id: i64,
    pub points: i32,
    pub score: f64,
    pub solved: bool,
    pub on_time: bool,
    pub first_ac_at: Option<DateTime<Utc>>,
    pub late_ac_at: Option<DateTime<Utc>>,
    pub late: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HomeworkMatrixRow {
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub student_no: Option<String>,
    pub real_name: Option<String>,
    pub extended_due_at: Option<DateTime<Utc>>,
    pub on_time_score: f64,
    pub late_score: f64,
    pub late_count: i32,
    pub cells: Vec<HomeworkCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HomeworkMatrixResponse {
    pub homework: HomeworkRow,
    pub problems: Vec<HomeworkProblemRow>,
    pub members: Vec<HomeworkMatrixRow>,
}

type HomeworkSubmissionRow = (
    i64,
    i64,
    String,
    Option<hgoj_domain::JudgeResult>,
    Option<f64>,
    Option<i32>,
    DateTime<Utc>,
);

/// Build the homework matrix from every submission tagged with `homework_id`.
pub async fn homework_matrix(
    pool: &PgPool,
    homework_id: i64,
) -> Result<Option<HomeworkMatrixResponse>, sqlx::Error> {
    let Some(homework) = get_homework(pool, homework_id).await? else {
        return Ok(None);
    };
    let problems = list_homework_problems(pool, homework_id).await?;
    let members = list_members(pool, homework.class_id).await?;

    let subs: Vec<HomeworkSubmissionRow> = sqlx::query_as(
        r#"
        SELECT user_id, problem_id, status::text, result, score::float8, score_max, queued_at
        FROM submissions
        WHERE homework_id = $1
          AND virtual_round_id IS NULL
        ORDER BY queued_at ASC, id ASC
        "#,
    )
    .bind(homework_id)
    .fetch_all(pool)
    .await?;

    let extensions: Vec<(i64, DateTime<Utc>)> = sqlx::query_as(
        "SELECT user_id, extended_due_at FROM homework_extensions WHERE homework_id = $1",
    )
    .bind(homework_id)
    .fetch_all(pool)
    .await?;
    let ext_map: std::collections::HashMap<i64, DateTime<Utc>> = extensions.into_iter().collect();

    let mut rows = Vec::with_capacity(members.len());
    for member in members {
        let effective_due = ext_map
            .get(&member.user_id)
            .copied()
            .unwrap_or(homework.due_at);
        let mut cells = Vec::with_capacity(problems.len());
        let mut on_time_score = 0.0_f64;
        let mut late_score = 0.0_f64;
        let mut late_count = 0;
        for problem in &problems {
            // Track on-time best and late best separately so a late improvement never
            // wipes out an on-time partial score, and ignore 0-point failed submissions.
            let mut best_on_time: Option<(f64, bool, DateTime<Utc>)> = None;
            let mut best_late: Option<(f64, bool, DateTime<Utc>)> = None;
            for (uid, pid, status, result, score, score_max, queued_at) in &subs {
                if *uid != member.user_id || *pid != problem.problem_id {
                    continue;
                }
                if status != "finished" {
                    continue;
                }
                if queued_at < &homework.start_at {
                    continue;
                }
                let max = score_max.unwrap_or(100).max(1);
                let full = result == &Some(hgoj_domain::JudgeResult::Accepted)
                    || score.unwrap_or(0.0) >= max as f64 - 1e-9;
                let ratio = if full {
                    1.0
                } else {
                    (score.unwrap_or(0.0) / max as f64).clamp(0.0, 1.0)
                };
                if !full && ratio <= 0.0 {
                    continue;
                }
                let slot = if *queued_at <= effective_due {
                    &mut best_on_time
                } else {
                    &mut best_late
                };
                match slot {
                    Some((prev, prev_full, _)) if *prev_full || (!full && *prev >= ratio) => {}
                    _ => *slot = Some((ratio, full, *queued_at)),
                }
            }

            let on_time_pts = best_on_time
                .map(|(r, _, _)| r * problem.points as f64)
                .unwrap_or(0.0);
            let late_total_pts = best_late
                .map(|(r, _, _)| r * problem.points as f64)
                .unwrap_or(0.0);
            let on_time_full = best_on_time.map(|(_, f, _)| f).unwrap_or(false);
            let late_full = best_late.map(|(_, f, _)| f).unwrap_or(false);
            let first_ac_at = best_on_time.map(|(_, _, at)| at);
            let late_ac_at = if late_total_pts > on_time_pts {
                best_late.map(|(_, _, at)| at)
            } else {
                None
            };

            let cell_on_time = on_time_pts > 0.0;
            let cell_late = late_total_pts > on_time_pts;
            let cell_score = on_time_pts.max(late_total_pts);
            let solved = on_time_full || late_full;

            if on_time_pts > 0.0 {
                on_time_score += on_time_pts;
            }
            if late_total_pts > on_time_pts {
                late_score += late_total_pts - on_time_pts;
                late_count += 1;
            }
            cells.push(HomeworkCell {
                problem_id: problem.problem_id,
                points: problem.points,
                score: cell_score,
                solved,
                on_time: cell_on_time,
                first_ac_at,
                late_ac_at,
                late: cell_late,
            });
        }
        rows.push(HomeworkMatrixRow {
            user_id: member.user_id,
            username: member.username,
            nickname: member.nickname,
            student_no: member.student_no,
            real_name: member.real_name,
            extended_due_at: ext_map.get(&member.user_id).copied(),
            on_time_score,
            late_score,
            late_count,
            cells,
        });
    }
    Ok(Some(HomeworkMatrixResponse {
        homework,
        problems,
        members: rows,
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClassExportRow {
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub student_no: Option<String>,
    pub real_name: Option<String>,
    pub on_time_score: f64,
    pub late_count: i32,
    pub late_score: f64,
    pub homeworks: Vec<ClassHomeworkScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClassHomeworkScore {
    pub homework_id: i64,
    pub title: String,
    pub on_time_score: f64,
    pub late_score: f64,
}

type UserHomeworkScoreMap = std::collections::HashMap<i64, (f64, f64, i32)>;

/// Aggregate per-student totals across all homework of a class.
pub async fn class_totals(
    pool: &PgPool,
    class_id: i64,
) -> Result<Vec<ClassExportRow>, sqlx::Error> {
    let members = list_members(pool, class_id).await?;
    let homeworks = list_homeworks(pool, class_id).await?;
    // Precompute each homework matrix once (O(H) queries instead of O(M * H)).
    let mut matrices: Vec<(&HomeworkRow, UserHomeworkScoreMap)> =
        Vec::with_capacity(homeworks.len());
    for hw in &homeworks {
        if let Some(matrix) = homework_matrix(pool, hw.id).await? {
            let map = matrix
                .members
                .into_iter()
                .map(|r| (r.user_id, (r.on_time_score, r.late_score, r.late_count)))
                .collect();
            matrices.push((hw, map));
        }
    }

    let mut result = Vec::with_capacity(members.len());
    for member in members {
        let mut on_time = 0.0;
        let mut late_score = 0.0;
        let mut late_count = 0;
        let mut homework_scores = Vec::with_capacity(matrices.len());
        for (hw, by_user) in &matrices {
            let (hw_on_time, hw_late, hw_late_cnt) = by_user
                .get(&member.user_id)
                .copied()
                .unwrap_or((0.0, 0.0, 0));
            on_time += hw_on_time;
            late_score += hw_late;
            late_count += hw_late_cnt;
            homework_scores.push(ClassHomeworkScore {
                homework_id: hw.id,
                title: hw.title.clone(),
                on_time_score: hw_on_time,
                late_score: hw_late,
            });
        }
        result.push(ClassExportRow {
            user_id: member.user_id,
            username: member.username,
            nickname: member.nickname,
            student_no: member.student_no,
            real_name: member.real_name,
            on_time_score: on_time,
            late_count,
            late_score,
            homeworks: homework_scores,
        });
    }
    Ok(result)
}
