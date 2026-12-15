use crate::auth_extract::{load_session_context, require_user, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{Duration, Utc};
use hgoj_db::contests::{get_contest_by_id, ScoreboardResponse};
use hgoj_db::virtual_contests::{
    create_virtual_round, get_virtual_round, join_virtual_round, list_virtual_rounds,
    virtual_scoreboard, VirtualRoundRow,
};
use hgoj_domain::AppError;
use serde::Serialize;
use utoipa::ToSchema;

const JOIN_WINDOW_MINUTES: i64 = 15;
const SCOREBOARD_CACHE_SECS: u64 = 5;

#[derive(Debug, Serialize, ToSchema)]
pub struct VirtualRoundsResponse {
    pub rounds: Vec<VirtualRoundRow>,
}

fn ensure_contest(
    contest: Option<hgoj_db::contests::ContestRow>,
) -> Result<hgoj_db::contests::ContestRow, AppError> {
    contest.ok_or_else(|| AppError::not_found("比赛不存在"))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/virtual",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 200, body = VirtualRoundsResponse))
)]
pub async fn list_contest_virtual_rounds(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(contest_id): Path<i64>,
) -> ApiResult<Json<VirtualRoundsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let contest =
        ensure_contest(get_contest_by_id(&state.pool, contest_id, false, viewer_id).await?)?;
    let rounds = list_virtual_rounds(&state.pool, contest.id, viewer_id).await?;
    Ok(Json(VirtualRoundsResponse { rounds }))
}

#[utoipa::path(
    post,
    path = "/api/v1/contests/{id}/virtual",
    tag = "Contests",
    params(("id" = i64, Path, description = "Contest ID")),
    responses((status = 201, body = VirtualRoundRow))
)]
pub async fn create_contest_virtual_round(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(contest_id): Path<i64>,
) -> ApiResult<(StatusCode, Json<VirtualRoundRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    let contest = ensure_contest(
        get_contest_by_id(&state.pool, contest_id, user.role.is_admin(), Some(user.id)).await?,
    )?;
    if !crate::routes::contests::user_has_contest_access(&contest, Some(user), Some(session)) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }
    let now = Utc::now();
    if now <= contest.end_at {
        return Err(AppError::bad_request(
            "contest_not_ended",
            "只有已结束的比赛才能开启虚拟赛场次",
        )
        .into());
    }
    let duration = contest.end_at - contest.start_at;
    if duration <= Duration::zero() {
        return Err(AppError::bad_request("invalid_contest_window", "比赛时间窗口无效").into());
    }
    let start_at = now;
    let end_at = start_at + duration;
    let join_deadline = start_at + Duration::minutes(JOIN_WINDOW_MINUTES);
    let round_id = create_virtual_round(
        &state.pool,
        contest.id,
        user.id,
        start_at,
        end_at,
        join_deadline,
    )
    .await?;
    let round = get_virtual_round(&state.pool, round_id, Some(user.id))
        .await?
        .ok_or_else(|| AppError::Internal("虚拟赛场次创建后读取失败".into()))?;
    Ok((StatusCode::CREATED, Json(round)))
}

#[utoipa::path(
    post,
    path = "/api/v1/contests/{id}/virtual/{round_id}/join",
    tag = "Contests",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        ("round_id" = i64, Path, description = "Virtual round ID")
    ),
    responses((status = 200, body = VirtualRoundRow))
)]
pub async fn join_contest_virtual_round(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((contest_id, round_id)): Path<(i64, i64)>,
) -> ApiResult<Json<VirtualRoundRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let contest = ensure_contest(
        get_contest_by_id(&state.pool, contest_id, user.role.is_admin(), Some(user.id)).await?,
    )?;
    if !crate::routes::contests::user_has_contest_access(&contest, Some(user), Some(session)) {
        return Err(AppError::forbidden("contest_password_required", "该比赛需要密码验证").into());
    }
    let round = get_virtual_round(&state.pool, round_id, Some(user.id))
        .await?
        .filter(|r| r.contest_id == contest_id)
        .ok_or_else(|| AppError::not_found("虚拟赛场次不存在"))?;
    if !join_virtual_round(&state.pool, round_id, user.id, Utc::now()).await? {
        return Err(
            AppError::bad_request("virtual_join_closed", "已超过加入时间或该场次已结束").into(),
        );
    }
    let updated = get_virtual_round(&state.pool, round.id, Some(user.id))
        .await?
        .ok_or_else(|| AppError::not_found("虚拟赛场次不存在"))?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/api/v1/contests/{id}/virtual/{round_id}/scoreboard",
    tag = "Contests",
    params(
        ("id" = i64, Path, description = "Contest ID"),
        ("round_id" = i64, Path, description = "Virtual round ID")
    ),
    responses((status = 200, body = ScoreboardResponse))
)]
pub async fn get_virtual_round_scoreboard(
    State(state): State<AppState>,
    Path((contest_id, round_id)): Path<(i64, i64)>,
) -> ApiResult<Json<ScoreboardResponse>> {
    let contest = ensure_contest(get_contest_by_id(&state.pool, contest_id, false, None).await?)?;
    let round = get_virtual_round(&state.pool, round_id, None)
        .await?
        .filter(|r| r.contest_id == contest_id)
        .ok_or_else(|| AppError::not_found("虚拟赛场次不存在"))?;

    let cache_key = format!("hgoj:vscoreboard:{round_id}");
    if let Some(Some(cached)) = state.redis.get_kv(&cache_key).await {
        if let Ok(mut board) = serde_json::from_str::<ScoreboardResponse>(&cached) {
            board.server_time = Utc::now();
            return Ok(Json(board));
        }
    }

    let board = virtual_scoreboard(&state.pool, &contest, &round).await?;
    if let Ok(payload) = serde_json::to_string(&board) {
        state
            .redis
            .set_kv_ex(&cache_key, &payload, SCOREBOARD_CACHE_SECS)
            .await;
    }
    Ok(Json(board))
}
