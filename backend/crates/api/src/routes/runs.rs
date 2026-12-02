use crate::auth_extract::{
    load_session_context, require_teacher_or_admin, require_user, require_verified_email,
    verify_csrf,
};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use chrono::Utc;
use futures_util::stream::{self, Stream};
use hgoj_db::contests::{can_manage_contest, get_contest_by_id};
use hgoj_db::custom_runs::{create_custom_run, get_custom_run, CustomRunRow};
use hgoj_db::plagiarism::{list_plagiarism_matches, PlagiarismMatchRow};
use hgoj_db::settings::{get_language_by_id, get_site_settings};
use hgoj_domain::{AppError, CustomRunEvent, DispatchHint, JudgeJobType, SubmissionStatus};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};

const MAX_SOURCE_BYTES: usize = 64 * 1024;
const MAX_INPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCustomRunRequest {
    pub language_id: i16,
    pub source: String,
    #[serde(default)]
    pub input_text: String,
    /// Optional active contest context. When valid (user has access and contest is running),
    /// unverified-email restriction is exempted so contestants can self-test during contests.
    pub contest_id: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreateCustomRunResponse {
    pub id: i64,
    pub status: SubmissionStatus,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListPlagiarismQuery {
    pub problem_id: Option<i64>,
    pub contest_id: Option<i64>,
    pub min_similarity: Option<i16>,
    pub limit: Option<i64>,
}

#[utoipa::path(
    post,
    path = "/api/v1/runs",
    tag = "Runs",
    request_body = CreateCustomRunRequest,
    responses((status = 201, body = CreateCustomRunResponse))
)]
pub async fn create_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateCustomRunRequest>,
) -> ApiResult<(StatusCode, Json<CreateCustomRunResponse>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    if let Some(cid) = req.contest_id {
        let contest = get_contest_by_id(&state.pool, cid, user.role.is_admin(), Some(user.id))
            .await?
            .ok_or_else(|| AppError::not_found("比赛不存在"))?;
        if !crate::routes::contests::user_has_contest_access(&contest, Some(user), Some(session)) {
            return Err(
                AppError::forbidden("contest_password_required", "该比赛需要密码验证").into(),
            );
        }
        let now = Utc::now();
        if !can_manage_contest(&contest, user) {
            if now < contest.start_at {
                return Err(AppError::forbidden("contest_not_started", "比赛尚未开始").into());
            }
            if now > contest.end_at {
                return Err(AppError::forbidden("contest_ended", "比赛已结束").into());
            }
        }
    } else {
        let site = get_site_settings(&state.pool).await?;
        require_verified_email(user, &site)?;
    }

    state
        .rate_limiter
        .check(
            &format!("custom_run:{}", user.id),
            15,
            Duration::from_secs(60),
        )
        .await?;

    if req.source.trim().is_empty() {
        return Err(AppError::validation("代码不能为空", None).into());
    }
    if req.source.len() > MAX_SOURCE_BYTES {
        return Err(AppError::validation("代码长度不能超过 64KB", None).into());
    }
    if req.input_text.len() > MAX_INPUT_BYTES {
        return Err(AppError::validation("自定义输入不能超过 64KB", None).into());
    }

    let lang = get_language_by_id(&state.pool, req.language_id)
        .await?
        .ok_or_else(|| AppError::bad_request("language_disabled", "不支持的编程语言"))?;
    if !lang.enabled {
        return Err(AppError::bad_request("language_disabled", "该语言当前未启用").into());
    }

    let id = create_custom_run(&state.pool, user.id, lang.id, &req.source, &req.input_text).await?;

    state
        .redis
        .publish_dispatch(DispatchHint {
            job_type: JudgeJobType::CustomRun,
            problem_id: None,
            testdata_sha256: None,
            language_id: Some(lang.id),
            priority: 15,
        })
        .await;

    Ok((
        StatusCode::CREATED,
        Json(CreateCustomRunResponse {
            id,
            status: SubmissionStatus::Queued,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/runs/{id}",
    tag = "Runs",
    params(("id" = i64, Path, description = "Custom run ID")),
    responses((status = 200, body = CustomRunRow))
)]
pub async fn get_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<CustomRunRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;

    let run = get_custom_run(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("自测记录不存在"))?;

    if run.user_id != user.id && !user.role.is_admin() {
        return Err(AppError::forbidden("forbidden", "无权查看他人自测记录").into());
    }

    Ok(Json(run))
}

#[utoipa::path(
    get,
    path = "/api/v1/runs/{id}/events",
    tag = "Runs",
    params(("id" = i64, Path, description = "Custom run ID")),
    responses((status = 200, description = "Server-Sent Events stream of custom run progress"))
)]
pub async fn custom_run_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;

    let rx = state.redis.run_tx.subscribe();
    let run = get_custom_run(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("自测记录不存在"))?;

    if run.user_id != user.id && !user.role.is_admin() {
        return Err(AppError::forbidden("forbidden", "无权查看他人自测记录").into());
    }

    let initial = CustomRunEvent {
        id: run.id,
        status: run.status,
        result: run.result,
        time_ms: run.time_ms,
        memory_kb: run.memory_kb,
        stdout_text: run.stdout_text,
        stderr_text: run.stderr_text,
        compile_output: run.compile_output,
        error_message: run.error_message,
    };

    let pool = state.pool.clone();
    let s = stream::unfold(
        (rx, Some(initial), false),
        move |(mut rx, pending_initial, done)| {
            let pool = pool.clone();
            async move {
                if done {
                    return None;
                }
                if let Some(ev) = pending_initial {
                    let is_term = ev.status.is_terminal();
                    let ev_name = if is_term { "finished" } else { "status" };
                    let data = serde_json::to_string(&ev).unwrap_or_default();
                    return Some((
                        Ok(Event::default().event(ev_name).data(data)),
                        (rx, None, is_term),
                    ));
                }

                loop {
                    match tokio::time::timeout(Duration::from_secs(15), rx.recv()).await {
                        Ok(Ok(ev)) => {
                            if ev.id != id {
                                continue;
                            }
                            let is_term = ev.status.is_terminal();
                            let ev_name = if is_term { "finished" } else { "status" };
                            let data = serde_json::to_string(&ev).unwrap_or_default();
                            return Some((
                                Ok(Event::default().event(ev_name).data(data)),
                                (rx, None, is_term),
                            ));
                        }
                        Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => {
                            if let Ok(Some(fresh)) = get_custom_run(&pool, id).await {
                                let is_term = fresh.status.is_terminal();
                                let ev = CustomRunEvent {
                                    id: fresh.id,
                                    status: fresh.status,
                                    result: fresh.result,
                                    time_ms: fresh.time_ms,
                                    memory_kb: fresh.memory_kb,
                                    stdout_text: fresh.stdout_text,
                                    stderr_text: fresh.stderr_text,
                                    compile_output: fresh.compile_output,
                                    error_message: fresh.error_message,
                                };
                                let ev_name = if is_term { "finished" } else { "status" };
                                let data = serde_json::to_string(&ev).unwrap_or_default();
                                return Some((
                                    Ok(Event::default().event(ev_name).data(data)),
                                    (rx, None, is_term),
                                ));
                            }
                        }
                        Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => return None,
                        Err(_) => {
                            if let Ok(Some(fresh)) = get_custom_run(&pool, id).await {
                                if fresh.status.is_terminal() {
                                    let ev = CustomRunEvent {
                                        id: fresh.id,
                                        status: fresh.status,
                                        result: fresh.result,
                                        time_ms: fresh.time_ms,
                                        memory_kb: fresh.memory_kb,
                                        stdout_text: fresh.stdout_text,
                                        stderr_text: fresh.stderr_text,
                                        compile_output: fresh.compile_output,
                                        error_message: fresh.error_message,
                                    };
                                    let data = serde_json::to_string(&ev).unwrap_or_default();
                                    return Some((
                                        Ok(Event::default().event("finished").data(data)),
                                        (rx, None, true),
                                    ));
                                }
                            }
                            let hb =
                                serde_json::json!({ "ts": Utc::now().to_rfc3339() }).to_string();
                            return Some((
                                Ok(Event::default().event("heartbeat").data(hb)),
                                (rx, None, false),
                            ));
                        }
                    }
                }
            }
        },
    );

    Ok(Sse::new(s).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/plagiarism",
    tag = "Admin",
    params(ListPlagiarismQuery),
    responses((status = 200, body = [PlagiarismMatchRow]))
)]
pub async fn admin_list_plagiarism(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListPlagiarismQuery>,
) -> ApiResult<Json<Vec<PlagiarismMatchRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;

    // Teacher may ONLY inspect plagiarism for their own contest
    if !user.role.is_admin() {
        let Some(cid) = query.contest_id else {
            return Err(
                AppError::forbidden("forbidden", "教师仅可查看自己创建的比赛查重记录").into(),
            );
        };
        let contest = get_contest_by_id(&state.pool, cid, true, Some(user.id))
            .await?
            .ok_or_else(|| AppError::not_found("比赛不存在"))?;
        if !can_manage_contest(&contest, user) {
            return Err(AppError::forbidden("forbidden", "无权查看该比赛的查重记录").into());
        }
    }

    let min_sim = query.min_similarity.unwrap_or(75).clamp(0, 100);
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let rows = list_plagiarism_matches(
        &state.pool,
        query.problem_id,
        query.contest_id,
        min_sim,
        limit,
    )
    .await?;

    Ok(Json(rows))
}
