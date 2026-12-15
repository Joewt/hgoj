pub mod admin_overview;
pub mod announcements;
pub mod assets;
pub mod audit;
pub mod clarifications;
pub mod classes;
pub mod comments;
pub mod contests;
pub mod custom_runs;
pub mod device_auth;
pub mod discussions;
pub mod email_logs;
pub mod judges;
pub mod model_solutions;
pub mod models;
pub mod notifications;
pub mod passkeys;
pub mod plagiarism;
pub mod points;
pub mod problem_lists;
pub mod problems;
pub mod profile;
pub mod ranklist;
pub mod search;
pub mod sessions;
pub mod settings;
pub mod solutions;
pub mod storage;
pub mod submissions;
pub mod taxonomy;
pub mod users;
pub mod virtual_contests;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

const MIGRATION_LOCK_KEY: i64 = 746_129_384;

pub async fn connect_pool(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .connect(database_url)
        .await
}

/// Run SQLx migrations safely under a PostgreSQL session advisory lock.
pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut conn = pool.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await?;

    let result = sqlx::migrate!("../../migrations").run(&mut *conn).await;

    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await;

    result.map_err(|e| sqlx::Error::Migrate(Box::new(e)))
}
