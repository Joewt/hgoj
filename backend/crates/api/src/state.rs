use crate::security::RateLimiter;
use hgoj_domain::SubmissionEvent;
use sqlx::postgres::PgListener;
use sqlx::PgPool;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{debug, warn};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub problems_data_dir: PathBuf,
    pub cookie_secure: bool,
    pub event_tx: broadcast::Sender<SubmissionEvent>,
    pub rate_limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(pool: PgPool, problems_data_dir: PathBuf, cookie_secure: bool) -> Self {
        let (event_tx, _) = broadcast::channel(512);
        Self {
            pool,
            problems_data_dir,
            cookie_secure,
            event_tx,
            rate_limiter: Arc::new(RateLimiter::new()),
        }
    }

    /// Spawn background PostgreSQL LISTEN task to fan out judge updates to SSE subscribers.
    pub fn spawn_event_listener(&self) {
        let pool = self.pool.clone();
        let tx = self.event_tx.clone();
        tokio::spawn(async move {
            loop {
                match PgListener::connect_with(&pool).await {
                    Ok(mut listener) => {
                        if let Err(e) = listener.listen("submission_events").await {
                            warn!(error = %e, "Failed to LISTEN submission_events");
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            continue;
                        }
                        while let Ok(notification) = listener.recv().await {
                            match serde_json::from_str::<SubmissionEvent>(notification.payload()) {
                                Ok(ev) => {
                                    debug!(submission_id = ev.id, status = ?ev.status, "Broadcasting submission event");
                                    let _ = tx.send(ev);
                                }
                                Err(e) => {
                                    warn!(error = %e, "Invalid submission_events JSON payload");
                                }
                            }
                        }
                    }
                    Err(e) => {
                        warn!(error = %e, "PgListener for submission_events failed, retrying");
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                }
            }
        });
    }
}
