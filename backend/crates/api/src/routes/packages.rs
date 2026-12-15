//! v3.19.0 complete problem packages (manifest.json + problem.xml + assets + testdata) and
//! one-shot direct transfer tickets that bypass the Cloudflare Worker body limit.

use crate::audit::{actor_from_user, request_context};
use crate::auth_extract::{
    load_session_context, require_admin, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::routes::fps::{build_fps_xml, parse_fps_xml};
use crate::state::AppState;
use crate::storage::service::{self, CreateAssetInput};
use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use hgoj_db::assets;
use hgoj_db::notifications::CreateNotificationInput;
use hgoj_db::problems::{
    create_problem_tx, get_problem_by_id, update_testdata_metadata, CreateProblemInput,
};
use hgoj_domain::{
    extract_asset_public_ids, sanitize_filename, AppError, AssetKind, AssetReviewStatus,
    AssetScope, AuditActor, AuditCategory, AuditEvent, AuditOutcome, AuditSeverity, AuditTarget,
    ProblemSample, PACKAGE_MAX_BYTES,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::path::Path as FsPath;
use utoipa::ToSchema;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const TICKET_TTL_SECS: u64 = 600;
const MAX_PACKAGE_ENTRIES: usize = 5000;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ManifestAsset {
    pub old_public_id: Uuid,
    pub file: String,
    pub kind: AssetKind,
    pub mime: String,
    pub original_name: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub sha256: String,
    pub size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PackageManifest {
    pub version: String,
    pub title: String,
    pub assets: Vec<ManifestAsset>,
    pub testdata: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PackageImportResponse {
    pub problem_id: i64,
    pub title: String,
    pub imported_assets: usize,
    pub imported_testdata: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PackageTicket {
    pub ticket: String,
    pub url: String,
    pub expires_at: DateTime<Utc>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn direct_base() -> String {
    std::env::var("PACKAGE_DIRECT_BASE_URL")
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_string()
}

fn ticket_key(ticket: &str) -> String {
    format!("hgoj:package_ticket:{}", sha256_hex(ticket.as_bytes()))
}

#[derive(Debug, Serialize, Deserialize)]
struct TicketPayload {
    user_id: i64,
    purpose: String,
    problem_id: Option<i64>,
    max_bytes: i64,
}

async fn issue_ticket(
    state: &AppState,
    user_id: i64,
    purpose: &str,
    problem_id: Option<i64>,
    max_bytes: i64,
    path: &str,
) -> Result<PackageTicket, AppError> {
    if !state.redis.is_redis_enabled() {
        return Err(AppError::BadGateway {
            code: "package_ticket_unavailable",
            message: "Redis 未启用，无法签发一次性直传票据".to_string(),
        });
    }
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let ticket = hex::encode(bytes);
    let payload = TicketPayload {
        user_id,
        purpose: purpose.to_string(),
        problem_id,
        max_bytes,
    };
    let encoded = serde_json::to_string(&payload)
        .map_err(|e| AppError::Internal(format!("serialize ticket: {e}")))?;
    let stored = state
        .redis
        .set_kv_ex(&ticket_key(&ticket), &encoded, TICKET_TTL_SECS)
        .await;
    if stored.is_none() {
        return Err(AppError::BadGateway {
            code: "package_ticket_unavailable",
            message: "票据存储失败".to_string(),
        });
    }
    Ok(PackageTicket {
        ticket: ticket.clone(),
        url: format!("{}{}", direct_base(), path.replace("{ticket}", &ticket)),
        expires_at: Utc::now() + Duration::seconds(TICKET_TTL_SECS as i64),
    })
}

async fn consume_ticket(
    state: &AppState,
    ticket: &str,
    expected_purpose: &str,
) -> Result<TicketPayload, AppError> {
    let Some(Some(raw)) = state.redis.get_del_kv(&ticket_key(ticket)).await else {
        return Err(AppError::Forbidden {
            code: "package_ticket_invalid",
            message: "票据无效、已过期或已被使用".to_string(),
        });
    };
    let payload: TicketPayload = serde_json::from_str(&raw).map_err(|_| AppError::Forbidden {
        code: "package_ticket_invalid",
        message: "票据无效".to_string(),
    })?;
    if payload.purpose != expected_purpose {
        return Err(AppError::Forbidden {
            code: "package_ticket_invalid",
            message: "票据用途不匹配".to_string(),
        });
    }
    Ok(payload)
}

fn collect_files(
    root: &FsPath,
    prefix: &str,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), AppError> {
    if !root.is_dir() {
        return Ok(());
    }
    let entries = std::fs::read_dir(root).map_err(|e| AppError::Internal(e.to_string()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            collect_files(&path, &format!("{prefix}{name}/"), out)?;
        } else if path.is_file() {
            let bytes = std::fs::read(&path).map_err(|e| AppError::Internal(e.to_string()))?;
            out.push((format!("{prefix}{name}"), bytes));
        }
    }
    Ok(())
}

async fn load_problem_for_export(
    state: &AppState,
    problem_id: i64,
) -> Result<hgoj_db::models::ProblemRow, AppError> {
    get_problem_by_id(&state.pool, problem_id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))
}

async fn build_package_bytes(
    state: &AppState,
    problem_id: i64,
) -> Result<(Vec<u8>, String), AppError> {
    let problem = load_problem_for_export(state, problem_id).await?;
    let referenced = assets::assets_for_target(&state.pool, "problem", problem_id).await?;
    let dir = state.problems_data_dir.join(problem_id.to_string());
    let dir_for_read = dir.clone();
    let testdata = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        collect_files(&dir_for_read, "", &mut out)?;
        Ok::<_, AppError>(out)
    })
    .await
    .map_err(|e| AppError::Internal(format!("collect testdata task failed: {e}")))??;

    let mut manifest = PackageManifest {
        version: "1".to_string(),
        title: problem.title.clone(),
        assets: Vec::new(),
        testdata: testdata.iter().map(|(name, _)| name.clone()).collect(),
    };
    let mut asset_files: Vec<(ManifestAsset, Vec<u8>)> = Vec::new();

    for asset in referenced {
        if asset.deleted_at.is_some() {
            return Err(AppError::Conflict {
                code: "asset_not_found",
                message: format!("题目引用的资源 {} 已删除", asset.public_id),
            });
        }
        let bytes = state
            .storage
            .get(asset.storage_backend, &asset.object_key)
            .await
            .map_err(service::map_storage_error)?;
        let file = format!(
            "assets/{}/{}",
            asset.public_id,
            sanitize_filename(&asset.original_name)
        );
        manifest.assets.push(ManifestAsset {
            old_public_id: asset.public_id,
            file: file.clone(),
            kind: asset.kind,
            mime: asset.mime.clone(),
            original_name: asset.original_name.clone(),
            width: asset.width,
            height: asset.height,
            sha256: asset.sha256.clone(),
            size: asset.size_bytes,
        });
        asset_files.push((
            ManifestAsset {
                old_public_id: asset.public_id,
                file,
                kind: asset.kind,
                mime: asset.mime,
                original_name: asset.original_name,
                width: asset.width,
                height: asset.height,
                sha256: asset.sha256,
                size: asset.size_bytes,
            },
            bytes.to_vec(),
        ));
    }

    let problem_title = problem.title.clone();
    let bytes = tokio::task::spawn_blocking(move || {
        let xml = build_fps_xml(&problem, &dir);
        let manifest_json = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| AppError::Internal(format!("serialize manifest: {e}")))?;

        let mut cursor = Cursor::new(Vec::<u8>::new());
        {
            let mut zip = ZipWriter::new(&mut cursor);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("manifest.json", options)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.write_all(&manifest_json)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.start_file("problem.xml", options)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.write_all(xml.as_bytes())
                .map_err(|e| AppError::Internal(e.to_string()))?;

            for (asset, bytes) in &asset_files {
                zip.start_file(asset.file.clone(), options)
                    .map_err(|e| AppError::Internal(e.to_string()))?;
                zip.write_all(bytes)
                    .map_err(|e| AppError::Internal(e.to_string()))?;
            }
            for (name, bytes) in &testdata {
                zip.start_file(format!("testdata/{name}"), options)
                    .map_err(|e| AppError::Internal(e.to_string()))?;
                zip.write_all(bytes)
                    .map_err(|e| AppError::Internal(e.to_string()))?;
            }
            zip.finish()
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }

        let bytes = cursor.into_inner();
        if bytes.len() > PACKAGE_MAX_BYTES {
            return Err(AppError::BadRequest {
                code: "package_too_large",
                message: "题目包超过 256MB".to_string(),
                details: None,
            });
        }
        Ok::<_, AppError>(bytes)
    })
    .await
    .map_err(|e| AppError::Internal(format!("build package task failed: {e}")))??;
    Ok((bytes, problem_title))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/export/package",
    tag = "Admin Packages",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, description = "Problem package ZIP"))
)]
pub async fn admin_export_package(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    require_admin(&ctx)?;
    let (bytes, title) = build_package_bytes(&state, id).await?;
    let filename = sanitize_filename(&format!("{title}-package.zip"));
    let mut response = (StatusCode::OK, bytes).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!(
            "attachment; filename=\"problem-{id}.zip\"; filename*=UTF-8''{}",
            rfc5987(&filename)
        )
        .parse()
        .unwrap(),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    Ok(response)
}

fn rfc5987(name: &str) -> String {
    let mut out = String::new();
    for byte in name.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '_' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/import/package/ticket",
    tag = "Admin Packages",
    responses((status = 200, body = PackageTicket))
)]
pub async fn admin_import_package_ticket(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<PackageTicket>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let max = state.storage.config().package_max_bytes.max(0);
    let ticket = issue_ticket(
        &state,
        admin.id,
        "import",
        None,
        max,
        "/api/v1/package/import",
    )
    .await?;
    Ok(Json(ticket))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/{id}/export/package/ticket",
    tag = "Admin Packages",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, body = PackageTicket))
)]
pub async fn admin_export_package_ticket(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<PackageTicket>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    if get_problem_by_id(&state.pool, id, true).await?.is_none() {
        return Err(AppError::not_found("题目不存在").into());
    }
    let ticket = issue_ticket(
        &state,
        admin.id,
        "export",
        Some(id),
        state.storage.config().package_max_bytes,
        "/api/v1/package/export/{ticket}",
    )
    .await?;
    Ok(Json(ticket))
}

fn read_bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

struct ParsedPackage {
    entries: HashMap<String, Vec<u8>>,
    manifest: PackageManifest,
    xml: String,
}

fn parse_package(raw: &[u8], max_bytes: i64) -> Result<ParsedPackage, AppError> {
    let limit = if max_bytes > 0 {
        max_bytes.min(PACKAGE_MAX_BYTES as i64)
    } else {
        PACKAGE_MAX_BYTES as i64
    };
    if raw.len() as i64 > limit {
        return Err(AppError::BadRequest {
            code: "package_too_large",
            message: "题目包超过允许大小".to_string(),
            details: None,
        });
    }
    let mut entries =
        crate::routes::import_zip::read_zip_entries(raw, limit as u64, MAX_PACKAGE_ENTRIES)?;

    let manifest_bytes = entries
        .remove("manifest.json")
        .ok_or_else(|| AppError::bad_request("invalid_package", "缺少 manifest.json"))?;
    let manifest: PackageManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| AppError::bad_request("invalid_package", format!("manifest 无效：{e}")))?;
    let xml = entries
        .remove("problem.xml")
        .ok_or_else(|| AppError::bad_request("invalid_package", "缺少 problem.xml"))?;
    let xml = String::from_utf8(xml)
        .map_err(|_| AppError::bad_request("invalid_package", "problem.xml 不是 UTF-8"))?;
    Ok(ParsedPackage {
        entries,
        manifest,
        xml,
    })
}

fn rewrite_asset_urls(text: &str, mapping: &HashMap<Uuid, Uuid>) -> String {
    let mut out = text.to_string();
    for old in extract_asset_public_ids(text) {
        if let Some(new) = mapping.get(&old) {
            out = out.replace(
                &format!("/api/v1/assets/{old}"),
                &format!("/api/v1/assets/{new}"),
            );
        }
    }
    out
}

async fn import_package(
    state: &AppState,
    admin_id: i64,
    parsed: ParsedPackage,
) -> Result<PackageImportResponse, AppError> {
    if parsed.manifest.version != "1" {
        return Err(AppError::bad_request(
            "invalid_package",
            "不支持的题目包版本",
        ));
    }
    let items = parse_fps_xml(&parsed.xml);
    let item = items
        .into_iter()
        .next()
        .ok_or_else(|| AppError::bad_request("invalid_package", "problem.xml 没有题目"))?;

    let required: i64 = parsed.manifest.assets.iter().map(|a| a.size.max(0)).sum();
    let config = state.storage.config();
    let usage = assets::usage_summary(&state.pool, config.max_total_bytes).await?;
    if config.max_total_bytes > 0 && usage.total_bytes + required > config.max_total_bytes {
        return Err(AppError::BadRequest {
            code: "storage_quota_exceeded",
            message: "存储配额不足，无法导入题目包".to_string(),
            details: None,
        });
    }

    let mut mapping: HashMap<Uuid, Uuid> = HashMap::new();
    let mut created: Vec<hgoj_db::assets::AssetRow> = Vec::new();
    let staging = state
        .problems_data_dir
        .join(format!(".pkg_staging_{}", Uuid::new_v4().simple()));
    let testdata_files: Vec<(String, Vec<u8>)> = parsed
        .entries
        .iter()
        .filter_map(|(name, bytes)| {
            name.strip_prefix("testdata/")
                .map(|rel| (rel.to_string(), bytes.clone()))
        })
        .collect();
    let testdata_count = testdata_files.len();

    let result: Result<i64, AppError> = async {
        for asset in &parsed.manifest.assets {
            let bytes = parsed.entries.get(&asset.file).ok_or_else(|| {
                AppError::bad_request("invalid_package", format!("缺少资源文件 {}", asset.file))
            })?;
            if sha256_hex(bytes) != asset.sha256 {
                return Err(AppError::bad_request(
                    "invalid_package",
                    format!("资源校验失败 {}", asset.old_public_id),
                ));
            }
            let created_asset = service::store_processed_asset(
                state,
                CreateAssetInput {
                    original_name: sanitize_filename(&asset.original_name),
                    scope: AssetScope::Unbound,
                    scope_id: None,
                    review_status: AssetReviewStatus::Approved,
                    uploaded_by: admin_id,
                    avatar: false,
                },
                crate::storage::process::process_upload(bytes.clone(), false)
                    .await
                    .map_err(service::map_process_error)?,
            )
            .await?;
            mapping.insert(asset.old_public_id, created_asset.public_id);
            created.push(created_asset);
        }

        let statement = rewrite_asset_urls(&item.description, &mapping);
        let input = rewrite_asset_urls(&item.input, &mapping);
        let output = rewrite_asset_urls(&item.output, &mapping);
        let hint = rewrite_asset_urls(&item.hint, &mapping);
        let samples: Vec<ProblemSample> = item
            .samples
            .iter()
            .map(|sample| ProblemSample {
                input: sample.input.clone(),
                output: sample.output.clone(),
                explanation: rewrite_asset_urls(&sample.explanation, &mapping),
            })
            .collect();
        let mut samples_text = String::new();
        for sample in &samples {
            if !sample.explanation.is_empty() {
                samples_text.push_str(&sample.explanation);
                samples_text.push('\n');
            }
        }
        let fields = [
            ("statement_md", statement.as_str()),
            ("input_md", input.as_str()),
            ("output_md", output.as_str()),
            ("hint_md", hint.as_str()),
            ("samples", samples_text.as_str()),
        ];

        if !testdata_files.is_empty() {
            let staging_write = staging.clone();
            let files_write = testdata_files.clone();
            tokio::task::spawn_blocking(move || {
                std::fs::create_dir_all(&staging_write)
                    .map_err(|e| AppError::Internal(e.to_string()))?;
                for (rel, bytes) in &files_write {
                    let target = staging_write.join(rel);
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|e| AppError::Internal(e.to_string()))?;
                    }
                    std::fs::write(&target, bytes)
                        .map_err(|e| AppError::Internal(e.to_string()))?;
                }
                Ok::<_, AppError>(())
            })
            .await
            .map_err(|e| AppError::Internal(format!("stage testdata task failed: {e}")))??;
        }

        let mut tx = state.pool.begin().await?;
        let acquired = create_problem_tx(
            &mut tx,
            CreateProblemInput {
                title: &item.title,
                statement_md: &statement,
                input_md: &input,
                output_md: &output,
                sample_input: item.sample_input.as_str(),
                sample_output: item.sample_output.as_str(),
                samples: Some(&samples),
                hint_md: &hint,
                source: Some(item.source.as_str()).filter(|s| !s.is_empty()),
                difficulty: 0,
                bank_id: None,
                tag_ids: &[],
                time_limit_ms: item.time_limit_ms,
                memory_limit_kb: item.memory_limit_kb,
                is_special_judge: false,
                is_visible: true,
                created_by: Some(admin_id),
            },
        )
        .await?;
        service::sync_content_references_tx(
            &mut tx,
            "problem",
            acquired.id,
            AssetScope::Problem,
            true,
            true,
            &fields,
        )
        .await?;
        if !testdata_files.is_empty() {
            let final_dir = state.problems_data_dir.join(acquired.id.to_string());
            let staging_move = staging.clone();
            let final_move = final_dir.clone();
            tokio::task::spawn_blocking(move || {
                let _ = std::fs::remove_dir_all(&final_move);
                std::fs::rename(&staging_move, &final_move)
                    .map_err(|e| AppError::Internal(format!("move testdata dir: {e}")))
            })
            .await
            .map_err(|e| AppError::Internal(format!("move testdata task failed: {e}")))??;
        }
        tx.commit().await?;
        Ok(acquired.id)
    }
    .await;

    let problem_id = match result {
        Ok(id) => id,
        Err(error) => {
            for asset in &created {
                let _ = service::purge_asset(state, asset).await;
            }
            let _ = std::fs::remove_dir_all(&staging);
            return Err(error);
        }
    };

    if !testdata_files.is_empty() {
        let final_dir = state.problems_data_dir.join(problem_id.to_string());
        let (sha, pairs) = tokio::task::spawn_blocking(move || {
            let sha = crate::testdata_bundle::compute_problem_dir_sha256(&final_dir)
                .ok()
                .flatten();
            let pairs = if final_dir.is_dir() {
                std::fs::read_dir(&final_dir)
                    .map(|entries| {
                        entries
                            .flatten()
                            .filter(|e| e.file_name().to_string_lossy().ends_with(".in"))
                            .count() as i32
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            (sha, pairs)
        })
        .await
        .map_err(|e| AppError::Internal(format!("hash testdata task failed: {e}")))?;
        let _ = update_testdata_metadata(&state.pool, problem_id, pairs, sha.as_deref()).await;
    }

    // Compile a packaged checker only after the problem exists; failure never enables SPJ.
    if let Some(code) = item.spj_code.clone() {
        let is_c = item
            .spj_lang
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case("c"))
            .unwrap_or(false);
        let final_dir = state.problems_data_dir.join(problem_id.to_string());
        std::fs::create_dir_all(&final_dir).map_err(|e| AppError::Internal(e.to_string()))?;
        let src = final_dir.join(if is_c { "spj.c" } else { "spj.cc" });
        let bin = final_dir.join("spj");
        std::fs::write(
            final_dir.join("testlib.h"),
            crate::testdata_bundle::TESTLIB_H,
        )
        .map_err(|e| AppError::Internal(e.to_string()))?;
        std::fs::write(&src, code.as_bytes()).map_err(|e| AppError::Internal(e.to_string()))?;
        if let Ok(Ok((outcome, Some(sha)))) =
            tokio::task::spawn_blocking(move || hgoj_sandbox::compile::compile_spj(&src, &bin))
                .await
        {
            if outcome.success {
                let dir = final_dir.clone();
                let td_sha = tokio::task::spawn_blocking(move || {
                    crate::testdata_bundle::compute_problem_dir_sha256(&dir)
                })
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten();
                let _ = hgoj_db::problems::update_spj_metadata(
                    &state.pool,
                    problem_id,
                    "hustoj",
                    &sha,
                    td_sha.as_deref(),
                )
                .await;
                let _ = sqlx::query("UPDATE problems SET is_special_judge = true WHERE id = $1")
                    .bind(problem_id)
                    .execute(&state.pool)
                    .await;
            }
        }
    }

    crate::routes::notifications::notify_best_effort(
        &state.pool,
        CreateNotificationInput {
            user_id: admin_id,
            kind: hgoj_domain::notification_kind::CONTENT_MODERATED,
            i18n_key: "notifications.events.packageImported",
            payload: serde_json::json!({ "problem_id": problem_id }),
            actor_id: None,
            actor_nickname: "",
            actor_avatar_url: None,
            link_path: Some(&format!("/problems/{problem_id}")),
            dedupe_key: None,
        },
    )
    .await;

    Ok(PackageImportResponse {
        problem_id,
        title: item.title,
        imported_assets: created.len(),
        imported_testdata: testdata_count,
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/import/package",
    tag = "Admin Packages",
    request_body(content = String, content_type = "multipart/form-data", description = "package ZIP"),
    responses((status = 201, body = PackageImportResponse))
)]
pub async fn admin_import_package(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<PackageImportResponse>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let raw = read_package_multipart(&mut multipart).await?;
    let max_bytes = state.storage.config().package_max_bytes;
    let parsed = tokio::task::spawn_blocking(move || parse_package(&raw, max_bytes))
        .await
        .map_err(|e| AppError::Internal(format!("parse package task failed: {e}")))??;
    let response = import_package(&state, admin.id, parsed).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

#[allow(clippy::too_many_arguments)]
async fn record_direct_package_event(
    state: &AppState,
    headers: &HeaderMap,
    user_id: i64,
    action: &'static str,
    operation: &'static str,
    method: &'static str,
    route: &'static str,
    status_code: u16,
    problem_id: i64,
) {
    let actor = match hgoj_db::users::find_by_id(&state.pool, user_id).await {
        Ok(Some(user)) => actor_from_user(&user),
        _ => AuditActor::user(user_id, format!("user:{user_id}"), "admin"),
    };
    let event = AuditEvent::new(
        AuditCategory::Admin,
        action,
        operation,
        AuditOutcome::Success,
        AuditSeverity::Info,
    )
    .with_actor(actor)
    .with_target(AuditTarget::new("problem", problem_id.to_string()))
    // Never pass the raw path containing the ticket plaintext; use the route template.
    .with_request(request_context(
        headers,
        method,
        route,
        route,
        status_code,
        None,
    ));
    state.audit.record(event).await;
}

async fn read_package_multipart(multipart: &mut Multipart) -> Result<Vec<u8>, AppError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?
    {
        if field.name() == Some("file") {
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?;
            return Ok(data.to_vec());
        }
        let _ = field.bytes().await;
    }
    Err(AppError::bad_request(
        "invalid_package",
        "请上传 ZIP（字段名 file）",
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/package/import",
    tag = "Packages",
    request_body(content = String, content_type = "multipart/form-data", description = "package ZIP with Bearer ticket"),
    responses((status = 201, body = PackageImportResponse))
)]
pub async fn direct_import_package(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<PackageImportResponse>)> {
    let ticket = read_bearer(&headers).ok_or_else(|| AppError::Forbidden {
        code: "package_ticket_invalid",
        message: "缺少直传票据".to_string(),
    })?;
    let payload = consume_ticket(&state, &ticket, "import").await?;
    let raw = read_package_multipart(&mut multipart).await?;
    if payload.max_bytes > 0 && raw.len() as i64 > payload.max_bytes {
        return Err(AppError::bad_request("package_too_large", "题目包超过票据上限").into());
    }
    let max_bytes = payload.max_bytes;
    let parsed = tokio::task::spawn_blocking(move || parse_package(&raw, max_bytes))
        .await
        .map_err(|e| AppError::Internal(format!("parse package task failed: {e}")))??;
    let response = import_package(&state, payload.user_id, parsed).await?;
    record_direct_package_event(
        &state,
        &headers,
        payload.user_id,
        "problem_package_direct_import",
        "import",
        "POST",
        "/api/v1/package/import",
        StatusCode::CREATED.as_u16(),
        response.problem_id,
    )
    .await;
    Ok((StatusCode::CREATED, Json(response)))
}

#[utoipa::path(
    get,
    path = "/api/v1/package/export/{ticket}",
    tag = "Packages",
    params(("ticket" = String, Path, description = "One-shot export ticket")),
    responses((status = 200, description = "Problem package ZIP"))
)]
pub async fn direct_export_package(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ticket): Path<String>,
) -> ApiResult<Response> {
    let payload = consume_ticket(&state, &ticket, "export").await?;
    let problem_id = payload.problem_id.ok_or_else(|| AppError::Forbidden {
        code: "package_ticket_invalid",
        message: "票据缺少题目".to_string(),
    })?;
    let (bytes, title) = build_package_bytes(&state, problem_id).await?;
    let filename = sanitize_filename(&format!("{title}-package.zip"));
    let mut response = (StatusCode::OK, bytes).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!(
            "attachment; filename=\"problem-{problem_id}.zip\"; filename*=UTF-8''{}",
            rfc5987(&filename)
        )
        .parse()
        .unwrap(),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    response
        .headers_mut()
        .insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    record_direct_package_event(
        &state,
        &headers,
        payload.user_id,
        "problem_package_direct_export",
        "export",
        "GET",
        "/api/v1/package/export/{ticket}",
        StatusCode::OK.as_u16(),
        problem_id,
    )
    .await;
    Ok(response)
}
