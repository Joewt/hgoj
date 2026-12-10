//! Best-effort, source-agnostic audit writer.
//!
//! Producers only build an [`AuditEvent`]; this layer owns persistence and can later fan out
//! to additional sinks (SIEM/OTLP/stream) without changing middleware or handlers.

use hgoj_domain::AuditEvent;
use sqlx::PgPool;
use tracing::warn;

#[derive(Clone)]
pub struct AuditRecorder {
    pool: PgPool,
}

impl AuditRecorder {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Persist an event. Failures are logged and never propagate to the caller.
    pub async fn record(&self, event: AuditEvent) {
        if let Err(error) = hgoj_db::audit::insert_audit_event(&self.pool, &event).await {
            warn!(
                audit_action = %event.action,
                audit_category = %event.category.as_str(),
                audit_outcome = %event.outcome.as_str(),
                error = %error,
                "failed to persist audit event"
            );
        }
    }
}
