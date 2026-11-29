use anyhow::Result;
use hgoj_db::custom_runs::{claim_next_custom_run, fail_custom_run, finish_custom_run};
use hgoj_db::plagiarism::{fetch_candidate_ac_sources, upsert_similarity_match};
use hgoj_db::submissions::{
    claim_next_submission, fail_submission, finish_submission, reclaim_stale_submissions,
};
use hgoj_domain::JudgeResult;
use hgoj_judge::runner::{execute_custom_run, execute_judge_job, JudgeRunnerConfig};
use hgoj_judge::sim::compute_similarity_pct;
use hgoj_sandbox::SandboxConfig;
use sqlx::postgres::PgListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, Semaphore};
use tracing::{error, info, warn};

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_bool(key: &str, default: bool) -> bool {
    std::env::var(key)
        .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(default)
}

fn cleanup_stale_workdirs(work_root: &Path) {
    if let Ok(entries) = std::fs::read_dir(work_root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("run_") {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env_or("RUST_LOG", "info,hgoj_judge=debug,hgoj_sandbox=debug"))
        .init();

    let database_url = env_or("DATABASE_URL", "postgres://hgoj:hgoj@127.0.0.1:5432/hgoj");
    let worker_id = env_or("JUDGE_WORKER_ID", "judge-1");
    let concurrency: usize = env_or("JUDGE_CONCURRENCY", "2").parse().unwrap_or(2).max(1);
    let problems_data_dir = PathBuf::from(env_or("PROBLEMS_DATA_DIR", "/data/problems"));
    let work_root_dir = PathBuf::from(env_or("JUDGE_WORK_DIR", "/data/judge"));
    let sim_enabled = env_bool("JUDGE_SIM_ENABLE", true);
    let sim_threshold: i16 = env_or("JUDGE_SIM_THRESHOLD", "75").parse().unwrap_or(75);

    std::fs::create_dir_all(&work_root_dir)?;
    cleanup_stale_workdirs(&work_root_dir);

    let runner_cfg = Arc::new(JudgeRunnerConfig {
        problems_data_dir,
        work_root_dir,
        sandbox: SandboxConfig {
            judge_uid: env_or("JUDGE_UID", "1536").parse().unwrap_or(1536),
            judge_gid: env_or("JUDGE_GID", "1536").parse().unwrap_or(1536),
            use_chroot: env_bool("JUDGE_USE_CHROOT", false),
            use_ptrace: env_bool("JUDGE_USE_PTRACE", true),
            use_seccomp: env_bool("JUDGE_USE_SECCOMP", true),
            use_landlock: env_bool("JUDGE_USE_LANDLOCK", true),
            cpu_compensation: env_or("JUDGE_CPU_COMPENSATION", "1.0").parse().unwrap_or(1.0),
        },
        oi_mode: env_bool("JUDGE_OI_MODE", false),
        use_max_time: env_bool("JUDGE_USE_MAX_TIME", true),
        max_total_time_ms: env_or("JUDGE_MAX_TOTAL_TIME_MS", "15000")
            .parse()
            .unwrap_or(15000),
    });

    info!(
        worker_id = %worker_id,
        concurrency = concurrency,
        sim_enabled = sim_enabled,
        "Starting hgoj-judge daemon"
    );

    let pool = hgoj_db::connect_pool(&database_url, (concurrency as u32) * 2 + 4).await?;
    hgoj_db::run_migrations(&pool).await?;

    let wakeup = Arc::new(Notify::new());

    // PostgreSQL LISTEN for low-latency job wakeup (both submissions & custom runs)
    {
        let pool_listen = pool.clone();
        let wakeup_listen = wakeup.clone();
        tokio::spawn(async move {
            loop {
                match PgListener::connect_with(&pool_listen).await {
                    Ok(mut listener) => {
                        if let Err(e) = listener.listen("new_submission").await {
                            warn!(error = %e, "Failed to LISTEN new_submission");
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            continue;
                        }
                        while let Ok(_) = listener.recv().await {
                            wakeup_listen.notify_one();
                        }
                    }
                    Err(e) => {
                        warn!(error = %e, "PgListener connection failed, retrying");
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                }
            }
        });
    }

    // Periodic lease reaper for crashed workers
    {
        let pool_reap = pool.clone();
        let wakeup_reap = wakeup.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                match reclaim_stale_submissions(&pool_reap, 10, 3).await {
                    Ok((requeued, failed)) if requeued > 0 || failed > 0 => {
                        warn!(requeued, failed, "Reclaimed stale judging submissions");
                        if requeued > 0 {
                            wakeup_reap.notify_one();
                        }
                    }
                    Err(e) => error!(error = %e, "Failed to reclaim stale submissions"),
                    _ => {}
                }
            }
        });
    }

    let sem = Arc::new(Semaphore::new(concurrency));
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                info!("Shutdown signal received, stopping hgoj-judge");
                break;
            }
            permit = sem.clone().acquire_owned() => {
                let permit = permit?;

                // Priority 1: Formal submissions
                match claim_next_submission(&pool, &worker_id).await {
                    Ok(Some(job)) => {
                        let pool_job = pool.clone();
                        let cfg_job = runner_cfg.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let sub_id = job.id;
                            let user_id = job.user_id;
                            let problem_id = job.problem_id;
                            let contest_id = job.contest_id;
                            let source_for_sim = job.source.clone();

                            let res = tokio::task::spawn_blocking(move || execute_judge_job(&cfg_job, &job)).await;
                            match res {
                                Ok(Ok(finish_input)) => {
                                    let is_ac = finish_input.result == JudgeResult::Accepted;
                                    if let Err(e) = finish_submission(&pool_job, finish_input).await {
                                        error!(submission_id = sub_id, error = %e, "Failed to persist judge result");
                                    } else if is_ac && sim_enabled {
                                        run_plagiarism_check(
                                            &pool_job,
                                            sub_id,
                                            user_id,
                                            problem_id,
                                            contest_id,
                                            &source_for_sim,
                                            sim_threshold,
                                        )
                                        .await;
                                    }
                                }
                                Ok(Err(e)) => {
                                    error!(submission_id = sub_id, error = %e, "Judge execution error");
                                    let _ = fail_submission(&pool_job, sub_id, &e.to_string()).await;
                                }
                                Err(e) => {
                                    error!(submission_id = sub_id, error = %e, "Judge worker panicked");
                                    let _ = fail_submission(&pool_job, sub_id, "判题进程异常中止").await;
                                }
                            }
                        });
                        continue;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        drop(permit);
                        error!(error = %e, "Failed to poll submission queue");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        continue;
                    }
                }

                // Priority 2: Online Custom Input Runs
                match claim_next_custom_run(&pool, &worker_id).await {
                    Ok(Some(run)) => {
                        let pool_run = pool.clone();
                        let cfg_run = runner_cfg.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let run_id = run.id;
                            let res = tokio::task::spawn_blocking(move || execute_custom_run(&cfg_run, &run)).await;
                            match res {
                                Ok(Ok(finished)) => {
                                    if let Err(e) = finish_custom_run(&pool_run, finished).await {
                                        error!(run_id, error = %e, "Failed to persist custom run");
                                    }
                                }
                                Ok(Err(e)) => {
                                    let _ = fail_custom_run(&pool_run, run_id, &e.to_string()).await;
                                }
                                Err(_) => {
                                    let _ = fail_custom_run(&pool_run, run_id, "自测进程异常中止").await;
                                }
                            }
                        });
                        continue;
                    }
                    Ok(None) => {
                        drop(permit);
                        tokio::select! {
                            _ = &mut shutdown => {
                                info!("Shutdown signal received, stopping hgoj-judge");
                                break;
                            }
                            _ = wakeup.notified() => {}
                            _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                        }
                    }
                    Err(e) => {
                        drop(permit);
                        error!(error = %e, "Failed to poll custom_runs queue");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                }
            }
        }
    }

    Ok(())
}

async fn run_plagiarism_check(
    pool: &sqlx::PgPool,
    submission_id: i64,
    user_id: i64,
    problem_id: i64,
    contest_id: Option<i64>,
    source: &str,
    threshold: i16,
) {
    let candidates = match fetch_candidate_ac_sources(
        pool,
        submission_id,
        user_id,
        problem_id,
        contest_id,
        200,
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            warn!(submission_id, error = %e, "SIM candidate query failed");
            return;
        }
    };

    let mut best: Option<(i64, i16)> = None;
    for cand in candidates {
        let pct = compute_similarity_pct(source, &cand.source);
        if pct >= threshold && best.map(|(_, b)| pct > b).unwrap_or(true) {
            best = Some((cand.submission_id, pct));
        }
    }

    if let Some((matched_id, pct)) = best {
        info!(
            submission_id,
            matched_submission_id = matched_id,
            similarity_pct = pct,
            "Plagiarism match recorded"
        );
        let _ = upsert_similarity_match(pool, submission_id, matched_id, problem_id, contest_id, pct)
            .await;
    }
}
