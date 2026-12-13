//! Background storage migration worker: copy objects to the target backend and switch reads.

use crate::state::AppState;
use hgoj_db::assets;
use hgoj_domain::StorageBackend;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tracing::{info, warn};

const BATCH: i64 = 25;

/// Spawn a task that processes pending migration jobs for this replica.
pub fn spawn_worker(state: AppState) {
    tokio::spawn(async move {
        // Run once at startup, then every 20s while idle.
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(20));
        loop {
            interval.tick().await;
            loop {
                match assets::claim_migration_job(&state.pool).await {
                    Ok(Some(job)) => {
                        run_job(&state, job.id).await;
                    }
                    Ok(None) => break,
                    Err(error) => {
                        warn!(error = %error, "failed to claim storage migration job");
                        break;
                    }
                }
            }
        }
    });
}

pub fn spawn_job(state: AppState, job_id: i64) {
    tokio::spawn(async move {
        run_job(&state, job_id).await;
    });
}

async fn run_job(state: &AppState, job_id: i64) {
    let job = match assets::get_migration_job(&state.pool, job_id).await {
        Ok(Some(job)) if job.status == "running" => job,
        Ok(Some(job)) if job.status == "pending" => {
            match assets::claim_migration_job_by_id(&state.pool, job_id).await {
                Ok(Some(job)) => job,
                _ => return,
            }
        }
        _ => return,
    };
    info!(
        job_id = job.id,
        target = job.target_backend.as_str(),
        "storage migration started"
    );

    let mut done = job.done_assets;
    let mut failed = job.failed_assets;
    let mut copied = job.copied_bytes;
    let mut last_error: Option<String> = None;
    let mut after_id = 0i64;
    let mut canceled = false;

    'outer: loop {
        let batch = match assets::list_assets_for_migration(
            &state.pool,
            job.target_backend,
            after_id,
            BATCH,
        )
        .await
        {
            Ok(batch) => batch,
            Err(error) => {
                last_error = Some(format!("list assets: {error}"));
                break;
            }
        };
        if batch.is_empty() {
            break;
        }
        for asset in batch {
            after_id = after_id.max(asset.id);
            if migration_canceled(state, job.id).await {
                canceled = true;
                break 'outer;
            }
            match copy_asset(state, job.target_backend, &asset).await {
                Ok(bytes) => {
                    done += 1;
                    copied += bytes;
                }
                Err(error) => {
                    failed += 1;
                    last_error = Some(error.clone());
                    warn!(asset = %asset.public_id, error = %error, "asset migration failed");
                }
            }
            let _ = assets::update_migration_progress(
                &state.pool,
                job.id,
                done,
                failed,
                copied,
                last_error.as_deref(),
            )
            .await;
        }
    }

    let status = if canceled {
        "canceled"
    } else if failed > 0 {
        "failed"
    } else {
        "completed"
    };
    let _ = assets::update_migration_progress(
        &state.pool,
        job.id,
        done,
        failed,
        copied,
        last_error.as_deref(),
    )
    .await;
    match assets::finish_migration_job(&state.pool, job.id, status).await {
        Ok(_) => info!(
            job_id = job.id,
            status, done, failed, copied, "storage migration finished"
        ),
        Err(error) => {
            warn!(job_id = job.id, error = %error, "failed to finish storage migration job")
        }
    }
}

async fn migration_canceled(state: &AppState, job_id: i64) -> bool {
    matches!(
        assets::get_migration_job(&state.pool, job_id).await,
        Ok(Some(job)) if job.status == "canceled"
    )
}

/// Copy original + variants to the target backend, verify the original digest, then switch reads.
async fn copy_asset(
    state: &AppState,
    target: StorageBackend,
    asset: &assets::AssetRow,
) -> Result<i64, String> {
    let source = asset.storage_backend;
    if source == target {
        return Ok(0);
    }
    let variants = assets::list_variants(&state.pool, asset.id)
        .await
        .map_err(|e| format!("load variants {}: {e}", asset.public_id))?;

    if target == StorageBackend::Local {
        let needed = asset.size_bytes.max(0) as u64
            + variants
                .iter()
                .filter(|v| v.storage_backend != target)
                .map(|v| v.size_bytes.max(0) as u64)
                .sum::<u64>();
        let reserve = state.storage.config().min_free_bytes.max(0) as u64;
        if let Some(free) = state.storage.local_free_bytes() {
            if free < reserve.saturating_add(needed) {
                return Err(format!(
                    "local disk free space too low ({free} < {})",
                    reserve.saturating_add(needed)
                ));
            }
        }
    }

    let bytes = state
        .storage
        .get(source, &asset.object_key)
        .await
        .map_err(|e| format!("read {}: {e}", asset.public_id))?;

    let digest = hex::encode(Sha256::digest(&bytes));
    if digest != asset.sha256 {
        return Err(format!("sha256 mismatch for {}", asset.public_id));
    }
    state
        .storage
        .put(target, &asset.object_key, bytes.clone(), &asset.mime)
        .await
        .map_err(|e| format!("write {}: {e}", asset.public_id))?;

    for variant in &variants {
        if variant.storage_backend == target {
            continue;
        }
        let vbytes = state
            .storage
            .get(variant.storage_backend, &variant.object_key)
            .await
            .map_err(|e| format!("read variant {}: {e}", asset.public_id))?;
        state
            .storage
            .put(target, &variant.object_key, vbytes, &variant.mime)
            .await
            .map_err(|e| format!("write variant {}: {e}", asset.public_id))?;
    }

    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| format!("begin tx: {e}"))?;
    if let Err(error) =
        assets::move_asset_backend(&mut tx, asset.id, target, &asset.object_key).await
    {
        tx.rollback().await.ok();
        return Err(format!("switch asset {}: {error}", asset.public_id));
    }
    for variant in &variants {
        if let Err(error) = assets::move_variant_backend(
            &mut tx,
            asset.id,
            &variant.variant,
            target,
            &variant.object_key,
        )
        .await
        {
            tx.rollback().await.ok();
            return Err(format!("switch variant {}: {error}", asset.public_id));
        }
    }
    tx.commit()
        .await
        .map_err(|e| format!("commit asset {}: {e}", asset.public_id))?;

    Ok(bytes.len() as i64 + variants.iter().map(|v| v.size_bytes).sum::<i64>())
}

/// Used by the API to run a single job without waiting for the scheduler.
pub async fn run_now(state: &Arc<AppState>, job_id: i64) {
    run_job(state, job_id).await;
}
