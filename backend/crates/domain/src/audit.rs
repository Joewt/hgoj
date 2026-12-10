//! Generic, IO-free audit event model shared by API, judge, desktop and future producers.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// High-level audit stream. New categories are added in code without a database migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditCategory {
    Admin,
    Auth,
    Security,
    System,
    Judge,
    Desktop,
    Other,
}

impl AuditCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Auth => "auth",
            Self::Security => "security",
            Self::System => "system",
            Self::Judge => "judge",
            Self::Desktop => "desktop",
            Self::Other => "other",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "admin" => Some(Self::Admin),
            "auth" => Some(Self::Auth),
            "security" => Some(Self::Security),
            "system" => Some(Self::System),
            "judge" => Some(Self::Judge),
            "desktop" => Some(Self::Desktop),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// Terminal result of an audited operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    Success,
    Failure,
    Denied,
}

impl AuditOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Denied => "denied",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "success" => Some(Self::Success),
            "failure" => Some(Self::Failure),
            "denied" => Some(Self::Denied),
            _ => None,
        }
    }

    /// Map an HTTP status to an audit outcome.
    pub fn from_status(status: u16) -> Self {
        match status {
            200..=299 => Self::Success,
            401 | 403 => Self::Denied,
            _ => Self::Failure,
        }
    }
}

/// Operational importance, used for filtering and UI emphasis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "info" => Some(Self::Info),
            "warning" => Some(Self::Warning),
            "critical" => Some(Self::Critical),
            _ => None,
        }
    }
}

/// Origin of an audit event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSource {
    Web,
    Api,
    Judge,
    Desktop,
    System,
}

impl AuditSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Api => "api",
            Self::Judge => "judge",
            Self::Desktop => "desktop",
            Self::System => "system",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "web" => Some(Self::Web),
            "api" => Some(Self::Api),
            "judge" => Some(Self::Judge),
            "desktop" => Some(Self::Desktop),
            "system" => Some(Self::System),
            _ => None,
        }
    }
}

/// Kind of principal that produced an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditActorKind {
    User,
    System,
    Judge,
    ApiToken,
    Anonymous,
}

impl AuditActorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::System => "system",
            Self::Judge => "judge",
            Self::ApiToken => "api_token",
            Self::Anonymous => "anonymous",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "user" => Some(Self::User),
            "system" => Some(Self::System),
            "judge" => Some(Self::Judge),
            "api_token" => Some(Self::ApiToken),
            "anonymous" => Some(Self::Anonymous),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditActor {
    pub kind: AuditActorKind,
    pub user_id: Option<i64>,
    pub username: String,
    pub role: String,
}

impl Default for AuditActor {
    fn default() -> Self {
        Self::anonymous()
    }
}

impl AuditActor {
    pub fn anonymous() -> Self {
        Self {
            kind: AuditActorKind::Anonymous,
            user_id: None,
            username: String::new(),
            role: String::new(),
        }
    }

    pub fn user(user_id: i64, username: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            kind: AuditActorKind::User,
            user_id: Some(user_id),
            username: username.into(),
            role: role.into(),
        }
    }

    pub fn system() -> Self {
        Self {
            kind: AuditActorKind::System,
            user_id: None,
            username: "system".to_string(),
            role: "system".to_string(),
        }
    }

    pub fn judge(node_id: impl Into<String>) -> Self {
        Self {
            kind: AuditActorKind::Judge,
            user_id: None,
            username: node_id.into(),
            role: "judge".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AuditTarget {
    pub target_type: String,
    pub target_id: String,
    pub label: String,
}

impl AuditTarget {
    pub fn new(target_type: impl Into<String>, target_id: impl Into<String>) -> Self {
        Self {
            target_type: target_type.into(),
            target_id: target_id.into(),
            label: String::new(),
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AuditRequestContext {
    pub method: String,
    pub path: String,
    pub route: String,
    pub status_code: i32,
    pub client_ip: String,
    pub user_agent: String,
    pub duration_ms: Option<i32>,
    pub request_id: String,
}

impl AuditRequestContext {
    pub fn new(
        method: impl Into<String>,
        path: impl Into<String>,
        route: impl Into<String>,
    ) -> Self {
        Self {
            method: method.into(),
            path: path.into(),
            route: route.into(),
            status_code: 0,
            client_ip: String::new(),
            user_agent: String::new(),
            duration_ms: None,
            request_id: String::new(),
        }
    }
}

/// A single, source-agnostic audit event. Producers should use the builder helpers
/// so new fields can be added without updating every call site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEvent {
    /// Schema version of the event; bump when the shape changes.
    pub event_version: u16,
    pub source: AuditSource,
    pub category: AuditCategory,
    pub action: String,
    pub operation: String,
    pub severity: AuditSeverity,
    pub outcome: AuditOutcome,
    /// Stable failure/denial reason code (for example `invalid_credentials`).
    pub reason: String,
    pub actor: AuditActor,
    pub target: AuditTarget,
    pub request: Option<AuditRequestContext>,
    pub details: serde_json::Value,
    pub occurred_at: DateTime<Utc>,
}

pub const AUDIT_EVENT_VERSION: u16 = 1;

impl AuditEvent {
    pub fn new(
        category: AuditCategory,
        action: impl Into<String>,
        operation: impl Into<String>,
        outcome: AuditOutcome,
        severity: AuditSeverity,
    ) -> Self {
        Self {
            event_version: AUDIT_EVENT_VERSION,
            source: AuditSource::Web,
            category,
            action: action.into(),
            operation: operation.into(),
            severity,
            outcome,
            reason: String::new(),
            actor: AuditActor::anonymous(),
            target: AuditTarget::default(),
            request: None,
            details: serde_json::json!({}),
            occurred_at: Utc::now(),
        }
    }

    pub fn with_source(mut self, source: AuditSource) -> Self {
        self.source = source;
        self
    }

    pub fn with_actor(mut self, actor: AuditActor) -> Self {
        self.actor = actor;
        self
    }

    pub fn with_target(mut self, target: AuditTarget) -> Self {
        self.target = target;
        self
    }

    pub fn with_request(mut self, request: AuditRequestContext) -> Self {
        self.request = Some(request);
        self
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = details;
        self
    }

    pub fn with_severity(mut self, severity: AuditSeverity) -> Self {
        self.severity = severity;
        self
    }

    pub fn with_outcome(mut self, outcome: AuditOutcome) -> Self {
        self.outcome = outcome;
        self
    }

    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = reason.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_string_round_trips() {
        for value in [
            AuditCategory::Admin,
            AuditCategory::Auth,
            AuditCategory::System,
            AuditCategory::Judge,
        ] {
            assert_eq!(AuditCategory::from_code(value.as_str()), Some(value));
        }
        for value in [
            AuditOutcome::Success,
            AuditOutcome::Failure,
            AuditOutcome::Denied,
        ] {
            assert_eq!(AuditOutcome::from_code(value.as_str()), Some(value));
        }
        for value in [
            AuditSeverity::Info,
            AuditSeverity::Warning,
            AuditSeverity::Critical,
        ] {
            assert_eq!(AuditSeverity::from_code(value.as_str()), Some(value));
        }
        for value in [AuditSource::Web, AuditSource::Judge, AuditSource::Desktop] {
            assert_eq!(AuditSource::from_code(value.as_str()), Some(value));
        }
        for value in [
            AuditActorKind::User,
            AuditActorKind::System,
            AuditActorKind::Judge,
        ] {
            assert_eq!(AuditActorKind::from_code(value.as_str()), Some(value));
        }
        assert_eq!(AuditCategory::from_code("unknown-category"), None);
    }

    #[test]
    fn outcome_maps_http_status() {
        assert_eq!(AuditOutcome::from_status(200), AuditOutcome::Success);
        assert_eq!(AuditOutcome::from_status(201), AuditOutcome::Success);
        assert_eq!(AuditOutcome::from_status(401), AuditOutcome::Denied);
        assert_eq!(AuditOutcome::from_status(403), AuditOutcome::Denied);
        assert_eq!(AuditOutcome::from_status(422), AuditOutcome::Failure);
        assert_eq!(AuditOutcome::from_status(500), AuditOutcome::Failure);
    }

    #[test]
    fn builder_sets_defaults_and_extensions() {
        let event = AuditEvent::new(
            AuditCategory::Admin,
            "problem_update",
            "update",
            AuditOutcome::Success,
            AuditSeverity::Info,
        )
        .with_actor(AuditActor::user(7, "alice", "teacher"))
        .with_target(AuditTarget::new("problem", "42").with_label("A+B"))
        .with_source(AuditSource::Api)
        .with_details(serde_json::json!({ "path_params": { "id": "42" } }));

        assert_eq!(event.event_version, AUDIT_EVENT_VERSION);
        assert_eq!(event.source, AuditSource::Api);
        assert_eq!(event.actor.kind, AuditActorKind::User);
        assert_eq!(event.actor.user_id, Some(7));
        assert_eq!(event.target.label, "A+B");
        assert_eq!(event.details["path_params"]["id"], "42");
        assert!(event.request.is_none());
    }

    #[test]
    fn event_serializes_with_open_string_values() {
        let event = AuditEvent::new(
            AuditCategory::Judge,
            "judge_job_failed",
            "job_failed",
            AuditOutcome::Failure,
            AuditSeverity::Critical,
        )
        .with_source(AuditSource::Judge)
        .with_actor(AuditActor::judge("node-1"));
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["category"], "judge");
        assert_eq!(json["source"], "judge");
        assert_eq!(json["actor"]["kind"], "judge");
    }
}
