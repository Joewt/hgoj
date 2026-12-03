use crate::models::{ProblemBankBrief, TagBrief};
use crate::taxonomy::{load_banks_map, load_tags_for_problems};
use chrono::{DateTime, Utc};
use hgoj_domain::{ProblemListKind, ProblemListVisibility};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProblemListSummaryRow {
    pub id: i64,
    pub slug: Option<String>,
    pub title: String,
    pub description: String,
    pub kind: ProblemListKind,
    pub visibility: ProblemListVisibility,
    pub owner_id: Option<i64>,
    pub owner_username: Option<String>,
    pub owner_nickname: Option<String>,
    pub is_default_favorite: bool,
    pub is_featured: bool,
    pub cover_theme: String,
    pub sort_order: i32,
    pub problem_count: i64,
    pub solved_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProblemListItemRow {
    pub problem_id: i64,
    pub ordinal: i32,
    pub section_title: Option<String>,
    pub note: Option<String>,
    pub added_at: DateTime<Utc>,
    pub title: String,
    pub difficulty: i16,
    pub bank_id: Option<i64>,
    #[sqlx(skip)]
    pub bank: Option<ProblemBankBrief>,
    #[sqlx(skip)]
    pub tags: Vec<TagBrief>,
    pub is_special_judge: bool,
    pub is_visible: bool,
    pub accepted_count: i32,
    pub submission_count: i32,
    pub user_status: String,
    pub is_favorited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProblemListDetail {
    pub list: ProblemListSummaryRow,
    pub items: Vec<ProblemListItemRow>,
}

pub struct CreateProblemListInput<'a> {
    pub slug: Option<&'a str>,
    pub title: &'a str,
    pub description: &'a str,
    pub kind: ProblemListKind,
    pub visibility: ProblemListVisibility,
    pub owner_id: Option<i64>,
    pub is_featured: bool,
    pub cover_theme: &'a str,
    pub sort_order: i32,
}

pub struct UpdateProblemListInput<'a> {
    pub slug: Option<Option<&'a str>>,
    pub title: Option<&'a str>,
    pub description: Option<&'a str>,
    pub visibility: Option<ProblemListVisibility>,
    pub is_featured: Option<bool>,
    pub cover_theme: Option<&'a str>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct ProblemListItemUpsert {
    pub problem_id: i64,
    pub ordinal: Option<i32>,
    pub section_title: Option<String>,
    pub note: Option<String>,
}

pub async fn list_problem_lists(
    pool: &PgPool,
    kind: Option<ProblemListKind>,
    featured_only: bool,
    mine_only: bool,
    viewer_user_id: Option<i64>,
    viewer_is_admin: bool,
) -> Result<Vec<ProblemListSummaryRow>, sqlx::Error> {
    sqlx::query_as::<_, ProblemListSummaryRow>(
        r#"
        SELECT
            pl.id,
            pl.slug,
            pl.title,
            pl.description,
            pl.kind,
            pl.visibility,
            pl.owner_id,
            u.username::text AS owner_username,
            u.nickname AS owner_nickname,
            pl.is_default_favorite,
            pl.is_featured,
            pl.cover_theme,
            pl.sort_order,
            COUNT(p.id) FILTER (WHERE p.id IS NOT NULL AND ($5 OR p.is_visible = true))::bigint AS problem_count,
            COUNT(p.id) FILTER (
                WHERE p.id IS NOT NULL
                  AND ($5 OR p.is_visible = true)
                  AND ups.status = 'solved'
            )::bigint AS solved_count,
            pl.created_at,
            pl.updated_at
        FROM problem_lists pl
        LEFT JOIN users u ON u.id = pl.owner_id
        LEFT JOIN problem_list_items pli ON pli.list_id = pl.id
        LEFT JOIN problems p ON p.id = pli.problem_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $4
        WHERE ($1::problem_list_kind IS NULL OR pl.kind = $1)
          AND (NOT $2 OR pl.is_featured = true)
          AND (
              CASE
                  WHEN $3 THEN ($4::bigint IS NOT NULL AND pl.owner_id = $4)
                  WHEN $5 THEN (
                      pl.visibility = 'public'
                      OR pl.kind IN ('official', 'course')
                      OR ($4::bigint IS NOT NULL AND pl.owner_id = $4)
                  )
                  ELSE (
                      pl.visibility = 'public'
                      OR ($4::bigint IS NOT NULL AND pl.owner_id = $4)
                  )
              END
          )
        GROUP BY pl.id, u.username, u.nickname
        ORDER BY
            pl.is_default_favorite DESC,
            pl.is_featured DESC,
            pl.sort_order ASC,
            pl.id ASC
        "#,
    )
    .bind(kind)
    .bind(featured_only)
    .bind(mine_only)
    .bind(viewer_user_id)
    .bind(viewer_is_admin)
    .fetch_all(pool)
    .await
}

pub async fn get_problem_list_summary(
    pool: &PgPool,
    list_id: i64,
    viewer_user_id: Option<i64>,
    include_hidden_problems: bool,
) -> Result<Option<ProblemListSummaryRow>, sqlx::Error> {
    sqlx::query_as::<_, ProblemListSummaryRow>(
        r#"
        SELECT
            pl.id,
            pl.slug,
            pl.title,
            pl.description,
            pl.kind,
            pl.visibility,
            pl.owner_id,
            u.username::text AS owner_username,
            u.nickname AS owner_nickname,
            pl.is_default_favorite,
            pl.is_featured,
            pl.cover_theme,
            pl.sort_order,
            COUNT(p.id) FILTER (WHERE p.id IS NOT NULL AND ($3 OR p.is_visible = true))::bigint AS problem_count,
            COUNT(p.id) FILTER (
                WHERE p.id IS NOT NULL
                  AND ($3 OR p.is_visible = true)
                  AND ups.status = 'solved'
            )::bigint AS solved_count,
            pl.created_at,
            pl.updated_at
        FROM problem_lists pl
        LEFT JOIN users u ON u.id = pl.owner_id
        LEFT JOIN problem_list_items pli ON pli.list_id = pl.id
        LEFT JOIN problems p ON p.id = pli.problem_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $2
        WHERE pl.id = $1
        GROUP BY pl.id, u.username, u.nickname
        "#,
    )
    .bind(list_id)
    .bind(viewer_user_id)
    .bind(include_hidden_problems)
    .fetch_optional(pool)
    .await
}

pub async fn get_problem_list_detail(
    pool: &PgPool,
    list_id: i64,
    viewer_user_id: Option<i64>,
    include_hidden_problems: bool,
) -> Result<Option<ProblemListDetail>, sqlx::Error> {
    let Some(list) =
        get_problem_list_summary(pool, list_id, viewer_user_id, include_hidden_problems).await?
    else {
        return Ok(None);
    };

    let mut items = sqlx::query_as::<_, ProblemListItemRow>(
        r#"
        SELECT
            pli.problem_id,
            pli.ordinal,
            pli.section_title,
            pli.note,
            pli.added_at,
            p.title,
            p.difficulty,
            p.bank_id,
            p.is_special_judge,
            p.is_visible,
            p.accepted_count,
            p.submission_count,
            CASE
                WHEN $2::bigint IS NULL THEN 'none'
                WHEN ups.status = 'solved' THEN 'solved'
                WHEN ups.status = 'attempted' THEN 'attempted'
                ELSE 'none'
            END AS user_status,
            CASE
                WHEN $2::bigint IS NULL THEN false
                ELSE EXISTS (
                    SELECT 1
                    FROM problem_list_items fpli
                    JOIN problem_lists fpl ON fpl.id = fpli.list_id
                    WHERE fpl.owner_id = $2
                      AND fpl.is_default_favorite = true
                      AND fpli.problem_id = p.id
                )
            END AS is_favorited
        FROM problem_list_items pli
        JOIN problems p ON p.id = pli.problem_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $2
        WHERE pli.list_id = $1
          AND ($3 OR p.is_visible = true)
        ORDER BY pli.ordinal ASC, pli.added_at ASC, pli.problem_id ASC
        "#,
    )
    .bind(list_id)
    .bind(viewer_user_id)
    .bind(include_hidden_problems)
    .fetch_all(pool)
    .await?;

    let pids: Vec<i64> = items.iter().map(|i| i.problem_id).collect();
    let mut bank_ids: Vec<i64> = items.iter().filter_map(|i| i.bank_id).collect();
    bank_ids.sort_unstable();
    bank_ids.dedup();

    let banks = load_banks_map(pool, &bank_ids).await?;
    let mut tags_map = load_tags_for_problems(pool, &pids).await?;

    for item in &mut items {
        if let Some(bid) = item.bank_id {
            item.bank = banks.get(&bid).cloned();
        }
        item.tags = tags_map.remove(&item.problem_id).unwrap_or_default();
    }

    Ok(Some(ProblemListDetail { list, items }))
}

pub async fn count_user_personal_lists(pool: &PgPool, user_id: i64) -> Result<i64, sqlx::Error> {
    let (cnt,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM problem_lists WHERE owner_id = $1 AND kind = 'personal'",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(cnt)
}

/// Count all lists created by a user, excluding the system favorite folder.
pub async fn count_user_created_lists(pool: &PgPool, user_id: i64) -> Result<i64, sqlx::Error> {
    let (cnt,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM problem_lists WHERE owner_id = $1 AND NOT is_default_favorite",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(cnt)
}

/// Paginated list of a user's created lists for the admin user detail page.
/// Includes private lists and hidden problems (caller is an admin).
pub async fn list_admin_problem_lists_by_owner(
    pool: &PgPool,
    owner_id: i64,
    page: i64,
    page_size: i64,
) -> Result<(Vec<ProblemListSummaryRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;

    let (total,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM problem_lists WHERE owner_id = $1 AND NOT is_default_favorite",
    )
    .bind(owner_id)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, ProblemListSummaryRow>(
        r#"
        SELECT
            pl.id,
            pl.slug,
            pl.title,
            pl.description,
            pl.kind,
            pl.visibility,
            pl.owner_id,
            u.username::text AS owner_username,
            u.nickname AS owner_nickname,
            pl.is_default_favorite,
            pl.is_featured,
            pl.cover_theme,
            pl.sort_order,
            COUNT(p.id) FILTER (WHERE p.id IS NOT NULL)::bigint AS problem_count,
            COUNT(p.id) FILTER (WHERE p.id IS NOT NULL AND ups.status = 'solved')::bigint AS solved_count,
            pl.created_at,
            pl.updated_at
        FROM problem_lists pl
        LEFT JOIN users u ON u.id = pl.owner_id
        LEFT JOIN problem_list_items pli ON pli.list_id = pl.id
        LEFT JOIN problems p ON p.id = pli.problem_id
        LEFT JOIN user_problem_status ups ON ups.problem_id = p.id AND ups.user_id = $1
        WHERE pl.owner_id = $1 AND NOT pl.is_default_favorite
        GROUP BY pl.id, u.username, u.nickname
        ORDER BY pl.updated_at DESC, pl.id DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(owner_id)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}
pub async fn count_list_items(pool: &PgPool, list_id: i64) -> Result<i64, sqlx::Error> {
    let (cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM problem_list_items WHERE list_id = $1")
            .bind(list_id)
            .fetch_one(pool)
            .await?;
    Ok(cnt)
}

pub async fn create_problem_list(
    pool: &PgPool,
    input: CreateProblemListInput<'_>,
) -> Result<i64, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO problem_lists (
            slug, title, description, kind, visibility, owner_id,
            is_featured, cover_theme, sort_order
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id
        "#,
    )
    .bind(input.slug)
    .bind(input.title)
    .bind(input.description)
    .bind(input.kind)
    .bind(input.visibility)
    .bind(input.owner_id)
    .bind(input.is_featured)
    .bind(input.cover_theme)
    .bind(input.sort_order)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

type ExistingProblemListRow = (
    Option<String>,
    String,
    String,
    ProblemListVisibility,
    bool,
    String,
    i32,
);

pub async fn update_problem_list(
    pool: &PgPool,
    id: i64,
    input: UpdateProblemListInput<'_>,
) -> Result<bool, sqlx::Error> {
    let existing: Option<ExistingProblemListRow> = sqlx::query_as(
        r#"
            SELECT slug, title, description, visibility, is_featured, cover_theme, sort_order
            FROM problem_lists WHERE id = $1
            "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let Some((slug, title, description, visibility, is_featured, cover_theme, sort_order)) =
        existing
    else {
        return Ok(false);
    };

    let new_slug = match input.slug {
        Some(v) => v.map(str::to_string),
        None => slug,
    };

    let res = sqlx::query(
        r#"
        UPDATE problem_lists
        SET
            slug = $2,
            title = $3,
            description = $4,
            visibility = $5,
            is_featured = $6,
            cover_theme = $7,
            sort_order = $8,
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(new_slug)
    .bind(input.title.unwrap_or(&title))
    .bind(input.description.unwrap_or(&description))
    .bind(input.visibility.unwrap_or(visibility))
    .bind(input.is_featured.unwrap_or(is_featured))
    .bind(input.cover_theme.unwrap_or(&cover_theme))
    .bind(input.sort_order.unwrap_or(sort_order))
    .execute(pool)
    .await?;

    Ok(res.rows_affected() > 0)
}

pub async fn delete_problem_list(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM problem_lists WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn add_items_to_list(
    pool: &PgPool,
    list_id: i64,
    items: &[ProblemListItemUpsert],
) -> Result<u64, sqlx::Error> {
    if items.is_empty() {
        return Ok(0);
    }
    let mut tx = pool.begin().await?;
    let (mut next_ord,): (i32,) = sqlx::query_as(
        "SELECT COALESCE(MAX(ordinal), 0) FROM problem_list_items WHERE list_id = $1",
    )
    .bind(list_id)
    .fetch_one(&mut *tx)
    .await?;

    let mut inserted = 0u64;
    for item in items {
        let ord = match item.ordinal {
            Some(o) => o,
            None => {
                next_ord += 10;
                next_ord
            }
        };
        let res = sqlx::query(
            r#"
            INSERT INTO problem_list_items (list_id, problem_id, ordinal, section_title, note)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (list_id, problem_id) DO UPDATE
            SET
                section_title = COALESCE(EXCLUDED.section_title, problem_list_items.section_title),
                note = COALESCE(EXCLUDED.note, problem_list_items.note)
            "#,
        )
        .bind(list_id)
        .bind(item.problem_id)
        .bind(ord)
        .bind(item.section_title.as_deref())
        .bind(item.note.as_deref())
        .execute(&mut *tx)
        .await?;
        inserted += res.rows_affected();
    }

    sqlx::query("UPDATE problem_lists SET updated_at = now() WHERE id = $1")
        .bind(list_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(inserted)
}

pub async fn remove_item_from_list(
    pool: &PgPool,
    list_id: i64,
    problem_id: i64,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let res = sqlx::query("DELETE FROM problem_list_items WHERE list_id = $1 AND problem_id = $2")
        .bind(list_id)
        .bind(problem_id)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() > 0 {
        sqlx::query("UPDATE problem_lists SET updated_at = now() WHERE id = $1")
            .bind(list_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(res.rows_affected() > 0)
}

pub async fn reorder_list_items(
    pool: &PgPool,
    list_id: i64,
    items: &[ProblemListItemUpsert],
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    for (idx, item) in items.iter().enumerate() {
        let ord = item.ordinal.unwrap_or(((idx + 1) * 10) as i32);
        sqlx::query(
            r#"
            UPDATE problem_list_items
            SET ordinal = $3, section_title = $4, note = $5
            WHERE list_id = $1 AND problem_id = $2
            "#,
        )
        .bind(list_id)
        .bind(item.problem_id)
        .bind(ord)
        .bind(item.section_title.as_deref())
        .bind(item.note.as_deref())
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE problem_lists SET updated_at = now() WHERE id = $1")
        .bind(list_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn get_or_create_default_favorite_list(
    pool: &PgPool,
    user_id: i64,
) -> Result<i64, sqlx::Error> {
    if let Some((id,)) = sqlx::query_as::<_, (i64,)>(
        "SELECT id FROM problem_lists WHERE owner_id = $1 AND is_default_favorite = true LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    {
        return Ok(id);
    }

    let created: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO problem_lists (
            title, description, kind, visibility, owner_id,
            is_default_favorite, is_featured, cover_theme, sort_order
        )
        VALUES ('我的收藏', '默认题目收藏夹', 'personal', 'private', $1, true, false, 'amber', 0)
        ON CONFLICT (owner_id) WHERE is_default_favorite = true DO NOTHING
        RETURNING id
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    if let Some((id,)) = created {
        return Ok(id);
    }

    let (id,): (i64,) = sqlx::query_as(
        "SELECT id FROM problem_lists WHERE owner_id = $1 AND is_default_favorite = true LIMIT 1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn set_problem_favorite(
    pool: &PgPool,
    user_id: i64,
    problem_id: i64,
    favorited: bool,
) -> Result<(bool, i64), sqlx::Error> {
    let list_id = get_or_create_default_favorite_list(pool, user_id).await?;
    if favorited {
        let (max_ord,): (i32,) = sqlx::query_as(
            "SELECT COALESCE(MAX(ordinal), 0) FROM problem_list_items WHERE list_id = $1",
        )
        .bind(list_id)
        .fetch_one(pool)
        .await?;
        sqlx::query(
            r#"
            INSERT INTO problem_list_items (list_id, problem_id, ordinal)
            VALUES ($1, $2, $3)
            ON CONFLICT (list_id, problem_id) DO NOTHING
            "#,
        )
        .bind(list_id)
        .bind(problem_id)
        .bind(max_ord + 10)
        .execute(pool)
        .await?;
        sqlx::query("UPDATE problem_lists SET updated_at = now() WHERE id = $1")
            .bind(list_id)
            .execute(pool)
            .await?;
        Ok((true, list_id))
    } else {
        remove_item_from_list(pool, list_id, problem_id).await?;
        Ok((false, list_id))
    }
}

pub async fn list_owner_list_ids_containing_problem(
    pool: &PgPool,
    user_id: i64,
    problem_id: i64,
) -> Result<Vec<i64>, sqlx::Error> {
    let rows: Vec<(i64,)> = sqlx::query_as(
        r#"
        SELECT pli.list_id
        FROM problem_list_items pli
        JOIN problem_lists pl ON pl.id = pli.list_id
        WHERE pl.owner_id = $1 AND pli.problem_id = $2
        ORDER BY pli.list_id ASC
        "#,
    )
    .bind(user_id)
    .bind(problem_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}
