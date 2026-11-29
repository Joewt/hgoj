use chrono::{DateTime, Utc};
use hgoj_domain::JudgeNodeStatus;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct JudgeTokenRow {
    pub id: i64,
    pub name: String,
    pub token_prefix: String,
    pub created_by: Option<i64>,
    pub is_active: bool,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct JudgeNodeRow {
    pub node_id: String,
    pub display_name: String,
    pub hostname: String,
    pub ip: Option<String>,
    pub version: String,
    pub api_instance_id: Option<String>,
    pub status: JudgeNodeStatus,
    pub admin_draining: bool,
    pub max_concurrency: i32,
    pub supported_languages: Vec<i16>,
    pub total_completed: i64,
    pub total_failed: i64,
    pub connected_at: Option<DateTime<Utc>>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct QueueDepthStats {
    pub queued_submissions: i64,
    pub judging_submissions: i64,
    pub queued_custom_runs: i64,
    pub judging_custom_runs: i64,
}

pub async fn create_judge_token(
    pool: &PgPool,
    name: &str,
    token_prefix: &str,
    token_hash: &str,
    created_by: Option<i64>,
) -> Result<JudgeTokenRow, sqlx::Error> {
    sqlx::query_as::<_, JudgeTokenRow>(
        r#"
        INSERT INTO judge_tokens (name, token_prefix, token_hash, created_by)
        VALUES ($1, $2, $3, $4)
        RETURNING id, name, token_prefix, created_by, is_active, last_used_at, created_at
        "#,
    )
    .bind(name)
    .bind(token_prefix)
    .bind(token_hash)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

pub async fn list_judge_tokens(pool: &PgPool) -> Result<Vec<JudgeTokenRow>, sqlx::Error> {
    sqlx::query_as::<_, JudgeTokenRow>(
        r#"
        SELECT id, name, token_prefix, created_by, is_active, last_used_at, created_at
        FROM judge_tokens
        ORDER BY id DESC
        "#,
    )
    .fetch_all(pool)
    .await
}

pub async fn revoke_judge_token(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res =
        sqlx::query("UPDATE judge_tokens SET is_active = false WHERE id = $1 AND is_active = true")
            .bind(id)
            .execute(pool)
            .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn verify_judge_token_hash(pool: &PgPool, token_hash: &str) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE judge_tokens
        SET last_used_at = now()
        WHERE token_hash = $1 AND is_active = true
        "#,
    )
    .bind(token_hash)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_judge_node_online(
    pool: &PgPool,
    node_id: &str,
    display_name: &str,
    hostname: &str,
    ip: Option<&str>,
    version: &str,
    api_instance_id: &str,
    max_concurrency: i32,
    supported_languages: &[i16],
) -> Result<JudgeNodeRow, sqlx::Error> {
    sqlx::query_as::<_, JudgeNodeRow>(
        r#"
        INSERT INTO judge_nodes (
            node_id, display_name, hostname, ip, version, api_instance_id,
            status, admin_draining, max_concurrency, supported_languages,
            connected_at, last_seen_at, updated_at
        )
        VALUES (
            $1, $2, $3, $4::inet, $5, $6,
            'online', false, $7, $8,
            now(), now(), now()
        )
        ON CONFLICT (node_id) DO UPDATE SET
            display_name = EXCLUDED.display_name,
            hostname = EXCLUDED.hostname,
            ip = EXCLUDED.ip,
            version = EXCLUDED.version,
            api_instance_id = EXCLUDED.api_instance_id,
            status = CASE
                WHEN judge_nodes.admin_draining THEN 'draining'::judge_node_status
                ELSE 'online'::judge_node_status
            END,
            max_concurrency = EXCLUDED.max_concurrency,
            supported_languages = EXCLUDED.supported_languages,
            connected_at = now(),
            last_seen_at = now(),
            updated_at = now()
        RETURNING
            node_id, display_name, hostname, host(ip) AS ip, version, api_instance_id,
            status, admin_draining, max_concurrency, supported_languages,
            total_completed, total_failed, connected_at, last_seen_at, updated_at
        "#,
    )
    .bind(node_id)
    .bind(display_name)
    .bind(hostname)
    .bind(ip)
    .bind(version)
    .bind(api_instance_id)
    .bind(max_concurrency)
    .bind(supported_languages)
    .fetch_one(pool)
    .await
}

pub async fn mark_judge_node_offline(
    pool: &PgPool,
    node_id: &str,
    api_instance_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE judge_nodes
        SET status = 'offline', api_instance_id = NULL, last_seen_at = now(), updated_at = now()
        WHERE node_id = $1
          AND ($2::text IS NULL OR api_instance_id = $2)
        "#,
    )
    .bind(node_id)
    .bind(api_instance_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_stale_judge_nodes_offline(
    pool: &PgPool,
    alive_node_ids: &[String],
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        r#"
        UPDATE judge_nodes
        SET status = 'offline', api_instance_id = NULL, updated_at = now()
        WHERE status <> 'offline'
          AND NOT (node_id = ANY($1))
          AND (last_seen_at IS NULL OR last_seen_at < now() - interval '25 seconds')
        "#,
    )
    .bind(alive_node_ids)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

pub async fn set_judge_node_draining(
    pool: &PgPool,
    node_id: &str,
    draining: bool,
) -> Result<Option<JudgeNodeRow>, sqlx::Error> {
    sqlx::query_as::<_, JudgeNodeRow>(
        r#"
        UPDATE judge_nodes
        SET
            admin_draining = $2,
            status = CASE
                WHEN status = 'offline' THEN 'offline'::judge_node_status
                WHEN $2 THEN 'draining'::judge_node_status
                ELSE 'online'::judge_node_status
            END,
            updated_at = now()
        WHERE node_id = $1
        RETURNING
            node_id, display_name, hostname, host(ip) AS ip, version, api_instance_id,
            status, admin_draining, max_concurrency, supported_languages,
            total_completed, total_failed, connected_at, last_seen_at, updated_at
        "#,
    )
    .bind(node_id)
    .bind(draining)
    .fetch_optional(pool)
    .await
}

pub async fn increment_judge_node_stats(
    pool: &PgPool,
    node_id: &str,
    completed_delta: i64,
    failed_delta: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE judge_nodes
        SET
            total_completed = total_completed + $2,
            total_failed = total_failed + $3,
            last_seen_at = now(),
            updated_at = now()
        WHERE node_id = $1
        "#,
    )
    .bind(node_id)
    .bind(completed_delta)
    .bind(failed_delta)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_judge_nodes(pool: &PgPool) -> Result<Vec<JudgeNodeRow>, sqlx::Error> {
    sqlx::query_as::<_, JudgeNodeRow>(
        r#"
        SELECT
            node_id, display_name, hostname, host(ip) AS ip, version, api_instance_id,
            status, admin_draining, max_concurrency, supported_languages,
            total_completed, total_failed, connected_at, last_seen_at, updated_at
        FROM judge_nodes
        ORDER BY
            CASE status
                WHEN 'online' THEN 0
                WHEN 'draining' THEN 1
                ELSE 2
            END,
            node_id ASC
        "#,
    )
    .fetch_all(pool)
    .await
}

pub async fn get_judge_node(
    pool: &PgPool,
    node_id: &str,
) -> Result<Option<JudgeNodeRow>, sqlx::Error> {
    sqlx::query_as::<_, JudgeNodeRow>(
        r#"
        SELECT
            node_id, display_name, hostname, host(ip) AS ip, version, api_instance_id,
            status, admin_draining, max_concurrency, supported_languages,
            total_completed, total_failed, connected_at, last_seen_at, updated_at
        FROM judge_nodes
        WHERE node_id = $1
        "#,
    )
    .bind(node_id)
    .fetch_optional(pool)
    .await
}

pub async fn delete_offline_judge_node(pool: &PgPool, node_id: &str) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM judge_nodes WHERE node_id = $1 AND status = 'offline'")
        .bind(node_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn get_queue_depth(pool: &PgPool) -> Result<QueueDepthStats, sqlx::Error> {
    let (queued_submissions, judging_submissions): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status = 'queued'),
            COUNT(*) FILTER (WHERE status = 'judging')
        FROM submissions
        WHERE status IN ('queued', 'judging')
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (queued_custom_runs, judging_custom_runs): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status = 'queued'),
            COUNT(*) FILTER (WHERE status = 'judging')
        FROM custom_runs
        WHERE status IN ('queued', 'judging')
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(QueueDepthStats {
        queued_submissions,
        judging_submissions,
        queued_custom_runs,
        judging_custom_runs,
    })
}
