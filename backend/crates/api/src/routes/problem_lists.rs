use crate::auth_extract::{
    load_session_context, require_user, require_verified_email, verify_csrf,
};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hgoj_db::problem_lists::{
    add_items_to_list, count_list_items, count_user_personal_lists, create_problem_list,
    delete_problem_list, get_problem_list_detail, get_problem_list_summary,
    list_owner_list_ids_containing_problem, list_problem_lists, remove_item_from_list,
    reorder_list_items, set_problem_favorite, update_problem_list, CreateProblemListInput,
    ProblemListDetail, ProblemListItemUpsert, ProblemListSummaryRow, UpdateProblemListInput,
};
use hgoj_db::problems::get_problem_by_id;
use hgoj_db::settings::get_site_settings;
use hgoj_domain::{AppError, ProblemListKind, ProblemListVisibility};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

const MAX_PERSONAL_LISTS: i64 = 20;
const MAX_LIST_ITEMS: i64 = 500;

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListProblemListsQuery {
    pub kind: Option<ProblemListKind>,
    pub featured: Option<bool>,
    pub mine: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateProblemListRequest {
    pub slug: Option<String>,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub kind: Option<ProblemListKind>,
    pub visibility: Option<ProblemListVisibility>,
    #[serde(default)]
    pub is_featured: bool,
    pub cover_theme: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProblemListRequest {
    pub slug: Option<Option<String>>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub visibility: Option<ProblemListVisibility>,
    pub is_featured: Option<bool>,
    pub cover_theme: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProblemListItemInput {
    pub problem_id: i64,
    pub ordinal: Option<i32>,
    pub section_title: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddProblemListItemsRequest {
    pub items: Vec<ProblemListItemInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReorderProblemListItemsRequest {
    pub items: Vec<ProblemListItemInput>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FavoriteToggleResponse {
    pub is_favorited: bool,
    pub list_id: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProblemListMembershipResponse {
    pub list_ids: Vec<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ListItemsUpdatedResponse {
    pub affected: u64,
}

fn validate_cover_theme(theme: &str) -> &'static str {
    match theme.trim() {
        "blue" => "blue",
        "emerald" => "emerald",
        "purple" => "purple",
        "amber" => "amber",
        "rose" => "rose",
        "cyan" => "cyan",
        _ => "blue",
    }
}

fn can_manage_list(list: &ProblemListSummaryRow, user_id: i64, is_admin: bool) -> bool {
    if is_admin {
        return true;
    }
    list.owner_id == Some(user_id) && list.kind != ProblemListKind::Official
}

#[utoipa::path(
    get,
    path = "/api/v1/problem-lists",
    tag = "ProblemLists",
    params(ListProblemListsQuery),
    responses((status = 200, body = [ProblemListSummaryRow]))
)]
pub async fn list_problem_lists_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListProblemListsQuery>,
) -> ApiResult<Json<Vec<ProblemListSummaryRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let mine_only = query.mine.unwrap_or(false);
    if mine_only && viewer_id.is_none() {
        return Ok(Json(Vec::new()));
    }

    let items = list_problem_lists(
        &state.pool,
        query.kind,
        query.featured.unwrap_or(false),
        mine_only,
        viewer_id,
        is_admin,
    )
    .await?;
    Ok(Json(items))
}

#[utoipa::path(
    get,
    path = "/api/v1/problem-lists/{id}",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem List ID")),
    responses((status = 200, body = ProblemListDetail))
)]
pub async fn get_problem_list_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ProblemListDetail>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);

    let detail = get_problem_list_detail(&state.pool, id, viewer_id, is_admin)
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;

    if detail.list.visibility == ProblemListVisibility::Private
        && !is_admin
        && detail.list.owner_id != viewer_id
    {
        return Err(AppError::forbidden("forbidden", "无权查看该私有题单").into());
    }

    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/problem-lists",
    tag = "ProblemLists",
    request_body = CreateProblemListRequest,
    responses((status = 201, body = ProblemListSummaryRow))
)]
pub async fn create_problem_list_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateProblemListRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 80 {
        return Err(AppError::validation("题单标题长度须在 1 到 80 个字符之间", None).into());
    }

    let kind = req.kind.unwrap_or(ProblemListKind::Personal);
    match kind {
        ProblemListKind::Official => {
            if !user.role.is_admin() {
                return Err(AppError::forbidden("forbidden", "仅管理员可创建官方专题题单").into());
            }
        }
        ProblemListKind::Course => {
            if !user.role.is_teacher_or_admin() {
                return Err(
                    AppError::forbidden("forbidden", "仅教师或管理员可创建课程题单").into(),
                );
            }
        }
        ProblemListKind::Personal => {
            let existing_cnt = count_user_personal_lists(&state.pool, user.id).await?;
            if existing_cnt >= MAX_PERSONAL_LISTS {
                return Err(AppError::validation(
                    format!("最多只能创建 {} 个个人题单", MAX_PERSONAL_LISTS),
                    None,
                )
                .into());
            }
        }
    }

    let visibility = req.visibility.unwrap_or(match kind {
        ProblemListKind::Official => ProblemListVisibility::Public,
        ProblemListKind::Course => ProblemListVisibility::Public,
        ProblemListKind::Personal => ProblemListVisibility::Private,
    });

    let is_featured = if user.role.is_admin() && kind == ProblemListKind::Official {
        req.is_featured
    } else {
        false
    };
    let sort_order = if user.role.is_admin() {
        req.sort_order
    } else {
        0
    };
    let slug = if user.role.is_admin() {
        req.slug
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase)
    } else {
        None
    };
    let cover_theme = validate_cover_theme(req.cover_theme.as_deref().unwrap_or("blue"));

    let id = create_problem_list(
        &state.pool,
        CreateProblemListInput {
            slug: slug.as_deref(),
            title,
            description: req.description.trim(),
            kind,
            visibility,
            owner_id: Some(user.id),
            is_featured,
            cover_theme,
            sort_order,
        },
    )
    .await?;

    let summary = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::Internal("新建题单读取失败".into()))?;

    Ok((StatusCode::CREATED, Json(summary)).into_response())
}

#[utoipa::path(
    patch,
    path = "/api/v1/problem-lists/{id}",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem List ID")),
    request_body = UpdateProblemListRequest,
    responses((status = 200, body = ProblemListSummaryRow))
)]
pub async fn update_problem_list_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateProblemListRequest>,
) -> ApiResult<Json<ProblemListSummaryRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let existing = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;

    if !can_manage_list(&existing, user.id, user.role.is_admin()) {
        return Err(AppError::forbidden("forbidden", "无权修改该题单").into());
    }

    if let Some(ref t) = req.title {
        let trimmed = t.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 80 {
            return Err(AppError::validation("题单标题长度须在 1 到 80 个字符之间", None).into());
        }
    }

    let slug_owned = if user.role.is_admin() {
        req.slug.as_ref().map(|opt| {
            opt.as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_ascii_lowercase)
        })
    } else {
        None
    };
    let slug_ref = slug_owned.as_ref().map(|opt| opt.as_deref());
    let cover_theme = req.cover_theme.as_deref().map(validate_cover_theme);

    update_problem_list(
        &state.pool,
        id,
        UpdateProblemListInput {
            slug: slug_ref,
            title: req.title.as_deref().map(str::trim),
            description: req.description.as_deref().map(str::trim),
            visibility: req.visibility,
            is_featured: if user.role.is_admin() && existing.kind == ProblemListKind::Official {
                req.is_featured
            } else {
                None
            },
            cover_theme,
            sort_order: if user.role.is_admin() {
                req.sort_order
            } else {
                None
            },
        },
    )
    .await?;

    let updated = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;
    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/api/v1/problem-lists/{id}",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem List ID")),
    responses((status = 204))
)]
pub async fn delete_problem_list_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let existing = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;

    if !can_manage_list(&existing, user.id, user.role.is_admin()) {
        return Err(AppError::forbidden("forbidden", "无权删除该题单").into());
    }
    if existing.is_default_favorite {
        return Err(AppError::validation("默认收藏夹不可删除", None).into());
    }

    delete_problem_list(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/problem-lists/{id}/items",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem List ID")),
    request_body = AddProblemListItemsRequest,
    responses((status = 200, body = ListItemsUpdatedResponse))
)]
pub async fn add_problem_list_items_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<AddProblemListItemsRequest>,
) -> ApiResult<Json<ListItemsUpdatedResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let existing = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;

    if !can_manage_list(&existing, user.id, user.role.is_admin()) {
        return Err(AppError::forbidden("forbidden", "无权编辑该题单题目").into());
    }
    if req.items.is_empty() {
        return Err(AppError::validation("请至少选择一道题目", None).into());
    }

    let current_cnt = count_list_items(&state.pool, id).await?;
    if current_cnt + (req.items.len() as i64) > MAX_LIST_ITEMS {
        return Err(AppError::validation(
            format!("单个题单最多包含 {} 道题目", MAX_LIST_ITEMS),
            None,
        )
        .into());
    }

    // Validate all target problems exist (and are visible for non-admins)
    let mut upserts = Vec::with_capacity(req.items.len());
    for item in req.items {
        let p = get_problem_by_id(&state.pool, item.problem_id, user.role.is_admin()).await?;
        if p.is_none() {
            return Err(AppError::not_found(format!("题目 #{} 不存在", item.problem_id)).into());
        }
        upserts.push(ProblemListItemUpsert {
            problem_id: item.problem_id,
            ordinal: item.ordinal,
            section_title: item
                .section_title
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            note: item
                .note
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        });
    }

    let affected = add_items_to_list(&state.pool, id, &upserts).await?;
    Ok(Json(ListItemsUpdatedResponse { affected }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/problem-lists/{id}/items/{problem_id}",
    tag = "ProblemLists",
    params(
        ("id" = i64, Path, description = "Problem List ID"),
        ("problem_id" = i64, Path, description = "Problem ID")
    ),
    responses((status = 204))
)]
pub async fn remove_problem_list_item_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, problem_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let existing = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;

    if !can_manage_list(&existing, user.id, user.role.is_admin()) {
        return Err(AppError::forbidden("forbidden", "无权编辑该题单题目").into());
    }

    remove_item_from_list(&state.pool, id, problem_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/api/v1/problem-lists/{id}/items/order",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem List ID")),
    request_body = ReorderProblemListItemsRequest,
    responses((status = 200, body = ProblemListDetail))
)]
pub async fn reorder_problem_list_items_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ReorderProblemListItemsRequest>,
) -> ApiResult<Json<ProblemListDetail>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let existing = get_problem_list_summary(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;

    if !can_manage_list(&existing, user.id, user.role.is_admin()) {
        return Err(AppError::forbidden("forbidden", "无权调整该题单顺序").into());
    }

    let upserts: Vec<ProblemListItemUpsert> = req
        .items
        .into_iter()
        .map(|i| ProblemListItemUpsert {
            problem_id: i.problem_id,
            ordinal: i.ordinal,
            section_title: i
                .section_title
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            note: i
                .note
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        })
        .collect();

    reorder_list_items(&state.pool, id, &upserts).await?;
    let detail = get_problem_list_detail(&state.pool, id, Some(user.id), user.role.is_admin())
        .await?
        .ok_or_else(|| AppError::not_found("题单不存在"))?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/problems/{id}/favorite",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = FavoriteToggleResponse))
)]
pub async fn favorite_problem_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
) -> ApiResult<Json<FavoriteToggleResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let problem = get_problem_by_id(&state.pool, problem_id, user.role.is_admin()).await?;
    if problem.is_none() {
        return Err(AppError::not_found("题目不存在").into());
    }

    let (is_favorited, list_id) =
        set_problem_favorite(&state.pool, user.id, problem_id, true).await?;
    Ok(Json(FavoriteToggleResponse {
        is_favorited,
        list_id,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/problems/{id}/favorite",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = FavoriteToggleResponse))
)]
pub async fn unfavorite_problem_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
) -> ApiResult<Json<FavoriteToggleResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let (is_favorited, list_id) =
        set_problem_favorite(&state.pool, user.id, problem_id, false).await?;
    Ok(Json(FavoriteToggleResponse {
        is_favorited,
        list_id,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/problems/{id}/lists",
    tag = "ProblemLists",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = ProblemListMembershipResponse))
)]
pub async fn get_my_problem_list_memberships(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(problem_id): Path<i64>,
) -> ApiResult<Json<ProblemListMembershipResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;
    let list_ids = list_owner_list_ids_containing_problem(&state.pool, user.id, problem_id).await?;
    Ok(Json(ProblemListMembershipResponse { list_ids }))
}
