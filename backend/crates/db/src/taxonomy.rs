use crate::models::{ProblemBankBrief, ProblemBankRow, TagBrief, TagRow};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;

pub struct CreateProblemBankInput<'a> {
    pub slug: &'a str,
    pub name: &'a str,
    pub description: &'a str,
    pub sort_order: i32,
    pub is_visible: bool,
}

pub struct UpdateProblemBankInput<'a> {
    pub slug: Option<&'a str>,
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub sort_order: Option<i32>,
    pub is_visible: Option<bool>,
}

pub struct CreateTagInput<'a> {
    pub slug: &'a str,
    pub name: &'a str,
    pub group_name: &'a str,
    pub color: &'a str,
    pub sort_order: i32,
}

pub struct UpdateTagInput<'a> {
    pub slug: Option<&'a str>,
    pub name: Option<&'a str>,
    pub group_name: Option<&'a str>,
    pub color: Option<&'a str>,
    pub sort_order: Option<i32>,
}

pub async fn list_problem_banks(
    pool: &PgPool,
    include_hidden_banks: bool,
    include_hidden_problems: bool,
) -> Result<Vec<ProblemBankRow>, sqlx::Error> {
    sqlx::query_as::<_, ProblemBankRow>(
        r#"
        SELECT
            pb.id,
            pb.slug,
            pb.name,
            pb.description,
            pb.sort_order,
            pb.is_visible,
            COUNT(p.id) FILTER (WHERE $2 OR p.is_visible = true)::bigint AS problem_count,
            pb.created_at
        FROM problem_banks pb
        LEFT JOIN problems p ON p.bank_id = pb.id
        WHERE ($1 OR pb.is_visible = true)
        GROUP BY pb.id
        ORDER BY pb.sort_order ASC, pb.id ASC
        "#,
    )
    .bind(include_hidden_banks)
    .bind(include_hidden_problems)
    .fetch_all(pool)
    .await
}

pub async fn get_default_bank_id(pool: &PgPool) -> Result<Option<i64>, sqlx::Error> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT id FROM problem_banks WHERE slug = 'main' ORDER BY id ASC LIMIT 1")
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(id,)| id))
}

pub async fn bank_exists(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM problem_banks WHERE id = $1)")
            .bind(id)
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

pub async fn create_problem_bank(
    pool: &PgPool,
    input: CreateProblemBankInput<'_>,
) -> Result<ProblemBankRow, sqlx::Error> {
    sqlx::query_as::<_, ProblemBankRow>(
        r#"
        INSERT INTO problem_banks (slug, name, description, sort_order, is_visible)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, slug, name, description, sort_order, is_visible, 0::bigint AS problem_count, created_at
        "#,
    )
    .bind(input.slug)
    .bind(input.name)
    .bind(input.description)
    .bind(input.sort_order)
    .bind(input.is_visible)
    .fetch_one(pool)
    .await
}

pub async fn update_problem_bank(
    pool: &PgPool,
    id: i64,
    input: UpdateProblemBankInput<'_>,
) -> Result<Option<ProblemBankRow>, sqlx::Error> {
    let existing: Option<ProblemBankRow> = sqlx::query_as(
        r#"
        SELECT
            pb.id, pb.slug, pb.name, pb.description, pb.sort_order, pb.is_visible,
            COUNT(p.id)::bigint AS problem_count, pb.created_at
        FROM problem_banks pb
        LEFT JOIN problems p ON p.bank_id = pb.id
        WHERE pb.id = $1
        GROUP BY pb.id
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let Some(existing) = existing else {
        return Ok(None);
    };

    sqlx::query_as::<_, ProblemBankRow>(
        r#"
        UPDATE problem_banks
        SET
            slug = $2,
            name = $3,
            description = $4,
            sort_order = $5,
            is_visible = $6
        WHERE id = $1
        RETURNING id, slug, name, description, sort_order, is_visible,
            (SELECT COUNT(*)::bigint FROM problems p WHERE p.bank_id = problem_banks.id) AS problem_count,
            created_at
        "#,
    )
    .bind(id)
    .bind(input.slug.unwrap_or(&existing.slug))
    .bind(input.name.unwrap_or(&existing.name))
    .bind(input.description.unwrap_or(&existing.description))
    .bind(input.sort_order.unwrap_or(existing.sort_order))
    .bind(input.is_visible.unwrap_or(existing.is_visible))
    .fetch_optional(pool)
    .await
}

pub async fn delete_problem_bank(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let fallback: Option<(i64,)> =
        sqlx::query_as("SELECT id FROM problem_banks WHERE slug = 'main' AND id <> $1 LIMIT 1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;

    if let Some((fallback_id,)) = fallback {
        sqlx::query("UPDATE problems SET bank_id = $2 WHERE bank_id = $1")
            .bind(id)
            .bind(fallback_id)
            .execute(&mut *tx)
            .await?;
    }

    let res = sqlx::query("DELETE FROM problem_banks WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_tags(
    pool: &PgPool,
    bank_slug: Option<&str>,
    include_hidden_problems: bool,
) -> Result<Vec<TagRow>, sqlx::Error> {
    sqlx::query_as::<_, TagRow>(
        r#"
        SELECT
            t.id,
            t.slug,
            t.name,
            t.group_name,
            t.color,
            t.sort_order,
            COUNT(p.id) FILTER (
                WHERE p.id IS NOT NULL
                  AND ($2 OR p.is_visible = true)
                  AND ($1::text IS NULL OR pb.slug = $1)
            )::bigint AS problem_count,
            t.created_at
        FROM tags t
        LEFT JOIN problem_tags pt ON pt.tag_id = t.id
        LEFT JOIN problems p ON p.id = pt.problem_id
        LEFT JOIN problem_banks pb ON pb.id = p.bank_id
        GROUP BY t.id
        ORDER BY t.sort_order ASC, t.id ASC
        "#,
    )
    .bind(bank_slug)
    .bind(include_hidden_problems)
    .fetch_all(pool)
    .await
}

pub async fn create_tag(pool: &PgPool, input: CreateTagInput<'_>) -> Result<TagRow, sqlx::Error> {
    sqlx::query_as::<_, TagRow>(
        r#"
        INSERT INTO tags (slug, name, group_name, color, sort_order)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, slug, name, group_name, color, sort_order, 0::bigint AS problem_count, created_at
        "#,
    )
    .bind(input.slug)
    .bind(input.name)
    .bind(input.group_name)
    .bind(input.color)
    .bind(input.sort_order)
    .fetch_one(pool)
    .await
}

pub async fn update_tag(
    pool: &PgPool,
    id: i64,
    input: UpdateTagInput<'_>,
) -> Result<Option<TagRow>, sqlx::Error> {
    let existing: Option<(i64, String, String, String, String, i32)> = sqlx::query_as(
        "SELECT id, slug, name, group_name, color, sort_order FROM tags WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let Some((_, slug, name, group_name, color, sort_order)) = existing else {
        return Ok(None);
    };

    sqlx::query_as::<_, TagRow>(
        r#"
        UPDATE tags
        SET slug = $2, name = $3, group_name = $4, color = $5, sort_order = $6
        WHERE id = $1
        RETURNING id, slug, name, group_name, color, sort_order,
            (SELECT COUNT(*)::bigint FROM problem_tags pt WHERE pt.tag_id = tags.id) AS problem_count,
            created_at
        "#,
    )
    .bind(id)
    .bind(input.slug.unwrap_or(&slug))
    .bind(input.name.unwrap_or(&name))
    .bind(input.group_name.unwrap_or(&group_name))
    .bind(input.color.unwrap_or(&color))
    .bind(input.sort_order.unwrap_or(sort_order))
    .fetch_optional(pool)
    .await
}

pub async fn delete_tag(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM tags WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn count_existing_tags(pool: &PgPool, tag_ids: &[i64]) -> Result<i64, sqlx::Error> {
    if tag_ids.is_empty() {
        return Ok(0);
    }
    let (cnt,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tags WHERE id = ANY($1)")
        .bind(tag_ids)
        .fetch_one(pool)
        .await?;
    Ok(cnt)
}

pub async fn replace_problem_tags_tx(
    tx: &mut Transaction<'_, Postgres>,
    problem_id: i64,
    tag_ids: &[i64],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM problem_tags WHERE problem_id = $1")
        .bind(problem_id)
        .execute(&mut **tx)
        .await?;

    if !tag_ids.is_empty() {
        sqlx::query(
            r#"
            INSERT INTO problem_tags (problem_id, tag_id)
            SELECT $1, unnest($2::bigint[])
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(problem_id)
        .bind(tag_ids)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

pub async fn load_banks_map(
    pool: &PgPool,
    bank_ids: &[i64],
) -> Result<HashMap<i64, ProblemBankBrief>, sqlx::Error> {
    if bank_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query_as::<_, ProblemBankBrief>(
        "SELECT id, slug, name FROM problem_banks WHERE id = ANY($1)",
    )
    .bind(bank_ids)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|b| (b.id, b)).collect())
}

#[derive(sqlx::FromRow)]
struct ProblemTagJoinRow {
    problem_id: i64,
    id: i64,
    slug: String,
    name: String,
    group_name: String,
    color: String,
}

pub async fn load_tags_for_problems(
    pool: &PgPool,
    problem_ids: &[i64],
) -> Result<HashMap<i64, Vec<TagBrief>>, sqlx::Error> {
    if problem_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query_as::<_, ProblemTagJoinRow>(
        r#"
        SELECT pt.problem_id, t.id, t.slug, t.name, t.group_name, t.color
        FROM problem_tags pt
        JOIN tags t ON t.id = pt.tag_id
        WHERE pt.problem_id = ANY($1)
        ORDER BY t.sort_order ASC, t.id ASC
        "#,
    )
    .bind(problem_ids)
    .fetch_all(pool)
    .await?;

    let mut map: HashMap<i64, Vec<TagBrief>> = HashMap::new();
    for r in rows {
        map.entry(r.problem_id).or_default().push(TagBrief {
            id: r.id,
            slug: r.slug,
            name: r.name,
            group_name: r.group_name,
            color: r.color,
        });
    }
    Ok(map)
}

pub async fn is_problem_favorited(
    pool: &PgPool,
    user_id: i64,
    problem_id: i64,
) -> Result<bool, sqlx::Error> {
    let (fav,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM problem_list_items pli
            JOIN problem_lists pl ON pl.id = pli.list_id
            WHERE pl.owner_id = $1
              AND pl.is_default_favorite = true
              AND pli.problem_id = $2
        )
        "#,
    )
    .bind(user_id)
    .bind(problem_id)
    .fetch_one(pool)
    .await?;
    Ok(fav)
}
