use crate::judge_hub::JudgeHub;
use crate::redis_bus::RedisBus;
use crate::security::RateLimiter;
use sqlx::PgPool;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub problems_data_dir: PathBuf,
    pub cookie_secure: bool,
    pub redis: RedisBus,
    pub judge_hub: JudgeHub,
    pub rate_limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(
        pool: PgPool,
        problems_data_dir: PathBuf,
        cookie_secure: bool,
        redis: RedisBus,
        bootstrap_judge_token: Option<String>,
        sim_enabled: bool,
        sim_threshold: i16,
    ) -> Self {
        let rate_limiter = Arc::new(RateLimiter::new(Some(redis.clone())));
        let judge_hub = JudgeHub::new(
            pool.clone(),
            redis.clone(),
            bootstrap_judge_token,
            sim_enabled,
            sim_threshold,
        );
        Self {
            pool,
            problems_data_dir,
            cookie_secure,
            redis,
            judge_hub,
            rate_limiter,
        }
    }

    /// Spawn background Redis subscriber and JudgeHub coordination tasks.
    pub fn spawn_background_services(&self) {
        self.redis.spawn_subscriber();
        self.judge_hub.spawn_background_tasks();
    }
}
