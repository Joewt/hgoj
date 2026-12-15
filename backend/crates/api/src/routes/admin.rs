use crate::auth_extract::{
    load_session_context, require_admin, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::problems::{
    normalize_sort, normalize_status_filter, parse_difficulties, parse_slug_list, ListProblemsQuery,
};
use crate::state::AppState;
use crate::storage::service::{cascade_content_delete_tx, sync_content_references_tx};
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hgoj_db::models::{LanguageRow, ProblemRow, ProblemSummaryRow};
use hgoj_db::problems::{
    count_problem_submissions, create_problem_tx, delete_problem_tx, get_problem_by_id,
    get_problem_subtasks, list_problems, save_problem_subtasks, update_problem_tx,
    update_spj_metadata, update_testdata_metadata, CreateProblemInput, ProblemListFilter,
    SubtaskConfigEntry, UpdateProblemInput,
};
use hgoj_db::settings::{list_languages, update_language};
use hgoj_db::submissions::rejudge_by_scope;
use hgoj_db::taxonomy::bank_exists;
use hgoj_domain::{AppError, AssetScope, PaginatedResponse};
use hgoj_sandbox::compile::compile_spj;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use utoipa::ToSchema;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const MAX_ZIP_ENTRIES: usize = 2000;
const MAX_SINGLE_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_TOTAL_UNPACKED_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateProblemRequest {
    pub title: String,
    #[serde(default)]
    pub statement_md: String,
    #[serde(default)]
    pub input_md: String,
    #[serde(default)]
    pub output_md: String,
    #[serde(default)]
    pub sample_input: String,
    #[serde(default)]
    pub sample_output: String,
    pub samples: Option<Vec<hgoj_domain::ProblemSample>>,
    #[serde(default)]
    pub hint_md: String,
    pub source: Option<String>,
    #[serde(default)]
    pub difficulty: i16,
    pub bank_id: Option<i64>,
    #[serde(default)]
    pub tag_ids: Vec<i64>,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    #[serde(default)]
    pub is_special_judge: bool,
    #[serde(default = "default_true")]
    pub is_visible: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProblemRequest {
    pub title: Option<String>,
    pub statement_md: Option<String>,
    pub input_md: Option<String>,
    pub output_md: Option<String>,
    pub sample_input: Option<String>,
    pub sample_output: Option<String>,
    pub samples: Option<Vec<hgoj_domain::ProblemSample>>,
    pub hint_md: Option<String>,
    pub source: Option<Option<String>>,
    pub difficulty: Option<i16>,
    pub bank_id: Option<Option<i64>>,
    pub tag_ids: Option<Vec<i64>>,
    pub time_limit_ms: Option<i32>,
    pub memory_limit_kb: Option<i32>,
    pub is_special_judge: Option<bool>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TestDataFileItem {
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TestDataInfoResponse {
    pub problem_id: i64,
    pub test_case_count: i32,
    pub has_spj_binary: bool,
    pub spj_sha256: Option<String>,
    pub testdata_sha256: Option<String>,
    pub data_updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub paired_cases: Vec<String>,
    pub files: Vec<TestDataFileItem>,
    /// Inferred groups (prefix before the first dot) when no explicit config exists yet.
    pub inferred_subtasks: Vec<SubtaskResponseItem>,
    /// Finished submissions judged before the current testdata version (manual rejudge hint).
    pub stale_submissions: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SubtaskResponseItem {
    pub key: String,
    pub points: i32,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub cases: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SubtaskRequestItem {
    pub key: String,
    pub points: i32,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub cases: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSubtasksRequest {
    pub subtasks: Vec<SubtaskRequestItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubtasksResponse {
    pub subtasks: Vec<SubtaskResponseItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SpjUploadResponse {
    pub compiled: bool,
    pub spj_sha256: Option<String>,
    pub compiler_output: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RejudgeRequest {
    /// "submission" | "problem" | "contest"
    pub scope: String,
    pub id: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RejudgeResponse {
    pub requeued_count: u64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateLanguageRequest {
    pub enabled: Option<bool>,
    pub sort_order: Option<i32>,
}

fn ensure_problem_owner(
    user: &hgoj_db::models::UserRow,
    problem: &ProblemRow,
) -> Result<(), AppError> {
    if user.role.is_admin() || problem.created_by == Some(user.id) {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "problem_not_owner",
            "只能操作自己创建的题目",
        ))
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems",
    tag = "Admin",
    params(ListProblemsQuery),
    responses((status = 200, body = PaginatedResponse<ProblemSummaryRow>))
)]

pub async fn admin_list_problems(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListProblemsQuery>,
) -> ApiResult<Json<PaginatedResponse<ProblemSummaryRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    let filter = ProblemListFilter {
        include_hidden: true,
        query: query.q.as_deref().filter(|s| !s.trim().is_empty()),
        bank_slug: query
            .bank
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
        difficulties: parse_difficulties(query.difficulty.as_deref()),
        tag_slugs: parse_slug_list(query.tags.as_deref()),
        tag_mode_or: query
            .tag_mode
            .as_deref()
            .map(|m| m.eq_ignore_ascii_case("or"))
            .unwrap_or(false),
        status: normalize_status_filter(query.status.as_deref()),
        list_id: query.list_id,
        favorite_only: query.favorite_only.unwrap_or(false),
        created_by: (!user.role.is_admin()).then_some(user.id),
        sort: normalize_sort(query.sort.as_deref()),
        order_desc: query
            .order
            .as_deref()
            .map(|o| o.eq_ignore_ascii_case("desc"))
            .unwrap_or(false),
        viewer_user_id: Some(user.id),
        page,
        page_size,
    };

    let (items, total) = list_problems(&state.pool, &filter).await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems",
    tag = "Admin",
    request_body = CreateProblemRequest,
    responses((status = 201, body = ProblemRow))
)]
pub async fn admin_create_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateProblemRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    validate_problem_limits(&req.title, req.time_limit_ms, req.memory_limit_kb)?;
    if !(0..=1000).contains(&req.difficulty) {
        return Err(AppError::validation("难度值须在 0 到 1000 之间", None).into());
    }
    if let Some(bid) = req.bank_id {
        if !bank_exists(&state.pool, bid).await? {
            return Err(AppError::not_found("指定的题库分区不存在").into());
        }
    }

    let (normalized_samples, normalized_sin, normalized_sout) =
        hgoj_domain::normalize_problem_samples(
            req.samples.clone(),
            &req.sample_input,
            &req.sample_output,
        )?;

    let mut samples_text = String::new();
    for sample in &normalized_samples {
        if !sample.explanation.is_empty() {
            samples_text.push_str(&sample.explanation);
            samples_text.push('\n');
        }
    }
    let fields = [
        ("statement_md", req.statement_md.as_str()),
        ("input_md", req.input_md.as_str()),
        ("output_md", req.output_md.as_str()),
        ("hint_md", req.hint_md.as_str()),
        ("samples", samples_text.as_str()),
    ];

    let mut tx = state.pool.begin().await?;
    let inserted = create_problem_tx(
        &mut tx,
        CreateProblemInput {
            title: req.title.trim(),
            statement_md: &req.statement_md,
            input_md: &req.input_md,
            output_md: &req.output_md,
            sample_input: &normalized_sin,
            sample_output: &normalized_sout,
            samples: Some(&normalized_samples),
            hint_md: &req.hint_md,
            source: req.source.as_deref(),
            difficulty: req.difficulty,
            bank_id: req.bank_id,
            tag_ids: &req.tag_ids,
            time_limit_ms: req.time_limit_ms,
            memory_limit_kb: req.memory_limit_kb,
            is_special_judge: req.is_special_judge,
            is_visible: req.is_visible,
            created_by: Some(user.id),
        },
    )
    .await?;
    sync_content_references_tx(
        &mut tx,
        "problem",
        inserted.id,
        AssetScope::Problem,
        req.is_visible,
        true,
        &fields,
    )
    .await?;
    tx.commit().await?;
    let problem = get_problem_by_id(&state.pool, inserted.id, true)
        .await?
        .ok_or_else(|| AppError::Internal("created problem missing after commit".to_string()))?;

    let mut resp = (StatusCode::CREATED, Json(&problem)).into_response();
    resp.headers_mut().insert(
        header::LOCATION,
        format!("/api/v1/problems/{}", problem.id).parse().unwrap(),
    );
    Ok(resp)
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/problems/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    request_body = UpdateProblemRequest,
    responses((status = 200, body = ProblemRow))
)]
pub async fn admin_update_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateProblemRequest>,
) -> ApiResult<Json<ProblemRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let existing = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &existing)?;

    if let Some(ref title) = req.title {
        if title.trim().is_empty() {
            return Err(AppError::validation("题目标题不能为空", None).into());
        }
    }
    if let Some(t) = req.time_limit_ms {
        if !(100..=300_000).contains(&t) {
            return Err(AppError::validation("时间限制须在 100ms - 300000ms 之间", None).into());
        }
    }
    if let Some(m) = req.memory_limit_kb {
        if !(1024..=1_048_576).contains(&m) {
            return Err(AppError::validation("内存限制须在 1024KB - 1048576KB 之间", None).into());
        }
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

    if let Some(ref samples) = req.samples {
        hgoj_domain::validate_problem_samples(samples)?;
    }

    let existing = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    let next_visible = req.is_visible.unwrap_or(existing.is_visible);
    let next_statement = req
        .statement_md
        .clone()
        .unwrap_or_else(|| existing.statement_md.clone());
    let next_input = req
        .input_md
        .clone()
        .unwrap_or_else(|| existing.input_md.clone());
    let next_output = req
        .output_md
        .clone()
        .unwrap_or_else(|| existing.output_md.clone());
    let next_hint = req
        .hint_md
        .clone()
        .unwrap_or_else(|| existing.hint_md.clone());
    let next_samples = req
        .samples
        .clone()
        .unwrap_or_else(|| existing.samples.clone());
    let mut samples_text = String::new();
    for sample in &next_samples {
        if !sample.explanation.is_empty() {
            samples_text.push_str(&sample.explanation);
            samples_text.push('\n');
        }
    }
    let fields = [
        ("statement_md", next_statement.as_str()),
        ("input_md", next_input.as_str()),
        ("output_md", next_output.as_str()),
        ("hint_md", next_hint.as_str()),
        ("samples", samples_text.as_str()),
    ];

    let source_ref = req.source.as_ref().map(|opt| opt.as_deref());
    let mut tx = state.pool.begin().await?;
    update_problem_tx(
        &mut tx,
        id,
        UpdateProblemInput {
            title: req.title.as_deref().map(str::trim),
            statement_md: req.statement_md.as_deref(),
            input_md: req.input_md.as_deref(),
            output_md: req.output_md.as_deref(),
            sample_input: req.sample_input.as_deref(),
            sample_output: req.sample_output.as_deref(),
            samples: req.samples.as_deref(),
            hint_md: req.hint_md.as_deref(),
            source: source_ref,
            difficulty: req.difficulty,
            bank_id: req.bank_id,
            tag_ids: req.tag_ids.as_deref(),
            time_limit_ms: req.time_limit_ms,
            memory_limit_kb: req.memory_limit_kb,
            is_special_judge: req.is_special_judge,
            is_visible: req.is_visible,
        },
        &existing,
    )
    .await?
    .ok_or_else(|| AppError::not_found("题目不存在"))?;
    sync_content_references_tx(
        &mut tx,
        "problem",
        id,
        AssetScope::Problem,
        next_visible,
        true,
        &fields,
    )
    .await?;
    tx.commit().await?;
    let updated = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/problems/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 204))
)]
pub async fn admin_delete_problem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let existing = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &existing)?;

    let sub_count = count_problem_submissions(&state.pool, id).await?;
    if sub_count > 0 {
        return Err(AppError::conflict(
            "该题目已有提交记录，无法直接删除，请改为隐藏（is_visible=false）",
        )
        .into());
    }

    let mut tx = state.pool.begin().await?;
    cascade_content_delete_tx(&mut tx, "problem", id, user.id).await?;
    let deleted = delete_problem_tx(&mut tx, id).await?;
    tx.commit().await?;
    if !deleted {
        return Err(AppError::not_found("题目不存在").into());
    }

    let dir = state.problems_data_dir.join(id.to_string());
    let _ = std::fs::remove_dir_all(dir);
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/testdata",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = TestDataInfoResponse))
)]
pub async fn admin_get_testdata(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<TestDataInfoResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;

    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;

    let dir = state.problems_data_dir.join(id.to_string());
    let (files, paired_cases, has_spj) = inspect_problem_dir(&dir);

    Ok(Json(TestDataInfoResponse {
        problem_id: id,
        test_case_count: paired_cases.len() as i32,
        has_spj_binary: has_spj,
        spj_sha256: problem.spj_sha256,
        testdata_sha256: problem.testdata_sha256,
        data_updated_at: problem.data_updated_at,
        inferred_subtasks: infer_subtasks(&paired_cases),
        stale_submissions: count_stale_submissions(&state, id).await,
        paired_cases,
        files,
    }))
}

async fn count_stale_submissions(state: &AppState, problem_id: i64) -> i64 {
    sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*) FROM submissions
        WHERE problem_id = $1
          AND status = 'finished'
          AND virtual_round_id IS NULL
          AND judged_at < (SELECT data_updated_at FROM problems WHERE id = $1)
        "#,
    )
    .bind(problem_id)
    .fetch_one(&state.pool)
    .await
    .unwrap_or(0)
}

fn infer_subtasks(cases: &[String]) -> Vec<SubtaskResponseItem> {
    let mut groups: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut all_prefixed = !cases.is_empty();
    for case in cases {
        match case.split_once('.') {
            Some((prefix, _)) if !prefix.is_empty() => {
                groups
                    .entry(prefix.to_string())
                    .or_default()
                    .push(case.clone());
            }
            _ => {
                all_prefixed = false;
                break;
            }
        }
    }
    if !all_prefixed {
        return Vec::new();
    }
    groups
        .into_iter()
        .map(|(key, cases)| SubtaskResponseItem {
            key,
            points: 1,
            depends_on: Vec::new(),
            cases,
        })
        .collect()
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/subtasks",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = SubtasksResponse))
)]
pub async fn admin_get_subtasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<SubtasksResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;

    let entries = get_problem_subtasks(&state.pool, id).await?;
    if entries.is_empty() {
        let dir = state.problems_data_dir.join(id.to_string());
        let (_files, paired_cases, _has_spj) = inspect_problem_dir(&dir);
        return Ok(Json(SubtasksResponse {
            subtasks: infer_subtasks(&paired_cases),
        }));
    }
    Ok(Json(SubtasksResponse {
        subtasks: entries
            .into_iter()
            .map(|e| SubtaskResponseItem {
                key: e.key,
                points: e.points,
                depends_on: e.depends_on,
                cases: e.cases,
            })
            .collect(),
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/problems/{id}/subtasks",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    request_body = UpdateSubtasksRequest,
    responses((status = 200, body = SubtasksResponse))
)]
pub async fn admin_put_subtasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateSubtasksRequest>,
) -> ApiResult<Json<SubtasksResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;

    let dir = state.problems_data_dir.join(id.to_string());
    let (_files, paired_cases, _has_spj) = inspect_problem_dir(&dir);
    let entries: Vec<SubtaskConfigEntry> = req
        .subtasks
        .into_iter()
        .map(|s| SubtaskConfigEntry {
            key: s.key.trim().to_string(),
            points: s.points,
            depends_on: s.depends_on,
            cases: s.cases,
        })
        .collect();
    save_problem_subtasks(&state.pool, id, &entries, &paired_cases).await?;

    Ok(Json(SubtasksResponse {
        subtasks: entries
            .into_iter()
            .map(|e| SubtaskResponseItem {
                key: e.key,
                points: e.points,
                depends_on: e.depends_on,
                cases: e.cases,
            })
            .collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/{id}/testdata",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = TestDataInfoResponse))
)]
pub async fn admin_upload_testdata(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    mut multipart: Multipart,
) -> ApiResult<Json<TestDataInfoResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;

    let mut zip_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request("invalid_testdata_archive", e.to_string()))?
    {
        let fname = field.file_name().unwrap_or("").to_lowercase();
        let field_name = field.name().unwrap_or("");
        if field_name == "file" || fname.ends_with(".zip") {
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::bad_request("invalid_testdata_archive", e.to_string()))?;
            zip_bytes = Some(data.to_vec());
            break;
        }
    }

    let bytes = zip_bytes.ok_or_else(|| {
        AppError::bad_request(
            "invalid_testdata_archive",
            "请上传 .zip 文件（字段名 file）",
        )
    })?;

    let data_root = state.problems_data_dir.clone();
    std::fs::create_dir_all(&data_root).map_err(|e| AppError::Internal(e.to_string()))?;

    let target_dir = data_root.join(id.to_string());
    let staging_dir = data_root.join(format!(
        ".staging_{}_{}",
        id,
        chrono::Utc::now().timestamp_millis()
    ));

    let extract_res = tokio::task::spawn_blocking(
        move || -> Result<(Vec<TestDataFileItem>, Vec<String>, bool), AppError> {
            let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| {
                AppError::bad_request(
                    "invalid_testdata_archive",
                    format!("无效的 ZIP 文件: {}", e),
                )
            })?;

            if archive.len() > MAX_ZIP_ENTRIES {
                return Err(AppError::bad_request(
                    "invalid_testdata_archive",
                    format!("ZIP 条目数不能超过 {}", MAX_ZIP_ENTRIES),
                ));
            }

            std::fs::create_dir_all(&staging_dir).map_err(|e| AppError::Internal(e.to_string()))?;

            let mut total_unpacked: u64 = 0;
            for i in 0..archive.len() {
                let file = archive.by_index(i).map_err(|e| {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    AppError::bad_request("invalid_testdata_archive", e.to_string())
                })?;

                // Reject symlinks (Unix mode 0o120000)
                if let Some(mode) = file.unix_mode() {
                    if (mode & 0o170000) == 0o120000 {
                        let _ = std::fs::remove_dir_all(&staging_dir);
                        return Err(AppError::bad_request(
                            "invalid_testdata_archive",
                            "禁止压缩包内包含符号链接",
                        ));
                    }
                }

                if file.is_dir() {
                    continue;
                }

                let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(AppError::bad_request(
                        "invalid_testdata_archive",
                        "检测到非法路径穿越条目",
                    ));
                };

                // Flatten single top-level directory if present, taking basename for .in/.out
                let Some(file_name) = enclosed.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if file_name.starts_with('.') || enclosed.to_string_lossy().contains("__MACOSX") {
                    continue;
                }

                let ext = PathBuf::from(file_name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if !matches!(ext.as_str(), "in" | "out") {
                    continue;
                }

                let out_path = staging_dir.join(file_name);
                let mut out_file = std::fs::File::create(&out_path)
                    .map_err(|e| AppError::Internal(e.to_string()))?;

                let mut limited = file.take(MAX_SINGLE_FILE_BYTES + 1);
                let copied = std::io::copy(&mut limited, &mut out_file)
                    .map_err(|e| AppError::Internal(e.to_string()))?;
                if copied > MAX_SINGLE_FILE_BYTES {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(AppError::bad_request(
                        "invalid_testdata_archive",
                        "单个测试数据文件超过 32MB 上限",
                    ));
                }
                total_unpacked = total_unpacked.saturating_add(copied);
                if total_unpacked > MAX_TOTAL_UNPACKED_BYTES {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(AppError::bad_request(
                        "invalid_testdata_archive",
                        "解压后总大小超过 256MB 上限",
                    ));
                }
            }

            let (_, paired_cases, _) = inspect_problem_dir(&staging_dir);
            if paired_cases.is_empty() {
                let _ = std::fs::remove_dir_all(&staging_dir);
                return Err(AppError::bad_request(
                    "invalid_testdata_archive",
                    "压缩包内未找到成对的 .in 和 .out 测试文件",
                ));
            }

            // Preserve existing compiled SPJ binary & source if present
            for spj_name in ["spj", "spj.c", "spj.cc", "spj.cpp"] {
                let old_spj = target_dir.join(spj_name);
                if old_spj.is_file() {
                    let _ = std::fs::copy(&old_spj, staging_dir.join(spj_name));
                }
            }

            // Atomic swap: move old dir aside, rename staging into place, remove old backup
            let backup_dir = data_root.join(format!(
                ".backup_{}_{}",
                id,
                chrono::Utc::now().timestamp_millis()
            ));
            if target_dir.exists() {
                std::fs::rename(&target_dir, &backup_dir)
                    .map_err(|e| AppError::Internal(format!("backup rename failed: {}", e)))?;
            }
            if let Err(e) = std::fs::rename(&staging_dir, &target_dir) {
                if backup_dir.exists() {
                    let _ = std::fs::rename(&backup_dir, &target_dir);
                }
                return Err(AppError::Internal(format!("staging swap failed: {}", e)));
            }
            if backup_dir.exists() {
                let _ = std::fs::remove_dir_all(&backup_dir);
            }

            Ok(inspect_problem_dir(&target_dir))
        },
    )
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let (files, paired_cases, has_spj) = extract_res;
    let target_dir_hash = state.problems_data_dir.join(id.to_string());
    let target_dir_for_version = target_dir_hash.clone();
    let dir_sha = tokio::task::spawn_blocking(move || {
        crate::testdata_bundle::compute_problem_dir_sha256(&target_dir_hash)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    crate::testdata_bundle::write_version_sidecar(&target_dir_for_version, dir_sha.as_deref());
    update_testdata_metadata(
        &state.pool,
        id,
        paired_cases.len() as i32,
        dir_sha.as_deref(),
    )
    .await?;

    Ok(Json(TestDataInfoResponse {
        problem_id: id,
        test_case_count: paired_cases.len() as i32,
        has_spj_binary: has_spj,
        spj_sha256: problem.spj_sha256,
        testdata_sha256: dir_sha.clone(),
        data_updated_at: Some(chrono::Utc::now()),
        inferred_subtasks: infer_subtasks(&paired_cases),
        stale_submissions: count_stale_submissions(&state, id).await,
        paired_cases,
        files,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/testdata/download",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, description = "ZIP archive of test data"))
)]
pub async fn admin_download_testdata(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;

    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;

    let dir = state.problems_data_dir.join(id.to_string());
    if !dir.is_dir() {
        return Err(AppError::not_found("该题目暂无测试数据").into());
    }

    let zip_bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, AppError> {
        let mut buf = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();

        for entry in std::fs::read_dir(&dir).map_err(|e| AppError::Internal(e.to_string()))? {
            let entry = entry.map_err(|e| AppError::Internal(e.to_string()))?;
            let ft = entry
                .file_type()
                .map_err(|e| AppError::Internal(e.to_string()))?;
            if ft.is_symlink() || !ft.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let bytes =
                std::fs::read(entry.path()).map_err(|e| AppError::Internal(e.to_string()))?;
            zip.start_file(name, opts)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.write_all(&bytes)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        zip.finish()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(buf.into_inner())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let mut resp = (StatusCode::OK, zip_bytes).into_response();
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"problem_{}_testdata.zip\"", id)
            .parse()
            .unwrap(),
    );
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/{id}/spj",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = SpjUploadResponse))
)]
pub async fn admin_upload_spj(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    mut multipart: Multipart,
) -> ApiResult<Json<SpjUploadResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;

    let mut file_name = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    // Only the first multipart field is the SPJ source archive.
    if let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request("validation_error", e.to_string()))?
    {
        if let Some(name) = field.file_name() {
            file_name = name.to_string();
        }
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::bad_request("validation_error", e.to_string()))?;
        file_bytes = Some(data.to_vec());
    }

    let bytes =
        file_bytes.ok_or_else(|| AppError::validation("请上传 spj.c 或 spj.cc 源码", None))?;
    let ext = PathBuf::from(&file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("cc")
        .to_lowercase();
    if !matches!(ext.as_str(), "c" | "cc" | "cpp") {
        return Err(AppError::validation("SPJ 源码仅支持 .c / .cc / .cpp 文件", None).into());
    }

    let is_testlib = file_name.to_lowercase().starts_with("tpj");
    let spj_type = if is_testlib { "testlib" } else { "hustoj" };
    let dir = state.problems_data_dir.join(id.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Internal(e.to_string()))?;
    let src_path = dir.join(format!(
        "{}.{}",
        if is_testlib { "tpj" } else { "spj" },
        ext
    ));
    let bin_path = dir.join(if is_testlib { "tpj" } else { "spj" });
    std::fs::write(&src_path, &bytes).map_err(|e| AppError::Internal(e.to_string()))?;

    let (outcome, sha256) = tokio::task::spawn_blocking(move || compile_spj(&src_path, &bin_path))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .map_err(|e| AppError::bad_request("validation_error", e.to_string()))?;

    if outcome.success {
        if let Some(ref hash) = sha256 {
            let dir_hash = state.problems_data_dir.join(id.to_string());
            let td_sha = tokio::task::spawn_blocking(move || {
                crate::testdata_bundle::compute_problem_dir_sha256(&dir_hash)
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
            update_spj_metadata(&state.pool, id, spj_type, hash, td_sha.as_deref()).await?;
        }
    }

    Ok(Json(SpjUploadResponse {
        compiled: outcome.success,
        spj_sha256: sha256,
        compiler_output: outcome.output,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/rejudge",
    tag = "Admin",
    request_body = RejudgeRequest,
    responses((status = 200, body = RejudgeResponse))
)]
pub async fn admin_rejudge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RejudgeRequest>,
) -> ApiResult<Json<RejudgeResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if !matches!(req.scope.as_str(), "submission" | "problem" | "contest") {
        return Err(
            AppError::validation("scope 必须为 submission、problem 或 contest", None).into(),
        );
    }

    let count = rejudge_by_scope(&state.pool, &req.scope, req.id).await?;
    if count > 0 {
        if req.scope == "contest" {
            state.redis.invalidate_scoreboard(req.id).await;
        }
        state.redis.invalidate_ranklists().await;
        state
            .redis
            .publish_dispatch(hgoj_domain::DispatchHint {
                job_type: hgoj_domain::JudgeJobType::Submission,
                problem_id: (req.scope == "problem").then_some(req.id),
                testdata_sha256: None,
                language_id: None,
                priority: if req.scope == "submission" { 10 } else { 0 },
            })
            .await;
    }
    Ok(Json(RejudgeResponse {
        requeued_count: count,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/languages",
    tag = "Admin",
    responses((status = 200, body = [LanguageRow]))
)]
pub async fn admin_list_languages(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<LanguageRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _user) = require_admin(&ctx)?;
    let langs = list_languages(&state.pool, false).await?;
    Ok(Json(langs))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/languages/{id}",
    tag = "Admin",
    params(("id" = i16, Path, description = "Language ID")),
    request_body = UpdateLanguageRequest,
    responses((status = 200, body = LanguageRow))
)]
pub async fn admin_update_language(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i16>,
    Json(req): Json<UpdateLanguageRequest>,
) -> ApiResult<Json<LanguageRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let updated = update_language(&state.pool, id, req.enabled, req.sort_order)
        .await?
        .ok_or_else(|| AppError::not_found("语言不存在"))?;

    Ok(Json(updated))
}

fn validate_problem_limits(
    title: &str,
    time_limit_ms: i32,
    memory_limit_kb: i32,
) -> Result<(), AppError> {
    if title.trim().is_empty() {
        return Err(AppError::validation("题目标题不能为空", None));
    }
    if !(100..=300_000).contains(&time_limit_ms) {
        return Err(AppError::validation(
            "时间限制须在 100ms - 300000ms 之间",
            None,
        ));
    }
    if !(1024..=1_048_576).contains(&memory_limit_kb) {
        return Err(AppError::validation(
            "内存限制须在 1024KB - 1048576KB 之间",
            None,
        ));
    }
    Ok(())
}

fn inspect_problem_dir(dir: &std::path::Path) -> (Vec<TestDataFileItem>, Vec<String>, bool) {
    let mut files = Vec::new();
    let mut ins = BTreeSet::new();
    let mut outs = BTreeSet::new();
    let mut has_spj = false;

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() || !ft.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if name == "spj" || name == "tpj" {
                has_spj = true;
            }
            if let Some(stem) = name.strip_suffix(".in") {
                ins.insert(stem.to_string());
            } else if let Some(stem) = name.strip_suffix(".out") {
                outs.insert(stem.to_string());
            }
            files.push(TestDataFileItem {
                name,
                size_bytes: size,
            });
        }
    }

    files.sort_by(|a, b| a.name.cmp(&b.name));
    let paired: Vec<String> = ins.intersection(&outs).cloned().collect();
    (files, paired, has_spj)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TestdataFileContent {
    pub name: String,
    pub content: String,
    pub size_bytes: i64,
    pub too_large: bool,
    pub testdata_sha256: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaveModelSolutionRequest {
    pub language_id: i16,
    pub source: String,
    #[serde(default)]
    pub is_primary: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegenerateRequest {
    pub tag: Option<String>,
}

fn validate_testdata_file_name(name: &str) -> Result<(), AppError> {
    let valid = !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name.contains("..")
        && (name.ends_with(".in") || name.ends_with(".out"));
    if valid {
        Ok(())
    } else {
        Err(AppError::bad_request(
            "invalid_testdata_file",
            "只允许顶层 .in / .out 测试数据文件",
        ))
    }
}

fn if_match_sha(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
}

async fn dir_sha(dir: PathBuf) -> Result<Option<String>, AppError> {
    tokio::task::spawn_blocking(move || crate::testdata_bundle::compute_problem_dir_sha256(&dir))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

async fn write_testdata_file_atomic(
    dir: PathBuf,
    name: String,
    data: Vec<u8>,
) -> Result<(), AppError> {
    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        std::fs::create_dir_all(&dir).map_err(|e| AppError::Internal(e.to_string()))?;
        let target = dir.join(&name);
        if let Ok(meta) = std::fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(AppError::bad_request(
                    "invalid_testdata_file",
                    "目标不是普通文件",
                ));
            }
        }
        let tmp = dir.join(format!(".{}.{}.tmp", name, uuid::Uuid::new_v4().simple()));
        {
            use std::io::Write;
            let mut f =
                std::fs::File::create(&tmp).map_err(|e| AppError::Internal(e.to_string()))?;
            f.write_all(&data)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            f.sync_all()
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        std::fs::rename(&tmp, &target).map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/testdata/files/{name}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("name" = String, Path, description = "File name")),
    responses((status = 200, body = TestdataFileContent))
)]
pub async fn admin_get_testdata_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
) -> ApiResult<Json<TestdataFileContent>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    validate_testdata_file_name(&name)?;

    let dir = state.problems_data_dir.join(id.to_string());
    let path = dir.join(&name);
    let (size, too_large, content) =
        tokio::task::spawn_blocking(move || -> Result<(u64, bool, String), AppError> {
            let meta = std::fs::symlink_metadata(&path)
                .map_err(|_| AppError::not_found("测试数据文件不存在"))?;
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(AppError::bad_request(
                    "invalid_testdata_file",
                    "目标不是普通文件",
                ));
            }
            let size = meta.len();
            let too_large = size > 1024 * 1024;
            let content = if too_large {
                String::new()
            } else {
                String::from_utf8_lossy(
                    &std::fs::read(&path).map_err(|e| AppError::Internal(e.to_string()))?,
                )
                .into_owned()
            };
            Ok((size, too_large, content))
        })
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    let sha = dir_sha(dir).await?;
    Ok(Json(TestdataFileContent {
        name,
        content,
        size_bytes: size as i64,
        too_large,
        testdata_sha256: sha,
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/problems/{id}/testdata/files/{name}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("name" = String, Path, description = "File name")),
    request_body(content = String, content_type = "text/plain"),
    responses((status = 200, body = TestDataInfoResponse))
)]
pub async fn admin_put_testdata_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
    body: axum::body::Bytes,
) -> ApiResult<Json<TestDataInfoResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    validate_testdata_file_name(&name)?;
    if body.len() > MAX_SINGLE_FILE_BYTES as usize {
        return Err(AppError::bad_request("testdata_too_large", "单文件不能超过 32 MiB").into());
    }
    let expected = if_match_sha(&headers)
        .ok_or_else(|| AppError::bad_request("if_match_required", "缺少 If-Match 目录哈希"))?;

    let mut tx = state.pool.begin().await?;
    sqlx::query("SELECT 1 FROM problems WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    let dir = state.problems_data_dir.join(id.to_string());
    let before = dir_sha(dir.clone()).await?;
    let hash_matches = match before.as_deref() {
        Some(cur) => cur == expected.as_str(),
        None => expected == "empty" || expected == "*",
    };
    if !hash_matches {
        return Err(AppError::conflict("测试数据已被其他操作修改，请刷新后重试").into());
    }
    // Total size guard.
    let existing_total: u64 = std::fs::read_dir(&dir)
        .map(|it| {
            it.flatten()
                .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
                .map(|e| e.metadata().map(|m| m.len()).unwrap_or(0))
                .sum()
        })
        .unwrap_or(0);
    let replaced = std::fs::metadata(dir.join(&name))
        .map(|m| m.len())
        .unwrap_or(0);
    if existing_total
        .saturating_sub(replaced)
        .saturating_add(body.len() as u64)
        > MAX_TOTAL_UNPACKED_BYTES
    {
        return Err(
            AppError::bad_request("testdata_too_large", "题目测资总量不能超过 256 MiB").into(),
        );
    }

    write_testdata_file_atomic(dir.clone(), name.clone(), body.to_vec()).await?;
    let (files, paired_cases, has_spj) = inspect_problem_dir(&dir);
    let sha = dir_sha(dir.clone()).await?;
    if let Some(ref value) = sha {
        crate::testdata_bundle::write_version_sidecar(&dir, Some(value));
    }
    sqlx::query(
        "UPDATE problems SET test_case_count = $2, testdata_sha256 = $3, data_updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(paired_cases.len() as i32)
    .bind(sha.as_deref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(TestDataInfoResponse {
        problem_id: id,
        test_case_count: paired_cases.len() as i32,
        has_spj_binary: has_spj,
        spj_sha256: problem.spj_sha256,
        testdata_sha256: sha,
        data_updated_at: Some(chrono::Utc::now()),
        inferred_subtasks: infer_subtasks(&paired_cases),
        stale_submissions: count_stale_submissions(&state, id).await,
        paired_cases,
        files,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/problems/{id}/testdata/files/{name}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("name" = String, Path, description = "File name")),
    responses((status = 200, body = TestDataInfoResponse))
)]
pub async fn admin_delete_testdata_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
) -> ApiResult<Json<TestDataInfoResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    validate_testdata_file_name(&name)?;
    let expected = if_match_sha(&headers)
        .ok_or_else(|| AppError::bad_request("if_match_required", "缺少 If-Match 目录哈希"))?;

    let mut tx = state.pool.begin().await?;
    sqlx::query("SELECT 1 FROM problems WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let dir = state.problems_data_dir.join(id.to_string());
    let before = dir_sha(dir.clone()).await?;
    let hash_matches = match before.as_deref() {
        Some(cur) => cur == expected.as_str(),
        None => expected == "empty" || expected == "*",
    };
    if !hash_matches {
        return Err(AppError::conflict("测试数据已被其他操作修改，请刷新后重试").into());
    }
    let target = dir.join(&name);
    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        let meta = std::fs::symlink_metadata(&target)
            .map_err(|_| AppError::not_found("测试数据文件不存在"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(AppError::bad_request(
                "invalid_testdata_file",
                "目标不是普通文件",
            ));
        }
        std::fs::remove_file(&target).map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    let dir_for_inspect = dir.clone();
    let (files, paired_cases, has_spj) =
        tokio::task::spawn_blocking(move || inspect_problem_dir(&dir_for_inspect))
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
    let sha = dir_sha(dir.clone()).await?;
    let dir_for_sidecar = dir.clone();
    let sha_for_sidecar = sha.clone();
    let _ = tokio::task::spawn_blocking(move || {
        crate::testdata_bundle::write_version_sidecar(&dir_for_sidecar, sha_for_sidecar.as_deref());
    })
    .await;
    sqlx::query(
        "UPDATE problems SET test_case_count = $2, testdata_sha256 = $3, data_updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(paired_cases.len() as i32)
    .bind(sha.as_deref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(TestDataInfoResponse {
        problem_id: id,
        test_case_count: paired_cases.len() as i32,
        has_spj_binary: has_spj,
        spj_sha256: problem.spj_sha256,
        testdata_sha256: sha,
        data_updated_at: Some(chrono::Utc::now()),
        inferred_subtasks: infer_subtasks(&paired_cases),
        stale_submissions: count_stale_submissions(&state, id).await,
        paired_cases,
        files,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/model-solutions",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = Vec<hgoj_db::model_solutions::ModelSolutionRow>))
)]
pub async fn admin_list_model_solutions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<hgoj_db::model_solutions::ModelSolutionRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    Ok(Json(
        hgoj_db::model_solutions::list_model_solutions(&state.pool, id).await?,
    ))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/problems/{id}/model-solutions/{tag}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("tag" = String, Path, description = "Solution tag")),
    request_body = SaveModelSolutionRequest,
    responses((status = 200, body = hgoj_db::model_solutions::ModelSolutionRow))
)]
pub async fn admin_put_model_solution(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, tag)): Path<(i64, String)>,
    Json(req): Json<SaveModelSolutionRequest>,
) -> ApiResult<Json<hgoj_db::model_solutions::ModelSolutionRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    let tag = tag.trim();
    if tag.is_empty()
        || tag.len() > 32
        || !tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(
            AppError::validation("标程标签须为 1-32 位字母/数字/下划线/连字符", None).into(),
        );
    }
    if req.source.trim().is_empty() || req.source.len() > 512 * 1024 {
        return Err(AppError::validation("标程源码不能为空且不能超过 512 KB", None).into());
    }
    let languages = list_languages(&state.pool, false).await?;
    let lang = languages
        .iter()
        .find(|l| l.id == req.language_id)
        .filter(|l| l.enabled)
        .ok_or_else(|| AppError::bad_request("language_disabled", "请选择已启用的语言"))?;
    let sha = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(req.source.as_bytes());
        hex::encode(hasher.finalize())
    };
    hgoj_db::model_solutions::upsert_model_solution(
        &state.pool,
        id,
        tag,
        lang.id,
        &req.source,
        &sha,
        req.is_primary,
        user.id,
    )
    .await?;
    let row = hgoj_db::model_solutions::get_model_solution(&state.pool, id, tag)
        .await?
        .ok_or_else(|| AppError::Internal("标程保存后读取失败".into()))?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/problems/{id}/model-solutions/{tag}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("tag" = String, Path, description = "Solution tag")),
    responses((status = 204))
)]
pub async fn admin_delete_model_solution(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, tag)): Path<(i64, String)>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    if !hgoj_db::model_solutions::delete_model_solution(&state.pool, id, tag.trim()).await? {
        return Err(AppError::not_found("标程不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/{id}/testdata/files/{name}/regenerate",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("name" = String, Path, description = "Input file name")),
    request_body = RegenerateRequest,
    responses((status = 201, body = hgoj_db::model_solutions::RegenJobRow))
)]
pub async fn admin_regenerate_testdata(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
    Json(req): Json<RegenerateRequest>,
) -> ApiResult<(StatusCode, Json<hgoj_db::model_solutions::RegenJobRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    validate_testdata_file_name(&name)?;
    if !name.ends_with(".in") {
        return Err(
            AppError::bad_request("invalid_testdata_file", "只能基于 .in 输入生成输出").into(),
        );
    }
    let dir = state.problems_data_dir.join(id.to_string());
    let meta = std::fs::symlink_metadata(dir.join(&name))
        .map_err(|_| AppError::not_found("输入文件不存在"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(AppError::bad_request("invalid_testdata_file", "输入不是普通文件").into());
    }

    let solutions = hgoj_db::model_solutions::list_model_solutions(&state.pool, id).await?;
    let solution = match req.tag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(tag) => solutions.iter().find(|s| s.tag == tag).cloned(),
        None => solutions.iter().find(|s| s.is_primary).cloned(),
    }
    .ok_or_else(|| {
        AppError::bad_request(
            "model_solution_missing",
            "请先保存标程并标记主标程，或在请求中指定 tag",
        )
    })?;
    let job_id = hgoj_db::model_solutions::create_regen_job(
        &state.pool,
        id,
        &name,
        solution.language_id,
        &solution.source,
        &solution.source_sha256,
        problem.testdata_sha256.as_deref(),
        user.id,
    )
    .await?;
    state
        .redis
        .publish_dispatch(hgoj_domain::DispatchHint {
            job_type: hgoj_domain::JudgeJobType::TestdataRegen,
            problem_id: Some(id),
            testdata_sha256: problem.testdata_sha256.clone(),
            language_id: Some(solution.language_id),
            priority: 5,
        })
        .await;
    let job = hgoj_db::model_solutions::get_regen_job(&state.pool, job_id)
        .await?
        .ok_or_else(|| AppError::Internal("造数据任务创建后读取失败".into()))?;
    Ok((StatusCode::CREATED, Json(job)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/regen-jobs",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = Vec<hgoj_db::model_solutions::RegenJobRow>))
)]
pub async fn admin_list_regen_jobs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<hgoj_db::model_solutions::RegenJobRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_teacher_or_admin(&ctx)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    Ok(Json(
        hgoj_db::model_solutions::list_regen_jobs(&state.pool, id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/{id}/regen-jobs/{job_id}/apply",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID"), ("job_id" = i64, Path, description = "Regen job ID")),
    responses((status = 200, body = TestDataInfoResponse))
)]
pub async fn admin_apply_regen_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, job_id)): Path<(i64, i64)>,
) -> ApiResult<Json<TestDataInfoResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;
    ensure_problem_owner(user, &problem)?;
    let job = hgoj_db::model_solutions::get_regen_job(&state.pool, job_id)
        .await?
        .filter(|j| j.problem_id == id)
        .ok_or_else(|| AppError::not_found("造数据任务不存在"))?;
    if job.status != "finished" {
        return Err(AppError::conflict("造数据任务尚未成功完成").into());
    }
    let output = job
        .output
        .as_deref()
        .ok_or_else(|| AppError::conflict("造数据任务没有输出"))?;
    validate_testdata_file_name(&job.input_name)?;
    let out_name = job
        .input_name
        .strip_suffix(".in")
        .map(|stem| format!("{stem}.out"))
        .ok_or_else(|| AppError::bad_request("invalid_testdata_file", "输入文件名非法"))?;

    let mut tx = state.pool.begin().await?;
    sqlx::query("SELECT 1 FROM problems WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let dir = state.problems_data_dir.join(id.to_string());
    let before = dir_sha(dir.clone()).await?;
    if let (Some(expected), Some(current)) = (job.testdata_sha256.as_deref(), before.as_deref()) {
        if expected != current {
            return Err(AppError::conflict("测资已变化，请重新生成后再应用").into());
        }
    }
    write_testdata_file_atomic(dir.clone(), out_name, output.as_bytes().to_vec()).await?;
    let (files, paired_cases, has_spj) = inspect_problem_dir(&dir);
    let sha = dir_sha(dir.clone()).await?;
    if let Some(ref value) = sha {
        crate::testdata_bundle::write_version_sidecar(&dir, Some(value));
    }
    sqlx::query(
        "UPDATE problems SET test_case_count = $2, testdata_sha256 = $3, data_updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(paired_cases.len() as i32)
    .bind(sha.as_deref())
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE testdata_regen_jobs SET status = 'applied' WHERE id = $1")
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(TestDataInfoResponse {
        problem_id: id,
        test_case_count: paired_cases.len() as i32,
        has_spj_binary: has_spj,
        spj_sha256: problem.spj_sha256,
        testdata_sha256: sha,
        data_updated_at: Some(chrono::Utc::now()),
        inferred_subtasks: infer_subtasks(&paired_cases),
        stale_submissions: count_stale_submissions(&state, id).await,
        paired_cases,
        files,
    }))
}
