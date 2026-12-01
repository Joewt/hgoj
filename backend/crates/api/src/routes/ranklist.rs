use crate::auth_extract::load_session_context;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use hgoj_db::ranklist::{
    fetch_full_practice_ranklist, fetch_full_rating_ranklist, get_user_rating_history,
    slice_practice_ranklist, slice_rating_ranklist, PracticeRankScope, PracticeRankSort,
    PracticeRanklistItem, PracticeRanklistResponse, RanklistSliceParams, RatingRanklistItem,
    RatingRanklistResponse, UserRatingHistoryItem,
};
use hgoj_db::settings::get_site_settings;
use hgoj_db::users::find_by_id;
use hgoj_domain::AppError;
use serde::Deserialize;
use utoipa::IntoParams;

const RANKLIST_CACHE_TTL_SECS: u64 = 15;

#[derive(Debug, Deserialize, IntoParams)]
pub struct PracticeRanklistQuery {
    pub scope: Option<PracticeRankScope>,
    pub sort: Option<PracticeRankSort>,
    pub q: Option<String>,
    pub school: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct RatingRanklistQuery {
    pub q: Option<String>,
    pub school: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/api/v1/ranklist/practice",
    tag = "Ranklist",
    params(PracticeRanklistQuery),
    responses((status = 200, body = PracticeRanklistResponse))
)]
pub async fn get_practice_ranklist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PracticeRanklistQuery>,
) -> ApiResult<Json<PracticeRanklistResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let scope = query.scope.unwrap_or_default();
    let sort = query.sort.unwrap_or_default();
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, 100);

    let site = get_site_settings(&state.pool).await?;
    let ex_flag = if site.ranklist_exclude_staff {
        "1"
    } else {
        "0"
    };
    let cache_key = format!(
        "hgoj:ranklist:practice:{}:{}:{}",
        scope.as_str(),
        sort.as_str(),
        ex_flag
    );

    let all_rows: Vec<PracticeRanklistItem> =
        if let Some(Some(cached)) = state.redis.get_kv(&cache_key).await {
            match serde_json::from_str(&cached) {
                Ok(rows) => rows,
                Err(_) => {
                    let fresh = fetch_full_practice_ranklist(
                        &state.pool,
                        scope,
                        sort,
                        site.ranklist_exclude_staff,
                    )
                    .await?;
                    if let Ok(json) = serde_json::to_string(&fresh) {
                        state
                            .redis
                            .set_kv_ex(&cache_key, &json, RANKLIST_CACHE_TTL_SECS)
                            .await;
                    }
                    fresh
                }
            }
        } else {
            let fresh =
                fetch_full_practice_ranklist(&state.pool, scope, sort, site.ranklist_exclude_staff)
                    .await?;
            if let Ok(json) = serde_json::to_string(&fresh) {
                state
                    .redis
                    .set_kv_ex(&cache_key, &json, RANKLIST_CACHE_TTL_SECS)
                    .await;
            }
            fresh
        };

    let resp = slice_practice_ranklist(
        all_rows,
        scope,
        sort,
        RanklistSliceParams {
            viewer_user_id: viewer_id,
            q: query.q.as_deref(),
            school: query.school.as_deref(),
            page,
            page_size,
        },
    );
    Ok(Json(resp))
}

#[utoipa::path(
    get,
    path = "/api/v1/ranklist/rating",
    tag = "Ranklist",
    params(RatingRanklistQuery),
    responses((status = 200, body = RatingRanklistResponse))
)]
pub async fn get_rating_ranklist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RatingRanklistQuery>,
) -> ApiResult<Json<RatingRanklistResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, 100);

    let site = get_site_settings(&state.pool).await?;
    let ex_flag = if site.ranklist_exclude_staff {
        "1"
    } else {
        "0"
    };
    let cache_key = format!("hgoj:ranklist:rating:{}", ex_flag);

    let all_rows: Vec<RatingRanklistItem> = if let Some(Some(cached)) =
        state.redis.get_kv(&cache_key).await
    {
        match serde_json::from_str(&cached) {
            Ok(rows) => rows,
            Err(_) => {
                let fresh =
                    fetch_full_rating_ranklist(&state.pool, site.ranklist_exclude_staff).await?;
                if let Ok(json) = serde_json::to_string(&fresh) {
                    state
                        .redis
                        .set_kv_ex(&cache_key, &json, RANKLIST_CACHE_TTL_SECS)
                        .await;
                }
                fresh
            }
        }
    } else {
        let fresh = fetch_full_rating_ranklist(&state.pool, site.ranklist_exclude_staff).await?;
        if let Ok(json) = serde_json::to_string(&fresh) {
            state
                .redis
                .set_kv_ex(&cache_key, &json, RANKLIST_CACHE_TTL_SECS)
                .await;
        }
        fresh
    };

    let resp = slice_rating_ranklist(
        all_rows,
        viewer_id,
        query.q.as_deref(),
        query.school.as_deref(),
        page,
        page_size,
    );
    Ok(Json(resp))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}/rating-history",
    tag = "Users",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = [UserRatingHistoryItem]))
)]
pub async fn get_public_user_rating_history(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<UserRatingHistoryItem>>> {
    let _user = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    let items = get_user_rating_history(&state.pool, id).await?;
    Ok(Json(items))
}
