//! v3.19.0 asset storage data access: assets, variants, references, usage and migration jobs.

use crate::search::like_pattern;
use chrono::{DateTime, Utc};
use hgoj_domain::{
    AssetKind, AssetReviewStatus, AssetScope, StorageBackend, DEFAULT_TRASH_RETENTION_DAYS,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

const ASSET_COLUMNS: &str = r#"
    id, public_id, kind, mime, ext, original_name, object_key, storage_backend,
    size_bytes, width, height, sha256, scope_type, scope_id, review_status,
    reviewed_by, reviewed_at, review_note, uploaded_by, created_at, bound_at, deleted_at, deleted_by
"#;

/// Full asset row. `id` is internal-only and must never be serialized to clients.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AssetRow {
    pub id: i64,
    pub public_id: Uuid,
    pub kind: AssetKind,
    pub mime: String,
    pub ext: String,
    pub original_name: String,
    pub object_key: String,
    pub storage_backend: StorageBackend,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub sha256: String,
    pub scope_type: AssetScope,
    pub scope_id: Option<i64>,
    pub review_status: AssetReviewStatus,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub review_note: Option<String>,
    pub uploaded_by: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub bound_at: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub deleted_by: Option<i64>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AssetVariantRow {
    pub asset_id: i64,
    pub variant: String,
    pub mime: String,
    pub object_key: String,
    pub storage_backend: StorageBackend,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub created_at: DateTime<Utc>,
}

pub struct NewAsset<'a> {
    pub kind: AssetKind,
    pub mime: &'a str,
    pub ext: &'a str,
    pub original_name: &'a str,
    pub object_key: &'a str,
    pub storage_backend: StorageBackend,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub sha256: &'a str,
    pub scope_type: AssetScope,
    pub scope_id: Option<i64>,
    pub review_status: AssetReviewStatus,
    pub uploaded_by: Option<i64>,
}

pub struct NewVariant<'a> {
    pub variant: &'a str,
    pub mime: &'a str,
    pub object_key: &'a str,
    pub storage_backend: StorageBackend,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
}

pub async fn insert_asset(pool: &PgPool, input: &NewAsset<'_>) -> Result<AssetRow, sqlx::Error> {
    let sql = format!(
        r#"
        INSERT INTO assets (
            kind, mime, ext, original_name, object_key, storage_backend, size_bytes, width, height,
            sha256, scope_type, scope_id, review_status, uploaded_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        RETURNING {ASSET_COLUMNS}
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(input.kind)
        .bind(input.mime)
        .bind(input.ext)
        .bind(input.original_name)
        .bind(input.object_key)
        .bind(input.storage_backend)
        .bind(input.size_bytes)
        .bind(input.width)
        .bind(input.height)
        .bind(input.sha256)
        .bind(input.scope_type)
        .bind(input.scope_id)
        .bind(input.review_status)
        .bind(input.uploaded_by)
        .fetch_one(pool)
        .await
}

pub async fn insert_variant(
    pool: &PgPool,
    asset_id: i64,
    input: &NewVariant<'_>,
) -> Result<AssetVariantRow, sqlx::Error> {
    sqlx::query_as::<_, AssetVariantRow>(
        r#"
        INSERT INTO asset_variants (
            asset_id, variant, mime, object_key, storage_backend, size_bytes, width, height
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING asset_id, variant, mime, object_key, storage_backend, size_bytes, width, height, created_at
        "#,
    )
    .bind(asset_id)
    .bind(input.variant)
    .bind(input.mime)
    .bind(input.object_key)
    .bind(input.storage_backend)
    .bind(input.size_bytes)
    .bind(input.width)
    .bind(input.height)
    .fetch_one(pool)
    .await
}

pub async fn find_asset_by_public_id(
    pool: &PgPool,
    public_id: Uuid,
) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE public_id = $1");
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(public_id)
        .fetch_optional(pool)
        .await
}

pub async fn find_asset_by_public_id_tx(
    tx: &mut Transaction<'_, Postgres>,
    public_id: Uuid,
) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE public_id = $1 FOR UPDATE");
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(public_id)
        .fetch_optional(&mut **tx)
        .await
}

pub async fn find_asset_by_id(pool: &PgPool, id: i64) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE id = $1");
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn find_assets_by_public_ids(
    pool: &PgPool,
    public_ids: &[Uuid],
) -> Result<Vec<AssetRow>, sqlx::Error> {
    if public_ids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE public_id = ANY($1)");
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(public_ids)
        .fetch_all(pool)
        .await
}

pub async fn list_variants(
    pool: &PgPool,
    asset_id: i64,
) -> Result<Vec<AssetVariantRow>, sqlx::Error> {
    sqlx::query_as::<_, AssetVariantRow>(
        r#"
        SELECT asset_id, variant, mime, object_key, storage_backend, size_bytes, width, height, created_at
        FROM asset_variants
        WHERE asset_id = $1
        "#,
    )
    .bind(asset_id)
    .fetch_all(pool)
    .await
}

pub async fn soft_delete_asset(
    pool: &PgPool,
    public_id: Uuid,
    deleted_by: Option<i64>,
) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        UPDATE assets
        SET deleted_at = now(), deleted_by = $2
        WHERE public_id = $1 AND deleted_at IS NULL
        RETURNING {ASSET_COLUMNS}
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(public_id)
        .bind(deleted_by)
        .fetch_optional(pool)
        .await
}

pub async fn restore_asset(
    pool: &PgPool,
    public_id: Uuid,
) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        UPDATE assets
        SET deleted_at = NULL, deleted_by = NULL
        WHERE public_id = $1 AND deleted_at IS NOT NULL
        RETURNING {ASSET_COLUMNS}
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(public_id)
        .fetch_optional(pool)
        .await
}

pub async fn set_asset_scope(
    pool: &PgPool,
    asset_id: i64,
    scope: AssetScope,
    scope_id: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE assets
        SET scope_type = $2, scope_id = $3, bound_at = CASE WHEN $2 = 'unbound' THEN NULL ELSE now() END
        WHERE id = $1
        "#,
    )
    .bind(asset_id)
    .bind(scope)
    .bind(scope_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Hard-delete an asset row (variants and references cascade). The caller must delete objects
/// from storage first. Returns true when a row was removed.
pub async fn purge_asset_row(pool: &PgPool, asset_id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM assets WHERE id = $1")
        .bind(asset_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn count_references(pool: &PgPool, asset_id: i64) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM asset_references WHERE asset_id = $1")
            .bind(asset_id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

pub async fn delete_references_for_target_tx(
    tx: &mut Transaction<'_, Postgres>,
    ref_type: &str,
    ref_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM asset_references WHERE ref_type = $1 AND ref_id = $2")
        .bind(ref_type)
        .bind(ref_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn insert_reference_tx(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    ref_type: &str,
    ref_id: i64,
    field: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO asset_references (asset_id, ref_type, ref_id, field)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (asset_id, ref_type, ref_id, field) DO NOTHING
        "#,
    )
    .bind(asset_id)
    .bind(ref_type)
    .bind(ref_id)
    .bind(field)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn bind_asset_tx(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    target_scope: AssetScope,
    target_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE assets
        SET scope_type = $2, scope_id = $3, bound_at = now()
        WHERE id = $1 AND scope_type = 'unbound'
        "#,
    )
    .bind(asset_id)
    .bind(target_scope)
    .bind(target_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn assets_for_target(
    pool: &PgPool,
    ref_type: &str,
    ref_id: i64,
) -> Result<Vec<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {}
        FROM assets a
        JOIN asset_references r ON r.asset_id = a.id
        WHERE r.ref_type = $1 AND r.ref_id = $2 AND a.deleted_at IS NULL
        GROUP BY a.id
        ORDER BY a.id
        "#,
        ASSET_COLUMNS
            .split(',')
            .map(|col| format!("a.{}", col.trim()))
            .collect::<Vec<_>>()
            .join(", ")
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(ref_type)
        .bind(ref_id)
        .fetch_all(pool)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize, ToSchema)]
pub struct AssetReferenceView {
    pub public_id: Uuid,
    pub ref_type: String,
    pub ref_id: i64,
    pub field: String,
    pub ref_title: Option<String>,
    pub ref_url: Option<String>,
}

pub async fn list_references_for_asset(
    pool: &PgPool,
    asset_id: i64,
) -> Result<Vec<AssetReferenceView>, sqlx::Error> {
    sqlx::query_as::<_, AssetReferenceView>(
        r#"
        SELECT
            a.public_id,
            r.ref_type,
            r.ref_id,
            r.field,
            CASE r.ref_type
                WHEN 'problem' THEN p.title
                WHEN 'announcement' THEN an.title
                WHEN 'contest' THEN c.title
                WHEN 'user' THEN u.nickname
                ELSE NULL
            END AS ref_title,
            CASE r.ref_type
                WHEN 'problem' THEN '/problems/' || r.ref_id::text
                WHEN 'announcement' THEN '/announcements/' || r.ref_id::text
                WHEN 'contest' THEN '/contests/' || r.ref_id::text
                WHEN 'user' THEN '/users/' || r.ref_id::text
                ELSE NULL
            END AS ref_url
        FROM asset_references r
        JOIN assets a ON a.id = r.asset_id
        LEFT JOIN problems p ON r.ref_type = 'problem' AND p.id = r.ref_id
        LEFT JOIN announcements an ON r.ref_type = 'announcement' AND an.id = r.ref_id
        LEFT JOIN contests c ON r.ref_type = 'contest' AND c.id = r.ref_id
        LEFT JOIN users u ON r.ref_type = 'user' AND u.id = r.ref_id
        WHERE r.asset_id = $1
        ORDER BY r.ref_type, r.ref_id, r.field
        "#,
    )
    .bind(asset_id)
    .fetch_all(pool)
    .await
}

#[derive(Debug, Clone, Default)]
pub struct AdminAssetFilter<'a> {
    /// `active` (default) or `trashed`.
    pub status: Option<&'a str>,
    pub kind: Option<AssetKind>,
    pub scope_type: Option<AssetScope>,
    pub scope_id: Option<i64>,
    pub review_status: Option<AssetReviewStatus>,
    pub uploaded_by: Option<i64>,
    pub q: Option<&'a str>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub unreferenced: bool,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize, ToSchema)]
pub struct AdminAssetRow {
    pub public_id: Uuid,
    pub kind: AssetKind,
    pub mime: String,
    pub ext: String,
    pub original_name: String,
    pub storage_backend: StorageBackend,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub scope_type: AssetScope,
    pub scope_id: Option<i64>,
    pub review_status: AssetReviewStatus,
    pub uploaded_by: Option<i64>,
    pub uploader_name: Option<String>,
    pub reference_count: i64,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

const ADMIN_FILTER_SQL: &str = r#"
    WHERE (CASE WHEN $1 = 'trashed' THEN a.deleted_at IS NOT NULL ELSE a.deleted_at IS NULL END)
      AND ($2::text IS NULL OR a.kind = $2)
      AND ($3::text IS NULL OR a.scope_type = $3)
      AND ($4::text IS NULL OR a.review_status = $4)
      AND ($5::bigint IS NULL OR a.uploaded_by = $5)
      AND ($6::text IS NULL OR a.original_name ILIKE $6 OR a.public_id::text ILIKE $6)
      AND ($7::timestamptz IS NULL OR a.created_at >= $7)
      AND ($8::timestamptz IS NULL OR a.created_at <= $8)
      AND (NOT $9 OR (a.scope_type <> 'avatar' AND NOT EXISTS (SELECT 1 FROM asset_references r WHERE r.asset_id = a.id)))
      AND ($10::bigint IS NULL OR a.scope_id = $10)
"#;

pub async fn list_admin_assets(
    pool: &PgPool,
    filter: &AdminAssetFilter<'_>,
) -> Result<(Vec<AdminAssetRow>, i64), sqlx::Error> {
    let status = filter.status.unwrap_or("active");
    let pattern = filter
        .q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(like_pattern);
    let offset = (filter.page.max(1) - 1) * filter.page_size.max(1);

    let count_sql = format!("SELECT COUNT(*) FROM assets a {ADMIN_FILTER_SQL}");
    let (total,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(count_sql))
        .bind(status)
        .bind(filter.kind)
        .bind(filter.scope_type)
        .bind(filter.review_status)
        .bind(filter.uploaded_by)
        .bind(pattern.as_deref())
        .bind(filter.from)
        .bind(filter.to)
        .bind(filter.unreferenced)
        .bind(filter.scope_id)
        .fetch_one(pool)
        .await?;

    let sql = format!(
        r#"
        SELECT
            a.public_id, a.kind, a.mime, a.ext, a.original_name, a.storage_backend,
            a.size_bytes, a.width, a.height, a.scope_type, a.scope_id, a.review_status,
            a.uploaded_by,
            u.nickname AS uploader_name,
            (SELECT COUNT(*) FROM asset_references r WHERE r.asset_id = a.id)::bigint AS reference_count,
            a.created_at, a.deleted_at
        FROM assets a
        LEFT JOIN users u ON u.id = a.uploaded_by
        {ADMIN_FILTER_SQL}
        ORDER BY a.created_at DESC, a.id DESC
        LIMIT $11 OFFSET $12
        "#
    );
    let rows = sqlx::query_as::<_, AdminAssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(status)
        .bind(filter.kind)
        .bind(filter.scope_type)
        .bind(filter.review_status)
        .bind(filter.uploaded_by)
        .bind(pattern.as_deref())
        .bind(filter.from)
        .bind(filter.to)
        .bind(filter.unreferenced)
        .bind(filter.scope_id)
        .bind(filter.page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;
    Ok((rows, total))
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize, ToSchema)]
pub struct AssetUsage {
    pub total_bytes: i64,
    pub assets_bytes: i64,
    pub variants_bytes: i64,
    pub image_bytes: i64,
    pub attachment_bytes: i64,
    pub trash_bytes: i64,
    pub avatar_bytes: i64,
    pub local_bytes: i64,
    pub s3_bytes: i64,
    pub active_count: i64,
    pub trashed_count: i64,
    pub pending_avatar_count: i64,
    pub max_total_bytes: i64,
}

pub async fn usage_summary(pool: &PgPool, max_total_bytes: i64) -> Result<AssetUsage, sqlx::Error> {
    let usage = sqlx::query_as::<_, AssetUsage>(
        r#"
        WITH asset_sums AS (
            SELECT
                COALESCE(SUM(a.size_bytes), 0)::bigint AS assets_bytes,
                COALESCE(SUM(a.size_bytes) FILTER (WHERE a.kind = 'image'), 0)::bigint AS image_bytes,
                COALESCE(SUM(a.size_bytes) FILTER (WHERE a.kind = 'attachment'), 0)::bigint AS attachment_bytes,
                COALESCE(SUM(a.size_bytes) FILTER (WHERE a.deleted_at IS NOT NULL), 0)::bigint AS trash_bytes,
                COALESCE(SUM(a.size_bytes) FILTER (WHERE a.scope_type = 'avatar'), 0)::bigint AS avatar_bytes,
                COALESCE(SUM(a.size_bytes) FILTER (WHERE a.storage_backend = 'local'), 0)::bigint AS local_bytes,
                COALESCE(SUM(a.size_bytes) FILTER (WHERE a.storage_backend = 's3'), 0)::bigint AS s3_bytes,
                COUNT(*) FILTER (WHERE a.deleted_at IS NULL)::bigint AS active_count,
                COUNT(*) FILTER (WHERE a.deleted_at IS NOT NULL)::bigint AS trashed_count,
                COUNT(*) FILTER (WHERE a.scope_type = 'avatar' AND a.review_status = 'pending' AND a.deleted_at IS NULL)::bigint AS pending_avatar_count
            FROM assets a
        ),
        variant_sums AS (
            SELECT
                COALESCE(SUM(v.size_bytes), 0)::bigint AS variants_bytes,
                COALESCE(SUM(v.size_bytes) FILTER (WHERE a.kind = 'image'), 0)::bigint AS v_image_bytes,
                COALESCE(SUM(v.size_bytes) FILTER (WHERE a.deleted_at IS NOT NULL), 0)::bigint AS v_trash_bytes,
                COALESCE(SUM(v.size_bytes) FILTER (WHERE a.scope_type = 'avatar'), 0)::bigint AS v_avatar_bytes,
                COALESCE(SUM(v.size_bytes) FILTER (WHERE v.storage_backend = 'local'), 0)::bigint AS v_local_bytes,
                COALESCE(SUM(v.size_bytes) FILTER (WHERE v.storage_backend = 's3'), 0)::bigint AS v_s3_bytes
            FROM asset_variants v
            JOIN assets a ON a.id = v.asset_id
        )
        SELECT
            (s.assets_bytes + v.variants_bytes)::bigint AS total_bytes,
            s.assets_bytes,
            v.variants_bytes,
            (s.image_bytes + v.v_image_bytes)::bigint AS image_bytes,
            s.attachment_bytes,
            (s.trash_bytes + v.v_trash_bytes)::bigint AS trash_bytes,
            (s.avatar_bytes + v.v_avatar_bytes)::bigint AS avatar_bytes,
            (s.local_bytes + v.v_local_bytes)::bigint AS local_bytes,
            (s.s3_bytes + v.v_s3_bytes)::bigint AS s3_bytes,
            s.active_count,
            s.trashed_count,
            s.pending_avatar_count,
            $1::bigint AS max_total_bytes
        FROM asset_sums s CROSS JOIN variant_sums v
        "#,
    )
    .bind(max_total_bytes)
    .fetch_one(pool)
    .await?;
    Ok(usage)
}

pub async fn list_expired_unbound(
    pool: &PgPool,
    ttl_hours: i64,
    limit: i64,
) -> Result<Vec<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {ASSET_COLUMNS}
        FROM assets
        WHERE scope_type = 'unbound' AND deleted_at IS NULL
          AND created_at < now() - ($1::bigint * interval '1 hour')
        ORDER BY created_at ASC
        LIMIT $2
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(ttl_hours)
        .bind(limit)
        .fetch_all(pool)
        .await
}

pub async fn list_expired_trash(
    pool: &PgPool,
    retention_days: i64,
    limit: i64,
) -> Result<Vec<AssetRow>, sqlx::Error> {
    let days = if retention_days <= 0 {
        DEFAULT_TRASH_RETENTION_DAYS
    } else {
        retention_days
    };
    let sql = format!(
        r#"
        SELECT {ASSET_COLUMNS}
        FROM assets
        WHERE deleted_at IS NOT NULL
          AND deleted_at < now() - ($1::bigint * interval '1 day')
        ORDER BY deleted_at ASC
        LIMIT $2
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(days)
        .bind(limit)
        .fetch_all(pool)
        .await
}

/// Distinct storage backends used by live or trashed assets (for migration planning).
pub async fn count_assets_by_backend(
    pool: &PgPool,
) -> Result<Vec<(StorageBackend, i64, i64)>, sqlx::Error> {
    let rows: Vec<(StorageBackend, i64, i64)> = sqlx::query_as(
        r#"
        SELECT storage_backend, COUNT(*)::bigint, COALESCE(SUM(size_bytes), 0)::bigint
        FROM assets
        GROUP BY storage_backend
        "#,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

// ---------------------------------------------------------------------------
// Migration jobs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize, ToSchema)]
pub struct MigrationJobRow {
    pub id: i64,
    pub target_backend: StorageBackend,
    pub status: String,
    pub total_assets: i64,
    pub done_assets: i64,
    pub failed_assets: i64,
    pub total_bytes: i64,
    pub copied_bytes: i64,
    pub last_error: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

pub async fn create_migration_job(
    pool: &PgPool,
    target: StorageBackend,
    created_by: Option<i64>,
) -> Result<MigrationJobRow, sqlx::Error> {
    let (total_assets, total_bytes): (i64, i64) = sqlx::query_as(
        r#"
        SELECT COUNT(*)::bigint, COALESCE(SUM(a.size_bytes + COALESCE(v.bytes, 0)), 0)::bigint
        FROM assets a
        LEFT JOIN (
            SELECT asset_id, SUM(size_bytes) AS bytes FROM asset_variants GROUP BY asset_id
        ) v ON v.asset_id = a.id
        WHERE a.storage_backend <> $1
        "#,
    )
    .bind(target)
    .fetch_one(pool)
    .await?;

    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        INSERT INTO storage_migration_jobs (target_backend, status, total_assets, total_bytes, created_by)
        VALUES ($1, 'pending', $2, $3, $4)
        RETURNING id, target_backend, status, total_assets, done_assets, failed_assets,
                  total_bytes, copied_bytes, last_error, created_by, created_at, updated_at, finished_at
        "#,
    )
    .bind(target)
    .bind(total_assets)
    .bind(total_bytes)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

pub async fn get_migration_job(
    pool: &PgPool,
    id: i64,
) -> Result<Option<MigrationJobRow>, sqlx::Error> {
    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        SELECT id, target_backend, status, total_assets, done_assets, failed_assets,
               total_bytes, copied_bytes, last_error, created_by, created_at, updated_at, finished_at
        FROM storage_migration_jobs WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list_migration_jobs(
    pool: &PgPool,
    limit: i64,
) -> Result<Vec<MigrationJobRow>, sqlx::Error> {
    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        SELECT id, target_backend, status, total_assets, done_assets, failed_assets,
               total_bytes, copied_bytes, last_error, created_by, created_at, updated_at, finished_at
        FROM storage_migration_jobs
        ORDER BY created_at DESC, id DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

/// Claim the oldest pending job for this worker instance.
pub async fn claim_migration_job(pool: &PgPool) -> Result<Option<MigrationJobRow>, sqlx::Error> {
    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        WITH claimed AS (
            SELECT id FROM storage_migration_jobs
            WHERE status = 'pending'
            ORDER BY created_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE storage_migration_jobs j
        SET status = 'running', updated_at = now()
        FROM claimed
        WHERE j.id = claimed.id
        RETURNING j.id, j.target_backend, j.status, j.total_assets, j.done_assets, j.failed_assets,
                  j.total_bytes, j.copied_bytes, j.last_error, j.created_by, j.created_at, j.updated_at, j.finished_at
        "#,
    )
    .fetch_optional(pool)
    .await
}

pub async fn update_migration_progress(
    pool: &PgPool,
    id: i64,
    done_assets: i64,
    failed_assets: i64,
    copied_bytes: i64,
    last_error: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE storage_migration_jobs
        SET done_assets = $2, failed_assets = $3, copied_bytes = $4,
            last_error = COALESCE($5, last_error), updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(done_assets)
    .bind(failed_assets)
    .bind(copied_bytes)
    .bind(last_error)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn finish_migration_job(
    pool: &PgPool,
    id: i64,
    status: &str,
) -> Result<Option<MigrationJobRow>, sqlx::Error> {
    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        UPDATE storage_migration_jobs
        SET status = $2, updated_at = now(), finished_at = now()
        WHERE id = $1
        RETURNING id, target_backend, status, total_assets, done_assets, failed_assets,
                  total_bytes, copied_bytes, last_error, created_by, created_at, updated_at, finished_at
        "#,
    )
    .bind(id)
    .bind(status)
    .fetch_optional(pool)
    .await
}

pub async fn cancel_migration_job(
    pool: &PgPool,
    id: i64,
) -> Result<Option<MigrationJobRow>, sqlx::Error> {
    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        UPDATE storage_migration_jobs
        SET status = 'canceled', updated_at = now(), finished_at = now()
        WHERE id = $1 AND status IN ('pending', 'running')
        RETURNING id, target_backend, status, total_assets, done_assets, failed_assets,
                  total_bytes, copied_bytes, last_error, created_by, created_at, updated_at, finished_at
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

/// Assets whose recorded backend differs from the job target, oldest first.
pub async fn list_assets_for_migration(
    pool: &PgPool,
    target: StorageBackend,
    after_id: i64,
    limit: i64,
) -> Result<Vec<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {ASSET_COLUMNS}
        FROM assets
        WHERE storage_backend <> $1 AND id > $2
        ORDER BY id ASC
        LIMIT $3
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(target)
        .bind(after_id)
        .bind(limit)
        .fetch_all(pool)
        .await
}

pub async fn move_asset_backend(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    backend: StorageBackend,
    object_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE assets SET storage_backend = $2, object_key = $3 WHERE id = $1")
        .bind(asset_id)
        .bind(backend)
        .bind(object_key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn move_variant_backend(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    variant: &str,
    backend: StorageBackend,
    object_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE asset_variants SET storage_backend = $3, object_key = $4 WHERE asset_id = $1 AND variant = $2",
    )
    .bind(asset_id)
    .bind(variant)
    .bind(backend)
    .bind(object_key)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Avatar review queries
// ---------------------------------------------------------------------------

pub async fn find_pending_avatar(
    pool: &PgPool,
    user_id: i64,
) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {ASSET_COLUMNS}
        FROM assets
        WHERE scope_type = 'avatar' AND scope_id = $1 AND review_status = 'pending' AND deleted_at IS NULL
        ORDER BY created_at DESC
        LIMIT 1
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn find_latest_rejected_avatar(
    pool: &PgPool,
    user_id: i64,
) -> Result<Option<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {ASSET_COLUMNS}
        FROM assets
        WHERE scope_type = 'avatar' AND scope_id = $1 AND review_status = 'rejected'
        ORDER BY reviewed_at DESC NULLS LAST, created_at DESC
        LIMIT 1
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn approve_avatar_tx(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    reviewed_by: i64,
) -> Result<AssetRow, sqlx::Error> {
    let sql = format!(
        r#"
        UPDATE assets
        SET review_status = 'approved', reviewed_by = $2, reviewed_at = now(), review_note = NULL
        WHERE id = $1
        RETURNING {ASSET_COLUMNS}
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(asset_id)
        .bind(reviewed_by)
        .fetch_one(&mut **tx)
        .await
}

pub async fn reject_avatar_tx(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    reviewed_by: i64,
    note: Option<&str>,
) -> Result<AssetRow, sqlx::Error> {
    let sql = format!(
        r#"
        UPDATE assets
        SET review_status = 'rejected', reviewed_by = $2, reviewed_at = now(), review_note = $3,
            deleted_at = now(), deleted_by = $2
        WHERE id = $1
        RETURNING {ASSET_COLUMNS}
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(asset_id)
        .bind(reviewed_by)
        .bind(note)
        .fetch_one(&mut **tx)
        .await
}

pub async fn cancel_avatar_tx(
    tx: &mut Transaction<'_, Postgres>,
    asset_id: i64,
    user_id: i64,
) -> Result<AssetRow, sqlx::Error> {
    let sql = format!(
        r#"
        UPDATE assets
        SET review_status = 'canceled', deleted_at = now(), deleted_by = $2
        WHERE id = $1 AND review_status = 'pending'
        RETURNING {ASSET_COLUMNS}
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(asset_id)
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
}

pub async fn list_expired_pending_avatars(
    pool: &PgPool,
    ttl_days: i64,
    limit: i64,
) -> Result<Vec<AssetRow>, sqlx::Error> {
    let sql = format!(
        r#"
        SELECT {ASSET_COLUMNS}
        FROM assets
        WHERE scope_type = 'avatar' AND review_status = 'pending' AND deleted_at IS NULL
          AND created_at < now() - ($1::bigint * interval '1 day')
        ORDER BY created_at ASC
        LIMIT $2
        "#
    );
    sqlx::query_as::<_, AssetRow>(sqlx::AssertSqlSafe(sql))
        .bind(ttl_days)
        .bind(limit)
        .fetch_all(pool)
        .await
}

#[derive(Debug, Clone, Default)]
pub struct AdminAvatarFilter<'a> {
    pub status: Option<AssetReviewStatus>,
    pub q: Option<&'a str>,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize, ToSchema)]
pub struct AdminAvatarRow {
    pub public_id: Uuid,
    pub status: AssetReviewStatus,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub size_bytes: i64,
    pub review_note: Option<String>,
    pub submitted_at: DateTime<Utc>,
    pub reviewed_at: Option<DateTime<Utc>>,
}

pub async fn list_admin_avatars(
    pool: &PgPool,
    filter: &AdminAvatarFilter<'_>,
) -> Result<(Vec<AdminAvatarRow>, i64), sqlx::Error> {
    let pattern = filter
        .q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(like_pattern);
    let offset = (filter.page.max(1) - 1) * filter.page_size.max(1);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM assets a
        JOIN users u ON u.id = a.scope_id
        WHERE a.scope_type = 'avatar'
          AND ($1::text IS NULL OR a.review_status = $1)
          AND ($2::text IS NULL OR u.username::text ILIKE $2 OR u.nickname ILIKE $2)
        "#,
    )
    .bind(filter.status)
    .bind(pattern.as_deref())
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as::<_, AdminAvatarRow>(
        r#"
        SELECT
            a.public_id,
            a.review_status AS status,
            a.scope_id AS user_id,
            u.username::text AS username,
            u.nickname,
            a.size_bytes,
            a.review_note,
            a.created_at AS submitted_at,
            a.reviewed_at
        FROM assets a
        JOIN users u ON u.id = a.scope_id
        WHERE a.scope_type = 'avatar'
          AND ($1::text IS NULL OR a.review_status = $1)
          AND ($2::text IS NULL OR u.username::text ILIKE $2 OR u.nickname ILIKE $2)
        ORDER BY a.created_at DESC, a.id DESC
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(filter.status)
    .bind(pattern.as_deref())
    .bind(filter.page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok((rows, total))
}

pub async fn count_pending_avatars(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*) FROM assets
        WHERE scope_type = 'avatar' AND review_status = 'pending' AND deleted_at IS NULL
        "#,
    )
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// Assets directly bound to a user avatar reference (used for purge protection).
pub async fn user_avatar_reference_count(pool: &PgPool, asset_id: i64) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM asset_references WHERE asset_id = $1 AND ref_type = 'user' AND field = 'avatar'",
    )
    .bind(asset_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// Claim one specific pending migration job (used right after creating it).
pub async fn claim_migration_job_by_id(
    pool: &PgPool,
    id: i64,
) -> Result<Option<MigrationJobRow>, sqlx::Error> {
    sqlx::query_as::<_, MigrationJobRow>(
        r#"
        UPDATE storage_migration_jobs
        SET status = 'running', updated_at = now()
        WHERE id = $1 AND status = 'pending'
        RETURNING id, target_backend, status, total_assets, done_assets, failed_assets,
                  total_bytes, copied_bytes, last_error, created_by, created_at, updated_at, finished_at
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}
