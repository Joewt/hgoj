use crate::auth_extract::{load_session_context, require_teacher_or_admin, verify_csrf};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use hgoj_db::classes::{
    add_co_teacher, class_by_invite_code, class_manageable, class_member, class_totals,
    create_class, create_homework, create_invite_link, delete_class, delete_extension,
    delete_homework, get_class, get_homework, homework_matrix, join_class, join_class_by_token,
    list_classes, list_co_teachers, list_homework_problems, list_homeworks, list_invite_links,
    list_members, remove_co_teacher, remove_member, reset_invite_code, revoke_invite_link,
    set_extension, set_homework_problems, update_class, update_homework, update_member_profile,
    ClassExportRow, ClassRow, HomeworkMatrixResponse, HomeworkProblemInput, HomeworkRow,
};
use hgoj_db::models::UserRow;
use hgoj_db::notifications::CreateNotificationInput;
use hgoj_domain::{AppError, UserRole};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

fn is_admin(user: &UserRow) -> bool {
    user.role.is_admin()
}

async fn manage_class(
    state: &AppState,
    class_id: i64,
    user: &UserRow,
) -> Result<ClassRow, AppError> {
    let class = get_class(&state.pool, class_id, user.id, is_admin(user))
        .await?
        .ok_or_else(|| AppError::not_found("班级不存在"))?;
    if !class_manageable(&state.pool, class_id, user.id, is_admin(user)).await? {
        return Err(AppError::forbidden("not_class_manager", "无权管理该班级"));
    }
    Ok(class)
}

async fn visible_class(
    state: &AppState,
    class_id: i64,
    user: &UserRow,
) -> Result<ClassRow, AppError> {
    let class = get_class(&state.pool, class_id, user.id, is_admin(user))
        .await?
        .ok_or_else(|| AppError::not_found("班级不存在"))?;
    if !class_manageable(&state.pool, class_id, user.id, is_admin(user)).await?
        && !class_member(&state.pool, class_id, user.id).await?
    {
        return Err(AppError::not_found("班级不存在"));
    }
    Ok(class)
}

fn normalize_slug(raw: &str) -> Result<String, AppError> {
    let slug = raw.trim().to_ascii_lowercase();
    let ok = (3..=32).contains(&slug.len())
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !ok {
        return Err(AppError::validation(
            "班级标识须为 3-32 位小写字母、数字或连字符",
            None,
        ));
    }
    Ok(slug)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateClassRequest {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateClassRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub is_archived: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct JoinClassRequest {
    #[serde(default)]
    pub code: String,
    pub student_no: Option<String>,
    pub real_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateMemberRequest {
    pub student_no: Option<String>,
    pub real_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddCoTeacherRequest {
    pub user_id: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateInviteLinkRequest {
    pub expires_at: Option<DateTime<Utc>>,
    pub max_uses: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateHomeworkRequest {
    pub title: String,
    #[serde(default)]
    pub description_md: String,
    pub start_at: DateTime<Utc>,
    pub due_at: DateTime<Utc>,
    #[serde(default = "default_true")]
    pub allow_late: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateHomeworkRequest {
    pub title: Option<String>,
    pub description_md: Option<String>,
    pub start_at: Option<DateTime<Utc>>,
    pub due_at: Option<DateTime<Utc>>,
    pub allow_late: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetHomeworkProblemsRequest {
    pub problems: Vec<HomeworkProblemRequest>,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
pub struct HomeworkProblemRequest {
    pub problem_id: i64,
    #[serde(default)]
    pub ordinal: i32,
    #[serde(default = "default_points")]
    pub points: i32,
}

fn default_points() -> i32 {
    100
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetExtensionRequest {
    pub extended_due_at: DateTime<Utc>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportMembersRequest {
    pub csv: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportRowPreview {
    pub student_no: String,
    pub real_name: String,
    pub username: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClassImportPreviewResponse {
    pub rows: Vec<ImportRowPreview>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportResultRow {
    pub student_no: String,
    pub username: String,
    pub real_name: String,
    pub password: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClassImportMembersResponse {
    pub created_count: usize,
    pub rows: Vec<ImportResultRow>,
}

#[derive(Debug, Deserialize)]
struct CsvRow {
    student_no: String,
    real_name: Option<String>,
}

fn parse_csv_rows(csv: &str) -> Result<Vec<CsvRow>, AppError> {
    let mut rows = Vec::new();
    let mut seen_header = false;
    for (idx, raw) in csv.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let fields = split_csv_line(line);
        let first = fields
            .first()
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_default();
        if !seen_header && (first == "student_no" || first == "学号") {
            seen_header = true;
            continue;
        }
        seen_header = true;
        let student_no = fields
            .first()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let real_name = fields
            .get(1)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if student_no.is_empty() {
            return Err(AppError::validation(
                format!("第 {} 行缺少学号", idx + 1),
                None,
            ));
        }
        if student_no.len() > 32
            || !student_no
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            return Err(AppError::validation(
                format!(
                    "第 {} 行学号格式非法（仅限 1-32 位字母、数字、-、_、.）",
                    idx + 1
                ),
                None,
            ));
        }
        rows.push(CsvRow {
            student_no,
            real_name,
        });
        if rows.len() > 1000 {
            return Err(AppError::validation("单次最多导入 1000 名学生", None));
        }
    }
    Ok(rows)
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                fields.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    fields.push(current);
    fields
}

fn csv_escape(value: &str) -> String {
    let safe = match value.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{value}"),
        _ => value.to_string(),
    };
    if safe.contains(',') || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn csv_stream_response(lines: Vec<String>) -> Response {
    let stream = futures_util::stream::iter(
        std::iter::once(Ok::<_, std::convert::Infallible>(
            axum::body::Bytes::from_static(b"\xef\xbb\xbf"),
        ))
        .chain(
            lines
                .into_iter()
                .map(|line| Ok::<_, std::convert::Infallible>(axum::body::Bytes::from(line))),
        ),
    );
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"export.csv\"",
            ),
        ],
        axum::body::Body::from_stream(stream),
    )
        .into_response()
}

#[utoipa::path(get, path = "/api/v1/classes", tag = "Classes", responses((status = 200, body = Vec<ClassRow>)))]
pub async fn list_my_classes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<ClassRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    Ok(Json(
        list_classes(&state.pool, user.id, is_admin(user)).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/classes", tag = "Classes", request_body = CreateClassRequest, responses((status = 201, body = ClassRow)))]
pub async fn create_class_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateClassRequest>,
) -> ApiResult<(StatusCode, Json<ClassRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let slug = normalize_slug(&req.slug)?;
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AppError::validation("班级名称不能为空", None).into());
    }
    let id = create_class(&state.pool, &slug, name, req.description.trim(), user.id).await?;
    let class = get_class(&state.pool, id, user.id, is_admin(user))
        .await?
        .ok_or_else(|| AppError::not_found("班级不存在"))?;
    Ok((StatusCode::CREATED, Json(class)))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200, body = ClassRow)))]
pub async fn get_class_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ClassRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    Ok(Json(visible_class(&state, id, user).await?))
}

#[utoipa::path(patch, path = "/api/v1/classes/{id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), request_body = UpdateClassRequest, responses((status = 200, body = ClassRow)))]
pub async fn update_class_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateClassRequest>,
) -> ApiResult<Json<ClassRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    update_class(
        &state.pool,
        id,
        req.name.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        req.description.as_deref(),
        req.is_archived,
    )
    .await?;
    Ok(Json(manage_class(&state, id, user).await?))
}

#[utoipa::path(delete, path = "/api/v1/classes/{id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 204)))]
pub async fn delete_class_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let class = manage_class(&state, id, user).await?;
    if class.owner_id != user.id && !is_admin(user) {
        return Err(AppError::forbidden("only_owner", "只有班级创建者可以删除班级").into());
    }
    if !delete_class(&state.pool, id).await? {
        return Err(AppError::not_found("班级不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/api/v1/classes/join", tag = "Classes", request_body = JoinClassRequest, responses((status = 200, body = ClassRow)))]
pub async fn join_class_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<JoinClassRequest>,
) -> ApiResult<Json<ClassRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = crate::auth_extract::require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    if req.code.trim().is_empty() {
        return Err(AppError::bad_request("invalid_invite_code", "邀请码无效").into());
    }
    let Some((class_id, _)) = class_by_invite_code(&state.pool, &req.code).await? else {
        return Err(AppError::bad_request("invalid_invite_code", "邀请码无效").into());
    };
    join_class(
        &state.pool,
        class_id,
        user.id,
        req.student_no.as_deref(),
        req.real_name.as_deref(),
    )
    .await?;
    Ok(Json(visible_class(&state, class_id, user).await?))
}

#[utoipa::path(post, path = "/api/v1/classes/join/{token}", tag = "Classes", params(("token" = String, Path, description = "Invite token")), request_body = JoinClassRequest, responses((status = 200, body = ClassRow)))]
pub async fn join_class_by_token_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(token): Path<String>,
    Json(req): Json<JoinClassRequest>,
) -> ApiResult<Json<ClassRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = crate::auth_extract::require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let Some(class_id) = join_class_by_token(
        &state.pool,
        &token,
        user.id,
        req.student_no.as_deref(),
        req.real_name.as_deref(),
    )
    .await?
    else {
        return Err(AppError::bad_request("invalid_invite_link", "邀请链接无效或已过期").into());
    };
    Ok(Json(visible_class(&state, class_id, user).await?))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/members", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200, body = Vec<hgoj_db::classes::ClassMemberRow>)))]
pub async fn list_members_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<hgoj_db::classes::ClassMemberRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    manage_class(&state, id, user).await?;
    Ok(Json(list_members(&state.pool, id).await?))
}

#[utoipa::path(delete, path = "/api/v1/classes/{id}/members/{user_id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("user_id" = i64, Path, description = "Member user ID")), responses((status = 204)))]
pub async fn remove_member_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, user_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    if !remove_member(&state.pool, id, user_id).await? {
        return Err(AppError::not_found("成员不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(patch, path = "/api/v1/classes/{id}/members/{user_id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("user_id" = i64, Path, description = "Member user ID")), request_body = UpdateMemberRequest, responses((status = 200)))]
pub async fn update_member_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, user_id)): Path<(i64, i64)>,
    Json(req): Json<UpdateMemberRequest>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    if !update_member_profile(
        &state.pool,
        id,
        user_id,
        req.student_no.as_deref(),
        req.real_name.as_deref(),
    )
    .await?
    {
        return Err(AppError::not_found("成员不存在").into());
    }
    Ok(StatusCode::OK)
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/invite/reset", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200)))]
pub async fn reset_invite_code_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    let code = reset_invite_code(&state.pool, id).await?;
    Ok(Json(serde_json::json!({ "invite_code": code })))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/invite-links", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200, body = Vec<hgoj_db::classes::ClassInviteLinkRow>)))]
pub async fn list_invite_links_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<hgoj_db::classes::ClassInviteLinkRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    manage_class(&state, id, user).await?;
    Ok(Json(list_invite_links(&state.pool, id).await?))
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/invite-links", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), request_body = CreateInviteLinkRequest, responses((status = 201, body = hgoj_db::classes::ClassInviteLinkRow)))]
pub async fn create_invite_link_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<CreateInviteLinkRequest>,
) -> ApiResult<(StatusCode, Json<hgoj_db::classes::ClassInviteLinkRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    if let Some(max) = req.max_uses {
        if max <= 0 {
            return Err(AppError::validation("最大使用次数必须大于 0", None).into());
        }
    }
    let link = create_invite_link(&state.pool, id, req.expires_at, req.max_uses, user.id).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

#[utoipa::path(delete, path = "/api/v1/classes/{id}/invite-links/{link_id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("link_id" = i64, Path, description = "Invite link ID")), responses((status = 204)))]
pub async fn revoke_invite_link_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, link_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    if !revoke_invite_link(&state.pool, id, link_id).await? {
        return Err(AppError::not_found("邀请链接不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/co-teachers", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200, body = Vec<hgoj_db::classes::ClassCoTeacherRow>)))]
pub async fn list_co_teachers_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<hgoj_db::classes::ClassCoTeacherRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    visible_class(&state, id, user).await?;
    Ok(Json(list_co_teachers(&state.pool, id).await?))
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/co-teachers", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), request_body = AddCoTeacherRequest, responses((status = 201)))]
pub async fn add_co_teacher_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<AddCoTeacherRequest>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let class = manage_class(&state, id, user).await?;
    if class.owner_id != user.id && !is_admin(user) {
        return Err(AppError::forbidden("only_owner", "只有创建者可以添加协作者").into());
    }
    let target: Option<(UserRole,)> = sqlx::query_as("SELECT role FROM users WHERE id = $1")
        .bind(req.user_id)
        .fetch_optional(&state.pool)
        .await?;
    let Some((role,)) = target else {
        return Err(AppError::not_found("用户不存在").into());
    };
    if role != UserRole::Teacher && role != UserRole::Admin {
        return Err(AppError::bad_request("not_teacher", "只能添加教师为协作者").into());
    }
    add_co_teacher(&state.pool, id, req.user_id, user.id).await?;
    Ok(StatusCode::CREATED)
}

#[utoipa::path(delete, path = "/api/v1/classes/{id}/co-teachers/{user_id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("user_id" = i64, Path, description = "Co-teacher user ID")), responses((status = 204)))]
pub async fn remove_co_teacher_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, user_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let class = manage_class(&state, id, user).await?;
    if class.owner_id != user.id && !is_admin(user) {
        return Err(AppError::forbidden("only_owner", "只有创建者可以移除协作者").into());
    }
    remove_co_teacher(&state.pool, id, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/homeworks", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200, body = Vec<HomeworkRow>)))]
pub async fn list_homeworks_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<HomeworkRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    visible_class(&state, id, user).await?;
    Ok(Json(list_homeworks(&state.pool, id).await?))
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/homeworks", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), request_body = CreateHomeworkRequest, responses((status = 201, body = HomeworkRow)))]
pub async fn create_homework_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<CreateHomeworkRequest>,
) -> ApiResult<(StatusCode, Json<HomeworkRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    let title = req.title.trim();
    if title.is_empty() || req.due_at <= req.start_at {
        return Err(AppError::validation("作业标题不能为空且截止时间须晚于开始时间", None).into());
    }
    let hid = create_homework(
        &state.pool,
        id,
        title,
        req.description_md.trim(),
        req.start_at,
        req.due_at,
        req.allow_late,
        user.id,
    )
    .await?;
    let hw = get_homework(&state.pool, hid)
        .await?
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    Ok((StatusCode::CREATED, Json(hw)))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/homeworks/{hid}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), responses((status = 200, body = HomeworkRow)))]
pub async fn get_homework_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
) -> ApiResult<Json<HomeworkRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    visible_class(&state, id, user).await?;
    let hw = get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    Ok(Json(hw))
}

#[utoipa::path(patch, path = "/api/v1/classes/{id}/homeworks/{hid}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), request_body = UpdateHomeworkRequest, responses((status = 200, body = HomeworkRow)))]
pub async fn update_homework_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
    Json(req): Json<UpdateHomeworkRequest>,
) -> ApiResult<Json<HomeworkRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    let existing = get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    let eff_start = req.start_at.unwrap_or(existing.start_at);
    let eff_due = req.due_at.unwrap_or(existing.due_at);
    if eff_due <= eff_start {
        return Err(AppError::validation("截止时间必须晚于开始时间", None).into());
    }
    update_homework(
        &state.pool,
        hid,
        req.title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
        req.description_md.as_deref(),
        req.start_at,
        req.due_at,
        req.allow_late,
    )
    .await?;
    let hw = get_homework(&state.pool, hid)
        .await?
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    Ok(Json(hw))
}

#[utoipa::path(delete, path = "/api/v1/classes/{id}/homeworks/{hid}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), responses((status = 204)))]
pub async fn delete_homework_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    delete_homework(&state.pool, hid).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/homeworks/{hid}/problems", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), responses((status = 200, body = Vec<hgoj_db::classes::HomeworkProblemRow>)))]
pub async fn list_homework_problems_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
) -> ApiResult<Json<Vec<hgoj_db::classes::HomeworkProblemRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    visible_class(&state, id, user).await?;
    get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    Ok(Json(list_homework_problems(&state.pool, hid).await?))
}

#[utoipa::path(put, path = "/api/v1/classes/{id}/homeworks/{hid}/problems", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), request_body = SetHomeworkProblemsRequest, responses((status = 200)))]
pub async fn set_homework_problems_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
    Json(req): Json<SetHomeworkProblemsRequest>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    if req.problems.iter().any(|p| p.points <= 0) {
        return Err(AppError::validation("每题分值必须大于 0", None).into());
    }
    let mut seen_problem_ids = std::collections::HashSet::with_capacity(req.problems.len());
    for p in &req.problems {
        if !seen_problem_ids.insert(p.problem_id) {
            return Err(AppError::validation("作业中不能重复添加同一题目", None).into());
        }
        let prob = hgoj_db::problems::get_problem_by_id(&state.pool, p.problem_id, true)
            .await?
            .ok_or_else(|| AppError::not_found(format!("题目 {} 不存在", p.problem_id)))?;
        if !user.role.is_admin() && !prob.is_visible && prob.created_by != Some(user.id) {
            return Err(
                AppError::forbidden("problem_not_owner", "无权将他人未公开的题目加入作业").into(),
            );
        }
    }
    let items: Vec<HomeworkProblemInput> = req
        .problems
        .into_iter()
        .map(|p| HomeworkProblemInput {
            problem_id: p.problem_id,
            ordinal: p.ordinal,
            points: p.points,
        })
        .collect();
    set_homework_problems(&state.pool, hid, &items).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(put, path = "/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID"), ("user_id" = i64, Path, description = "Student user ID")), request_body = SetExtensionRequest, responses((status = 200)))]
pub async fn set_extension_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid, user_id)): Path<(i64, i64, i64)>,
    Json(req): Json<SetExtensionRequest>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    let existing = get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    if req.extended_due_at <= existing.start_at {
        return Err(AppError::validation("延期截止时间必须晚于作业开始时间", None).into());
    }
    if !class_member(&state.pool, id, user_id).await? {
        return Err(AppError::not_found("成员不存在").into());
    }
    set_extension(
        &state.pool,
        hid,
        user_id,
        req.extended_due_at,
        req.note.as_deref(),
        user.id,
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(delete, path = "/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID"), ("user_id" = i64, Path, description = "Student user ID")), responses((status = 204)))]
pub async fn delete_extension_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid, user_id)): Path<(i64, i64, i64)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    manage_class(&state, id, user).await?;
    get_homework(&state.pool, hid)
        .await?
        .filter(|h| h.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    delete_extension(&state.pool, hid, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/homeworks/{hid}/matrix", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), responses((status = 200, body = HomeworkMatrixResponse)))]
pub async fn homework_matrix_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
) -> ApiResult<Json<HomeworkMatrixResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    manage_class(&state, id, user).await?;
    let matrix = homework_matrix(&state.pool, hid)
        .await?
        .filter(|m| m.homework.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    Ok(Json(matrix))
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/members/import/preview", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), request_body = ImportMembersRequest, responses((status = 200, body = ClassImportPreviewResponse)))]
pub async fn import_members_preview_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ImportMembersRequest>,
) -> ApiResult<Json<ClassImportPreviewResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let class = manage_class(&state, id, user).await?;
    let parsed = parse_csv_rows(&req.csv)?;
    let existing = list_members(&state.pool, id).await?;
    let mut seen_student_nos = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for row in parsed {
        let username = format!("{}_{}", class.slug, row.student_no);
        let duplicate_in_csv = !seen_student_nos.insert(row.student_no.clone());
        let duplicate_no = duplicate_in_csv
            || existing
                .iter()
                .any(|m| m.student_no.as_deref() == Some(row.student_no.as_str()));
        let exists_user: (bool,) = if duplicate_no {
            (false,)
        } else {
            sqlx::query_as("SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)")
                .bind(&username)
                .fetch_one(&state.pool)
                .await?
        };
        let (status, message) = if duplicate_in_csv {
            ("duplicate", "名单中存在重复学号")
        } else if duplicate_no {
            ("duplicate", "学号已在班级中")
        } else if exists_user.0 {
            ("conflict", "用户名已被占用")
        } else {
            ("ready", "")
        };
        rows.push(ImportRowPreview {
            student_no: row.student_no,
            real_name: row.real_name.unwrap_or_default(),
            username,
            status: status.into(),
            message: message.into(),
        });
    }
    Ok(Json(ClassImportPreviewResponse { rows }))
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/members/import", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), request_body = ImportMembersRequest, responses((status = 200, body = ClassImportMembersResponse)))]
pub async fn import_members_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ImportMembersRequest>,
) -> ApiResult<Json<ClassImportMembersResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let class = manage_class(&state, id, user).await?;
    let parsed = parse_csv_rows(&req.csv)?;
    let existing = list_members(&state.pool, id).await?;
    let mut seen_student_nos = std::collections::HashSet::new();
    let mut rows = Vec::new();
    let mut created_count = 0;
    for row in parsed {
        let username = format!("{}_{}", class.slug, row.student_no);
        let real_name_display = row.real_name.clone().unwrap_or_default();
        if !seen_student_nos.insert(row.student_no.clone())
            || existing
                .iter()
                .any(|m| m.student_no.as_deref() == Some(row.student_no.as_str()))
        {
            rows.push(ImportResultRow {
                student_no: row.student_no,
                username,
                real_name: real_name_display.clone(),
                password: None,
                status: "duplicate".into(),
            });
            continue;
        }
        let exists_user: (bool,) =
            sqlx::query_as("SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)")
                .bind(&username)
                .fetch_one(&state.pool)
                .await?;
        if exists_user.0 {
            rows.push(ImportResultRow {
                student_no: row.student_no,
                username,
                real_name: real_name_display.clone(),
                password: None,
                status: "conflict".into(),
            });
            continue;
        }
        let plain = crate::routes::extras::generate_plain_password();
        let hash = crate::security::hash_password(&plain)?;
        let email = format!("{username}@class.hgoj.local");
        let nickname = row.real_name.clone().unwrap_or_else(|| username.clone());
        match hgoj_db::classes::create_class_student_account(
            &state.pool,
            id,
            &username,
            &email,
            &hash,
            &nickname,
            &row.student_no,
            row.real_name.as_deref(),
        )
        .await
        {
            Ok(_) => {
                created_count += 1;
                rows.push(ImportResultRow {
                    student_no: row.student_no,
                    username,
                    real_name: real_name_display.clone(),
                    password: Some(plain),
                    status: "created".into(),
                });
            }
            Err(_) => {
                rows.push(ImportResultRow {
                    student_no: row.student_no,
                    username,
                    real_name: real_name_display.clone(),
                    password: None,
                    status: "failed".into(),
                });
            }
        }
    }
    let _ = crate::routes::notifications::notify_best_effort(
        &state.pool,
        CreateNotificationInput {
            user_id: user.id,
            kind: hgoj_domain::notification_kind::CONTENT_MODERATED,
            i18n_key: "notifications.events.classImported",
            payload: serde_json::json!({ "class_id": id, "count": created_count }),
            actor_id: None,
            actor_nickname: "",
            actor_avatar_url: None,
            link_path: Some(&format!("/admin/classes/{id}")),
            dedupe_key: None,
        },
    )
    .await;
    Ok(Json(ClassImportMembersResponse {
        created_count,
        rows,
    }))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/export.csv", tag = "Classes", params(("id" = i64, Path, description = "Class ID")), responses((status = 200)))]
pub async fn export_class_csv_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    manage_class(&state, id, user).await?;
    let rows: Vec<ClassExportRow> = class_totals(&state.pool, id).await?;
    let homeworks = list_homeworks(&state.pool, id).await?;
    let mut header =
        String::from("student_no,real_name,username,on_time_score,late_score,late_count");
    for hw in &homeworks {
        header.push_str(&format!(",HW{}_on_time,HW{}_late", hw.id, hw.id));
    }
    header.push('\n');
    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(header);
    for row in rows {
        let mut line = format!(
            "{},{},{},{:.2},{:.2},{}",
            csv_escape(row.student_no.as_deref().unwrap_or("")),
            csv_escape(row.real_name.as_deref().unwrap_or("")),
            csv_escape(&row.username),
            row.on_time_score,
            row.late_score,
            row.late_count
        );
        for hw in &row.homeworks {
            line.push_str(&format!(",{:.2},{:.2}", hw.on_time_score, hw.late_score));
        }
        line.push('\n');
        lines.push(line);
    }
    Ok(csv_stream_response(lines))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/homeworks/{hid}/export.csv", tag = "Classes", params(("id" = i64, Path, description = "Class ID"), ("hid" = i64, Path, description = "Homework ID")), responses((status = 200)))]
pub async fn export_homework_csv_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, hid)): Path<(i64, i64)>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let user = ctx
        .user
        .as_ref()
        .ok_or_else(|| AppError::unauthorized("请先登录"))?;
    manage_class(&state, id, user).await?;
    let matrix = homework_matrix(&state.pool, hid)
        .await?
        .filter(|m| m.homework.class_id == id)
        .ok_or_else(|| AppError::not_found("作业不存在"))?;
    let mut header_line = String::from("student_no,real_name,username");
    for problem in &matrix.problems {
        header_line.push_str(&format!(
            ",P{}_score,P{}_first_ac,P{}_late_ac,P{}_late",
            problem.problem_id, problem.problem_id, problem.problem_id, problem.problem_id
        ));
    }
    header_line.push_str(",on_time_score,late_score\n");
    let mut lines = Vec::with_capacity(matrix.members.len() + 1);
    lines.push(header_line);
    for member in matrix.members {
        let mut line = format!(
            "{},{},{}",
            csv_escape(member.student_no.as_deref().unwrap_or("")),
            csv_escape(member.real_name.as_deref().unwrap_or("")),
            csv_escape(&member.username)
        );
        for cell in &member.cells {
            line.push_str(&format!(
                ",{:.2},{},{},{}",
                cell.score,
                cell.first_ac_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
                cell.late_ac_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
                if cell.late { "1" } else { "0" }
            ));
        }
        line.push_str(&format!(
            ",{:.2},{:.2}\n",
            member.on_time_score, member.late_score
        ));
        lines.push(line);
    }
    Ok(csv_stream_response(lines))
}
