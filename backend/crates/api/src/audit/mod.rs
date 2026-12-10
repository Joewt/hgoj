//! Generic audit pipeline: event construction, auth-event helpers, HTTP middleware and writer.

pub mod middleware;
pub mod recorder;
pub mod registry;
pub mod retention;

pub use middleware::audit_middleware;
pub use recorder::AuditRecorder;
pub use retention::{AuditRetentionView, RetentionPolicy};

use crate::auth_extract::client_ip;
use crate::error::ApiError;
use crate::state::AppState;
use axum::http::{header, HeaderMap};
use axum::response::Response;
use hgoj_db::models::UserRow;
use hgoj_domain::{
    AuditActor, AuditCategory, AuditEvent, AuditOutcome, AuditRequestContext, AuditSeverity,
    AuditTarget, UserRole,
};
use serde_json::Value;
use uuid::Uuid;

/// Response extension used by auth wrappers to pass the authenticated actor back out of a handler.
#[derive(Debug, Clone)]
pub struct AuditedActor(pub AuditActor);

impl AuditedActor {
    pub fn new(actor: AuditActor) -> Self {
        Self(actor)
    }
}

pub fn role_str(role: UserRole) -> &'static str {
    match role {
        UserRole::User => "user",
        UserRole::Teacher => "teacher",
        UserRole::Admin => "admin",
    }
}

pub fn actor_from_user(user: &UserRow) -> AuditActor {
    AuditActor::user(user.id, user.username.clone(), role_str(user.role))
}

/// Truncate by characters (not bytes) and strip control characters that could break log lines.
pub fn sanitize_text(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .take(max_chars)
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect()
}

pub fn request_context(
    headers: &HeaderMap,
    method: &str,
    path: &str,
    route: &str,
    status_code: u16,
    duration_ms: Option<i32>,
) -> AuditRequestContext {
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");

    AuditRequestContext {
        method: sanitize_text(method, 16),
        path: sanitize_text(path, 512),
        route: sanitize_text(route, 256),
        status_code: i32::from(status_code),
        client_ip: sanitize_text(&client_ip(headers), 64),
        user_agent: sanitize_text(user_agent, 512),
        duration_ms,
        request_id: Uuid::new_v4().to_string(),
    }
}

pub fn severity_for(outcome: AuditOutcome, status_code: u16) -> AuditSeverity {
    match outcome {
        AuditOutcome::Success => AuditSeverity::Info,
        AuditOutcome::Denied => AuditSeverity::Warning,
        AuditOutcome::Failure if status_code >= 500 => AuditSeverity::Critical,
        AuditOutcome::Failure => AuditSeverity::Warning,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AuthAuditSpec {
    pub method: &'static str,
    pub action: &'static str,
    pub operation: &'static str,
    pub route: &'static str,
}

/// Record the outcome of a wrapped auth handler from owned values so the handler future
/// never holds a non-Sync HTTP response across an await point.
/// Extract owned audit fields from a handler result before any await point.
pub fn auth_result_summary(
    result: &Result<Response, ApiError>,
) -> (u16, String, Option<AuditActor>) {
    match result {
        Ok(response) => (
            response.status().as_u16(),
            String::new(),
            response
                .extensions()
                .get::<AuditedActor>()
                .map(|actor| actor.0.clone()),
        ),
        Err(error) => {
            let (status, envelope) = error.0.status_and_envelope();
            (status, envelope.error.code, None)
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn record_auth_result(
    state: &AppState,
    headers: &HeaderMap,
    spec: AuthAuditSpec,
    fallback_actor: Option<AuditActor>,
    details: Value,
    status_code: u16,
    reason: String,
    response_actor: Option<AuditActor>,
) {
    let outcome = AuditOutcome::from_status(status_code);
    let actor = response_actor
        .or(fallback_actor)
        .unwrap_or_else(AuditActor::anonymous);
    record_auth_event(
        state,
        headers,
        spec,
        outcome,
        status_code,
        reason,
        actor,
        details,
    )
    .await;
}

/// Record a successful auth event from a handler returning JSON instead of `Response`.
pub async fn record_auth_success(
    state: &AppState,
    headers: &HeaderMap,
    spec: AuthAuditSpec,
    actor: AuditActor,
    status_code: u16,
    details: Value,
) {
    record_auth_event(
        state,
        headers,
        spec,
        AuditOutcome::Success,
        status_code,
        String::new(),
        actor,
        details,
    )
    .await;
}

#[allow(clippy::too_many_arguments)]
async fn record_auth_event(
    state: &AppState,
    headers: &HeaderMap,
    spec: AuthAuditSpec,
    outcome: AuditOutcome,
    status_code: u16,
    reason: String,
    actor: AuditActor,
    details: Value,
) {
    let target_id = actor.user_id.map(|id| id.to_string()).unwrap_or_default();
    let event = AuditEvent::new(
        AuditCategory::Auth,
        spec.action,
        spec.operation,
        outcome,
        severity_for(outcome, status_code),
    )
    .with_actor(actor)
    .with_target(AuditTarget::new("user", target_id))
    .with_request(request_context(
        headers,
        spec.method,
        spec.route,
        spec.route,
        status_code,
        None,
    ))
    .with_reason(reason)
    .with_details(details);

    state.audit.record(event).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn sanitize_text_truncates_and_replaces_controls() {
        assert_eq!(sanitize_text("a\nb\tc", 32), "a b c");
        assert_eq!(sanitize_text("abcdef", 3), "abc");
        assert_eq!(sanitize_text("中文测试", 2), "中文");
    }

    #[test]
    fn request_context_extracts_ip_and_user_agent() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::USER_AGENT,
            HeaderValue::from_static("hgoj-test/1.0"),
        );
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.9, 10.0.0.1"),
        );
        let context = request_context(
            &headers,
            "POST",
            "/api/v1/admin/tags",
            "/api/v1/admin/tags",
            201,
            Some(12),
        );
        assert_eq!(context.client_ip, "203.0.113.9");
        assert_eq!(context.user_agent, "hgoj-test/1.0");
        assert_eq!(context.status_code, 201);
        assert_eq!(context.duration_ms, Some(12));
        assert!(!context.request_id.is_empty());
    }

    #[test]
    fn severity_escalates_for_denials_and_server_errors() {
        assert_eq!(
            severity_for(AuditOutcome::Success, 200),
            AuditSeverity::Info
        );
        assert_eq!(
            severity_for(AuditOutcome::Denied, 403),
            AuditSeverity::Warning
        );
        assert_eq!(
            severity_for(AuditOutcome::Failure, 422),
            AuditSeverity::Warning
        );
        assert_eq!(
            severity_for(AuditOutcome::Failure, 500),
            AuditSeverity::Critical
        );
    }
}
