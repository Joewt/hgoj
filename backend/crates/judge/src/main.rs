use anyhow::{Context, Result};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use hgoj_domain::language::{LANG_C, LANG_CPP, LANG_GO, LANG_JAVA, LANG_PYTHON, LANG_RUST};
use hgoj_domain::{
    CustomRunDispatchPayload, CustomRunOutcome, HubToJudge, JudgeJobType, JudgeResult, JudgeStage,
    JudgeToHub, RunningJobSnapshot, SubmissionDispatchPayload, SubmissionJudgeOutcome,
    TestdataRegenDispatchPayload, TestdataRegenOutcome,
};
use hgoj_judge::cache::TestdataCache;
use hgoj_judge::runner::{
    execute_custom_run, execute_judge_job, execute_testdata_regen, JudgeRunnerConfig,
};
use hgoj_judge::telemetry::TelemetryCollector;
use hgoj_sandbox::SandboxConfig;
use rand::RngExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, Semaphore};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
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

fn derive_api_base_url(ws_url: &str) -> String {
    if let Ok(explicit) = std::env::var("JUDGE_API_BASE_URL") {
        let t = explicit.trim();
        if !t.is_empty() {
            return t.trim_end_matches('/').to_string();
        }
    }
    let http = if let Some(rest) = ws_url.strip_prefix("wss://") {
        format!("https://{}", rest)
    } else if let Some(rest) = ws_url.strip_prefix("ws://") {
        format!("http://{}", rest)
    } else {
        ws_url.to_string()
    };
    http.strip_suffix("/api/v1/internal/judge/ws")
        .unwrap_or(&http)
        .trim_end_matches('/')
        .to_string()
}

fn detect_supported_languages() -> Vec<i16> {
    if let Ok(raw) = std::env::var("JUDGE_LANGUAGES") {
        let parsed: Vec<i16> = raw
            .split(',')
            .filter_map(|s| s.trim().parse::<i16>().ok())
            .collect();
        if !parsed.is_empty() {
            return parsed;
        }
    }
    let mut langs = Vec::new();
    let checks: &[(i16, &[&str])] = &[
        (LANG_C, &["/usr/bin/gcc"]),
        (LANG_CPP, &["/usr/bin/g++"]),
        (LANG_JAVA, &["/usr/bin/javac", "/usr/bin/java"]),
        (LANG_PYTHON, &["/usr/bin/python3"]),
        (LANG_GO, &["/usr/bin/go"]),
        (LANG_RUST, &["/usr/bin/rustc"]),
    ];
    for &(id, bins) in checks {
        if bins.iter().all(|b| Path::new(b).exists()) {
            langs.push(id);
        }
    }
    // If running on non-Linux dev host where /usr/bin paths differ, leave empty (= accept all)
    langs
}

struct ActiveJobEntry {
    snapshot: RunningJobSnapshot,
    cancel: Arc<AtomicBool>,
}

struct WorkerRuntime {
    node_id: String,
    display_name: String,
    hostname: String,
    version: String,
    concurrency: usize,
    supported_languages: Vec<i16>,
    runner_cfg: Arc<JudgeRunnerConfig>,
    cache: Arc<TestdataCache>,
    telemetry: Arc<TelemetryCollector>,
    sem: Arc<Semaphore>,
    draining: AtomicBool,
    active_jobs: Mutex<HashMap<(JudgeJobType, i64), ActiveJobEntry>>,
}

impl WorkerRuntime {
    fn snapshot_running(&self) -> Vec<RunningJobSnapshot> {
        let guard = self.active_jobs.lock().unwrap();
        guard.values().map(|e| e.snapshot.clone()).collect()
    }

    fn active_count(&self) -> usize {
        self.active_jobs.lock().unwrap().len()
    }

    fn cancel_all(&self) {
        let guard = self.active_jobs.lock().unwrap();
        for entry in guard.values() {
            entry.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn cancel_one(&self, job_type: JudgeJobType, job_id: i64) {
        let guard = self.active_jobs.lock().unwrap();
        if let Some(entry) = guard.get(&(job_type, job_id)) {
            entry.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn update_stage(
        &self,
        job_type: JudgeJobType,
        job_id: i64,
        stage: JudgeStage,
        completed: u32,
        total: u32,
    ) {
        let mut guard = self.active_jobs.lock().unwrap();
        if let Some(entry) = guard.get_mut(&(job_type, job_id)) {
            entry.snapshot.stage = stage;
            entry.snapshot.completed_cases = completed;
            entry.snapshot.total_cases = total;
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env_or(
            "RUST_LOG",
            "info,hgoj_judge=debug,hgoj_sandbox=debug",
        ))
        .init();

    // tokio-tungstenite / reqwest 同时启用了 rustls 的 ring 与 aws-lc-rs 两个后端时，
    // rustls 无法自动确定进程级 CryptoProvider，wss:// 连接会在握手阶段直接 panic。
    // 判题机统一使用 ring（与 API 侧 sqlx 的 rustls 后端一致），需在首次建连前显式安装。
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    let hub_url = env_or(
        "JUDGE_HUB_URL",
        "ws://127.0.0.1:8080/api/v1/internal/judge/ws",
    );
    let token = std::env::var("JUDGE_TOKEN")
        .or_else(|_| std::env::var("JUDGE_BOOTSTRAP_TOKEN"))
        .unwrap_or_else(|_| "hgoj-dev-judge-token".to_string());
    let api_base_url = derive_api_base_url(&hub_url);

    let hostname = std::env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "judge-host".to_string());
    let node_id = std::env::var("JUDGE_WORKER_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("judge-{}", hostname));
    let display_name = std::env::var("JUDGE_DISPLAY_NAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| node_id.clone());
    let concurrency: usize = env_or("JUDGE_CONCURRENCY", "2").parse().unwrap_or(2).max(1);
    let work_root_dir = PathBuf::from(env_or("JUDGE_WORK_DIR", "/data/judge"));
    let cache_dir = PathBuf::from(env_or("JUDGE_CACHE_DIR", "/data/judge-cache"));
    let cache_max_bytes: u64 = env_or("JUDGE_CACHE_MAX_BYTES", "2147483648")
        .parse()
        .unwrap_or(2 * 1024 * 1024 * 1024);

    std::fs::create_dir_all(&work_root_dir)?;
    cleanup_stale_workdirs(&work_root_dir);

    let runner_cfg = Arc::new(JudgeRunnerConfig {
        work_root_dir,
        sandbox: SandboxConfig {
            judge_uid: env_or("JUDGE_UID", "1536").parse().unwrap_or(1536),
            judge_gid: env_or("JUDGE_GID", "1536").parse().unwrap_or(1536),
            use_chroot: env_bool("JUDGE_USE_CHROOT", false),
            use_ptrace: env_bool("JUDGE_USE_PTRACE", true),
            use_seccomp: env_bool("JUDGE_USE_SECCOMP", true),
            use_landlock: env_bool("JUDGE_USE_LANDLOCK", true),
            cpu_compensation: env_or("JUDGE_CPU_COMPENSATION", "1.0")
                .parse()
                .unwrap_or(1.0),
        },
        oi_mode: env_bool("JUDGE_OI_MODE", false),
        use_max_time: env_bool("JUDGE_USE_MAX_TIME", true),
        max_total_time_ms: env_or("JUDGE_MAX_TOTAL_TIME_MS", "15000")
            .parse()
            .unwrap_or(15000),
    });

    let cache = Arc::new(TestdataCache::new(
        cache_dir,
        cache_max_bytes,
        api_base_url.clone(),
        token.clone(),
    )?);
    let supported_languages = detect_supported_languages();

    let runtime = Arc::new(WorkerRuntime {
        node_id: node_id.clone(),
        display_name,
        hostname,
        version: env!("CARGO_PKG_VERSION").to_string(),
        concurrency,
        supported_languages: supported_languages.clone(),
        runner_cfg,
        cache,
        telemetry: Arc::new(TelemetryCollector::new()),
        sem: Arc::new(Semaphore::new(concurrency)),
        draining: AtomicBool::new(false),
        active_jobs: Mutex::new(HashMap::new()),
    });

    info!(
        node_id = %node_id,
        hub_url = %hub_url,
        api_base_url = %api_base_url,
        concurrency,
        languages = ?supported_languages,
        "Starting decoupled hgoj-judge WebSocket worker"
    );

    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);

    let mut backoff_ms: u64 = 500;
    loop {
        tokio::select! {
            _ = &mut shutdown => {
                info!("Shutdown signal received, stopping hgoj-judge");
                runtime.cancel_all();
                break;
            }
            res = run_ws_session(runtime.clone(), &hub_url, &token) => {
                match res {
                    Ok(was_connected) => {
                        if was_connected {
                            backoff_ms = 500;
                        }
                        warn!("Disconnected from JudgeHub, reconnecting");
                    }
                    Err(e) => {
                        warn!(error = %e, "JudgeHub session error, retrying");
                    }
                }
                runtime.cancel_all();
                let jitter = rand::rng().random_range(0..=300);
                let sleep_dur = Duration::from_millis(backoff_ms + jitter);
                backoff_ms = (backoff_ms * 2).min(5000);
                tokio::select! {
                    _ = &mut shutdown => {
                        info!("Shutdown signal received during reconnect backoff");
                        break;
                    }
                    _ = tokio::time::sleep(sleep_dur) => {}
                }
            }
        }
    }

    Ok(())
}

async fn run_ws_session(runtime: Arc<WorkerRuntime>, hub_url: &str, token: &str) -> Result<bool> {
    let mut req = hub_url
        .into_client_request()
        .with_context(|| format!("invalid JUDGE_HUB_URL: {}", hub_url))?;
    req.headers_mut().insert(
        "Authorization",
        HeaderValue::from_str(&format!("Bearer {}", token))?,
    );

    let (ws_stream, _) = connect_async(req)
        .await
        .with_context(|| format!("failed to connect to {}", hub_url))?;
    let (mut ws_tx, mut ws_rx) = ws_stream.split();

    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<JudgeToHub>();

    // Send Hello immediately
    let hello = JudgeToHub::Hello {
        node_id: runtime.node_id.clone(),
        display_name: runtime.display_name.clone(),
        hostname: runtime.hostname.clone(),
        version: runtime.version.clone(),
        max_concurrency: runtime.concurrency,
        supported_languages: runtime.supported_languages.clone(),
        cached_problems: runtime.cache.cached_versions(),
    };
    let _ = out_tx.send(hello);

    // Writer task
    let writer_handle = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg) {
                if ws_tx.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Heartbeat task (every 5s)
    let hb_runtime = runtime.clone();
    let hb_tx = out_tx.clone();
    let hb_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            let (cbytes, centries, chits, cmisses) = hb_runtime.cache.stats();
            let metrics = hb_runtime
                .telemetry
                .collect(cbytes, centries, chits, cmisses);
            let running_jobs = hb_runtime.snapshot_running();
            let active_jobs = hb_runtime.active_count();
            if hb_tx
                .send(JudgeToHub::Heartbeat {
                    active_jobs,
                    metrics,
                    running_jobs,
                })
                .is_err()
            {
                break;
            }
        }
    });

    let mut connected = false;
    while let Some(frame) = ws_rx.next().await {
        match frame {
            Ok(Message::Text(txt)) => match serde_json::from_str::<HubToJudge>(&txt) {
                Ok(HubToJudge::Welcome {
                    api_instance_id,
                    heartbeat_interval_secs: _,
                    draining,
                }) => {
                    connected = true;
                    runtime.draining.store(draining, Ordering::Relaxed);
                    info!(
                        api_instance = %api_instance_id,
                        draining,
                        "Connected and registered with JudgeHub"
                    );
                }
                Ok(HubToJudge::DispatchSubmission {
                    dispatch_token,
                    job,
                }) => {
                    handle_dispatch_submission(
                        runtime.clone(),
                        out_tx.clone(),
                        dispatch_token,
                        job,
                    );
                }
                Ok(HubToJudge::DispatchCustomRun {
                    dispatch_token,
                    job,
                }) => {
                    handle_dispatch_custom_run(
                        runtime.clone(),
                        out_tx.clone(),
                        dispatch_token,
                        job,
                    );
                }
                Ok(HubToJudge::DispatchTestdataRegen {
                    dispatch_token,
                    job,
                }) => {
                    handle_dispatch_testdata_regen(
                        runtime.clone(),
                        out_tx.clone(),
                        dispatch_token,
                        job,
                    );
                }
                Ok(HubToJudge::CancelJob {
                    job_type,
                    job_id,
                    dispatch_token: _,
                }) => {
                    info!(?job_type, job_id, "Received CancelJob from JudgeHub");
                    runtime.cancel_one(job_type, job_id);
                }
                Ok(HubToJudge::SetDraining { draining }) => {
                    info!(draining, "Updated node draining mode from JudgeHub");
                    runtime.draining.store(draining, Ordering::Relaxed);
                }
                Ok(HubToJudge::ForceDisconnect { reason }) => {
                    warn!(reason = %reason, "Received ForceDisconnect from JudgeHub");
                    break;
                }
                Err(e) => {
                    warn!(error = %e, "Malformed JSON frame from JudgeHub");
                }
            },
            Ok(Message::Close(_)) => break,
            Ok(Message::Ping(_))
            | Ok(Message::Pong(_))
            | Ok(Message::Binary(_))
            | Ok(Message::Frame(_)) => {}
            Err(e) => {
                warn!(error = %e, "WebSocket read error");
                break;
            }
        }
    }

    hb_handle.abort();
    writer_handle.abort();
    Ok(connected)
}

fn handle_dispatch_submission(
    runtime: Arc<WorkerRuntime>,
    out_tx: mpsc::UnboundedSender<JudgeToHub>,
    dispatch_token: String,
    job: SubmissionDispatchPayload,
) {
    if runtime.draining.load(Ordering::Relaxed) {
        let _ = out_tx.send(JudgeToHub::JobReject {
            job_type: JudgeJobType::Submission,
            job_id: job.id,
            dispatch_token,
            reason: "node_draining".to_string(),
        });
        return;
    }

    let Ok(permit) = runtime.sem.clone().try_acquire_owned() else {
        let _ = out_tx.send(JudgeToHub::JobReject {
            job_type: JudgeJobType::Submission,
            job_id: job.id,
            dispatch_token,
            reason: "concurrency_full".to_string(),
        });
        return;
    };

    let sub_id = job.id;
    let problem_id = job.problem_id;
    let lang_id = job.language_id;
    let cancel = Arc::new(AtomicBool::new(false));

    {
        let mut guard = runtime.active_jobs.lock().unwrap();
        guard.insert(
            (JudgeJobType::Submission, sub_id),
            ActiveJobEntry {
                snapshot: RunningJobSnapshot {
                    job_type: JudgeJobType::Submission,
                    job_id: sub_id,
                    problem_id: Some(problem_id),
                    language_id: lang_id,
                    started_at: Utc::now(),
                    stage: JudgeStage::FetchingData,
                    completed_cases: 0,
                    total_cases: 0,
                },
                cancel: cancel.clone(),
            },
        );
    }

    let _ = out_tx.send(JudgeToHub::JobAck {
        job_type: JudgeJobType::Submission,
        job_id: sub_id,
        dispatch_token: dispatch_token.clone(),
    });

    tokio::spawn(async move {
        let _permit = permit;

        let _ = out_tx.send(JudgeToHub::JobProgress {
            job_type: JudgeJobType::Submission,
            job_id: sub_id,
            dispatch_token: dispatch_token.clone(),
            stage: JudgeStage::FetchingData,
            completed_cases: 0,
            total_cases: 0,
            latest_case: None,
        });

        let problem_dir = match runtime
            .cache
            .ensure_problem_testdata(problem_id, job.testdata_sha256.as_deref())
            .await
        {
            Ok((dir, updated)) => {
                if let Some((new_sha, evicted)) = updated {
                    let _ = out_tx.send(JudgeToHub::CacheUpdated {
                        problem_id,
                        testdata_sha256: new_sha,
                        evicted_problem_ids: evicted,
                    });
                }
                dir
            }
            Err(e) => {
                error!(submission_id = sub_id, error = %e, "Failed to sync testdata");
                let _ = out_tx.send(JudgeToHub::SubmissionFinished {
                    submission_id: sub_id,
                    dispatch_token,
                    outcome: SubmissionJudgeOutcome {
                        submission_id: sub_id,
                        problem_id,
                        result: JudgeResult::InternalError,
                        time_ms: 0,
                        memory_kb: 0,
                        pass_rate: None,
                        judge_detail: vec![],
                        score: 0.0,
                        score_max: 1,
                        subtasks: vec![],
                        compile_output: None,
                        runtime_output: None,
                        error_message: Some(format!("{:#}", e)),
                    },
                });
                runtime
                    .active_jobs
                    .lock()
                    .unwrap()
                    .remove(&(JudgeJobType::Submission, sub_id));
                return;
            }
        };

        let cfg = runtime.runner_cfg.clone();
        let rt_prog = runtime.clone();
        let tx_prog = out_tx.clone();
        let tok_prog = dispatch_token.clone();
        let cancel_run = cancel.clone();

        let res = tokio::task::spawn_blocking(move || {
            execute_judge_job(
                &cfg,
                &problem_dir,
                &job,
                &cancel_run,
                |stage, done, total, latest| {
                    rt_prog.update_stage(JudgeJobType::Submission, sub_id, stage, done, total);
                    let _ = tx_prog.send(JudgeToHub::JobProgress {
                        job_type: JudgeJobType::Submission,
                        job_id: sub_id,
                        dispatch_token: tok_prog.clone(),
                        stage,
                        completed_cases: done,
                        total_cases: total,
                        latest_case: latest,
                    });
                },
            )
        })
        .await;

        runtime
            .active_jobs
            .lock()
            .unwrap()
            .remove(&(JudgeJobType::Submission, sub_id));

        if cancel.load(Ordering::Relaxed) {
            warn!(
                submission_id = sub_id,
                "Submission cancelled, skipping result report"
            );
            return;
        }

        let outcome = match res {
            Ok(Ok(o)) => o,
            Ok(Err(e)) => {
                error!(submission_id = sub_id, error = %e, "Judge execution error");
                SubmissionJudgeOutcome {
                    submission_id: sub_id,
                    problem_id,
                    result: JudgeResult::InternalError,
                    time_ms: 0,
                    memory_kb: 0,
                    pass_rate: None,
                    judge_detail: vec![],
                    score: 0.0,
                    score_max: 1,
                    subtasks: vec![],
                    compile_output: None,
                    runtime_output: None,
                    error_message: Some(e.to_string()),
                }
            }
            Err(e) => {
                error!(submission_id = sub_id, error = %e, "Judge worker panicked");
                SubmissionJudgeOutcome {
                    submission_id: sub_id,
                    problem_id,
                    result: JudgeResult::InternalError,
                    time_ms: 0,
                    memory_kb: 0,
                    pass_rate: None,
                    judge_detail: vec![],
                    score: 0.0,
                    score_max: 1,
                    subtasks: vec![],
                    compile_output: None,
                    runtime_output: None,
                    error_message: Some("判题进程异常中止".to_string()),
                }
            }
        };

        let _ = out_tx.send(JudgeToHub::SubmissionFinished {
            submission_id: sub_id,
            dispatch_token,
            outcome,
        });
    });
}

fn handle_dispatch_custom_run(
    runtime: Arc<WorkerRuntime>,
    out_tx: mpsc::UnboundedSender<JudgeToHub>,
    dispatch_token: String,
    run: CustomRunDispatchPayload,
) {
    if runtime.draining.load(Ordering::Relaxed) {
        let _ = out_tx.send(JudgeToHub::JobReject {
            job_type: JudgeJobType::CustomRun,
            job_id: run.id,
            dispatch_token,
            reason: "node_draining".to_string(),
        });
        return;
    }

    let Ok(permit) = runtime.sem.clone().try_acquire_owned() else {
        let _ = out_tx.send(JudgeToHub::JobReject {
            job_type: JudgeJobType::CustomRun,
            job_id: run.id,
            dispatch_token,
            reason: "concurrency_full".to_string(),
        });
        return;
    };

    let run_id = run.id;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut guard = runtime.active_jobs.lock().unwrap();
        guard.insert(
            (JudgeJobType::CustomRun, run_id),
            ActiveJobEntry {
                snapshot: RunningJobSnapshot {
                    job_type: JudgeJobType::CustomRun,
                    job_id: run_id,
                    problem_id: None,
                    language_id: run.language_id,
                    started_at: Utc::now(),
                    stage: JudgeStage::Compiling,
                    completed_cases: 0,
                    total_cases: 1,
                },
                cancel: cancel.clone(),
            },
        );
    }

    let _ = out_tx.send(JudgeToHub::JobAck {
        job_type: JudgeJobType::CustomRun,
        job_id: run_id,
        dispatch_token: dispatch_token.clone(),
    });

    tokio::spawn(async move {
        let _permit = permit;
        let cfg = runtime.runner_cfg.clone();
        let res = tokio::task::spawn_blocking(move || execute_custom_run(&cfg, &run)).await;

        runtime
            .active_jobs
            .lock()
            .unwrap()
            .remove(&(JudgeJobType::CustomRun, run_id));

        if cancel.load(Ordering::Relaxed) {
            return;
        }

        let outcome = match res {
            Ok(Ok(o)) => o,
            Ok(Err(e)) => CustomRunOutcome {
                id: run_id,
                result: JudgeResult::InternalError,
                time_ms: 0,
                memory_kb: 0,
                stdout_text: None,
                stderr_text: None,
                compile_output: None,
                error_message: Some(e.to_string()),
            },
            Err(_) => CustomRunOutcome {
                id: run_id,
                result: JudgeResult::InternalError,
                time_ms: 0,
                memory_kb: 0,
                stdout_text: None,
                stderr_text: None,
                compile_output: None,
                error_message: Some("自测进程异常中止".to_string()),
            },
        };

        let _ = out_tx.send(JudgeToHub::CustomRunFinished {
            run_id,
            dispatch_token,
            outcome,
        });
    });
}

fn handle_dispatch_testdata_regen(
    runtime: Arc<WorkerRuntime>,
    out_tx: mpsc::UnboundedSender<JudgeToHub>,
    dispatch_token: String,
    job: TestdataRegenDispatchPayload,
) {
    if runtime.draining.load(Ordering::Relaxed) {
        let _ = out_tx.send(JudgeToHub::JobReject {
            job_type: JudgeJobType::TestdataRegen,
            job_id: job.id,
            dispatch_token,
            reason: "node_draining".to_string(),
        });
        return;
    }
    let Ok(permit) = runtime.sem.clone().try_acquire_owned() else {
        let _ = out_tx.send(JudgeToHub::JobReject {
            job_type: JudgeJobType::TestdataRegen,
            job_id: job.id,
            dispatch_token,
            reason: "concurrency_full".to_string(),
        });
        return;
    };

    let job_id = job.id;
    let problem_id = job.problem_id;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut guard = runtime.active_jobs.lock().unwrap();
        guard.insert(
            (JudgeJobType::TestdataRegen, job_id),
            ActiveJobEntry {
                snapshot: RunningJobSnapshot {
                    job_type: JudgeJobType::TestdataRegen,
                    job_id,
                    problem_id: Some(problem_id),
                    language_id: job.language_id,
                    started_at: Utc::now(),
                    stage: JudgeStage::FetchingData,
                    completed_cases: 0,
                    total_cases: 1,
                },
                cancel: cancel.clone(),
            },
        );
    }
    let _ = out_tx.send(JudgeToHub::JobAck {
        job_type: JudgeJobType::TestdataRegen,
        job_id,
        dispatch_token: dispatch_token.clone(),
    });

    tokio::spawn(async move {
        let _permit = permit;
        let problem_dir = runtime
            .cache
            .ensure_problem_testdata(problem_id, job.testdata_sha256.as_deref())
            .await;
        let outcome = match problem_dir {
            Ok((dir, _)) => {
                let cfg = runtime.runner_cfg.clone();
                match tokio::task::spawn_blocking(move || execute_testdata_regen(&cfg, &dir, &job))
                    .await
                {
                    Ok(Ok(outcome)) => outcome,
                    Ok(Err(e)) => TestdataRegenOutcome {
                        id: job_id,
                        result: JudgeResult::InternalError,
                        time_ms: 0,
                        memory_kb: 0,
                        output: None,
                        error_message: Some(e.to_string()),
                    },
                    Err(_) => TestdataRegenOutcome {
                        id: job_id,
                        result: JudgeResult::InternalError,
                        time_ms: 0,
                        memory_kb: 0,
                        output: None,
                        error_message: Some("造数据进程异常中止".to_string()),
                    },
                }
            }
            Err(e) => TestdataRegenOutcome {
                id: job_id,
                result: JudgeResult::InternalError,
                time_ms: 0,
                memory_kb: 0,
                output: None,
                error_message: Some(format!("{e:#}")),
            },
        };

        runtime
            .active_jobs
            .lock()
            .unwrap()
            .remove(&(JudgeJobType::TestdataRegen, job_id));
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let _ = out_tx.send(JudgeToHub::TestdataRegenFinished {
            job_id,
            dispatch_token,
            outcome,
        });
    });
}
