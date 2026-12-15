use crate::redis_bus::RedisBus;
use axum::extract::ws::{Message, WebSocket};
use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use hgoj_db::custom_runs::{
    claim_next_custom_run, fail_custom_run, finish_custom_run, has_queued_custom_runs,
    reclaim_custom_runs_for_node, reclaim_orphaned_custom_runs, requeue_custom_run_by_token,
    FinishCustomRunInput,
};
use hgoj_db::judges::{
    increment_judge_node_stats, mark_judge_node_offline, mark_stale_judge_nodes_offline,
    upsert_judge_node_online, verify_judge_token_hash,
};
use hgoj_db::model_solutions::{
    claim_next_regen_job, fail_regen_job, finish_regen_job, reclaim_regen_jobs_for_node,
    recover_stale_regen_jobs, requeue_regen_by_token,
};
use hgoj_db::plagiarism::{fetch_candidate_ac_sources, upsert_similarity_match};
use hgoj_db::problems::recalculate_all_problem_counts;
use hgoj_db::submissions::{
    claim_next_submission, fail_submission, finish_submission, get_submission_source,
    has_queued_submissions, reclaim_orphaned_submissions, reclaim_submissions_for_node,
    requeue_submission_by_token, FinishSubmissionInput,
};
use hgoj_domain::{
    compute_similarity_pct, CustomRunDispatchPayload, CustomRunEvent, DispatchHint, HubToJudge,
    JudgeControlCommand, JudgeJobType, JudgeNodeMetrics, JudgeNodeRuntime, JudgeNodeStatus,
    JudgeResult, JudgeToHub, RunningJobSnapshot, SubmissionDispatchPayload, SubmissionEvent,
    SubmissionStatus, TestdataRegenDispatchPayload,
};
use rand::RngExt;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

struct ConnectedJudge {
    conn_id: u64,
    node_id: String,
    tx: mpsc::UnboundedSender<HubToJudge>,
    max_concurrency: usize,
    reserved_slots: usize,
    draining: bool,
    supported_languages: Vec<i16>,
    cached_problems: HashMap<i64, String>,
    in_flight: HashMap<(JudgeJobType, i64), String>,
    metrics: JudgeNodeMetrics,
    running_jobs: Vec<RunningJobSnapshot>,
    last_heartbeat_at: DateTime<Utc>,
}

struct SimTask {
    submission_id: i64,
    user_id: i64,
    problem_id: i64,
    contest_id: Option<i64>,
}

struct JudgeHubInner {
    api_instance_id: String,
    hostname: String,
    pool: PgPool,
    redis: RedisBus,
    bootstrap_token: Option<String>,
    sim_enabled: bool,
    sim_tx: mpsc::Sender<SimTask>,
    next_conn_id: AtomicU64,
    nodes: RwLock<HashMap<String, ConnectedJudge>>,
}

#[derive(Clone)]
pub struct JudgeHub {
    inner: Arc<JudgeHubInner>,
}

impl JudgeHub {
    pub fn new(
        pool: PgPool,
        redis: RedisBus,
        bootstrap_token: Option<String>,
        sim_enabled: bool,
        sim_threshold: i16,
    ) -> Self {
        let hostname = std::env::var("HOSTNAME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "hgoj-api".to_string());
        let short_id = &Uuid::new_v4().to_string()[..8];
        let api_instance_id = format!("{}-{}", hostname, short_id);

        let (sim_tx, mut sim_rx) = mpsc::channel::<SimTask>(512);
        let pool_sim = pool.clone();
        tokio::spawn(async move {
            while let Some(task) = sim_rx.recv().await {
                if !sim_enabled {
                    continue;
                }
                let Ok(Some(source)) = get_submission_source(&pool_sim, task.submission_id).await
                else {
                    continue;
                };
                let candidates = match fetch_candidate_ac_sources(
                    &pool_sim,
                    task.submission_id,
                    task.user_id,
                    task.problem_id,
                    task.contest_id,
                    200,
                )
                .await
                {
                    Ok(c) => c,
                    Err(e) => {
                        warn!(submission_id = task.submission_id, error = %e, "SIM candidate query failed");
                        continue;
                    }
                };
                let best = tokio::task::spawn_blocking(move || {
                    let mut best: Option<(i64, i16)> = None;
                    for cand in candidates {
                        let pct = compute_similarity_pct(&source, &cand.source);
                        if pct >= sim_threshold && best.map(|(_, b)| pct > b).unwrap_or(true) {
                            best = Some((cand.submission_id, pct));
                        }
                    }
                    best
                })
                .await
                .ok()
                .flatten();

                if let Some((matched_id, pct)) = best {
                    let _ = upsert_similarity_match(
                        &pool_sim,
                        task.submission_id,
                        matched_id,
                        task.problem_id,
                        task.contest_id,
                        pct,
                    )
                    .await;
                }
            }
        });

        Self {
            inner: Arc::new(JudgeHubInner {
                api_instance_id,
                hostname,
                pool,
                redis,
                bootstrap_token: bootstrap_token.filter(|s| !s.trim().is_empty()),
                sim_enabled,
                sim_tx,
                next_conn_id: AtomicU64::new(1),
                nodes: RwLock::new(HashMap::new()),
            }),
        }
    }

    pub fn api_instance_id(&self) -> &str {
        &self.inner.api_instance_id
    }

    pub fn local_connected_count(&self) -> usize {
        self.inner.nodes.try_read().map(|m| m.len()).unwrap_or(0)
    }

    pub async fn local_node_runtimes(&self) -> HashMap<String, JudgeNodeRuntime> {
        let guard = self.inner.nodes.read().await;
        guard
            .values()
            .map(|n| {
                let status = if n.draining {
                    JudgeNodeStatus::Draining
                } else {
                    JudgeNodeStatus::Online
                };
                (
                    n.node_id.clone(),
                    JudgeNodeRuntime {
                        node_id: n.node_id.clone(),
                        api_instance_id: self.inner.api_instance_id.clone(),
                        status,
                        max_concurrency: n.max_concurrency,
                        active_jobs: n.in_flight.len(),
                        metrics: n.metrics.clone(),
                        running_jobs: n.running_jobs.clone(),
                        last_heartbeat_at: n.last_heartbeat_at,
                    },
                )
            })
            .collect()
    }

    /// Authenticate a judge Bearer token against PostgreSQL `judge_tokens` or optional `JUDGE_BOOTSTRAP_TOKEN`.
    pub async fn verify_judge_token(&self, raw_token: &str) -> bool {
        let trimmed = raw_token.trim();
        if trimmed.is_empty() {
            return false;
        }
        if let Some(ref boot) = self.inner.bootstrap_token {
            if crate::security::constant_time_eq(trimmed, boot) {
                return true;
            }
        }
        let hash = sha256_hex(trimmed);
        verify_judge_token_hash(&self.inner.pool, &hash)
            .await
            .unwrap_or(false)
    }

    /// Spawn all background coordination tasks for this API replica.
    pub fn spawn_background_tasks(&self) {
        // 1. Cross-replica dispatch listener (slot-gated + cache-affinity jitter)
        {
            let hub = self.clone();
            let mut rx = self.inner.redis.dispatch_tx.subscribe();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(hint) => {
                            let hub_task = hub.clone();
                            tokio::spawn(async move {
                                hub_task.handle_dispatch_hint(hint).await;
                            });
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                            hub.try_dispatch_all().await;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        // 2. Cross-replica admin control command listener
        {
            let hub = self.clone();
            let mut rx = self.inner.redis.control_tx.subscribe();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(cmd) => hub.handle_control_command(cmd).await,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        // 3. API instance heartbeat + local judge WS watchdog (every 5s)
        {
            let hub = self.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(5));
                loop {
                    interval.tick().await;
                    let local_count = hub.inner.nodes.read().await.len();
                    hub.inner
                        .redis
                        .heartbeat_api_instance(
                            &hub.inner.api_instance_id,
                            &hub.inner.hostname,
                            local_count,
                        )
                        .await;

                    // Detect unresponsive local WS judges (> 20s without heartbeat)
                    let stale_nodes: Vec<(String, mpsc::UnboundedSender<HubToJudge>)> = {
                        let now = Utc::now();
                        let guard = hub.inner.nodes.read().await;
                        guard
                            .values()
                            .filter(|n| (now - n.last_heartbeat_at).num_seconds() > 20)
                            .map(|n| (n.node_id.clone(), n.tx.clone()))
                            .collect()
                    };
                    for (node_id, tx) in stale_nodes {
                        warn!(node_id = %node_id, "Judge node heartbeat timeout (>20s), closing connection");
                        let _ = tx.send(HubToJudge::ForceDisconnect {
                            reason: "heartbeat_timeout".to_string(),
                        });
                    }
                }
            });
        }

        // 4. Distributed Lease Reaper + missed-dispatch sweeper (every 15s, Redis NX lock)
        {
            let hub = self.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(15));
                loop {
                    interval.tick().await;
                    if !hub
                        .inner
                        .redis
                        .try_acquire_reaper_lock(&hub.inner.api_instance_id, 14)
                        .await
                    {
                        continue;
                    }
                    hub.run_reaper_cycle().await;
                }
            });
        }

        // 5. Periodic problem submission/accepted count reconciliation (every 10 minutes)
        {
            let hub = self.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(600));
                interval.tick().await; // skip immediate tick
                loop {
                    interval.tick().await;
                    if !hub
                        .inner
                        .redis
                        .try_acquire_reaper_lock(
                            &format!("{}:reconcile", hub.inner.api_instance_id),
                            30,
                        )
                        .await
                    {
                        continue;
                    }
                    if let Err(e) = recalculate_all_problem_counts(&hub.inner.pool).await {
                        warn!(error = %e, "Failed to reconcile problem counts");
                    }
                }
            });
        }
    }

    pub async fn shutdown(&self) {
        self.inner
            .redis
            .remove_api_instance(&self.inner.api_instance_id)
            .await;
    }

    async fn run_reaper_cycle(&self) {
        let alive_apis = self
            .inner
            .redis
            .list_alive_api_instances(&self.inner.api_instance_id)
            .await;
        let mut alive_node_map = self.inner.redis.list_node_runtimes().await;
        for (k, v) in self.local_node_runtimes().await {
            alive_node_map.entry(k).or_insert(v);
        }
        let alive_nodes: Vec<String> = alive_node_map.keys().cloned().collect();

        if let Ok(offlined) = mark_stale_judge_nodes_offline(&self.inner.pool, &alive_nodes).await {
            if offlined > 0 {
                warn!(offlined, "Marked stale judge nodes offline");
                self.inner
                    .redis
                    .publish_judge_event("nodes_stale_offlined".to_string())
                    .await;
            }
        }

        let mut need_dispatch_sub = false;
        let mut need_dispatch_run = false;

        match reclaim_orphaned_submissions(&self.inner.pool, &alive_apis, &alive_nodes, 600, 3)
            .await
        {
            Ok((requeued, failed)) if requeued > 0 || failed > 0 => {
                warn!(requeued, failed, "Reclaimed orphaned judging submissions");
                if requeued > 0 {
                    need_dispatch_sub = true;
                }
            }
            Err(e) => error!(error = %e, "Failed to reclaim orphaned submissions"),
            _ => {}
        }

        match reclaim_orphaned_custom_runs(&self.inner.pool, &alive_apis, &alive_nodes, 180, 3)
            .await
        {
            Ok((requeued, failed)) if requeued > 0 || failed > 0 => {
                warn!(requeued, failed, "Reclaimed orphaned custom runs");
                if requeued > 0 {
                    need_dispatch_run = true;
                }
            }
            Err(e) => error!(error = %e, "Failed to reclaim orphaned custom runs"),
            _ => {}
        }

        let mut need_dispatch_regen = false;
        match recover_stale_regen_jobs(&self.inner.pool, &alive_nodes).await {
            Ok(requeued) if requeued > 0 => {
                warn!(requeued, "Reclaimed stale testdata regen jobs");
                need_dispatch_regen = true;
            }
            Err(e) => error!(error = %e, "Failed to reclaim stale testdata regen jobs"),
            _ => {}
        }

        // Sweep for any queued items that might have missed a Redis publish during a Redis restart
        if !need_dispatch_sub && !alive_nodes.is_empty() {
            if let Ok(true) = has_queued_submissions(&self.inner.pool).await {
                need_dispatch_sub = true;
            }
        }
        if !need_dispatch_run && !alive_nodes.is_empty() {
            if let Ok(true) = has_queued_custom_runs(&self.inner.pool).await {
                need_dispatch_run = true;
            }
        }

        if need_dispatch_sub {
            self.inner
                .redis
                .publish_dispatch(DispatchHint {
                    job_type: JudgeJobType::Submission,
                    problem_id: None,
                    testdata_sha256: None,
                    language_id: None,
                    priority: 20,
                })
                .await;
        }
        if need_dispatch_run {
            self.inner
                .redis
                .publish_dispatch(DispatchHint {
                    job_type: JudgeJobType::CustomRun,
                    problem_id: None,
                    testdata_sha256: None,
                    language_id: None,
                    priority: 15,
                })
                .await;
        }
        if need_dispatch_regen {
            self.inner
                .redis
                .publish_dispatch(DispatchHint {
                    job_type: JudgeJobType::TestdataRegen,
                    problem_id: None,
                    testdata_sha256: None,
                    language_id: None,
                    priority: 5,
                })
                .await;
        }
    }

    async fn handle_dispatch_hint(&self, hint: DispatchHint) {
        let (has_eligible, has_cache_hit) = {
            let guard = self.inner.nodes.read().await;
            let mut eligible = false;
            let mut hit = false;
            for node in guard.values() {
                if node.draining || node.reserved_slots >= node.max_concurrency {
                    continue;
                }
                if let Some(lang) = hint.language_id {
                    if !node.supported_languages.is_empty()
                        && !node.supported_languages.contains(&lang)
                    {
                        continue;
                    }
                }
                eligible = true;
                if let (Some(pid), Some(ref sha)) = (hint.problem_id, &hint.testdata_sha256) {
                    if node
                        .cached_problems
                        .get(&pid)
                        .map(|s| s == sha)
                        .unwrap_or(false)
                    {
                        hit = true;
                    }
                }
            }
            (eligible, hit)
        };

        if !has_eligible {
            return;
        }

        // Cache-affinity scheduling without central locks:
        // replicas with a cached node claim at 0ms; non-cached replicas wait 25-45ms.
        if hint.problem_id.is_some() && hint.testdata_sha256.is_some() && !has_cache_hit {
            let delay_ms = rand::rng().random_range(25..=45);
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }

        self.try_dispatch_all().await;
    }

    async fn handle_control_command(&self, cmd: JudgeControlCommand) {
        match cmd {
            JudgeControlCommand::Drain { node_id, draining } => {
                let mut should_dispatch = false;
                let runtime_opt = {
                    let mut guard = self.inner.nodes.write().await;
                    if let Some(node) = guard.get_mut(&node_id) {
                        node.draining = draining;
                        let _ = node.tx.send(HubToJudge::SetDraining { draining });
                        if !draining {
                            should_dispatch = true;
                        }
                        Some(self.build_runtime(node))
                    } else {
                        None
                    }
                };
                if let Some(rt) = runtime_opt {
                    self.inner.redis.set_node_runtime(&rt).await;
                    self.inner
                        .redis
                        .publish_judge_event(format!("drain:{}:{}", node_id, draining))
                        .await;
                }
                if should_dispatch {
                    self.try_dispatch_all().await;
                }
            }
            JudgeControlCommand::Disconnect { node_id, reason } => {
                let tx_opt = {
                    let guard = self.inner.nodes.read().await;
                    guard.get(&node_id).map(|n| n.tx.clone())
                };
                if let Some(tx) = tx_opt {
                    info!(node_id = %node_id, reason = %reason, "Sending ForceDisconnect to judge node");
                    let _ = tx.send(HubToJudge::ForceDisconnect { reason });
                }
            }
            JudgeControlCommand::CancelJob {
                node_id,
                job_type,
                job_id,
                dispatch_token,
            } => {
                let tx_opt = {
                    let guard = self.inner.nodes.read().await;
                    guard.get(&node_id).map(|n| n.tx.clone())
                };
                if let Some(tx) = tx_opt {
                    let _ = tx.send(HubToJudge::CancelJob {
                        job_type,
                        job_id,
                        dispatch_token,
                    });
                }
            }
        }
    }

    fn build_runtime(&self, node: &ConnectedJudge) -> JudgeNodeRuntime {
        JudgeNodeRuntime {
            node_id: node.node_id.clone(),
            api_instance_id: self.inner.api_instance_id.clone(),
            status: if node.draining {
                JudgeNodeStatus::Draining
            } else {
                JudgeNodeStatus::Online
            },
            max_concurrency: node.max_concurrency,
            active_jobs: node.in_flight.len(),
            metrics: node.metrics.clone(),
            running_jobs: node.running_jobs.clone(),
            last_heartbeat_at: node.last_heartbeat_at,
        }
    }

    /// Greedily dispatch queued submissions (priority 1) and custom runs (priority 2) to free local judge slots.
    pub async fn try_dispatch_all(&self) {
        loop {
            let Some((node_id, supported_langs, cached_pids, tx)) = self.reserve_best_slot().await
            else {
                return;
            };

            let dispatch_token = Uuid::new_v4().to_string();

            // Priority 1: Formal submissions
            match claim_next_submission(
                &self.inner.pool,
                &node_id,
                &self.inner.api_instance_id,
                &dispatch_token,
                &supported_langs,
                &cached_pids,
            )
            .await
            {
                Ok(Some(job)) => {
                    let sub_id = job.id;
                    let payload = SubmissionDispatchPayload {
                        id: job.id,
                        user_id: job.user_id,
                        problem_id: job.problem_id,
                        contest_id: job.contest_id,
                        language_id: job.language_id,
                        source: job.source,
                        time_limit_ms: job.time_limit_ms,
                        memory_limit_kb: job.memory_limit_kb,
                        is_special_judge: job.is_special_judge,
                        spj_type: job.spj_type,
                        spj_sha256: job.spj_sha256,
                        testdata_sha256: job.testdata_sha256,
                        judge_attempts: job.judge_attempts,
                        scoring_mode: job.scoring_mode,
                        subtasks: job.subtasks,
                    };

                    {
                        let mut guard = self.inner.nodes.write().await;
                        if let Some(node) = guard.get_mut(&node_id) {
                            node.in_flight
                                .insert((JudgeJobType::Submission, sub_id), dispatch_token.clone());
                        }
                    }

                    if tx
                        .send(HubToJudge::DispatchSubmission {
                            dispatch_token: dispatch_token.clone(),
                            job: payload,
                        })
                        .is_err()
                    {
                        self.release_slot_and_flight(
                            &node_id,
                            Some((JudgeJobType::Submission, sub_id)),
                        )
                        .await;
                        let _ =
                            requeue_submission_by_token(&self.inner.pool, sub_id, &dispatch_token)
                                .await;
                        return;
                    }

                    self.inner
                        .redis
                        .publish_submission_event(SubmissionEvent {
                            id: sub_id,
                            status: SubmissionStatus::Judging,
                            result: None,
                            time_ms: None,
                            memory_kb: None,
                            pass_rate: None,
                            score: None,
                            score_max: None,
                            subtask_scores: vec![],
                            judge_detail: vec![],
                            compile_output: None,
                            runtime_output: None,
                            error_message: None,
                            stage: None,
                            completed_cases: None,
                            total_cases: None,
                        })
                        .await;
                    self.publish_node_rt_update(&node_id).await;
                    continue;
                }
                Ok(None) => {}
                Err(e) => {
                    error!(error = %e, "Failed to claim next submission");
                    self.release_slot_and_flight(&node_id, None).await;
                    return;
                }
            }

            // Priority 2: Online custom runs
            match claim_next_custom_run(
                &self.inner.pool,
                &node_id,
                &self.inner.api_instance_id,
                &dispatch_token,
                &supported_langs,
            )
            .await
            {
                Ok(Some(run)) => {
                    let run_id = run.id;
                    let payload = CustomRunDispatchPayload {
                        id: run.id,
                        user_id: run.user_id,
                        language_id: run.language_id,
                        source: run.source,
                        input_text: run.input_text,
                    };

                    {
                        let mut guard = self.inner.nodes.write().await;
                        if let Some(node) = guard.get_mut(&node_id) {
                            node.in_flight
                                .insert((JudgeJobType::CustomRun, run_id), dispatch_token.clone());
                        }
                    }

                    if tx
                        .send(HubToJudge::DispatchCustomRun {
                            dispatch_token: dispatch_token.clone(),
                            job: payload,
                        })
                        .is_err()
                    {
                        self.release_slot_and_flight(
                            &node_id,
                            Some((JudgeJobType::CustomRun, run_id)),
                        )
                        .await;
                        let _ =
                            requeue_custom_run_by_token(&self.inner.pool, run_id, &dispatch_token)
                                .await;
                        return;
                    }

                    self.inner
                        .redis
                        .publish_custom_run_event(CustomRunEvent {
                            id: run_id,
                            status: SubmissionStatus::Judging,
                            result: None,
                            time_ms: None,
                            memory_kb: None,
                            stdout_text: None,
                            stderr_text: None,
                            compile_output: None,
                            error_message: None,
                        })
                        .await;
                    self.publish_node_rt_update(&node_id).await;
                    continue;
                }
                Ok(None) => {
                    // Priority 3: asynchronous testdata regeneration.
                    match claim_next_regen_job(
                        &self.inner.pool,
                        &node_id,
                        &self.inner.api_instance_id,
                        &dispatch_token,
                        &supported_langs,
                    )
                    .await
                    {
                        Ok(Some(job)) => {
                            let job_id = job.id;
                            let payload = TestdataRegenDispatchPayload {
                                id: job.id,
                                problem_id: job.problem_id,
                                input_name: job.input_name,
                                language_id: job.language_id,
                                source: job.source,
                                time_limit_ms: job.time_limit_ms,
                                memory_limit_kb: job.memory_limit_kb,
                                testdata_sha256: job.testdata_sha256,
                                judge_attempts: job.judge_attempts,
                                max_output_bytes: 16 * 1024 * 1024,
                            };
                            {
                                let mut guard = self.inner.nodes.write().await;
                                if let Some(node) = guard.get_mut(&node_id) {
                                    node.in_flight.insert(
                                        (JudgeJobType::TestdataRegen, job_id),
                                        dispatch_token.clone(),
                                    );
                                }
                            }
                            if tx
                                .send(HubToJudge::DispatchTestdataRegen {
                                    dispatch_token: dispatch_token.clone(),
                                    job: payload,
                                })
                                .is_err()
                            {
                                self.release_slot_and_flight(
                                    &node_id,
                                    Some((JudgeJobType::TestdataRegen, job_id)),
                                )
                                .await;
                                let _ = requeue_regen_by_token(
                                    &self.inner.pool,
                                    job_id,
                                    &dispatch_token,
                                )
                                .await;
                                return;
                            }
                            self.publish_node_rt_update(&node_id).await;
                            continue;
                        }
                        Ok(None) => {
                            // All queues empty
                            self.release_slot_and_flight(&node_id, None).await;
                            return;
                        }
                        Err(e) => {
                            error!(error = %e, "Failed to claim next testdata regen job");
                            self.release_slot_and_flight(&node_id, None).await;
                            return;
                        }
                    }
                }
                Err(e) => {
                    error!(error = %e, "Failed to claim next custom run");
                    self.release_slot_and_flight(&node_id, None).await;
                    return;
                }
            }
        }
    }

    async fn reserve_best_slot(
        &self,
    ) -> Option<(
        String,
        Vec<i16>,
        Vec<i64>,
        mpsc::UnboundedSender<HubToJudge>,
    )> {
        let mut guard = self.inner.nodes.write().await;
        // Pick non-draining node with highest free-slot ratio
        let best_id = guard
            .values()
            .filter(|n| !n.draining && n.reserved_slots < n.max_concurrency)
            .max_by(|a, b| {
                let ratio_a = (a.max_concurrency - a.reserved_slots) as f64
                    / (a.max_concurrency.max(1) as f64);
                let ratio_b = (b.max_concurrency - b.reserved_slots) as f64
                    / (b.max_concurrency.max(1) as f64);
                ratio_a
                    .partial_cmp(&ratio_b)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|n| n.node_id.clone())?;

        let node = guard.get_mut(&best_id)?;
        node.reserved_slots += 1;
        let cached_pids: Vec<i64> = node.cached_problems.keys().copied().collect();
        Some((
            node.node_id.clone(),
            node.supported_languages.clone(),
            cached_pids,
            node.tx.clone(),
        ))
    }

    async fn release_slot_and_flight(
        &self,
        node_id: &str,
        flight_key: Option<(JudgeJobType, i64)>,
    ) {
        let mut guard = self.inner.nodes.write().await;
        if let Some(node) = guard.get_mut(node_id) {
            node.reserved_slots = node.reserved_slots.saturating_sub(1);
            if let Some(k) = flight_key {
                node.in_flight.remove(&k);
            }
        }
    }

    async fn publish_node_rt_update(&self, node_id: &str) {
        let rt_opt = {
            let guard = self.inner.nodes.read().await;
            guard.get(node_id).map(|n| self.build_runtime(n))
        };
        if let Some(rt) = rt_opt {
            self.inner.redis.set_node_runtime(&rt).await;
            self.inner
                .redis
                .publish_judge_event(format!("update:{}", node_id))
                .await;
        }
    }

    /// Handle an authenticated judge WebSocket lifecycle end-to-end.
    pub async fn handle_ws_connection(&self, socket: WebSocket, client_ip: Option<String>) {
        let (mut ws_tx, mut ws_rx) = socket.split();

        // Wait up to 10 seconds for initial Hello frame
        let hello = match tokio::time::timeout(Duration::from_secs(10), ws_rx.next()).await {
            Ok(Some(Ok(Message::Text(txt)))) => match serde_json::from_str::<JudgeToHub>(&txt) {
                Ok(JudgeToHub::Hello {
                    node_id,
                    display_name,
                    hostname,
                    version,
                    max_concurrency,
                    supported_languages,
                    cached_problems,
                }) => (
                    node_id,
                    display_name,
                    hostname,
                    version,
                    max_concurrency.max(1),
                    supported_languages,
                    cached_problems,
                ),
                Ok(_) => {
                    warn!("Judge WS first frame was not Hello, closing");
                    return;
                }
                Err(e) => {
                    warn!(error = %e, "Malformed Hello frame from judge");
                    return;
                }
            },
            _ => {
                warn!("Judge WS timed out waiting for Hello");
                return;
            }
        };

        let (
            node_id,
            display_name,
            hostname,
            version,
            max_concurrency,
            supported_languages,
            cached_problems,
        ) = hello;

        let db_node = match upsert_judge_node_online(
            &self.inner.pool,
            &node_id,
            &display_name,
            &hostname,
            client_ip.as_deref(),
            &version,
            &self.inner.api_instance_id,
            max_concurrency as i32,
            &supported_languages,
        )
        .await
        {
            Ok(row) => row,
            Err(e) => {
                error!(node_id = %node_id, error = %e, "Failed to register judge node in DB");
                return;
            }
        };

        let conn_id = self.inner.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let (tx, mut rx) = mpsc::unbounded_channel::<HubToJudge>();
        let draining = db_node.admin_draining;

        // Send Welcome immediately
        let _ = tx.send(HubToJudge::Welcome {
            api_instance_id: self.inner.api_instance_id.clone(),
            heartbeat_interval_secs: 5,
            draining,
        });

        let initial_rt = {
            let mut guard = self.inner.nodes.write().await;
            if let Some(old) = guard.insert(
                node_id.clone(),
                ConnectedJudge {
                    conn_id,
                    node_id: node_id.clone(),
                    tx: tx.clone(),
                    max_concurrency,
                    reserved_slots: 0,
                    draining,
                    supported_languages,
                    cached_problems: cached_problems.into_iter().collect(),
                    in_flight: HashMap::new(),
                    metrics: JudgeNodeMetrics::default(),
                    running_jobs: vec![],
                    last_heartbeat_at: Utc::now(),
                },
            ) {
                let _ = old.tx.send(HubToJudge::ForceDisconnect {
                    reason: "replaced_by_new_connection".to_string(),
                });
            }
            self.build_runtime(guard.get(&node_id).unwrap())
        };

        self.inner.redis.set_node_runtime(&initial_rt).await;
        self.inner
            .redis
            .publish_judge_event(format!("online:{}", node_id))
            .await;

        info!(
            node_id = %node_id,
            max_concurrency,
            draining,
            api_instance = %self.inner.api_instance_id,
            "Judge node connected"
        );

        // Writer task
        let writer_handle = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                let is_disconnect = matches!(msg, HubToJudge::ForceDisconnect { .. });
                if let Ok(json) = serde_json::to_string(&msg) {
                    if ws_tx.send(Message::Text(json.into())).await.is_err() {
                        break;
                    }
                }
                if is_disconnect {
                    let _ = ws_tx.send(Message::Close(None)).await;
                    break;
                }
            }
        });

        // Kick off dispatch immediately if there are queued jobs waiting
        if !draining {
            let hub_kick = self.clone();
            tokio::spawn(async move {
                hub_kick.try_dispatch_all().await;
            });
        }

        // Reader loop
        while let Some(frame) = ws_rx.next().await {
            match frame {
                Ok(Message::Text(txt)) => match serde_json::from_str::<JudgeToHub>(&txt) {
                    Ok(msg) => self.handle_judge_message(&node_id, conn_id, msg).await,
                    Err(e) => {
                        warn!(node_id = %node_id, error = %e, "Invalid JSON frame from judge")
                    }
                },
                Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {
                    let mut guard = self.inner.nodes.write().await;
                    if let Some(node) = guard.get_mut(&node_id) {
                        if node.conn_id == conn_id {
                            node.last_heartbeat_at = Utc::now();
                        }
                    }
                }
                Ok(Message::Close(_)) => break,
                Ok(Message::Binary(_)) => {}
                Err(e) => {
                    debug!(node_id = %node_id, error = %e, "Judge WS read error");
                    break;
                }
            }
        }

        writer_handle.abort();
        self.handle_disconnect(&node_id, conn_id).await;
    }

    async fn handle_judge_message(&self, node_id: &str, conn_id: u64, msg: JudgeToHub) {
        match msg {
            JudgeToHub::Hello { .. } => {}
            JudgeToHub::Heartbeat {
                active_jobs: _,
                metrics,
                running_jobs,
            } => {
                let rt_opt = {
                    let mut guard = self.inner.nodes.write().await;
                    if let Some(node) = guard.get_mut(node_id) {
                        if node.conn_id == conn_id {
                            node.last_heartbeat_at = Utc::now();
                            node.metrics = metrics;
                            node.running_jobs = running_jobs;
                            Some(self.build_runtime(node))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(rt) = rt_opt {
                    self.inner.redis.set_node_runtime(&rt).await;
                    self.inner
                        .redis
                        .publish_judge_event(format!("hb:{}", node_id))
                        .await;
                }
            }
            JudgeToHub::JobAck {
                job_type,
                job_id,
                dispatch_token: _,
            } => {
                debug!(node_id = %node_id, ?job_type, job_id, "Judge acknowledged job");
            }
            JudgeToHub::JobReject {
                job_type,
                job_id,
                dispatch_token,
                reason,
            } => {
                warn!(node_id = %node_id, ?job_type, job_id, reason = %reason, "Judge rejected job, requeuing");
                self.release_slot_and_flight(node_id, Some((job_type, job_id)))
                    .await;
                match job_type {
                    JudgeJobType::Submission => {
                        let _ =
                            requeue_submission_by_token(&self.inner.pool, job_id, &dispatch_token)
                                .await;
                    }
                    JudgeJobType::CustomRun => {
                        let _ =
                            requeue_custom_run_by_token(&self.inner.pool, job_id, &dispatch_token)
                                .await;
                    }
                    JudgeJobType::TestdataRegen => {
                        let _ =
                            requeue_regen_by_token(&self.inner.pool, job_id, &dispatch_token).await;
                    }
                }
                self.publish_node_rt_update(node_id).await;
                self.inner
                    .redis
                    .publish_dispatch(DispatchHint {
                        job_type,
                        problem_id: None,
                        testdata_sha256: None,
                        language_id: None,
                        priority: 20,
                    })
                    .await;
            }
            JudgeToHub::JobProgress {
                job_type,
                job_id,
                dispatch_token: _,
                stage,
                completed_cases,
                total_cases,
                latest_case,
            } => {
                if job_type == JudgeJobType::Submission {
                    let details = latest_case.into_iter().collect();
                    self.inner
                        .redis
                        .publish_submission_event(SubmissionEvent {
                            id: job_id,
                            status: SubmissionStatus::Judging,
                            result: None,
                            time_ms: None,
                            memory_kb: None,
                            pass_rate: None,
                            score: None,
                            score_max: None,
                            subtask_scores: vec![],
                            judge_detail: details,
                            compile_output: None,
                            runtime_output: None,
                            error_message: None,
                            stage: Some(stage),
                            completed_cases: Some(completed_cases),
                            total_cases: Some(total_cases),
                        })
                        .await;
                }
            }
            JudgeToHub::SubmissionFinished {
                submission_id,
                dispatch_token,
                outcome,
            } => {
                self.release_slot_and_flight(
                    node_id,
                    Some((JudgeJobType::Submission, submission_id)),
                )
                .await;

                let is_internal_err = outcome.result == JudgeResult::InternalError;
                let is_ac = outcome.result == JudgeResult::Accepted;

                let finish_res = finish_submission(
                    &self.inner.pool,
                    FinishSubmissionInput {
                        submission_id,
                        problem_id: outcome.problem_id,
                        result: outcome.result,
                        time_ms: outcome.time_ms,
                        memory_kb: outcome.memory_kb,
                        pass_rate: outcome.pass_rate,
                        judge_detail: outcome.judge_detail.clone(),
                        score: outcome.score,
                        score_max: outcome.score_max,
                        subtask_scores: outcome.subtasks.clone(),
                        compile_output: outcome.compile_output.clone(),
                        runtime_output: outcome.runtime_output.clone(),
                        error_message: outcome.error_message.clone(),
                    },
                    &dispatch_token,
                )
                .await;

                match finish_res {
                    Ok(Some(meta)) => {
                        let now = Utc::now();
                        let started = meta.judge_started_at.unwrap_or(now);
                        let queue_wait_ms = (started - meta.queued_at).num_milliseconds().max(0);
                        let judge_ms = (now - started).num_milliseconds().max(0);

                        let _ = increment_judge_node_stats(
                            &self.inner.pool,
                            node_id,
                            if is_internal_err { 0 } else { 1 },
                            if is_internal_err { 1 } else { 0 },
                        )
                        .await;
                        self.inner
                            .redis
                            .record_job_metrics(is_internal_err, queue_wait_ms, judge_ms)
                            .await;

                        self.inner
                            .redis
                            .publish_submission_event(SubmissionEvent {
                                id: submission_id,
                                status: SubmissionStatus::Finished,
                                result: Some(outcome.result),
                                time_ms: Some(outcome.time_ms),
                                memory_kb: Some(outcome.memory_kb),
                                pass_rate: outcome.pass_rate,
                                score: Some(outcome.score),
                                score_max: Some(outcome.score_max),
                                subtask_scores: outcome.subtasks,
                                judge_detail: outcome.judge_detail,
                                compile_output: outcome.compile_output,
                                runtime_output: outcome.runtime_output,
                                error_message: outcome.error_message,
                                stage: None,
                                completed_cases: None,
                                total_cases: None,
                            })
                            .await;

                        if let Some(rid) = meta.virtual_round_id {
                            self.inner
                                .redis
                                .del_kv(&format!("hgoj:vscoreboard:{rid}"))
                                .await;
                        }

                        if is_ac && meta.virtual_round_id.is_none() {
                            if let Err(e) = hgoj_db::points::award_submission_ac_points(
                                &self.inner.pool,
                                &meta,
                                submission_id,
                            )
                            .await
                            {
                                warn!(
                                    submission_id,
                                    user_id = meta.user_id,
                                    error = %e,
                                    "Failed to award AC points (isolated from judge pipeline)"
                                );
                            }
                        }

                        if is_ac && self.inner.sim_enabled && meta.virtual_round_id.is_none() {
                            let _ = self.inner.sim_tx.try_send(SimTask {
                                submission_id,
                                user_id: meta.user_id,
                                problem_id: meta.problem_id,
                                contest_id: meta.contest_id,
                            });
                        }
                    }
                    Ok(None) => {
                        warn!(
                            node_id = %node_id,
                            submission_id,
                            "Discarded stale SubmissionFinished due to fencing token mismatch"
                        );
                    }
                    Err(e) => {
                        error!(submission_id, error = %e, "Failed to persist submission result");
                        let _ = fail_submission(
                            &self.inner.pool,
                            submission_id,
                            Some(&dispatch_token),
                            "保存判题结果失败",
                        )
                        .await;
                    }
                }

                self.publish_node_rt_update(node_id).await;
                self.try_dispatch_all().await;
            }
            JudgeToHub::CustomRunFinished {
                run_id,
                dispatch_token,
                outcome,
            } => {
                self.release_slot_and_flight(node_id, Some((JudgeJobType::CustomRun, run_id)))
                    .await;

                let is_internal_err = outcome.result == JudgeResult::InternalError;
                let finish_res = finish_custom_run(
                    &self.inner.pool,
                    FinishCustomRunInput {
                        id: run_id,
                        result: outcome.result,
                        time_ms: outcome.time_ms,
                        memory_kb: outcome.memory_kb,
                        stdout_text: outcome.stdout_text.clone(),
                        stderr_text: outcome.stderr_text.clone(),
                        compile_output: outcome.compile_output.clone(),
                        error_message: outcome.error_message.clone(),
                    },
                    &dispatch_token,
                )
                .await;

                match finish_res {
                    Ok(Some((created_at, started_at))) => {
                        let now = Utc::now();
                        let started = started_at.unwrap_or(now);
                        let wait_ms = (started - created_at).num_milliseconds().max(0);
                        let judge_ms = (now - started).num_milliseconds().max(0);

                        let _ = increment_judge_node_stats(
                            &self.inner.pool,
                            node_id,
                            if is_internal_err { 0 } else { 1 },
                            if is_internal_err { 1 } else { 0 },
                        )
                        .await;
                        self.inner
                            .redis
                            .record_job_metrics(is_internal_err, wait_ms, judge_ms)
                            .await;

                        self.inner
                            .redis
                            .publish_custom_run_event(CustomRunEvent {
                                id: run_id,
                                status: SubmissionStatus::Finished,
                                result: Some(outcome.result),
                                time_ms: Some(outcome.time_ms),
                                memory_kb: Some(outcome.memory_kb),
                                stdout_text: outcome.stdout_text,
                                stderr_text: outcome.stderr_text,
                                compile_output: outcome.compile_output,
                                error_message: outcome.error_message,
                            })
                            .await;
                    }
                    Ok(None) => {
                        warn!(
                            node_id = %node_id,
                            run_id,
                            "Discarded stale CustomRunFinished due to fencing token mismatch"
                        );
                    }
                    Err(e) => {
                        error!(run_id, error = %e, "Failed to persist custom run result");
                        let _ = fail_custom_run(
                            &self.inner.pool,
                            run_id,
                            Some(&dispatch_token),
                            "保存自测结果失败",
                        )
                        .await;
                    }
                }

                self.publish_node_rt_update(node_id).await;
                self.try_dispatch_all().await;
            }
            JudgeToHub::TestdataRegenFinished {
                job_id,
                dispatch_token,
                outcome,
            } => {
                self.release_slot_and_flight(node_id, Some((JudgeJobType::TestdataRegen, job_id)))
                    .await;
                let persisted = finish_regen_job(
                    &self.inner.pool,
                    job_id,
                    &dispatch_token,
                    outcome.result,
                    outcome.time_ms,
                    outcome.memory_kb,
                    outcome.output.as_deref(),
                    outcome.error_message.as_deref(),
                )
                .await;
                if let Err(e) = persisted {
                    error!(job_id, error = %e, "Failed to persist testdata regen result");
                    let _ = fail_regen_job(
                        &self.inner.pool,
                        job_id,
                        Some(&dispatch_token),
                        "保存造数据结果失败",
                    )
                    .await;
                }
                self.inner
                    .redis
                    .publish_judge_event(format!("regen:{job_id}"))
                    .await;
                self.publish_node_rt_update(node_id).await;
                self.try_dispatch_all().await;
            }
            JudgeToHub::CacheUpdated {
                problem_id,
                testdata_sha256,
                evicted_problem_ids,
            } => {
                let mut guard = self.inner.nodes.write().await;
                if let Some(node) = guard.get_mut(node_id) {
                    if node.conn_id == conn_id {
                        node.cached_problems.insert(problem_id, testdata_sha256);
                        for evicted in evicted_problem_ids {
                            node.cached_problems.remove(&evicted);
                        }
                    }
                }
            }
        }
    }

    async fn handle_disconnect(&self, node_id: &str, conn_id: u64) {
        let removed = {
            let mut guard = self.inner.nodes.write().await;
            match guard.get(node_id) {
                Some(existing) if existing.conn_id == conn_id => {
                    guard.remove(node_id);
                    true
                }
                _ => false,
            }
        };

        if !removed {
            return;
        }

        info!(node_id = %node_id, "Judge node disconnected, reclaiming in-flight jobs");
        self.inner.redis.remove_node_runtime(node_id).await;
        let _ =
            mark_judge_node_offline(&self.inner.pool, node_id, Some(&self.inner.api_instance_id))
                .await;

        let mut requeued_sub = 0;
        if let Ok((rq, failed)) =
            reclaim_submissions_for_node(&self.inner.pool, node_id, &self.inner.api_instance_id, 3)
                .await
        {
            requeued_sub = rq;
            if rq > 0 || failed > 0 {
                warn!(node_id = %node_id, requeued = rq, failed, "Reclaimed submissions from disconnected judge");
            }
        }

        let mut requeued_run = 0;
        if let Ok((rq, failed)) =
            reclaim_custom_runs_for_node(&self.inner.pool, node_id, &self.inner.api_instance_id, 3)
                .await
        {
            requeued_run = rq;
            if rq > 0 || failed > 0 {
                warn!(node_id = %node_id, requeued = rq, failed, "Reclaimed custom runs from disconnected judge");
            }
        }

        let mut requeued_regen = 0;
        if let Ok((rq, failed)) =
            reclaim_regen_jobs_for_node(&self.inner.pool, node_id, &self.inner.api_instance_id, 3)
                .await
        {
            requeued_regen = rq;
            if rq > 0 || failed > 0 {
                warn!(node_id = %node_id, requeued = rq, failed, "Reclaimed testdata regen jobs from disconnected judge");
            }
        }

        self.inner
            .redis
            .publish_judge_event(format!("offline:{}", node_id))
            .await;

        if requeued_sub > 0 {
            self.inner
                .redis
                .publish_dispatch(DispatchHint {
                    job_type: JudgeJobType::Submission,
                    problem_id: None,
                    testdata_sha256: None,
                    language_id: None,
                    priority: 20,
                })
                .await;
        }
        if requeued_run > 0 {
            self.inner
                .redis
                .publish_dispatch(DispatchHint {
                    job_type: JudgeJobType::CustomRun,
                    problem_id: None,
                    testdata_sha256: None,
                    language_id: None,
                    priority: 15,
                })
                .await;
        }
        if requeued_regen > 0 {
            self.inner
                .redis
                .publish_dispatch(DispatchHint {
                    job_type: JudgeJobType::TestdataRegen,
                    problem_id: None,
                    testdata_sha256: None,
                    language_id: None,
                    priority: 5,
                })
                .await;
        }
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}
