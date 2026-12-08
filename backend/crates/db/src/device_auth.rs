use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};

pub const DEVICE_AUTH_STATUS_PENDING: &str = "pending";
pub const DEVICE_AUTH_STATUS_APPROVED: &str = "approved";
pub const DEVICE_AUTH_STATUS_CONSUMED: &str = "consumed";
pub const DEVICE_AUTH_STATUS_EXPIRED: &str = "expired";

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DeviceAuthRow {
    pub id: i64,
    pub device_code_hash: String,
    pub user_code: String,
    pub status: String,
    pub user_id: Option<i64>,
    pub client_name: String,
    pub ip_address: String,
    pub expires_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub consumed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CreateDeviceAuthInput {
    pub device_code_hash: String,
    pub user_code: String,
    pub client_name: String,
    pub ip_address: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub enum ApproveDeviceAuthOutcome {
    Approved(DeviceAuthRow),
    NotFound,
    Expired,
    AlreadyProcessed,
}

#[derive(Debug, Clone)]
pub enum ConsumeDeviceAuthOutcome {
    Pending,
    Consumed(DeviceAuthRow),
    Expired,
    AlreadyConsumed,
    NotFound,
}

pub async fn create_device_auth_request(
    pool: &PgPool,
    input: &CreateDeviceAuthInput,
) -> Result<DeviceAuthRow, sqlx::Error> {
    sqlx::query_as::<_, DeviceAuthRow>(
        r#"
        INSERT INTO device_auth_requests
            (device_code_hash, user_code, status, client_name, ip_address, expires_at)
        VALUES ($1, $2, 'pending', $3, $4, $5)
        RETURNING
            id, device_code_hash, user_code, status, user_id, client_name,
            ip_address, expires_at, approved_at, consumed_at, created_at
        "#,
    )
    .bind(&input.device_code_hash)
    .bind(&input.user_code)
    .bind(&input.client_name)
    .bind(&input.ip_address)
    .bind(input.expires_at)
    .fetch_one(pool)
    .await
}

pub async fn find_device_auth_by_user_code(
    pool: &PgPool,
    user_code: &str,
) -> Result<Option<DeviceAuthRow>, sqlx::Error> {
    sqlx::query_as::<_, DeviceAuthRow>(
        r#"
        SELECT
            id, device_code_hash, user_code, status, user_id, client_name,
            ip_address, expires_at, approved_at, consumed_at, created_at
        FROM device_auth_requests
        WHERE user_code = $1
        "#,
    )
    .bind(user_code)
    .fetch_optional(pool)
    .await
}

/// Approve a pending, non-expired device authorization request atomically.
pub async fn approve_device_auth_request(
    pool: &PgPool,
    user_code: &str,
    user_id: i64,
) -> Result<ApproveDeviceAuthOutcome, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let existing = sqlx::query_as::<_, DeviceAuthRow>(
        r#"
        SELECT
            id, device_code_hash, user_code, status, user_id, client_name,
            ip_address, expires_at, approved_at, consumed_at, created_at
        FROM device_auth_requests
        WHERE user_code = $1
        FOR UPDATE
        "#,
    )
    .bind(user_code)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = existing else {
        tx.rollback().await?;
        return Ok(ApproveDeviceAuthOutcome::NotFound);
    };

    let now = Utc::now();
    if row.expires_at <= now || row.status == DEVICE_AUTH_STATUS_EXPIRED {
        if row.status == DEVICE_AUTH_STATUS_PENDING {
            sqlx::query("UPDATE device_auth_requests SET status = 'expired' WHERE id = $1")
                .bind(row.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        } else {
            tx.rollback().await?;
        }
        return Ok(ApproveDeviceAuthOutcome::Expired);
    }

    if row.status != DEVICE_AUTH_STATUS_PENDING {
        tx.rollback().await?;
        return Ok(ApproveDeviceAuthOutcome::AlreadyProcessed);
    }

    let updated = sqlx::query_as::<_, DeviceAuthRow>(
        r#"
        UPDATE device_auth_requests
        SET status = 'approved', user_id = $2, approved_at = now()
        WHERE id = $1 AND status = 'pending'
        RETURNING
            id, device_code_hash, user_code, status, user_id, client_name,
            ip_address, expires_at, approved_at, consumed_at, created_at
        "#,
    )
    .bind(row.id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(ApproveDeviceAuthOutcome::Approved(updated))
}

/// Poll and atomically consume an approved device authorization request (strictly single-use).
pub async fn poll_and_consume_device_auth(
    pool: &PgPool,
    device_code_hash: &str,
) -> Result<ConsumeDeviceAuthOutcome, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let existing = sqlx::query_as::<_, DeviceAuthRow>(
        r#"
        SELECT
            id, device_code_hash, user_code, status, user_id, client_name,
            ip_address, expires_at, approved_at, consumed_at, created_at
        FROM device_auth_requests
        WHERE device_code_hash = $1
        FOR UPDATE
        "#,
    )
    .bind(device_code_hash)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = existing else {
        tx.rollback().await?;
        return Ok(ConsumeDeviceAuthOutcome::NotFound);
    };

    if row.status == DEVICE_AUTH_STATUS_CONSUMED {
        tx.rollback().await?;
        return Ok(ConsumeDeviceAuthOutcome::AlreadyConsumed);
    }

    let now = Utc::now();
    if row.expires_at <= now || row.status == DEVICE_AUTH_STATUS_EXPIRED {
        if row.status == DEVICE_AUTH_STATUS_PENDING || row.status == DEVICE_AUTH_STATUS_APPROVED {
            sqlx::query("UPDATE device_auth_requests SET status = 'expired' WHERE id = $1")
                .bind(row.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        } else {
            tx.rollback().await?;
        }
        return Ok(ConsumeDeviceAuthOutcome::Expired);
    }

    if row.status == DEVICE_AUTH_STATUS_PENDING {
        tx.rollback().await?;
        return Ok(ConsumeDeviceAuthOutcome::Pending);
    }

    let consumed = sqlx::query_as::<_, DeviceAuthRow>(
        r#"
        UPDATE device_auth_requests
        SET status = 'consumed', consumed_at = now()
        WHERE id = $1 AND status = 'approved'
        RETURNING
            id, device_code_hash, user_code, status, user_id, client_name,
            ip_address, expires_at, approved_at, consumed_at, created_at
        "#,
    )
    .bind(row.id)
    .fetch_optional(&mut *tx)
    .await?;

    tx.commit().await?;
    match consumed {
        Some(done) => Ok(ConsumeDeviceAuthOutcome::Consumed(done)),
        None => Ok(ConsumeDeviceAuthOutcome::AlreadyConsumed),
    }
}

/// Remove expired or consumed device authorization requests older than 1 hour.
pub async fn purge_stale_device_auth_requests(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        r#"
        DELETE FROM device_auth_requests
        WHERE expires_at <= now() - interval '1 hour'
           OR (status = 'consumed' AND consumed_at <= now() - interval '1 hour')
        "#,
    )
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}
