use chrono::{DateTime, Utc};
use hgoj_domain::AuditEvent;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::search::like_pattern;

/// Persisted, append-only audit record returned by the admin API.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AuditLogItem {
    pub id: i64,
    pub event_version: i16,
    pub source: String,
    pub category: String,
    pub action: String,
    pub operation: String,
    pub severity: String,
    pub outcome: String,
    pub actor_kind: String,
    pub actor_user_id: Option<i64>,
    pub actor_username: String,
    pub actor_role: String,
    pub target_type: String,
    pub target_id: String,
    pub target_label: String,
    pub method: String,
    pub path: String,
    pub route: String,
    pub status_code: i32,
    pub reason: String,
    pub client_ip: String,
    pub user_agent: String,
    pub duration_ms: Option<i32>,
    pub request_id: String,
    #[schema(value_type = Object)]
    pub details: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct AuditLogFilter<'a> {
    pub source: Option<&'a str>,
    pub category: Option<&'a str>,
    pub action: Option<&'a str>,
    pub operation: Option<&'a str>,
    pub severity: Option<&'a str>,
    pub outcome: Option<&'a str>,
    pub actor_kind: Option<&'a str>,
    pub actor: Option<&'a str>,
    pub target_type: Option<&'a str>,
    pub target_id: Option<&'a str>,
    pub target_label: Option<&'a str>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub q: Option<&'a str>,
    pub page: i64,
    pub page_size: i64,
    pub max_page_size: Option<i64>,
}

impl AuditLogFilter<'_> {
    pub fn normalized_page(&self) -> i64 {
        self.page.max(1)
    }

    pub fn normalized_page_size(&self) -> i64 {
        let cap = self.max_page_size.unwrap_or(100).clamp(1, 50_001);
        self.page_size.clamp(1, cap)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AuditFacetItem {
    pub value: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditLogFacets {
    pub sources: Vec<AuditFacetItem>,
    pub categories: Vec<AuditFacetItem>,
    pub actions: Vec<AuditFacetItem>,
    pub operations: Vec<AuditFacetItem>,
    pub severities: Vec<AuditFacetItem>,
    pub outcomes: Vec<AuditFacetItem>,
    pub actor_kinds: Vec<AuditFacetItem>,
    pub target_types: Vec<AuditFacetItem>,
    pub total: i64,
}

pub async fn insert_audit_event(pool: &PgPool, event: &AuditEvent) -> Result<(), sqlx::Error> {
    let request = event.request.as_ref();
    let method = request.map(|r| r.method.as_str()).unwrap_or("");
    let path = request.map(|r| r.path.as_str()).unwrap_or("");
    let route = request.map(|r| r.route.as_str()).unwrap_or("");
    let status_code = request.map(|r| r.status_code).unwrap_or(0);
    let client_ip = request.map(|r| r.client_ip.as_str()).unwrap_or("");
    let user_agent = request.map(|r| r.user_agent.as_str()).unwrap_or("");
    let duration_ms = request.and_then(|r| r.duration_ms);
    let request_id = request.map(|r| r.request_id.as_str()).unwrap_or("");

    sqlx::query(
        r#"
        INSERT INTO audit_logs (
            event_version, source, category, action, operation, severity, outcome,
            actor_kind, actor_user_id, actor_username, actor_role,
            target_type, target_id, target_label,
            method, path, route, status_code, reason, client_ip, user_agent,
            duration_ms, request_id, details, created_at
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7,
            $8, $9, $10, $11,
            $12, $13, $14,
            $15, $16, $17, $18, $19, $20, $21,
            $22, $23, $24, $25
        )
        "#,
    )
    .bind(event.event_version as i16)
    .bind(event.source.as_str())
    .bind(event.category.as_str())
    .bind(&event.action)
    .bind(&event.operation)
    .bind(event.severity.as_str())
    .bind(event.outcome.as_str())
    .bind(event.actor.kind.as_str())
    .bind(event.actor.user_id)
    .bind(&event.actor.username)
    .bind(&event.actor.role)
    .bind(&event.target.target_type)
    .bind(&event.target.target_id)
    .bind(&event.target.label)
    .bind(method)
    .bind(path)
    .bind(route)
    .bind(status_code)
    .bind(&event.reason)
    .bind(client_ip)
    .bind(user_agent)
    .bind(duration_ms)
    .bind(request_id)
    .bind(&event.details)
    .bind(event.occurred_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_audit_logs(
    pool: &PgPool,
    filter: AuditLogFilter<'_>,
) -> Result<(Vec<AuditLogItem>, i64), sqlx::Error> {
    let page = filter.normalized_page();
    let page_size = filter.normalized_page_size();
    let offset = (page - 1) * page_size;

    let actor_like = filter.actor.map(like_pattern);
    let actor_id = filter.actor.and_then(|value| value.parse::<i64>().ok());
    let target_label_like = filter.target_label.map(like_pattern);
    let q_like = filter.q.map(like_pattern);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM audit_logs
        WHERE ($1::text IS NULL OR source = $1)
          AND ($2::text IS NULL OR category = $2)
          AND ($3::text IS NULL OR action = $3)
          AND ($4::text IS NULL OR operation = $4)
          AND ($5::text IS NULL OR severity = $5)
          AND ($6::text IS NULL OR outcome = $6)
          AND ($7::text IS NULL OR actor_kind = $7)
          AND (
            $8::text IS NULL
            OR actor_username ILIKE $8
            OR ($9::bigint IS NOT NULL AND actor_user_id = $9)
          )
          AND ($10::text IS NULL OR target_type = $10)
          AND ($11::text IS NULL OR target_id = $11)
          AND ($12::text IS NULL OR target_label ILIKE $12)
          AND ($13::timestamptz IS NULL OR created_at >= $13)
          AND ($14::timestamptz IS NULL OR created_at < $14)
          AND (
            $15::text IS NULL
            OR action ILIKE $15
            OR operation ILIKE $15
            OR path ILIKE $15
            OR target_id ILIKE $15
            OR target_label ILIKE $15
            OR actor_username ILIKE $15
            OR reason ILIKE $15
          )
        "#,
    )
    .bind(filter.source)
    .bind(filter.category)
    .bind(filter.action)
    .bind(filter.operation)
    .bind(filter.severity)
    .bind(filter.outcome)
    .bind(filter.actor_kind)
    .bind(actor_like.as_deref())
    .bind(actor_id)
    .bind(filter.target_type)
    .bind(filter.target_id)
    .bind(target_label_like.as_deref())
    .bind(filter.from)
    .bind(filter.to)
    .bind(q_like.as_deref())
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, AuditLogItem>(
        r#"
        SELECT
            id, event_version, source, category, action, operation, severity, outcome,
            actor_kind, actor_user_id, actor_username, actor_role,
            target_type, target_id, target_label,
            method, path, route, status_code, reason, client_ip, user_agent,
            duration_ms, request_id, details, created_at
        FROM audit_logs
        WHERE ($1::text IS NULL OR source = $1)
          AND ($2::text IS NULL OR category = $2)
          AND ($3::text IS NULL OR action = $3)
          AND ($4::text IS NULL OR operation = $4)
          AND ($5::text IS NULL OR severity = $5)
          AND ($6::text IS NULL OR outcome = $6)
          AND ($7::text IS NULL OR actor_kind = $7)
          AND (
            $8::text IS NULL
            OR actor_username ILIKE $8
            OR ($9::bigint IS NOT NULL AND actor_user_id = $9)
          )
          AND ($10::text IS NULL OR target_type = $10)
          AND ($11::text IS NULL OR target_id = $11)
          AND ($12::text IS NULL OR target_label ILIKE $12)
          AND ($13::timestamptz IS NULL OR created_at >= $13)
          AND ($14::timestamptz IS NULL OR created_at < $14)
          AND (
            $15::text IS NULL
            OR action ILIKE $15
            OR operation ILIKE $15
            OR path ILIKE $15
            OR target_id ILIKE $15
            OR target_label ILIKE $15
            OR actor_username ILIKE $15
            OR reason ILIKE $15
          )
        ORDER BY created_at DESC, id DESC
        LIMIT $16 OFFSET $17
        "#,
    )
    .bind(filter.source)
    .bind(filter.category)
    .bind(filter.action)
    .bind(filter.operation)
    .bind(filter.severity)
    .bind(filter.outcome)
    .bind(filter.actor_kind)
    .bind(actor_like.as_deref())
    .bind(actor_id)
    .bind(filter.target_type)
    .bind(filter.target_id)
    .bind(target_label_like.as_deref())
    .bind(filter.from)
    .bind(filter.to)
    .bind(q_like.as_deref())
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

async fn facet_values(
    pool: &PgPool,
    column: &str,
    limit: i64,
) -> Result<Vec<AuditFacetItem>, sqlx::Error> {
    let sql = format!(
        "SELECT {column} AS value, COUNT(*) AS count FROM audit_logs WHERE {column} <> '' GROUP BY {column} ORDER BY count DESC, value ASC LIMIT $1"
    );
    sqlx::query_as::<_, AuditFacetItem>(sqlx::AssertSqlSafe(sql))
        .bind(limit)
        .fetch_all(pool)
        .await
}

pub async fn get_audit_log_facets(pool: &PgPool) -> Result<AuditLogFacets, sqlx::Error> {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_logs")
        .fetch_one(pool)
        .await?;

    Ok(AuditLogFacets {
        sources: facet_values(pool, "source", 50).await?,
        categories: facet_values(pool, "category", 50).await?,
        actions: facet_values(pool, "action", 200).await?,
        operations: facet_values(pool, "operation", 100).await?,
        severities: facet_values(pool, "severity", 20).await?,
        outcomes: facet_values(pool, "outcome", 20).await?,
        actor_kinds: facet_values(pool, "actor_kind", 20).await?,
        target_types: facet_values(pool, "target_type", 100).await?,
        total,
    })
}

pub async fn list_audit_categories(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT DISTINCT category FROM audit_logs ORDER BY category")
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().map(|(category,)| category).collect())
}

pub async fn prune_audit_logs(
    pool: &PgPool,
    before_days: i32,
    category: Option<&str>,
    source: Option<&str>,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        r#"
        DELETE FROM audit_logs
        WHERE created_at < now() - make_interval(days => $1)
          AND ($2::text IS NULL OR category = $2)
          AND ($3::text IS NULL OR source = $3)
        "#,
    )
    .bind(before_days)
    .bind(category)
    .bind(source)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_page_size_respects_default_and_export_cap() {
        let default_filter = AuditLogFilter {
            page_size: 500,
            ..Default::default()
        };
        assert_eq!(default_filter.normalized_page_size(), 100);

        let export_filter = AuditLogFilter {
            page_size: 50_001,
            max_page_size: Some(50_001),
            ..Default::default()
        };
        assert_eq!(export_filter.normalized_page_size(), 50_001);

        let capped_filter = AuditLogFilter {
            page_size: 99_999,
            max_page_size: Some(99_999),
            ..Default::default()
        };
        assert_eq!(capped_filter.normalized_page_size(), 50_001);
    }
}
