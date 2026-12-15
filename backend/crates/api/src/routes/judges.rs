use crate::auth_extract::{client_ip, load_session_context, require_admin, verify_csrf};
use crate::error::ApiResult;
use crate::judge_hub::sha256_hex;
use crate::redis_bus::ClusterRollingMetrics;
use crate::state::AppState;
use crate::testdata_bundle::{build_problem_testdata_zip, compute_problem_dir_sha256};
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use futures_util::stream::{self, Stream};
use hgoj_db::judges::{
    create_judge_token, delete_offline_judge_node, get_judge_node, get_queue_depth,
    list_judge_nodes, list_judge_tokens, revoke_judge_token, set_judge_node_draining,
    JudgeTokenRow, QueueDepthStats,
};
use hgoj_db::problems::{get_problem_by_id, update_problem_testdata_sha256};
use hgoj_domain::{
    AppError, JudgeControlCommand, JudgeNodeMetrics, JudgeNodeStatus, RunningJobSnapshot,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::time::Duration;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JudgeNodeView {
    pub node_id: String,
    pub display_name: String,
    pub hostname: String,
    pub ip: Option<String>,
    pub version: String,
    pub api_instance_id: Option<String>,
    pub status: JudgeNodeStatus,
    pub admin_draining: bool,
    pub max_concurrency: i32,
    pub active_jobs: i32,
    pub supported_languages: Vec<i16>,
    pub total_completed: i64,
    pub total_failed: i64,
    pub metrics: JudgeNodeMetrics,
    pub running_jobs: Vec<RunningJobSnapshot>,
    pub connected_at: Option<DateTime<Utc>>,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JudgeClusterOverview {
    pub api_replicas_online: usize,
    pub redis_enabled: bool,
    pub nodes_online: usize,
    pub nodes_draining: usize,
    pub nodes_offline: usize,
    pub total_concurrency: i32,
    pub active_slots: i32,
    pub queue: QueueDepthStats,
    pub rolling_5m: ClusterRollingMetrics,
    pub nodes: Vec<JudgeNodeView>,
    pub generated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DrainJudgeRequest {
    pub draining: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DisconnectJudgeRequest {
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateJudgeTokenRequest {
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedJudgeTokenResponse {
    pub token: JudgeTokenRow,
    pub raw_token: String,
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let val = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    val.strip_prefix("Bearer ").map(str::trim)
}

async fn verify_judge_request(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let Some(token) = extract_bearer_token(headers) else {
        return Err(AppError::unauthorized("缺少判题机 Bearer 认证令牌"));
    };
    if !state.judge_hub.verify_judge_token(token).await {
        return Err(AppError::unauthorized("无效或已吊销的判题机认证令牌"));
    }
    Ok(())
}

/// Internal WebSocket endpoint for `hgoj-judge` nodes.
pub async fn judge_ws(
    State(state): State<AppState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> ApiResult<Response> {
    verify_judge_request(&state, &headers).await?;
    let ip = Some(client_ip(&headers));
    let hub = state.judge_hub.clone();
    Ok(ws.on_upgrade(move |socket| async move {
        hub.handle_ws_connection(socket, ip).await;
    }))
}

/// Internal HTTP endpoint for `hgoj-judge` to fetch problem testdata ZIP with ETag/SHA256 validation.
pub async fn internal_download_testdata(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
) -> ApiResult<Response> {
    verify_judge_request(&state, &headers).await?;

    let problem = get_problem_by_id(&state.pool, problem_id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;

    let dir = state.problems_data_dir.join(problem_id.to_string());
    if !dir.is_dir() {
        return Err(AppError::not_found("该题目暂无测试数据").into());
    }

    // Check If-None-Match fast path
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().trim_matches('"').to_string());

    let sidecar_sha = {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || crate::testdata_bundle::read_version_sidecar(&dir))
            .await
            .ok()
            .flatten()
    };
    let db_sha = problem.testdata_sha256.clone();
    let current_sha = match sidecar_sha.clone().or(db_sha) {
        Some(ref sha) if !sha.is_empty() => Some(sha.clone()),
        _ => {
            let dir_clone = dir.clone();
            let computed =
                tokio::task::spawn_blocking(move || compute_problem_dir_sha256(&dir_clone))
                    .await
                    .map_err(|e| AppError::Internal(e.to_string()))??;
            if let Some(ref sha) = computed {
                let _ = update_problem_testdata_sha256(&state.pool, problem_id, sha).await;
            }
            computed
        }
    };

    if let (Some(req_etag), Some(ref sha)) = (if_none_match, &current_sha) {
        if req_etag == *sha {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            resp.headers_mut()
                .insert(header::ETAG, format!("\"{}\"", sha).parse().unwrap());
            resp.headers_mut()
                .insert("x-testdata-sha256", sha.parse().unwrap());
            return Ok(resp);
        }
    }

    let zip_dir = dir.clone();
    let (zip_bytes, sha256) =
        tokio::task::spawn_blocking(move || build_problem_testdata_zip(&zip_dir))
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;

    if current_sha.as_deref() != Some(sha256.as_str()) {
        let _ = update_problem_testdata_sha256(&state.pool, problem_id, &sha256).await;
    }
    {
        let dir = dir.clone();
        let sha = sha256.clone();
        let _ = tokio::task::spawn_blocking(move || {
            crate::testdata_bundle::write_version_sidecar(&dir, Some(&sha))
        })
        .await;
    }

    let mut resp = (StatusCode::OK, zip_bytes).into_response();
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    resp.headers_mut()
        .insert(header::ETAG, format!("\"{}\"", sha256).parse().unwrap());
    resp.headers_mut()
        .insert("x-testdata-sha256", sha256.parse().unwrap());
    Ok(resp)
}

pub async fn build_cluster_overview(state: &AppState) -> Result<JudgeClusterOverview, AppError> {
    let db_nodes = list_judge_nodes(&state.pool).await?;
    let queue = get_queue_depth(&state.pool).await?;
    let rolling_5m = state.redis.get_rolling_5m_metrics().await;
    let alive_apis = state
        .redis
        .list_alive_api_instances(state.judge_hub.api_instance_id())
        .await;

    let mut rt_map = state.redis.list_node_runtimes().await;
    for (k, v) in state.judge_hub.local_node_runtimes().await {
        rt_map.insert(k, v);
    }

    let mut nodes_online = 0usize;
    let mut nodes_draining = 0usize;
    let mut nodes_offline = 0usize;
    let mut total_concurrency = 0i32;
    let mut active_slots = 0i32;

    let mut views = Vec::with_capacity(db_nodes.len());
    for row in db_nodes {
        let rt = rt_map.get(&row.node_id);
        let (status, api_instance_id, active_jobs, metrics, running_jobs, last_hb) = match rt {
            Some(live) => {
                let st = if row.admin_draining {
                    JudgeNodeStatus::Draining
                } else {
                    live.status
                };
                (
                    st,
                    Some(live.api_instance_id.clone()),
                    live.active_jobs as i32,
                    live.metrics.clone(),
                    live.running_jobs.clone(),
                    Some(live.last_heartbeat_at),
                )
            }
            None => (
                JudgeNodeStatus::Offline,
                None,
                0,
                JudgeNodeMetrics::default(),
                vec![],
                row.last_seen_at,
            ),
        };

        match status {
            JudgeNodeStatus::Online => {
                nodes_online += 1;
                total_concurrency += row.max_concurrency;
                active_slots += active_jobs;
            }
            JudgeNodeStatus::Draining => {
                nodes_draining += 1;
                total_concurrency += row.max_concurrency;
                active_slots += active_jobs;
            }
            JudgeNodeStatus::Offline => {
                nodes_offline += 1;
            }
        }

        views.push(JudgeNodeView {
            node_id: row.node_id,
            display_name: row.display_name,
            hostname: row.hostname,
            ip: row.ip,
            version: row.version,
            api_instance_id,
            status,
            admin_draining: row.admin_draining,
            max_concurrency: row.max_concurrency,
            active_jobs,
            supported_languages: row.supported_languages,
            total_completed: row.total_completed,
            total_failed: row.total_failed,
            metrics,
            running_jobs,
            connected_at: row.connected_at,
            last_heartbeat_at: last_hb,
        });
    }

    Ok(JudgeClusterOverview {
        api_replicas_online: alive_apis.len().max(1),
        redis_enabled: state.redis.is_redis_enabled(),
        nodes_online,
        nodes_draining,
        nodes_offline,
        total_concurrency,
        active_slots,
        queue,
        rolling_5m,
        nodes: views,
        generated_at: Utc::now(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/judges/overview",
    tag = "Admin",
    responses((status = 200, body = JudgeClusterOverview))
)]
pub async fn admin_judges_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<JudgeClusterOverview>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _user) = require_admin(&ctx)?;
    let overview = build_cluster_overview(&state).await?;
    Ok(Json(overview))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/judges/events",
    tag = "Admin",
    responses((status = 200, description = "Server-Sent Events stream of live judge cluster status"))
)]
pub async fn admin_judges_events(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _user) = require_admin(&ctx)?;

    let rx = state.redis.judge_event_tx.subscribe();
    let initial = build_cluster_overview(&state).await?;
    let state_clone = state.clone();

    let s = stream::unfold(
        (rx, Some(initial), tokio::time::Instant::now()),
        move |(mut rx, pending_initial, last_sent)| {
            let state_ref = state_clone.clone();
            async move {
                if let Some(init) = pending_initial {
                    let data = serde_json::to_string(&init).unwrap_or_default();
                    return Some((
                        Ok(Event::default().event("overview").data(data)),
                        (rx, None, tokio::time::Instant::now()),
                    ));
                }

                // Wait for a judge event OR 5s periodic refresh; throttle burst updates to >= 1.5s
                let _ = tokio::time::timeout(Duration::from_secs(5), rx.recv()).await;
                let elapsed = last_sent.elapsed();
                if elapsed < Duration::from_millis(1500) {
                    tokio::time::sleep(Duration::from_millis(1500) - elapsed).await;
                }
                // Drain queued burst notifications
                while rx.try_recv().is_ok() {}

                match build_cluster_overview(&state_ref).await {
                    Ok(ov) => {
                        let data = serde_json::to_string(&ov).unwrap_or_default();
                        Some((
                            Ok(Event::default().event("overview").data(data)),
                            (rx, None, tokio::time::Instant::now()),
                        ))
                    }
                    Err(_) => {
                        let hb = serde_json::json!({ "ts": Utc::now().to_rfc3339() }).to_string();
                        Some((
                            Ok(Event::default().event("heartbeat").data(hb)),
                            (rx, None, tokio::time::Instant::now()),
                        ))
                    }
                }
            }
        },
    );

    Ok(Sse::new(s).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/judges/{node_id}/drain",
    tag = "Admin",
    params(("node_id" = String, Path, description = "Judge Node ID")),
    request_body = DrainJudgeRequest,
    responses((status = 200, body = JudgeNodeView))
)]
pub async fn admin_drain_judge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(node_id): Path<String>,
    Json(req): Json<DrainJudgeRequest>,
) -> ApiResult<Json<JudgeNodeView>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let updated = set_judge_node_draining(&state.pool, &node_id, req.draining)
        .await?
        .ok_or_else(|| AppError::not_found("判题节点不存在"))?;

    state
        .redis
        .publish_judge_control(JudgeControlCommand::Drain {
            node_id: node_id.clone(),
            draining: req.draining,
        })
        .await;
    state
        .redis
        .publish_judge_event(format!("admin_drain:{}:{}", node_id, req.draining))
        .await;

    let ov = build_cluster_overview(&state).await?;
    let view = ov
        .nodes
        .into_iter()
        .find(|n| n.node_id == updated.node_id)
        .ok_or_else(|| AppError::not_found("判题节点不存在"))?;
    Ok(Json(view))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/judges/{node_id}/disconnect",
    tag = "Admin",
    params(("node_id" = String, Path, description = "Judge Node ID")),
    request_body = DisconnectJudgeRequest,
    responses((status = 204))
)]
pub async fn admin_disconnect_judge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(node_id): Path<String>,
    Json(req): Json<DisconnectJudgeRequest>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let _ = get_judge_node(&state.pool, &node_id)
        .await?
        .ok_or_else(|| AppError::not_found("判题节点不存在"))?;

    state
        .redis
        .publish_judge_control(JudgeControlCommand::Disconnect {
            node_id: node_id.clone(),
            reason: req
                .reason
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "admin_requested".to_string()),
        })
        .await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/judges/{node_id}",
    tag = "Admin",
    params(("node_id" = String, Path, description = "Judge Node ID")),
    responses((status = 204))
)]
pub async fn admin_delete_judge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(node_id): Path<String>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let deleted = delete_offline_judge_node(&state.pool, &node_id).await?;
    if !deleted {
        return Err(
            AppError::bad_request("node_not_offline", "仅可移除已离线的判题节点记录").into(),
        );
    }
    state
        .redis
        .publish_judge_event(format!("deleted:{}", node_id))
        .await;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/judge-tokens",
    tag = "Admin",
    responses((status = 200, body = [JudgeTokenRow]))
)]
pub async fn admin_list_judge_tokens(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<JudgeTokenRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _user) = require_admin(&ctx)?;
    let rows = list_judge_tokens(&state.pool).await?;
    Ok(Json(rows))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/judge-tokens",
    tag = "Admin",
    request_body = CreateJudgeTokenRequest,
    responses((status = 201, body = CreatedJudgeTokenResponse))
)]
pub async fn admin_create_judge_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateJudgeTokenRequest>,
) -> ApiResult<(StatusCode, Json<CreatedJudgeTokenResponse>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let name = req.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::validation("令牌名称不能为空且不超过 64 字符", None).into());
    }

    let mut random_bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut random_bytes);
    let raw_token = format!("hgoj_j_{}", hex::encode(random_bytes));
    let prefix = raw_token.chars().take(14).collect::<String>();
    let hash = sha256_hex(&raw_token);

    let row = create_judge_token(&state.pool, name, &prefix, &hash, Some(user.id)).await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedJudgeTokenResponse {
            token: row,
            raw_token,
        }),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/judge-tokens/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Judge Token ID")),
    responses((status = 204))
)]
pub async fn admin_revoke_judge_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let revoked = revoke_judge_token(&state.pool, id).await?;
    if !revoked {
        return Err(AppError::not_found("令牌不存在或已吊销").into());
    }
    Ok(StatusCode::NO_CONTENT)
}
