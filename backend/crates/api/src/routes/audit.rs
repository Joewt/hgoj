use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::audit::{AuditLogFacets, AuditLogFilter, AuditLogItem};
use hgoj_domain::{AppError, PaginatedResponse};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::audit::retention::{AuditRetentionView, RetentionPolicy};
use crate::auth_extract::{load_session_context, require_admin, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;

const EXPORT_ROW_LIMIT: i64 = 50_000;

#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ListAuditLogsQuery {
    pub source: Option<String>,
    pub category: Option<String>,
    pub action: Option<String>,
    pub operation: Option<String>,
    pub severity: Option<String>,
    pub outcome: Option<String>,
    pub actor_kind: Option<String>,
    pub actor: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub target_label: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PruneAuditLogsRequest {
    /// Delete records older than this many days (1..=3650).
    pub before_days: u32,
    /// Optional category filter, for example "auth".
    pub category: Option<String>,
    /// Optional source filter, for example "judge".
    pub source: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PruneAuditLogsResponse {
    pub deleted: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditLogFacetsResponse {
    pub facets: AuditLogFacets,
    pub retention: AuditRetentionView,
}

fn clean(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn validate_query(query: &ListAuditLogsQuery) -> Result<(), AppError> {
    if let (Some(from), Some(to)) = (query.from.as_ref(), query.to.as_ref()) {
        if from > to {
            return Err(AppError::validation(
                "时间范围不合法：开始时间不能晚于结束时间",
                None,
            ));
        }
    }
    for value in [
        query.source.as_deref(),
        query.category.as_deref(),
        query.action.as_deref(),
        query.operation.as_deref(),
        query.severity.as_deref(),
        query.outcome.as_deref(),
        query.actor_kind.as_deref(),
        query.target_type.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if value.chars().count() > 64 {
            return Err(AppError::validation(
                "审计筛选值长度不能超过 64 个字符",
                None,
            ));
        }
    }
    if let Some(actor) = query.actor.as_deref() {
        if actor.chars().count() > 64 {
            return Err(AppError::validation(
                "操作者筛选长度不能超过 64 个字符",
                None,
            ));
        }
    }
    if let Some(target_id) = query.target_id.as_deref() {
        if target_id.chars().count() > 64 {
            return Err(AppError::validation("目标 ID 长度不能超过 64 个字符", None));
        }
    }
    if let Some(target_label) = query.target_label.as_deref() {
        if target_label.chars().count() > 128 {
            return Err(AppError::validation(
                "目标名称长度不能超过 128 个字符",
                None,
            ));
        }
    }
    if let Some(q) = query.q.as_deref() {
        if q.chars().count() > 100 {
            return Err(AppError::validation("关键词长度不能超过 100 个字符", None));
        }
    }
    Ok(())
}

fn build_filter(query: &ListAuditLogsQuery) -> AuditLogFilter<'_> {
    AuditLogFilter {
        source: clean(&query.source),
        category: clean(&query.category),
        action: clean(&query.action),
        operation: clean(&query.operation),
        severity: clean(&query.severity),
        outcome: clean(&query.outcome),
        actor_kind: clean(&query.actor_kind),
        actor: clean(&query.actor),
        target_type: clean(&query.target_type),
        target_id: clean(&query.target_id),
        target_label: clean(&query.target_label),
        from: query.from,
        to: query.to,
        q: clean(&query.q),
        page: query.page.unwrap_or(1).max(1),
        page_size: query.page_size.unwrap_or(20).clamp(1, 100),
        max_page_size: None,
    }
}

fn build_export_filter(query: &ListAuditLogsQuery) -> AuditLogFilter<'_> {
    let mut filter = build_filter(query);
    filter.page = 1;
    filter.page_size = EXPORT_ROW_LIMIT + 1;
    filter.max_page_size = Some(EXPORT_ROW_LIMIT + 1);
    filter
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/audit-logs",
    tag = "Admin",
    params(ListAuditLogsQuery),
    responses((status = 200, body = PaginatedResponse<AuditLogItem>))
)]
pub async fn admin_list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListAuditLogsQuery>,
) -> ApiResult<Json<PaginatedResponse<AuditLogItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    validate_query(&query)?;

    let filter = build_filter(&query);
    let page = filter.page;
    let page_size = filter.page_size;
    let (items, total) = hgoj_db::audit::list_audit_logs(&state.pool, filter).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/audit-logs/facets",
    tag = "Admin",
    responses((status = 200, body = AuditLogFacetsResponse))
)]
pub async fn admin_audit_facets(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AuditLogFacetsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    let facets = hgoj_db::audit::get_audit_log_facets(&state.pool).await?;
    Ok(Json(AuditLogFacetsResponse {
        facets,
        retention: RetentionPolicy::from_env().view(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/audit-logs/export",
    tag = "Admin",
    params(ListAuditLogsQuery),
    responses((status = 200, description = "UTF-8 BOM CSV export of audit logs"))
)]
pub async fn admin_export_audit_logs_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListAuditLogsQuery>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    validate_query(&query)?;

    let filter = build_export_filter(&query);

    let (mut rows, total) = hgoj_db::audit::list_audit_logs(&state.pool, filter).await?;
    let truncated = rows.len() as i64 > EXPORT_ROW_LIMIT || total > EXPORT_ROW_LIMIT;
    if rows.len() as i64 > EXPORT_ROW_LIMIT {
        rows.truncate(EXPORT_ROW_LIMIT as usize);
    }

    let mut csv = String::from("\u{FEFF}");
    csv.push_str("ID,Created At,Event Version,Source,Category,Action,Operation,Severity,Outcome,Status,Actor Kind,Actor ID,Actor Username,Actor Role,Target Type,Target ID,Target Label,IP,Method,Route,Path,Reason,User Agent,Duration ms,Request ID,Details\n");
    for row in &rows {
        let details = serde_json::to_string(&row.details).unwrap_or_default();
        let cells = [
            row.id.to_string(),
            row.created_at.to_rfc3339(),
            row.event_version.to_string(),
            row.source.clone(),
            row.category.clone(),
            row.action.clone(),
            row.operation.clone(),
            row.severity.clone(),
            row.outcome.clone(),
            row.status_code.to_string(),
            row.actor_kind.clone(),
            row.actor_user_id
                .map(|id| id.to_string())
                .unwrap_or_default(),
            row.actor_username.clone(),
            row.actor_role.clone(),
            row.target_type.clone(),
            row.target_id.clone(),
            row.target_label.clone(),
            row.client_ip.clone(),
            row.method.clone(),
            row.route.clone(),
            row.path.clone(),
            row.reason.clone(),
            row.user_agent.clone(),
            row.duration_ms
                .map(|value| value.to_string())
                .unwrap_or_default(),
            row.request_id.clone(),
            details,
        ];
        csv.push_str(
            &cells
                .iter()
                .map(|cell| csv_cell(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        csv.push('\n');
    }

    let filename = format!("hgoj-audit-logs-{}.csv", Utc::now().format("%Y%m%d-%H%M%S"));
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(disposition) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
    {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, disposition);
    }
    if truncated {
        response
            .headers_mut()
            .insert("x-audit-export-truncated", HeaderValue::from_static("1"));
    }
    Ok(response)
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/audit-logs/prune",
    tag = "Admin",
    request_body = PruneAuditLogsRequest,
    responses((status = 200, body = PruneAuditLogsResponse))
)]
pub async fn admin_prune_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PruneAuditLogsRequest>,
) -> ApiResult<Json<PruneAuditLogsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if !(1..=3650).contains(&req.before_days) {
        return Err(AppError::validation("清理天数需在 1 到 3650 之间", None).into());
    }
    let category = req
        .category
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let source = req
        .source
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if category.is_some_and(|value| value.chars().count() > 64)
        || source.is_some_and(|value| value.chars().count() > 64)
    {
        return Err(AppError::validation("审计筛选值长度不能超过 64 个字符", None).into());
    }
    let deleted =
        hgoj_db::audit::prune_audit_logs(&state.pool, req.before_days as i32, category, source)
            .await?;
    Ok(Json(PruneAuditLogsResponse {
        deleted: deleted as i64,
    }))
}

fn csv_cell(value: &str) -> String {
    let formula_risk = matches!(value.chars().next(), Some('=' | '+' | '-' | '@'));
    let mut cell = if formula_risk {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if cell.contains([',', '"', '\n', '\r']) {
        cell = format!("\"{}\"", cell.replace('"', "\"\""));
    }
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_with_range(from: DateTime<Utc>, to: DateTime<Utc>) -> ListAuditLogsQuery {
        ListAuditLogsQuery {
            from: Some(from),
            to: Some(to),
            ..Default::default()
        }
    }

    #[test]
    fn rejects_reversed_time_range() {
        let now = Utc::now();
        let query = query_with_range(now, now - chrono::Duration::seconds(1));
        assert!(validate_query(&query).is_err());
        let ok = query_with_range(now - chrono::Duration::seconds(1), now);
        assert!(validate_query(&ok).is_ok());
    }

    #[test]
    fn rejects_overlong_filters() {
        let query = ListAuditLogsQuery {
            q: Some("x".repeat(101)),
            ..Default::default()
        };
        assert!(validate_query(&query).is_err());
        let actor = ListAuditLogsQuery {
            actor: Some("a".repeat(65)),
            ..Default::default()
        };
        assert!(validate_query(&actor).is_err());
        let label = ListAuditLogsQuery {
            target_label: Some("x".repeat(129)),
            ..Default::default()
        };
        assert!(validate_query(&label).is_err());
    }

    #[test]
    fn csv_cell_escapes_commas_quotes_and_formulas() {
        assert_eq!(csv_cell("plain"), "plain");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("@cmd"), "'@cmd");
        assert_eq!(csv_cell("-1"), "'-1");
    }

    #[test]
    fn clean_trims_and_drops_blank_values() {
        assert_eq!(clean(&Some("  auth ".to_string())), Some("auth"));
        assert_eq!(clean(&Some("   ".to_string())), None);
        assert_eq!(clean(&None), None);
    }

    #[test]
    fn build_filter_normalizes_pagination() {
        let query = ListAuditLogsQuery {
            page: Some(-5),
            page_size: Some(500),
            category: Some(" auth ".to_string()),
            ..Default::default()
        };
        let filter = build_filter(&query);
        assert_eq!(filter.page, 1);
        assert_eq!(filter.page_size, 100);
        assert_eq!(filter.category, Some("auth"));
    }

    #[test]
    fn build_export_filter_preserves_full_export_limit_plus_one() {
        let query = ListAuditLogsQuery {
            page: Some(3),
            page_size: Some(20),
            category: Some("admin".to_string()),
            ..Default::default()
        };
        let filter = build_export_filter(&query);
        assert_eq!(filter.page, 1);
        assert_eq!(filter.page_size, EXPORT_ROW_LIMIT + 1);
        assert_eq!(filter.max_page_size, Some(EXPORT_ROW_LIMIT + 1));
        assert_eq!(filter.normalized_page_size(), EXPORT_ROW_LIMIT + 1);
        assert_eq!(filter.category, Some("admin"));
    }
}
