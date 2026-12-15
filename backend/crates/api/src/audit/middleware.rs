//! HTTP middleware that records admin mutations without touching every handler.

use std::collections::BTreeMap;
use std::time::Instant;

use axum::extract::{MatchedPath, Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use hgoj_domain::{AuditActor, AuditEvent, AuditOutcome, AuditSeverity, AuditTarget};
use serde_json::json;
use tracing::warn;

use crate::audit::{actor_from_user, registry, request_context, sanitize_text};
use crate::auth_extract::load_session_context;
use crate::state::AppState;

const ADMIN_PREFIX: &str = "/api/v1/admin/";
const CLASSES_PREFIX: &str = "/api/v1/classes";
const AUDIT_EXPORT_ROUTE: &str = "/api/v1/admin/audit-logs/export";

/// Whether an admin or class management request should produce an audit record.
pub fn should_audit(method: &Method, route: &str) -> bool {
    if route == AUDIT_EXPORT_ROUTE {
        return method.as_str() == "GET";
    }
    let is_mutation = !matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS");
    if !is_mutation {
        return false;
    }
    if route.starts_with(ADMIN_PREFIX) {
        return true;
    }
    if route.starts_with(CLASSES_PREFIX)
        && route != "/api/v1/classes/join"
        && route != "/api/v1/classes/join/{token}"
    {
        return true;
    }
    false
}

/// Pair route template segments with real path segments in template order.
pub fn extract_ordered_path_params(route: &str, path: &str) -> Vec<(String, String)> {
    let route_parts: Vec<&str> = route.split('/').collect();
    let path_parts: Vec<&str> = path.split('/').collect();
    let mut params = Vec::new();
    for (template, actual) in route_parts.iter().zip(path_parts.iter()) {
        if let Some(name) = template
            .strip_prefix('{')
            .and_then(|value| value.strip_suffix('}'))
        {
            params.push((name.to_string(), sanitize_text(actual, 128)));
        }
    }
    params
}

/// Pair route template segments with real path segments to recover `{id}`-style parameters.
pub fn extract_path_params(route: &str, path: &str) -> BTreeMap<String, String> {
    extract_ordered_path_params(route, path)
        .into_iter()
        .collect()
}

pub async fn audit_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let Some(route) = request
        .extensions()
        .get::<MatchedPath>()
        .map(|matched| matched.as_str().to_string())
    else {
        return next.run(request).await;
    };

    if !should_audit(&method, &route) {
        return next.run(request).await;
    }

    let headers = request.headers().clone();
    let actor = match load_session_context(&state, &headers).await {
        Ok(context) => context.user.as_ref().map(actor_from_user),
        Err(error) => {
            warn!(error = %error, "failed to load session for audit middleware");
            None
        }
    };
    let started = Instant::now();
    let response = next.run(request).await;
    let elapsed = started.elapsed().as_millis().min(i32::MAX as u128) as i32;
    let status = response.status();
    let outcome = AuditOutcome::from_status(status.as_u16());
    let action = registry::resolve(&method, &route);
    let ordered_params = extract_ordered_path_params(&route, &path);
    let target_id = ordered_params
        .first()
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let path_params: BTreeMap<String, String> = ordered_params.into_iter().collect();
    let reason = if outcome == AuditOutcome::Success {
        String::new()
    } else {
        format!("http_{}", status.as_u16())
    };

    let request_context = request_context(
        &headers,
        method.as_str(),
        &path,
        &route,
        status.as_u16(),
        Some(elapsed),
    );
    let severity = match outcome {
        AuditOutcome::Success => action.severity,
        AuditOutcome::Denied => AuditSeverity::Warning,
        AuditOutcome::Failure if status.as_u16() >= 500 => AuditSeverity::Critical,
        AuditOutcome::Failure => AuditSeverity::Warning,
    };

    let event = AuditEvent::new(
        action.category,
        action.action.clone(),
        action.operation.clone(),
        outcome,
        severity,
    )
    .with_actor(actor.unwrap_or_else(AuditActor::anonymous))
    .with_target(AuditTarget::new(action.target_type.clone(), target_id))
    .with_request(request_context)
    .with_reason(reason)
    .with_details(json!({
        "path_params": path_params,
        "registered_action": action.registered,
        "severity_override": action.severity.as_str(),
    }));

    state.audit.record(event).await;
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::sanitize_text;

    #[test]
    fn audits_admin_mutations_and_export_only() {
        assert!(should_audit(&Method::POST, "/api/v1/admin/problems"));
        assert!(should_audit(&Method::PATCH, "/api/v1/admin/settings"));
        assert!(should_audit(&Method::DELETE, "/api/v1/admin/tags/{id}"));
        assert!(should_audit(&Method::GET, AUDIT_EXPORT_ROUTE));
        assert!(!should_audit(&Method::GET, "/api/v1/admin/problems"));
        assert!(!should_audit(&Method::GET, "/api/v1/admin/audit-logs"));
        assert!(!should_audit(&Method::POST, "/api/v1/problems"));
    }

    #[test]
    fn extracts_route_parameters_in_template_order() {
        let params = extract_path_params(
            "/api/v1/admin/contests/{id}/participants/{user_id}",
            "/api/v1/admin/contests/17/participants/42",
        );
        assert_eq!(params.get("id").map(String::as_str), Some("17"));
        assert_eq!(params.get("user_id").map(String::as_str), Some("42"));

        let none = extract_path_params("/api/v1/admin/settings", "/api/v1/admin/settings");
        assert!(none.is_empty());
    }

    #[test]
    fn target_id_uses_first_parameter_in_template_order() {
        let ordered = extract_ordered_path_params(
            "/api/v1/admin/judges/{node_id}/actions/{action_id}",
            "/api/v1/admin/judges/worker-1/actions/act-9",
        );
        assert_eq!(
            ordered.first().map(|(k, v)| (k.as_str(), v.as_str())),
            Some(("node_id", "worker-1"))
        );
        assert_eq!(ordered.len(), 2);
    }

    #[test]
    fn sanitize_keeps_audit_fields_bounded() {
        assert_eq!(sanitize_text(&"x".repeat(600), 512).len(), 512);
    }
}
