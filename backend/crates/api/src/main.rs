use anyhow::Result;
use hgoj_api::redis_bus::RedisBus;
use hgoj_api::routes::build_router;
use hgoj_api::state::AppState;
use std::path::PathBuf;
use std::time::Duration;
use tracing::{info, warn};

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_bool(key: &str, default: bool) -> bool {
    std::env::var(key)
        .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(default)
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env_or("RUST_LOG", "info,hgoj_api=debug,tower_http=info"))
        .init();

    let database_url = env_or("DATABASE_URL", "postgres://hgoj:hgoj@127.0.0.1:5432/hgoj");
    let redis_url = std::env::var("REDIS_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let bind_addr = env_or("BIND_ADDR", "0.0.0.0:8080");
    let problems_data_dir = PathBuf::from(env_or("PROBLEMS_DATA_DIR", "/data/problems"));
    let assets_data_dir = PathBuf::from(env_or("ASSETS_DATA_DIR", "/data/assets"));
    let cookie_secure = env_bool("COOKIE_SECURE", false);
    let bootstrap_judge_token = std::env::var("JUDGE_BOOTSTRAP_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let sim_enabled = env_bool("JUDGE_SIM_ENABLE", true);
    let sim_threshold: i16 = env_or("JUDGE_SIM_THRESHOLD", "75").parse().unwrap_or(75);

    std::fs::create_dir_all(&problems_data_dir)?;
    std::fs::create_dir_all(&assets_data_dir)?;

    let pool = hgoj_db::connect_pool(&database_url, 20).await?;
    hgoj_db::run_migrations(&pool).await?;

    // Optional bootstrap admin ONLY when zero admins exist and non-empty env vars are explicitly provided
    if let (Ok(admin_user), Ok(admin_email), Ok(admin_pass)) = (
        std::env::var("INIT_ADMIN_USERNAME"),
        std::env::var("INIT_ADMIN_EMAIL"),
        std::env::var("INIT_ADMIN_PASSWORD"),
    ) {
        if !admin_user.trim().is_empty()
            && !admin_email.trim().is_empty()
            && !admin_pass.is_empty()
            && hgoj_db::users::count_admins(&pool).await? == 0
        {
            let hash = hgoj_api::security::hash_password(&admin_pass)?;
            hgoj_db::users::create_user(
                &pool,
                hgoj_db::users::CreateUserInput {
                    username: &admin_user,
                    email: &admin_email,
                    email_verified: true,
                    password_hash: &hash,
                    nickname: "Administrator",
                    school: None,
                    role: hgoj_domain::UserRole::Admin,
                },
            )
            .await?;
            info!(username = %admin_user, "Bootstrapped initial admin user on empty database");
        }
    }

    let mail_config = hgoj_api::mail::config::MailConfig::from_env()?;
    let mailer = std::sync::Arc::new(hgoj_api::mail::router::EmailRouter::from_config(
        &mail_config,
    )?);
    let turnstile_config = hgoj_api::turnstile::TurnstileConfig::from_env();
    let turnstile = std::sync::Arc::new(hgoj_api::turnstile::TurnstileVerifier::from_config(
        turnstile_config,
    )?);
    let passkey = match hgoj_api::passkey::config::WebAuthnConfig::from_env()? {
        Some(cfg) => {
            let svc = hgoj_api::passkey::config::WebAuthnService::from_config(cfg)?;
            info!(
                rp_id = %svc.rp_id(),
                origins = ?svc.rp_origins(),
                "WebAuthn / Passkey service initialized"
            );
            Some(std::sync::Arc::new(svc))
        }
        None => {
            info!("WebAuthn / Passkey disabled (WEBAUTHN_RP_ID / WEBAUTHN_RP_ORIGINS not set)");
            None
        }
    };

    let redis = RedisBus::connect(redis_url).await;
    let state = AppState::new(
        pool.clone(),
        problems_data_dir,
        assets_data_dir,
        cookie_secure,
        redis,
        bootstrap_judge_token,
        sim_enabled,
        sim_threshold,
        mailer,
        turnstile,
        passkey,
    );
    state.spawn_background_services();

    // Periodic expired session cleanup
    {
        let pool_cleanup = pool.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(3600));
            loop {
                interval.tick().await;
                if let Err(e) = hgoj_db::sessions::purge_expired_sessions(&pool_cleanup).await {
                    warn!(error = %e, "Failed to purge expired sessions");
                }
            }
        });
    }

    // Periodic audit retention (global default + per-category overrides).
    let retention = hgoj_api::audit::retention::RetentionPolicy::from_env();
    if retention.is_enabled() {
        let pool_audit = pool.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(86_400));
            loop {
                interval.tick().await;
                match hgoj_api::audit::retention::prune_all_categories(&pool_audit, &retention)
                    .await
                {
                    Ok(rows) => info!(categories = rows.len(), "audit retention pass completed"),
                    Err(error) => warn!(error = %error, "failed to prune audit logs"),
                }
            }
        });
    }

    // Periodic notification retention cleanup (NOTIFICATION_RETENTION_DAYS, default 90; 0 disables).
    let notif_retention_days = hgoj_domain::parse_notification_retention_days(
        std::env::var("NOTIFICATION_RETENTION_DAYS").ok().as_deref(),
    );
    if notif_retention_days > 0 {
        let pool_notif = pool.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(86_400));
            loop {
                interval.tick().await;
                match hgoj_db::notifications::prune_old_notifications(
                    &pool_notif,
                    notif_retention_days,
                )
                .await
                {
                    Ok(deleted) => info!(
                        deleted,
                        days = notif_retention_days,
                        "notification retention pass completed"
                    ),
                    Err(error) => warn!(error = %error, "failed to prune old notifications"),
                }
            }
        });
    }

    let shutdown_hub = state.judge_hub.clone();
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    info!(
        addr = %bind_addr,
        api_instance = %shutdown_hub.api_instance_id(),
        "hgoj-api listening (OpenAPI docs at /api/docs)"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            info!("Shutdown signal received, stopping hgoj-api");
            shutdown_hub.shutdown().await;
        })
        .await?;

    Ok(())
}
