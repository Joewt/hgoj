use crate::auth_extract::{load_session_context, require_admin, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hgoj_db::models::{ProblemBankRow, TagRow};
use hgoj_db::problems::{batch_update_problems, BatchUpdateProblemsInput};
use hgoj_db::taxonomy::{
    bank_exists, count_existing_tags, create_problem_bank, create_tag, delete_problem_bank,
    delete_tag, list_problem_banks, list_tags, update_problem_bank, update_tag,
    CreateProblemBankInput, CreateTagInput, UpdateProblemBankInput, UpdateTagInput,
};
use hgoj_domain::AppError;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const MAX_BATCH_PROBLEMS: usize = 200;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateProblemBankRequest {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default = "default_true")]
    pub is_visible: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProblemBankRequest {
    pub slug: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub sort_order: Option<i32>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTagRequest {
    pub slug: String,
    pub name: String,
    #[serde(default = "default_tag_group")]
    pub group_name: String,
    #[serde(default = "default_tag_color")]
    pub color: String,
    #[serde(default)]
    pub sort_order: i32,
}

fn default_tag_group() -> String {
    "其他".to_string()
}

fn default_tag_color() -> String {
    "#64748b".to_string()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateTagRequest {
    pub slug: Option<String>,
    pub name: Option<String>,
    pub group_name: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchUpdateProblemsRequest {
    pub problem_ids: Vec<i64>,
    pub bank_id: Option<Option<i64>>,
    pub difficulty: Option<i16>,
    pub is_visible: Option<bool>,
    pub add_tag_ids: Option<Vec<i64>>,
    pub remove_tag_ids: Option<Vec<i64>>,
    pub replace_tag_ids: Option<Vec<i64>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchUpdateProblemsResponse {
    pub updated_count: u64,
}

fn validate_slug(raw: &str) -> Result<String, AppError> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s.len() > 64 {
        return Err(AppError::validation(
            "标识 slug 长度须在 1 到 64 字符之间",
            None,
        ));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(AppError::validation(
            "标识 slug 仅允许小写字母、数字、连字符和下划线",
            None,
        ));
    }
    Ok(s)
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/batch",
    tag = "Admin",
    request_body = BatchUpdateProblemsRequest,
    responses((status = 200, body = BatchUpdateProblemsResponse))
)]
pub async fn admin_batch_update_problems(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BatchUpdateProblemsRequest>,
) -> ApiResult<Json<BatchUpdateProblemsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if req.problem_ids.is_empty() || req.problem_ids.len() > MAX_BATCH_PROBLEMS {
        return Err(AppError::validation(
            format!("单次批量操作题目数量须在 1 到 {} 之间", MAX_BATCH_PROBLEMS),
            None,
        )
        .into());
    }

    if let Some(d) = req.difficulty {
        if !(0..=1000).contains(&d) {
            return Err(AppError::validation("难度值须在 0 到 1000 之间", None).into());
        }
    }

    if let Some(Some(bid)) = req.bank_id {
        if !bank_exists(&state.pool, bid).await? {
            return Err(AppError::not_found("指定的题库分区不存在").into());
        }
    }

    for tag_list in [
        req.replace_tag_ids.as_deref(),
        req.add_tag_ids.as_deref(),
        req.remove_tag_ids.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if !tag_list.is_empty() {
            let mut uniq: Vec<i64> = tag_list.to_vec();
            uniq.sort_unstable();
            uniq.dedup();
            let found = count_existing_tags(&state.pool, &uniq).await?;
            if found as usize != uniq.len() {
                return Err(AppError::validation("包含不存在的标签 ID", None).into());
            }
        }
    }

    if req.is_visible == Some(false) {
        let conflict: Option<(i64, uuid::Uuid)> = sqlx::query_as(
            r#"
            SELECT r.ref_id, a.public_id
            FROM asset_references r
            JOIN assets a ON a.id = r.asset_id
            WHERE r.ref_type = 'problem'
              AND r.ref_id = ANY($1)
              AND a.scope_type = 'global'
              AND a.deleted_at IS NULL
            LIMIT 1
            "#,
        )
        .bind(&req.problem_ids)
        .fetch_optional(&state.pool)
        .await?;
        if let Some((problem_id, public_id)) = conflict {
            return Err(AppError::BadRequest {
                code: "asset_public_scope_forbidden",
                message: "隐藏题目不能引用全局资源，请先替换为绑定到本内容的私有资源".to_string(),
                details: Some(serde_json::json!({
                    "problem_id": problem_id,
                    "public_id": public_id,
                })),
            }
            .into());
        }
    }

    let updated_count = batch_update_problems(
        &state.pool,
        BatchUpdateProblemsInput {
            problem_ids: &req.problem_ids,
            bank_id: req.bank_id,
            difficulty: req.difficulty,
            is_visible: req.is_visible,
            add_tag_ids: req.add_tag_ids.as_deref(),
            remove_tag_ids: req.remove_tag_ids.as_deref(),
            replace_tag_ids: req.replace_tag_ids.as_deref(),
        },
    )
    .await?;

    Ok(Json(BatchUpdateProblemsResponse { updated_count }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problem-banks",
    tag = "Admin",
    responses((status = 200, body = [ProblemBankRow]))
)]
pub async fn admin_list_problem_banks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<ProblemBankRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let _ = require_admin(&ctx)?;
    let rows = list_problem_banks(&state.pool, true, true).await?;
    Ok(Json(rows))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problem-banks",
    tag = "Admin",
    request_body = CreateProblemBankRequest,
    responses((status = 201, body = ProblemBankRow))
)]
pub async fn admin_create_problem_bank(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateProblemBankRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let slug = validate_slug(&req.slug)?;
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(AppError::validation("分区名称长度须在 1 到 40 个字符之间", None).into());
    }

    let row = create_problem_bank(
        &state.pool,
        CreateProblemBankInput {
            slug: &slug,
            name,
            description: req.description.trim(),
            sort_order: req.sort_order,
            is_visible: req.is_visible,
        },
    )
    .await?;

    Ok((StatusCode::CREATED, Json(row)).into_response())
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/problem-banks/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem Bank ID")),
    request_body = UpdateProblemBankRequest,
    responses((status = 200, body = ProblemBankRow))
)]
pub async fn admin_update_problem_bank(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateProblemBankRequest>,
) -> ApiResult<Json<ProblemBankRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let slug = match req.slug.as_deref() {
        Some(s) => Some(validate_slug(s)?),
        None => None,
    };
    if let Some(ref name) = req.name {
        let t = name.trim();
        if t.is_empty() || t.chars().count() > 40 {
            return Err(AppError::validation("分区名称长度须在 1 到 40 个字符之间", None).into());
        }
    }

    let row = update_problem_bank(
        &state.pool,
        id,
        UpdateProblemBankInput {
            slug: slug.as_deref(),
            name: req.name.as_deref().map(str::trim),
            description: req.description.as_deref().map(str::trim),
            sort_order: req.sort_order,
            is_visible: req.is_visible,
        },
    )
    .await?
    .ok_or_else(|| AppError::not_found("题库分区不存在"))?;

    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/problem-banks/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem Bank ID")),
    responses((status = 204))
)]
pub async fn admin_delete_problem_bank(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let deleted = delete_problem_bank(&state.pool, id).await?;
    if !deleted {
        return Err(AppError::not_found("题库分区不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/tags",
    tag = "Admin",
    responses((status = 200, body = [TagRow]))
)]
pub async fn admin_list_tags(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<TagRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let _ = require_admin(&ctx)?;
    let rows = list_tags(&state.pool, None, true).await?;
    Ok(Json(rows))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/tags",
    tag = "Admin",
    request_body = CreateTagRequest,
    responses((status = 201, body = TagRow))
)]
pub async fn admin_create_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTagRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let slug = validate_slug(&req.slug)?;
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err(AppError::validation("标签名称长度须在 1 到 32 个字符之间", None).into());
    }
    let group_name = req.group_name.trim();
    let color = req.color.trim();

    let row = create_tag(
        &state.pool,
        CreateTagInput {
            slug: &slug,
            name,
            group_name: if group_name.is_empty() {
                "其他"
            } else {
                group_name
            },
            color: if color.is_empty() { "#64748b" } else { color },
            sort_order: req.sort_order,
        },
    )
    .await?;

    Ok((StatusCode::CREATED, Json(row)).into_response())
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/tags/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Tag ID")),
    request_body = UpdateTagRequest,
    responses((status = 200, body = TagRow))
)]
pub async fn admin_update_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateTagRequest>,
) -> ApiResult<Json<TagRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let slug = match req.slug.as_deref() {
        Some(s) => Some(validate_slug(s)?),
        None => None,
    };
    if let Some(ref name) = req.name {
        let t = name.trim();
        if t.is_empty() || t.chars().count() > 32 {
            return Err(AppError::validation("标签名称长度须在 1 到 32 个字符之间", None).into());
        }
    }

    let row = update_tag(
        &state.pool,
        id,
        UpdateTagInput {
            slug: slug.as_deref(),
            name: req.name.as_deref().map(str::trim),
            group_name: req.group_name.as_deref().map(str::trim),
            color: req.color.as_deref().map(str::trim),
            sort_order: req.sort_order,
        },
    )
    .await?
    .ok_or_else(|| AppError::not_found("标签不存在"))?;

    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/tags/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Tag ID")),
    responses((status = 204))
)]
pub async fn admin_delete_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let deleted = delete_tag(&state.pool, id).await?;
    if !deleted {
        return Err(AppError::not_found("标签不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}
