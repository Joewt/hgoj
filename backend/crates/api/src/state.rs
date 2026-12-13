use crate::audit::AuditRecorder;
use crate::judge_hub::JudgeHub;
use crate::mail::otp::EmailOtpStore;
use crate::mail::router::EmailRouter;
use crate::passkey::config::WebAuthnService;
use crate::passkey::store::PasskeyStateStore;
use crate::redis_bus::RedisBus;
use crate::security::RateLimiter;
use crate::storage::{StorageKeyring, StorageManager};
use crate::turnstile::TurnstileVerifier;
use sqlx::PgPool;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub problems_data_dir: PathBuf,
    pub storage: Arc<StorageManager>,
    pub cookie_secure: bool,
    pub redis: RedisBus,
    pub judge_hub: JudgeHub,
    pub audit: Arc<AuditRecorder>,
    pub rate_limiter: Arc<RateLimiter>,
    pub mailer: Arc<EmailRouter>,
    pub email_otp: Arc<EmailOtpStore>,
    pub turnstile: Arc<TurnstileVerifier>,
    pub passkey: Option<Arc<WebAuthnService>>,
    pub passkey_store: Arc<PasskeyStateStore>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pool: PgPool,
        problems_data_dir: PathBuf,
        assets_data_dir: PathBuf,
        cookie_secure: bool,
        redis: RedisBus,
        bootstrap_judge_token: Option<String>,
        sim_enabled: bool,
        sim_threshold: i16,
        mailer: Arc<EmailRouter>,
        turnstile: Arc<TurnstileVerifier>,
        passkey: Option<Arc<WebAuthnService>>,
    ) -> Self {
        let rate_limiter = Arc::new(RateLimiter::new(Some(redis.clone())));
        let email_otp = Arc::new(EmailOtpStore::new(Some(redis.clone())));
        let passkey_store = Arc::new(PasskeyStateStore::new(Some(redis.clone())));
        let judge_hub = JudgeHub::new(
            pool.clone(),
            redis.clone(),
            bootstrap_judge_token,
            sim_enabled,
            sim_threshold,
        );
        let audit = Arc::new(AuditRecorder::new(pool.clone()));
        let storage = Arc::new(
            StorageManager::new(assets_data_dir, StorageKeyring::from_env())
                .expect("failed to initialise local asset storage"),
        );
        Self {
            pool,
            problems_data_dir,
            storage,
            cookie_secure,
            redis,
            judge_hub,
            audit,
            rate_limiter,
            mailer,
            email_otp,
            turnstile,
            passkey,
            passkey_store,
        }
    }

    /// Spawn background Redis subscriber and JudgeHub coordination tasks.
    pub fn spawn_background_services(&self) {
        self.redis.spawn_subscriber();
        self.judge_hub.spawn_background_tasks();

        let pool = self.pool.clone();
        let storage = self.storage.clone();
        let mut storage_updates = self.redis.storage_config_tx.subscribe();
        {
            let pool = pool.clone();
            let storage = storage.clone();
            tokio::spawn(async move {
                while storage_updates.recv().await.is_ok() {
                    if let Err(error) = storage.reload(&pool).await {
                        tracing::warn!(error = %error, "storage config reload after pub/sub failed");
                    }
                }
            });
        }
        crate::storage::migration::spawn_worker(self.clone());
        let cleanup_state = self.clone();
        tokio::spawn(async move {
            // Startup pass, then daily retention/unbound/pending-avatar cleanup.
            crate::storage::service::run_daily_cleanup(&cleanup_state).await;
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(86_400));
            interval.tick().await;
            loop {
                interval.tick().await;
                crate::storage::service::run_daily_cleanup(&cleanup_state).await;
            }
        });
        tokio::spawn(async move {
            crate::storage::initialise_storage(&pool, &storage).await;
            // 60s TTL fallback for settings changed on another replica without a pub/sub message.
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            interval.tick().await;
            loop {
                interval.tick().await;
                if let Err(error) = storage.reload(&pool).await {
                    tracing::warn!(error = %error, "periodic storage config reload failed");
                }
            }
        });
    }
}
