use crate::audit::{actor_from_user, request_context};
use crate::auth_extract::{load_session_context, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, Sse};
use axum::Json;
use hgoj_db::clarifications::{
    answer_clarification, contest_problem_id_by_label, contest_problem_label,
    count_pending_clarifications, create_clarification, get_clarification, list_clarifications,
    set_clarification_private, withdraw_clarification, ClarificationRow, CreateClarificationInput,
};
use hgoj_db::contests::{can_manage_contest, get_contest_by_id};
use hgoj_db::notifications::CreateNotificationInput;
use hgoj_domain::{
    AppError, AuditCategory, AuditEvent, AuditOutcome, AuditSeverity, AuditTarget, ContestEvent,
    UserRole,
};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::time::Duration;
use utoipa::ToSchema;

use crate::routes::contests::user_has_contest_access;

const MAX_QUESTION_CHARS: usize = 8 * 1024;
const MAX_ANSWER_CHARS: usize = 8 * 1024;
const RATE_LIMIT_WINDOW_SECS: i64 = 60;
const RATE_LIMIT_MAX: i64 = 5;

#[derive(Debug, Serialize, ToSchema)]
pub struct ClarificationsResponse {
    pub items: Vec<ClarificationRow>,
    /// Unanswered count for contest managers (0 for regular viewers).
    pub pending_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateClarificationRequest {
    pub question_md: String,
    pub problem_id: Option<i64>,
    pub label: Option<String>,
    #[serde(default)]
    pub is_private: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateClarificationRequest {
    pub answer_md: Option<String>,
    pub is_private: Option<bool>,
    #[serde(default)]
    pub withdraw: bool,
}

fn contest_event_visible(ev: &ContestEvent, is_manager: bool, viewer_id: i64) -> bool {
    !ev.is_private || is_manager || ev.asker_id == Some(viewer_id)
}

fn validate_body(text: &str, max_bytes: usize, field: &str) -> Result<String, AppError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation(format!("{field}不能为空"), None));
    }
    if trimmed.len() > max_bytes {
        return Err(AppError::validation(
            format!("{field}不能超过 {max_bytes} 字节"),
            None,
        ));
    }
    Ok(trimmed.to_string())
}

async fn load_contest(
    state: &AppState,
    contest_id: i64,
    viewer: Option<&hgoj_db::models::UserRow>,
) -> Result<hgoj_db::contests::ContestRow, AppError> {
    get_contest_by_id(&state.pool, contest_id, true, viewer.map(|u| u.id))
        .await?
        .filter(|c| c.is_visible || viewer.map(|u| can_manage_contest(c, u)).unwrap_or(false))
        .ok_or_else(|| AppError::not_found("比赛不存在"))
}

fn contest_is_active(contest: &hgoj_db::contests::ContestRow) -> bool {
    let now = chrono::Utc::now();
    now >= contest.start_at && now <= contest.end_at
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/clarifications",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = ClarificationsResponse))
)]
pub async fn list_contest_clarifications(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(contest_id): Path<i64>,
) -> ApiResult<Json<ClarificationsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx.user.as_ref();
    let contest = load_contest(&state, contest_id, user).await?;
    if !user_has_contest_access(&contest, user, ctx.session.as_ref()) {
        return Err(AppError::forbidden("no_contest_access", "无权查看该比赛的答疑").into());
    }
    let is_manager = user
        .map(|u| can_manage_contest(&contest, u))
        .unwrap_or(false);
    if !is_manager {
        if let Some(u) = user {
            if hgoj_db::virtual_contests::active_virtual_round_for_user(
                &state.pool,
                contest_id,
                u.id,
            )
            .await?
            .is_some()
            {
                return Err(AppError::forbidden(
                    "clarification_closed",
                    "虚拟赛场次进行中已关闭答疑",
                )
                .into());
            }
        }
    }
    let viewer_id = user.map(|u| u.id);
    let items = list_clarifications(&state.pool, contest_id, viewer_id, is_manager).await?;
    let pending_count = if is_manager {
        count_pending_clarifications(&state.pool, contest_id).await?
    } else {
        0
    };
    Ok(Json(ClarificationsResponse {
        items,
        pending_count,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/contests/{id}/clarifications",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    request_body = CreateClarificationRequest,
    responses((status = 201, body = ClarificationRow))
)]
pub async fn create_contest_clarification(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(contest_id): Path<i64>,
    Json(req): Json<CreateClarificationRequest>,
) -> ApiResult<(StatusCode, Json<ClarificationRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = match (ctx.session.as_ref(), ctx.user.as_ref()) {
        (Some(s), Some(u)) => (s, u),
        _ => return Err(AppError::unauthorized("请先登录").into()),
    };
    verify_csrf(&headers, session)?;

    let contest = load_contest(&state, contest_id, Some(user)).await?;
    if !user_has_contest_access(&contest, Some(user), Some(session)) {
        return Err(AppError::forbidden("no_contest_access", "无权在该比赛中提问").into());
    }
    if !contest_is_active(&contest) {
        return Err(AppError::bad_request("clarification_closed", "比赛进行中才能提问").into());
    }

    let question_md = validate_body(&req.question_md, MAX_QUESTION_CHARS, "问题")?;

    let (problem_id, label) = if let Some(pid) = req.problem_id {
        let label = contest_problem_label(&state.pool, contest_id, pid)
            .await?
            .ok_or_else(|| AppError::bad_request("invalid_problem", "题目不属于该比赛"))?;
        (Some(pid), Some(label))
    } else if let Some(raw_label) = req
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pid = contest_problem_id_by_label(&state.pool, contest_id, raw_label)
            .await?
            .ok_or_else(|| AppError::bad_request("invalid_problem", "题号不属于该比赛"))?;
        (Some(pid), Some(raw_label.to_string()))
    } else {
        (None, None)
    };

    state
        .rate_limiter
        .check(
            &format!("clarification:{contest_id}:{}", user.id),
            RATE_LIMIT_MAX as usize,
            Duration::from_secs(RATE_LIMIT_WINDOW_SECS as u64),
        )
        .await?;

    let is_manager = can_manage_contest(&contest, user);
    let id = create_clarification(
        &state.pool,
        CreateClarificationInput {
            contest_id,
            problem_id,
            label: label.as_deref(),
            asker_id: user.id,
            question_md: &question_md,
            is_private: req.is_private && is_manager,
        },
    )
    .await?;

    let row = get_clarification(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::Internal("答疑创建后读取失败".into()))?;
    state
        .redis
        .publish_contest_event(ContestEvent {
            contest_id,
            kind: "clarification_created".into(),
            clarification_id: Some(id),
            asker_id: Some(user.id),
            is_private: row.is_private,
            server_time: chrono::Utc::now(),
        })
        .await;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/contests/{id}/clarifications/{cid}",
    tag = "Contests",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        ("cid" = i64, Path, description = "Clarification ID")
    ),
    request_body = UpdateClarificationRequest,
    responses((status = 200, body = ClarificationRow))
)]
pub async fn update_contest_clarification(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((contest_id, cid)): Path<(i64, i64)>,
    Json(req): Json<UpdateClarificationRequest>,
) -> ApiResult<Json<ClarificationRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = match (ctx.session.as_ref(), ctx.user.as_ref()) {
        (Some(s), Some(u)) => (s, u),
        _ => return Err(AppError::unauthorized("请先登录").into()),
    };
    verify_csrf(&headers, session)?;
    let contest = load_contest(&state, contest_id, Some(user)).await?;
    if !user_has_contest_access(&contest, Some(user), Some(session)) {
        return Err(AppError::forbidden("no_contest_access", "无权操作该比赛的答疑").into());
    }
    let is_manager = can_manage_contest(&contest, user);

    let row = get_clarification(&state.pool, cid)
        .await?
        .filter(|r| r.contest_id == contest_id)
        .ok_or_else(|| AppError::not_found("答疑不存在"))?;
    if !is_manager && row.is_private && row.asker_id != user.id {
        return Err(AppError::not_found("答疑不存在").into());
    }

    let mut changed_kind: Option<&'static str> = None;
    let mut turned_private = false;

    if is_manager {
        if req.withdraw {
            if row.asker_id != user.id {
                return Err(AppError::forbidden("denied", "只能撤回自己的提问").into());
            }
            if !contest_is_active(&contest) {
                return Err(AppError::bad_request(
                    "clarification_closed",
                    "比赛结束后不能撤回提问",
                )
                .into());
            }
            if !withdraw_clarification(&state.pool, cid, user.id).await? {
                return Err(AppError::conflict("该答疑已撤回").into());
            }
            record_clarification_audit(
                &state,
                &headers,
                user,
                contest_id,
                cid,
                "clarification_withdraw",
                "withdraw",
            );
            changed_kind = Some("clarification_withdrawn");
        }
        if let Some(answer) = req.answer_md.as_deref() {
            let answer_md = validate_body(answer, MAX_ANSWER_CHARS, "答复")?;
            if !answer_clarification(&state.pool, cid, &answer_md, user.id).await? {
                return Err(AppError::conflict("该答疑不可答复").into());
            }
            if row.asker_id != user.id {
                let link = format!("/contests/{contest_id}?tab=clarifications#c-{cid}");
                let _ = crate::routes::notifications::notify_best_effort(
                    &state.pool,
                    CreateNotificationInput {
                        user_id: row.asker_id,
                        kind: hgoj_domain::notification_kind::CLARIFICATION_REPLY,
                        i18n_key: "notifications.events.clarificationReply",
                        payload: serde_json::json!({
                            "contest_id": contest_id,
                            "clarification_id": cid,
                        }),
                        actor_id: Some(user.id),
                        actor_nickname: &user.nickname,
                        actor_avatar_url: None,
                        link_path: Some(&link),
                        dedupe_key: Some(&format!("clarification_reply:{cid}")),
                    },
                )
                .await;
            }
            record_clarification_audit(
                &state,
                &headers,
                user,
                contest_id,
                cid,
                "clarification_answer",
                "answer",
            );
            changed_kind = Some("clarification_updated");
        }
        if let Some(is_private) = req.is_private {
            if !row.is_private && is_private {
                turned_private = true;
            }
            set_clarification_private(&state.pool, cid, is_private).await?;
            record_clarification_audit(
                &state,
                &headers,
                user,
                contest_id,
                cid,
                "clarification_visibility",
                "visibility",
            );
            changed_kind = Some("clarification_updated");
        }
    } else {
        if !req.withdraw {
            return Err(AppError::forbidden("denied", "无权修改该答疑").into());
        }
        if row.asker_id != user.id {
            return Err(AppError::forbidden("denied", "只能撤回自己的提问").into());
        }
        if !contest_is_active(&contest) {
            return Err(
                AppError::bad_request("clarification_closed", "比赛结束后不能撤回提问").into(),
            );
        }
        if !withdraw_clarification(&state.pool, cid, user.id).await? {
            return Err(AppError::conflict("该答疑已撤回").into());
        }
        record_clarification_audit(
            &state,
            &headers,
            user,
            contest_id,
            cid,
            "clarification_withdraw",
            "withdraw",
        );
        changed_kind = Some("clarification_withdrawn");
    }

    let updated = get_clarification(&state.pool, cid)
        .await?
        .ok_or_else(|| AppError::not_found("答疑不存在"))?;
    if let Some(kind) = changed_kind {
        state
            .redis
            .publish_contest_event(ContestEvent {
                contest_id,
                kind: kind.into(),
                clarification_id: Some(cid),
                asker_id: Some(updated.asker_id),
                is_private: if turned_private {
                    false
                } else {
                    updated.is_private
                },
                server_time: chrono::Utc::now(),
            })
            .await;
    }
    Ok(Json(updated))
}

fn record_clarification_audit(
    state: &AppState,
    headers: &HeaderMap,
    user: &hgoj_db::models::UserRow,
    contest_id: i64,
    cid: i64,
    action: &str,
    operation: &str,
) {
    let state = state.clone();
    let headers = headers.clone();
    let user = user.clone();
    let action = action.to_string();
    let operation = operation.to_string();
    tokio::spawn(async move {
        let actual_path = format!("/api/v1/contests/{contest_id}/clarifications/{cid}");
        let event = AuditEvent::new(
            AuditCategory::Admin,
            action,
            operation,
            AuditOutcome::Success,
            AuditSeverity::Info,
        )
        .with_actor(actor_from_user(&user))
        .with_target(AuditTarget::new("clarification", cid.to_string()))
        .with_request(request_context(
            &headers,
            "PATCH",
            &actual_path,
            "/api/v1/contests/{id}/clarifications/{cid}",
            200,
            None,
        ));
        state.audit.record(event).await;
    });
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/clarifications/events",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, description = "Server-Sent Events stream of contest clarifications"))
)]
pub async fn contest_clarification_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(contest_id): Path<i64>,
) -> ApiResult<Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    let contest = load_contest(&state, contest_id, Some(user)).await?;
    if !user_has_contest_access(&contest, Some(user), ctx.session.as_ref()) {
        return Err(AppError::forbidden("no_contest_access", "无权订阅该比赛的答疑").into());
    }
    let is_manager = can_manage_contest(&contest, user) || user.role == UserRole::Admin;
    if !is_manager
        && hgoj_db::virtual_contests::active_virtual_round_for_user(
            &state.pool,
            contest_id,
            user.id,
        )
        .await?
        .is_some()
    {
        return Err(
            AppError::forbidden("clarification_closed", "虚拟赛场次进行中已关闭答疑").into(),
        );
    }
    let viewer_id = user.id;
    let rx = state.redis.contest_tx.subscribe();

    let stream = futures_util::stream::unfold(rx, move |mut rx| async move {
        loop {
            match tokio::time::timeout(Duration::from_secs(20), rx.recv()).await {
                Ok(Ok(ev)) => {
                    if ev.contest_id != contest_id {
                        continue;
                    }
                    if !contest_event_visible(&ev, is_manager, viewer_id) {
                        continue;
                    }
                    let data = serde_json::to_string(&ev).unwrap_or_default();
                    return Some((Ok(Event::default().event(ev.kind.clone()).data(data)), rx));
                }
                Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => {
                    let refresh = ContestEvent {
                        contest_id,
                        kind: "refresh".into(),
                        clarification_id: None,
                        asker_id: None,
                        is_private: false,
                        server_time: chrono::Utc::now(),
                    };
                    let data = serde_json::to_string(&refresh).unwrap_or_default();
                    return Some((Ok(Event::default().event("refresh").data(data)), rx));
                }
                Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => return None,
                Err(_) => {
                    return Some((Ok(Event::default().comment("keep-alive")), rx));
                }
            }
        }
    });
    Ok(Sse::new(stream))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(is_private: bool, asker_id: Option<i64>) -> ContestEvent {
        ContestEvent {
            contest_id: 1,
            kind: "clarification_created".into(),
            clarification_id: Some(2),
            asker_id,
            is_private,
            server_time: chrono::Utc::now(),
        }
    }

    #[test]
    fn private_events_are_only_visible_to_asker_and_managers() {
        let private = event(true, Some(7));
        assert!(contest_event_visible(&private, false, 7));
        assert!(!contest_event_visible(&private, false, 8));
        assert!(contest_event_visible(&private, true, 8));
        let public = event(false, Some(7));
        assert!(contest_event_visible(&public, false, 8));
        assert!(contest_event_visible(&event(true, None), true, 8));
    }
}
