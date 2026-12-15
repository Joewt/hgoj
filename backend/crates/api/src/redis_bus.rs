use chrono::{Duration as ChronoDuration, Utc};
use futures_util::StreamExt;
use hgoj_domain::{
    ContestEvent, CustomRunEvent, DispatchHint, JudgeControlCommand, JudgeNodeRuntime,
    SubmissionEvent,
};
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Mutex};
use tracing::{debug, info, warn};
use utoipa::ToSchema;

const CH_DISPATCH: &str = "dispatch";
const CH_SUBMISSION_EVENTS: &str = "submission_events";
const CH_RUN_EVENTS: &str = "run_events";
const CH_CONTEST_EVENTS: &str = "contest_events";
const CH_JUDGE_CONTROL: &str = "judge_control";
const CH_JUDGE_EVENTS: &str = "judge_events";
const CH_STORAGE_CONFIG: &str = "storage.config.changed";

/// Parse the logical database index from a Redis URL (`redis://host:6379/2` or `?db=2`).
/// Returns 0 when absent or unparsable.
pub fn redis_db_index(url: &str) -> i64 {
    let (base, query) = match url.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (url, None),
    };
    if let Some(q) = query {
        for pair in q.split('&') {
            if let Some(v) = pair.strip_prefix("db=") {
                if let Ok(n) = v.parse::<i64>() {
                    return n;
                }
            }
        }
    }
    if base.starts_with("redis+unix:") || base.starts_with("unix:") {
        return 0;
    }
    let after_scheme = base.split_once("://").map(|(_, r)| r).unwrap_or(base);
    after_scheme
        .split_once('/')
        .and_then(|(_, path)| path.trim_matches('/').parse::<i64>().ok())
        .unwrap_or(0)
}

/// Redis Pub/Sub channels are global and ignore `SELECT`/DB index, so multiple HGOJ deployments
/// sharing one Redis instance must use distinct channel namespaces. DB 0 keeps the legacy `hgoj:`
/// namespace for backward compatibility; DB N defaults to `hgoj:dbN:`. `REDIS_CHANNEL_NAMESPACE`
/// overrides the derived value.
pub fn channel_namespace(redis_url: Option<&str>, override_ns: Option<&str>) -> String {
    if let Some(ns) = override_ns.map(str::trim).filter(|s| !s.is_empty()) {
        return ns.trim_end_matches(':').to_string();
    }
    match redis_url.map(redis_db_index).unwrap_or(0) {
        0 => "hgoj".to_string(),
        n => format!("hgoj:db{n}"),
    }
}

#[derive(Debug, Clone)]
struct Channels {
    dispatch: String,
    submission_events: String,
    run_events: String,
    contest_events: String,
    judge_control: String,
    judge_events: String,
    storage_config: String,
}

impl Channels {
    fn new(ns: &str) -> Self {
        let ch = |name: &str| format!("{ns}:{name}");
        Self {
            dispatch: ch(CH_DISPATCH),
            submission_events: ch(CH_SUBMISSION_EVENTS),
            run_events: ch(CH_RUN_EVENTS),
            contest_events: ch(CH_CONTEST_EVENTS),
            judge_control: ch(CH_JUDGE_CONTROL),
            judge_events: ch(CH_JUDGE_EVENTS),
            storage_config: ch(CH_STORAGE_CONFIG),
        }
    }
}

const KEY_API_ALIVE_PREFIX: &str = "hgoj:api:alive:";
const KEY_API_ALIVE_INDEX: &str = "hgoj:api:alive_index";
const KEY_NODE_RT_PREFIX: &str = "hgoj:node:rt:";
const KEY_NODE_RT_INDEX: &str = "hgoj:node:rt_index";
const KEY_METRICS_PREFIX: &str = "hgoj:metrics:min:";
const KEY_REAPER_LOCK: &str = "hgoj:reaper:lock";
const KEY_RATELIMIT_PREFIX: &str = "hgoj:ratelimit:";

const RATE_LIMIT_LUA: &str = r#"
local current = redis.call('INCR', KEYS[1])
if current == 1 then
    redis.call('EXPIRE', KEYS[1], ARGV[1])
end
return current
"#;

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct ClusterRollingMetrics {
    pub completed_5m: i64,
    pub failed_5m: i64,
    pub throughput_per_min: f64,
    pub avg_queue_wait_ms: i64,
    pub avg_judge_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiInstanceHeartbeat {
    pub instance_id: String,
    pub hostname: String,
    pub connected_nodes: usize,
    pub updated_at: chrono::DateTime<Utc>,
}

#[derive(Clone)]
pub struct RedisBus {
    conn: Option<ConnectionManager>,
    redis_url: Option<String>,
    channels: Arc<Channels>,
    pub dispatch_tx: broadcast::Sender<DispatchHint>,
    pub submission_tx: broadcast::Sender<SubmissionEvent>,
    pub run_tx: broadcast::Sender<CustomRunEvent>,
    pub contest_tx: broadcast::Sender<ContestEvent>,
    pub control_tx: broadcast::Sender<JudgeControlCommand>,
    pub judge_event_tx: broadcast::Sender<String>,
    pub storage_config_tx: broadcast::Sender<String>,
    pub global_ranks_refresh_lock: Arc<Mutex<()>>,
}

impl RedisBus {
    pub async fn connect(redis_url: Option<String>) -> Self {
        let (dispatch_tx, _) = broadcast::channel(1024);
        let (submission_tx, _) = broadcast::channel(1024);
        let (run_tx, _) = broadcast::channel(512);
        let (contest_tx, _) = broadcast::channel(512);
        let (control_tx, _) = broadcast::channel(256);
        let (judge_event_tx, _) = broadcast::channel(512);
        let (storage_config_tx, _) = broadcast::channel(16);

        let cleaned_url = redis_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        let ns_override = std::env::var("REDIS_CHANNEL_NAMESPACE").ok();
        let namespace = channel_namespace(cleaned_url.as_deref(), ns_override.as_deref());
        let channels = Arc::new(Channels::new(&namespace));

        let conn = if let Some(ref url) = cleaned_url {
            match redis::Client::open(url.as_str()) {
                Ok(client) => match ConnectionManager::new(client).await {
                    Ok(mgr) => {
                        info!("Connected to Redis multi-replica coordination bus");
                        Some(mgr)
                    }
                    Err(e) => {
                        warn!(error = %e, "Failed to connect Redis ConnectionManager, falling back to local broadcast");
                        None
                    }
                },
                Err(e) => {
                    warn!(error = %e, "Invalid REDIS_URL, falling back to local broadcast");
                    None
                }
            }
        } else {
            None
        };

        if conn.is_some() {
            info!(namespace = %namespace, "Redis Pub/Sub channel namespace");
        }

        Self {
            conn,
            redis_url: cleaned_url,
            channels,
            dispatch_tx,
            submission_tx,
            run_tx,
            contest_tx,
            control_tx,
            judge_event_tx,
            storage_config_tx,
            global_ranks_refresh_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn is_redis_enabled(&self) -> bool {
        self.conn.is_some()
    }

    /// Spawn background Redis Pub/Sub subscriber that fans out messages into local broadcast channels.
    pub fn spawn_subscriber(&self) {
        let Some(url) = self.redis_url.clone() else {
            return;
        };
        let dispatch_tx = self.dispatch_tx.clone();
        let submission_tx = self.submission_tx.clone();
        let run_tx = self.run_tx.clone();
        let contest_tx = self.contest_tx.clone();
        let control_tx = self.control_tx.clone();
        let judge_event_tx = self.judge_event_tx.clone();
        let storage_config_tx = self.storage_config_tx.clone();
        let ch = self.channels.clone();

        tokio::spawn(async move {
            loop {
                let client = match redis::Client::open(url.as_str()) {
                    Ok(c) => c,
                    Err(e) => {
                        warn!(error = %e, "Redis pubsub client open failed");
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        continue;
                    }
                };

                let mut pubsub = match client.get_async_pubsub().await {
                    Ok(ps) => ps,
                    Err(e) => {
                        warn!(error = %e, "Redis pubsub connect failed, retrying");
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        continue;
                    }
                };

                if let Err(e) = pubsub
                    .subscribe(&[
                        ch.dispatch.as_str(),
                        ch.submission_events.as_str(),
                        ch.run_events.as_str(),
                        ch.contest_events.as_str(),
                        ch.judge_control.as_str(),
                        ch.judge_events.as_str(),
                        ch.storage_config.as_str(),
                    ])
                    .await
                {
                    warn!(error = %e, "Redis pubsub subscribe failed, retrying");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    continue;
                }

                info!("Redis Pub/Sub subscriber listening on HGOJ coordination channels");
                let mut stream = pubsub.on_message();
                while let Some(msg) = stream.next().await {
                    let channel = msg.get_channel_name();
                    let Ok(payload) = msg.get_payload::<String>() else {
                        continue;
                    };
                    if channel == ch.dispatch {
                        if let Ok(hint) = serde_json::from_str::<DispatchHint>(&payload) {
                            let _ = dispatch_tx.send(hint);
                        }
                    } else if channel == ch.submission_events {
                        if let Ok(ev) = serde_json::from_str::<SubmissionEvent>(&payload) {
                            debug!(submission_id = ev.id, status = ?ev.status, "Fanning out submission event");
                            let _ = submission_tx.send(ev);
                        }
                    } else if channel == ch.run_events {
                        if let Ok(ev) = serde_json::from_str::<CustomRunEvent>(&payload) {
                            let _ = run_tx.send(ev);
                        }
                    } else if channel == ch.contest_events {
                        if let Ok(ev) = serde_json::from_str::<ContestEvent>(&payload) {
                            let _ = contest_tx.send(ev);
                        }
                    } else if channel == ch.judge_control {
                        if let Ok(cmd) = serde_json::from_str::<JudgeControlCommand>(&payload) {
                            let _ = control_tx.send(cmd);
                        }
                    } else if channel == ch.judge_events {
                        let _ = judge_event_tx.send(payload);
                    } else if channel == ch.storage_config {
                        let _ = storage_config_tx.send(payload);
                    }
                }
                warn!("Redis Pub/Sub stream disconnected, reconnecting");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    pub async fn publish_dispatch(&self, hint: DispatchHint) {
        if let Some(mut conn) = self.conn.clone() {
            if let Ok(payload) = serde_json::to_string(&hint) {
                let res: Result<(), _> = conn.publish(&self.channels.dispatch, payload).await;
                if res.is_ok() {
                    return;
                }
            }
        }
        let _ = self.dispatch_tx.send(hint);
    }

    pub async fn publish_submission_event(&self, ev: SubmissionEvent) {
        if let Some(mut conn) = self.conn.clone() {
            if let Ok(payload) = serde_json::to_string(&ev) {
                let res: Result<(), _> = conn
                    .publish(&self.channels.submission_events, payload)
                    .await;
                if res.is_ok() {
                    return;
                }
            }
        }
        let _ = self.submission_tx.send(ev);
    }

    pub async fn publish_contest_event(&self, ev: ContestEvent) {
        if let Some(mut conn) = self.conn.clone() {
            if let Ok(payload) = serde_json::to_string(&ev) {
                let res: Result<(), _> = conn.publish(&self.channels.contest_events, payload).await;
                if res.is_ok() {
                    return;
                }
            }
        }
        let _ = self.contest_tx.send(ev);
    }

    pub async fn publish_custom_run_event(&self, ev: CustomRunEvent) {
        if let Some(mut conn) = self.conn.clone() {
            if let Ok(payload) = serde_json::to_string(&ev) {
                let res: Result<(), _> = conn.publish(&self.channels.run_events, payload).await;
                if res.is_ok() {
                    return;
                }
            }
        }
        let _ = self.run_tx.send(ev);
    }

    pub async fn publish_judge_control(&self, cmd: JudgeControlCommand) {
        if let Some(mut conn) = self.conn.clone() {
            if let Ok(payload) = serde_json::to_string(&cmd) {
                let res: Result<(), _> = conn.publish(&self.channels.judge_control, payload).await;
                if res.is_ok() {
                    return;
                }
            }
        }
        let _ = self.control_tx.send(cmd);
    }

    /// Notify every API replica that storage settings changed (other replicas reload immediately;
    /// a 60s TTL fallback covers missed messages).
    pub async fn publish_storage_config_changed(&self) {
        let payload = Utc::now().to_rfc3339();
        if let Some(mut conn) = self.conn.clone() {
            let res: Result<(), _> = conn.publish(&self.channels.storage_config, &payload).await;
            if res.is_ok() {
                return;
            }
        }
        let _ = self.storage_config_tx.send(payload);
    }

    pub async fn publish_judge_event(&self, payload: String) {
        if let Some(mut conn) = self.conn.clone() {
            let res: Result<(), _> = conn.publish(&self.channels.judge_events, &payload).await;
            if res.is_ok() {
                return;
            }
        }
        let _ = self.judge_event_tx.send(payload);
    }

    pub async fn heartbeat_api_instance(
        &self,
        instance_id: &str,
        hostname: &str,
        connected_nodes: usize,
    ) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let key = format!("{}{}", KEY_API_ALIVE_PREFIX, instance_id);
        let hb = ApiInstanceHeartbeat {
            instance_id: instance_id.to_string(),
            hostname: hostname.to_string(),
            connected_nodes,
            updated_at: Utc::now(),
        };
        if let Ok(json) = serde_json::to_string(&hb) {
            let _: Result<(), _> = conn.set_ex(&key, json, 20).await;
            let _: Result<(), _> = conn.sadd(KEY_API_ALIVE_INDEX, instance_id).await;
        }
    }

    pub async fn remove_api_instance(&self, instance_id: &str) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let key = format!("{}{}", KEY_API_ALIVE_PREFIX, instance_id);
        let _: Result<(), _> = conn.del(&key).await;
        let _: Result<(), _> = conn.srem(KEY_API_ALIVE_INDEX, instance_id).await;
    }

    pub async fn list_alive_api_instances(&self, local_instance_id: &str) -> Vec<String> {
        let Some(mut conn) = self.conn.clone() else {
            return vec![local_instance_id.to_string()];
        };
        let members: Vec<String> = match conn.smembers(KEY_API_ALIVE_INDEX).await {
            Ok(m) => m,
            Err(_) => return vec![local_instance_id.to_string()],
        };
        if members.is_empty() {
            return vec![local_instance_id.to_string()];
        }
        let keys: Vec<String> = members
            .iter()
            .map(|id| format!("{}{}", KEY_API_ALIVE_PREFIX, id))
            .collect();
        let vals: Vec<Option<String>> = match conn.mget(&keys).await {
            Ok(v) => v,
            Err(_) => return vec![local_instance_id.to_string()],
        };

        let mut alive = Vec::new();
        let mut stale = Vec::new();
        for (id, val) in members.into_iter().zip(vals) {
            if val.is_some() {
                alive.push(id);
            } else {
                stale.push(id);
            }
        }
        if !stale.is_empty() {
            let _: Result<(), _> = conn.srem(KEY_API_ALIVE_INDEX, stale).await;
        }
        if !alive.iter().any(|x| x == local_instance_id) {
            alive.push(local_instance_id.to_string());
        }
        alive
    }

    pub async fn set_node_runtime(&self, rt: &JudgeNodeRuntime) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let key = format!("{}{}", KEY_NODE_RT_PREFIX, rt.node_id);
        if let Ok(json) = serde_json::to_string(rt) {
            let _: Result<(), _> = conn.set_ex(&key, json, 25).await;
            let _: Result<(), _> = conn.sadd(KEY_NODE_RT_INDEX, &rt.node_id).await;
        }
    }

    pub async fn remove_node_runtime(&self, node_id: &str) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let key = format!("{}{}", KEY_NODE_RT_PREFIX, node_id);
        let _: Result<(), _> = conn.del(&key).await;
        let _: Result<(), _> = conn.srem(KEY_NODE_RT_INDEX, node_id).await;
    }

    pub async fn list_node_runtimes(&self) -> HashMap<String, JudgeNodeRuntime> {
        let Some(mut conn) = self.conn.clone() else {
            return HashMap::new();
        };
        let members: Vec<String> = match conn.smembers(KEY_NODE_RT_INDEX).await {
            Ok(m) => m,
            Err(_) => return HashMap::new(),
        };
        if members.is_empty() {
            return HashMap::new();
        }
        let keys: Vec<String> = members
            .iter()
            .map(|id| format!("{}{}", KEY_NODE_RT_PREFIX, id))
            .collect();
        let vals: Vec<Option<String>> = match conn.mget(&keys).await {
            Ok(v) => v,
            Err(_) => return HashMap::new(),
        };

        let mut map = HashMap::new();
        let mut stale = Vec::new();
        for (id, val) in members.into_iter().zip(vals) {
            match val.and_then(|s| serde_json::from_str::<JudgeNodeRuntime>(&s).ok()) {
                Some(rt) => {
                    map.insert(id, rt);
                }
                None => stale.push(id),
            }
        }
        if !stale.is_empty() {
            let _: Result<(), _> = conn.srem(KEY_NODE_RT_INDEX, stale).await;
        }
        map
    }

    pub async fn record_job_metrics(&self, failed: bool, queue_wait_ms: i64, judge_ms: i64) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let bucket = Utc::now().format("%Y%m%d%H%M").to_string();
        let key = format!("{}{}", KEY_METRICS_PREFIX, bucket);
        let mut pipe = redis::pipe();
        if failed {
            pipe.hincr(&key, "failed", 1i64);
        } else {
            pipe.hincr(&key, "completed", 1i64);
        }
        pipe.hincr(&key, "queue_wait_ms_sum", queue_wait_ms.max(0));
        pipe.hincr(&key, "judge_ms_sum", judge_ms.max(0));
        pipe.expire(&key, 600);
        let _: Result<(), _> = pipe.query_async(&mut conn).await;
    }

    pub async fn get_rolling_5m_metrics(&self) -> ClusterRollingMetrics {
        let Some(mut conn) = self.conn.clone() else {
            return ClusterRollingMetrics::default();
        };
        let now = Utc::now();
        let mut pipe = redis::pipe();
        for offset in 0..5 {
            let ts = now - ChronoDuration::minutes(offset);
            let key = format!("{}{}", KEY_METRICS_PREFIX, ts.format("%Y%m%d%H%M"));
            pipe.hgetall(key);
        }
        let buckets: Vec<HashMap<String, i64>> = match pipe.query_async(&mut conn).await {
            Ok(b) => b,
            Err(_) => return ClusterRollingMetrics::default(),
        };

        let mut completed = 0i64;
        let mut failed = 0i64;
        let mut wait_sum = 0i64;
        let mut judge_sum = 0i64;
        for b in buckets {
            completed += b.get("completed").copied().unwrap_or(0);
            failed += b.get("failed").copied().unwrap_or(0);
            wait_sum += b.get("queue_wait_ms_sum").copied().unwrap_or(0);
            judge_sum += b.get("judge_ms_sum").copied().unwrap_or(0);
        }
        let total = completed + failed;
        let avg_wait = if total > 0 { wait_sum / total } else { 0 };
        let avg_judge = if total > 0 { judge_sum / total } else { 0 };
        let throughput = (total as f64) / 5.0;

        ClusterRollingMetrics {
            completed_5m: completed,
            failed_5m: failed,
            throughput_per_min: (throughput * 10.0).round() / 10.0,
            avg_queue_wait_ms: avg_wait,
            avg_judge_ms: avg_judge,
        }
    }

    pub async fn try_acquire_reaper_lock(&self, instance_id: &str, ttl_secs: u64) -> bool {
        let Some(mut conn) = self.conn.clone() else {
            return true;
        };
        let res: Result<Option<String>, _> = redis::cmd("SET")
            .arg(KEY_REAPER_LOCK)
            .arg(instance_id)
            .arg("NX")
            .arg("EX")
            .arg(ttl_secs)
            .query_async(&mut conn)
            .await;
        matches!(res, Ok(Some(_)))
    }

    pub async fn check_rate_limit(
        &self,
        key: &str,
        max_requests: usize,
        window_secs: u64,
    ) -> Option<bool> {
        let mut conn = self.conn.clone()?;
        let full_key = format!("{}{}", KEY_RATELIMIT_PREFIX, key);
        let script = redis::Script::new(RATE_LIMIT_LUA);
        let res: Result<i64, _> = script
            .key(full_key)
            .arg(window_secs.max(1))
            .invoke_async(&mut conn)
            .await;
        match res {
            Ok(count) => Some((count as usize) <= max_requests),
            Err(e) => {
                warn!(error = %e, "Redis rate limit check failed, falling back to local memory");
                None
            }
        }
    }

    pub async fn get_kv(&self, key: &str) -> Option<Option<String>> {
        let mut conn = self.conn.clone()?;
        match conn.get(key).await {
            Ok(val) => Some(val),
            Err(e) => {
                warn!(error = %e, key = %key, "Redis get_kv failed");
                None
            }
        }
    }

    pub async fn set_kv_ex(&self, key: &str, value: &str, ttl_secs: u64) -> Option<bool> {
        let mut conn = self.conn.clone()?;
        match conn.set_ex::<_, _, ()>(key, value, ttl_secs.max(1)).await {
            Ok(()) => Some(true),
            Err(e) => {
                warn!(error = %e, key = %key, "Redis set_kv_ex failed");
                None
            }
        }
    }

    pub async fn set_kv_nx_ex(&self, key: &str, value: &str, ttl_secs: u64) -> Option<bool> {
        let mut conn = self.conn.clone()?;
        let res: Result<Option<String>, _> = redis::cmd("SET")
            .arg(key)
            .arg(value)
            .arg("NX")
            .arg("EX")
            .arg(ttl_secs.max(1))
            .query_async(&mut conn)
            .await;
        match res {
            Ok(Some(_)) => Some(true),
            Ok(None) => Some(false),
            Err(e) => {
                warn!(error = %e, key = %key, "Redis set_kv_nx_ex failed");
                None
            }
        }
    }

    pub async fn del_kv(&self, key: &str) -> Option<bool> {
        let mut conn = self.conn.clone()?;
        match conn.del::<_, i64>(key).await {
            Ok(_) => Some(true),
            Err(e) => {
                warn!(error = %e, key = %key, "Redis del_kv failed");
                None
            }
        }
    }

    pub async fn get_del_kv(&self, key: &str) -> Option<Option<String>> {
        let mut conn = self.conn.clone()?;
        match redis::cmd("GETDEL")
            .arg(key)
            .query_async::<Option<String>>(&mut conn)
            .await
        {
            Ok(val) => Some(val),
            Err(e) => {
                warn!(error = %e, key = %key, "Redis get_del_kv failed");
                None
            }
        }
    }

    pub async fn ttl_kv(&self, key: &str) -> Option<i64> {
        let mut conn = self.conn.clone()?;
        match conn.ttl::<_, i64>(key).await {
            Ok(secs) => Some(secs),
            Err(e) => {
                warn!(error = %e, key = %key, "Redis ttl_kv failed");
                None
            }
        }
    }

    /// Invalidate all short-TTL scoreboard cache buckets for a contest.
    pub async fn invalidate_scoreboard(&self, contest_id: i64) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let keys = [
            format!("hgoj:scoreboard:{contest_id}:pub"),
            format!("hgoj:scoreboard:{contest_id}:mgr_live"),
            format!("hgoj:scoreboard:{contest_id}:mgr_frozen"),
        ];
        let _: Result<i64, _> = conn.del(&keys).await;
    }

    /// O(1) lookup of `(global_solved_rank, global_rating_rank)` from the Redis hash populated by
    /// `set_global_user_ranks`. Returns `None` on cache miss or Redis unavailability; `Some(ranks)`
    /// on cache hit (including `(None, None)` for unranked users via sentinel field `_`).
    pub async fn get_global_user_rank(
        &self,
        exclude_staff: bool,
        user_id: i64,
    ) -> Option<(Option<i32>, Option<i32>)> {
        let mut conn = self.conn.clone()?;
        let key = format!(
            "hgoj:ranklist:global_ranks:{}",
            if exclude_staff { "1" } else { "0" }
        );
        let res: Result<Vec<Option<String>>, _> = redis::cmd("HMGET")
            .arg(&key)
            .arg("_")
            .arg(user_id.to_string())
            .query_async(&mut conn)
            .await;
        let vals = match res {
            Ok(v) if v.len() == 2 => v,
            Ok(_) => return None,
            Err(e) => {
                warn!(error = %e, key = %key, "Redis get_global_user_rank failed");
                return None;
            }
        };
        // Sentinel missing => hash expired / not populated yet
        vals[0].as_ref()?;
        let Some(encoded) = vals[1].as_deref() else {
            return Some((None, None));
        };
        let mut parts = encoded.split(',');
        let solved = parts.next().and_then(|s| s.parse::<i32>().ok());
        let rating = parts.next().and_then(|s| s.parse::<i32>().ok());
        Some((solved, rating))
    }

    /// Atomically populate the Redis hash `hgoj:ranklist:global_ranks:{ex}` for O(1) profile rank lookups.
    pub async fn set_global_user_ranks(
        &self,
        exclude_staff: bool,
        ranks: &[(i64, Option<i32>, Option<i32>)],
        ttl_secs: u64,
    ) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let key = format!(
            "hgoj:ranklist:global_ranks:{}",
            if exclude_staff { "1" } else { "0" }
        );
        let mut pipe = redis::pipe();
        pipe.atomic().del(&key).hset(&key, "_", "1");
        for chunk in ranks.chunks(1000) {
            let mut cmd = redis::cmd("HSET");
            cmd.arg(&key);
            for &(uid, sr, rr) in chunk {
                let s_str = sr.map(|v| v.to_string()).unwrap_or_default();
                let r_str = rr.map(|v| v.to_string()).unwrap_or_default();
                cmd.arg(uid.to_string()).arg(format!("{s_str},{r_str}"));
            }
            pipe.add_command(cmd);
        }
        pipe.expire(&key, ttl_secs.max(1) as i64);
        if let Err(e) = pipe.query_async::<()>(&mut conn).await {
            warn!(error = %e, key = %key, "Redis set_global_user_ranks failed");
        }
    }

    /// Invalidate all global practice & rating ranklist cache keys.
    pub async fn invalidate_ranklists(&self) {
        let Some(mut conn) = self.conn.clone() else {
            return;
        };
        let mut keys = Vec::with_capacity(26);
        for ex in ["0", "1"] {
            keys.push(format!("hgoj:ranklist:rating:{ex}"));
            keys.push(format!("hgoj:ranklist:global_ranks:{ex}"));
            for scope in ["all", "day", "week", "month", "year"] {
                for sort in ["solved", "weighted"] {
                    keys.push(format!("hgoj:ranklist:practice:{scope}:{sort}:{ex}"));
                }
            }
        }
        let _: Result<i64, _> = conn.del(&keys).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_db_index_from_url() {
        assert_eq!(redis_db_index("redis://redis:6379"), 0);
        assert_eq!(redis_db_index("redis://redis:6379/"), 0);
        assert_eq!(redis_db_index("redis://redis:6379/1"), 1);
        assert_eq!(redis_db_index("rediss://:pw@host:6380/7"), 7);
        assert_eq!(redis_db_index("redis://host:6379?db=3"), 3);
        assert_eq!(redis_db_index("redis+unix:///tmp/redis.sock?db=2"), 2);
        assert_eq!(redis_db_index("redis+unix:///tmp/redis.sock"), 0);
        assert_eq!(redis_db_index("redis://host:6379/abc"), 0);
    }

    #[test]
    fn channel_namespace_isolates_shared_redis() {
        // DB 0 keeps the legacy namespace for backward compatibility.
        assert_eq!(channel_namespace(Some("redis://r:6379"), None), "hgoj");
        assert_eq!(channel_namespace(Some("redis://r:6379/0"), None), "hgoj");
        assert_eq!(channel_namespace(None, None), "hgoj");
        // Non-zero DB derives an isolated namespace automatically.
        assert_eq!(
            channel_namespace(Some("redis://r:6379/1"), None),
            "hgoj:db1"
        );
        // Explicit override wins and trailing colon is trimmed.
        assert_eq!(
            channel_namespace(Some("redis://r:6379/1"), Some("hgoj-demo:")),
            "hgoj-demo"
        );
        assert_eq!(
            channel_namespace(Some("redis://r:6379/2"), Some("  ")),
            "hgoj:db2"
        );

        let prod = Channels::new(&channel_namespace(Some("redis://r/0"), None));
        let demo = Channels::new(&channel_namespace(Some("redis://r/1"), None));
        assert_eq!(prod.dispatch, "hgoj:dispatch");
        assert_eq!(prod.storage_config, "hgoj:storage.config.changed");
        assert_eq!(demo.dispatch, "hgoj:db1:dispatch");
        assert_ne!(prod.submission_events, demo.submission_events);
        assert_ne!(prod.judge_control, demo.judge_control);
    }
}
