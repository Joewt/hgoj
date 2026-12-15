use crate::auth_extract::{
    client_ip, load_session_context, require_user, require_verified_email, verify_csrf,
};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use futures_util::stream::{self, Stream};
use hgoj_db::models::SubmissionDetailRow;
use hgoj_db::problems::{get_problem_by_id, get_problem_by_id_for_viewer};
use hgoj_db::settings::{get_language_by_id, get_site_settings};
use hgoj_db::submissions::{
    create_submission as db_create_submission, get_submission_detail, get_submission_source,
    list_submissions as db_list_submissions, CreateSubmissionInput, ListSubmissionsFilter,
};
use hgoj_domain::{
    AppError, ContestRuleConfig, ContestVisibilityState, JudgeCaseDetail, JudgeResult,
    PaginatedResponse, SubmissionEvent, SubmissionStatus,
};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};

const MAX_SOURCE_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSubmissionRequest {
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub language_id: i16,
    pub source: String,
    #[serde(default)]
    pub virtual_round_id: Option<i64>,
    #[serde(default)]
    pub homework_id: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreateSubmissionResponse {
    pub id: i64,
    pub status: SubmissionStatus,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubmissionSummary {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub problem_id: i64,
    pub problem_title: String,
    pub contest_id: Option<i64>,
    pub language_id: i16,
    pub language_code: String,
    pub language_name: String,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub pass_rate: Option<f64>,
    pub score: Option<f64>,
    pub score_max: Option<i32>,
    pub code_length: i32,
    #[serde(default)]
    pub is_masked: bool,
    pub queued_at: DateTime<Utc>,
    pub judged_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubmissionDetail {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub problem_id: i64,
    pub problem_title: String,
    pub contest_id: Option<i64>,
    pub language_id: i16,
    pub language_code: String,
    pub language_name: String,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub pass_rate: Option<f64>,
    pub score: Option<f64>,
    pub score_max: Option<i32>,
    pub subtask_scores: Vec<hgoj_domain::SubtaskResult>,
    pub code_length: i32,
    pub can_view_source: bool,
    #[serde(default)]
    pub is_masked: bool,
    pub judge_detail: Vec<JudgeCaseDetail>,
    pub compile_output: Option<String>,
    pub runtime_output: Option<String>,
    pub error_message: Option<String>,
    pub queued_at: DateTime<Utc>,
    pub judge_started_at: Option<DateTime<Utc>>,
    pub judged_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubmissionSourceResponse {
    pub submission_id: i64,
    pub language_id: i16,
    pub language_code: String,
    pub source: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListSubmissionsQuery {
    /// Optional keyword: exact submission ID (with optional '#') or username/nickname/problem title match.
    pub q: Option<String>,
    pub user_id: Option<i64>,
    /// Optional username or nickname: case-insensitive substring match.
    pub username: Option<String>,
    pub problem_id: Option<i64>,
    pub contest_id: Option<i64>,
    pub language_id: Option<i16>,
    pub status: Option<SubmissionStatus>,
    pub result: Option<JudgeResult>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

fn can_manage_submission_contest(
    row: &SubmissionDetailRow,
    viewer: Option<&hgoj_db::models::UserRow>,
) -> bool {
    let Some(u) = viewer else {
        return false;
    };
    if u.role.is_admin() {
        return true;
    }
    u.role == hgoj_domain::UserRole::Teacher && row.contest_created_by == Some(u.id)
}

fn can_view_privileged_details(
    row: &SubmissionDetailRow,
    viewer: Option<&hgoj_db::models::UserRow>,
) -> bool {
    let Some(u) = viewer else {
        return false;
    };
    if u.role.is_admin() || row.user_id == u.id {
        return true;
    }
    if u.role == hgoj_domain::UserRole::Teacher && row.contest_created_by == Some(u.id) {
        return true;
    }
    false
}

/// Evaluate whether a contest submission's judge result/metrics must be masked due to
/// active scoreboard freeze (non-owner) or traditional OI hidden feedback (all non-managers).
pub fn submission_row_is_masked(
    row: &SubmissionDetailRow,
    viewer: Option<&hgoj_db::models::UserRow>,
    now: DateTime<Utc>,
) -> bool {
    if row.contest_id.is_none() {
        return false;
    }
    let viewer_is_manager = can_manage_submission_contest(row, viewer);
    let viewer_is_owner = viewer.map(|u| u.id == row.user_id).unwrap_or(false);
    let (Some(scoring_rule), Some(start_at), Some(end_at)) = (
        row.contest_scoring_rule,
        row.contest_start_at,
        row.contest_end_at,
    ) else {
        return false;
    };
    let raw_cfg = row
        .contest_rule_config
        .as_ref()
        .map(|j| &j.0)
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    let cfg = ContestRuleConfig::from_json_with_defaults(scoring_rule, &raw_cfg);
    let vis = ContestVisibilityState::evaluate(
        scoring_rule,
        &cfg,
        start_at,
        end_at,
        row.contest_freeze_minutes.unwrap_or(0),
        row.contest_unfrozen_at,
        now,
    );
    vis.should_mask_submission(viewer_is_manager, viewer_is_owner, row.queued_at)
}

pub fn to_submission_summary(
    r: SubmissionDetailRow,
    viewer: Option<&hgoj_db::models::UserRow>,
    now: DateTime<Utc>,
) -> SubmissionSummary {
    let masked = submission_row_is_masked(&r, viewer, now);
    SubmissionSummary {
        id: r.id,
        user_id: r.user_id,
        username: r.username,
        nickname: r.nickname,
        problem_id: r.problem_id,
        problem_title: r.problem_title,
        contest_id: r.contest_id,
        language_id: r.language_id,
        language_code: r.language_code,
        language_name: r.language_name,
        status: r.status,
        result: if masked { None } else { r.result },
        time_ms: if masked { None } else { r.time_ms },
        memory_kb: if masked { None } else { r.memory_kb },
        pass_rate: if masked { None } else { r.pass_rate },
        score: if masked { None } else { r.score },
        score_max: if masked { None } else { r.score_max },
        code_length: r.code_length,
        is_masked: masked,
        queued_at: r.queued_at,
        judged_at: r.judged_at,
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/submissions",
    tag = "Submissions",
    request_body = CreateSubmissionRequest,
    responses((status = 201, body = CreateSubmissionResponse))
)]
pub async fn create_submission(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateSubmissionRequest>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;

    // Practice (non-contest, non-homework) submissions require verified email when enabled;
    // contest and homework submissions are exempted to support intranet contests and class batch accounts.
    if req.contest_id.is_none() && req.homework_id.is_none() {
        let site = get_site_settings(&state.pool).await?;
        require_verified_email(user, &site)?;
    }

    state
        .rate_limiter
        .check(&format!("submit:{}", user.id), 10, Duration::from_secs(60))
        .await?;

    if req.source.trim().is_empty() {
        return Err(AppError::validation("代码不能为空", None).into());
    }
    if req.source.len() > MAX_SOURCE_BYTES {
        return Err(AppError::validation("代码长度不能超过 64KB", None).into());
    }

    if let Some(hid) = req.homework_id {
        if req.contest_id.is_some() || req.virtual_round_id.is_some() {
            return Err(AppError::bad_request(
                "homework_contest_conflict",
                "作业提交不能同时属于比赛",
            )
            .into());
        }
        let homework = hgoj_db::classes::get_homework(&state.pool, hid)
            .await?
            .ok_or_else(|| AppError::not_found("作业不存在"))?;
        let (is_archived,): (bool,) =
            sqlx::query_as("SELECT is_archived FROM class_groups WHERE id = $1")
                .bind(homework.class_id)
                .fetch_one(&state.pool)
                .await?;
        if is_archived {
            return Err(AppError::forbidden("homework_closed", "班级已归档，无法提交作业").into());
        }
        if !hgoj_db::classes::class_member(&state.pool, homework.class_id, user.id).await? {
            return Err(AppError::forbidden("not_class_member", "你不是该班级成员").into());
        }
        let in_homework: (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM homework_problems WHERE homework_id = $1 AND problem_id = $2)",
        )
        .bind(hid)
        .bind(req.problem_id)
        .fetch_one(&state.pool)
        .await?;
        if !in_homework.0 {
            return Err(AppError::not_found("该题目不属于本次作业").into());
        }
        let now = Utc::now();
        if now < homework.start_at {
            return Err(AppError::forbidden("homework_not_started", "作业尚未开始").into());
        }
        let extension = hgoj_db::classes::get_extension(&state.pool, hid, user.id).await?;
        let effective_due = extension
            .map(|e| e.extended_due_at)
            .unwrap_or(homework.due_at);
        if now > effective_due && !homework.allow_late {
            return Err(AppError::forbidden("homework_closed", "作业已截止").into());
        }
        let problem =
            get_problem_by_id_for_viewer(&state.pool, req.problem_id, false, Some(user.id))
                .await?
                .ok_or_else(|| AppError::not_found("题目不存在"))?;
        let lang = get_language_by_id(&state.pool, req.language_id)
            .await?
            .ok_or_else(|| AppError::bad_request("language_disabled", "不支持的编程语言"))?;
        if !lang.enabled {
            return Err(AppError::bad_request("language_disabled", "该语言当前未启用").into());
        }
        let ip = client_ip(&headers);
        let priority: i16 = 20;
        let sub_id = db_create_submission(
            &state.pool,
            CreateSubmissionInput {
                user_id: user.id,
                problem_id: problem.id,
                contest_id: None,
                language_id: lang.id,
                source: &req.source,
                ip: Some(&ip),
                priority,
                virtual_round_id: None,
                homework_id: Some(hid),
            },
        )
        .await?;
        state
            .redis
            .publish_dispatch(hgoj_domain::DispatchHint {
                job_type: hgoj_domain::JudgeJobType::Submission,
                problem_id: Some(problem.id),
                testdata_sha256: problem.testdata_sha256.clone(),
                language_id: Some(lang.id),
                priority,
            })
            .await;
        let mut resp = (
            StatusCode::CREATED,
            Json(CreateSubmissionResponse {
                id: sub_id,
                status: SubmissionStatus::Queued,
            }),
        )
            .into_response();
        resp.headers_mut().insert(
            header::LOCATION,
            format!("/api/v1/submissions/{sub_id}").parse().unwrap(),
        );
        return Ok(resp);
    }

    if let Some(rid) = req.virtual_round_id {
        let Some(cid) = req.contest_id else {
            return Err(AppError::bad_request(
                "virtual_round_requires_contest",
                "虚拟提交必须携带比赛 ID",
            )
            .into());
        };
        let contest = hgoj_db::contests::get_contest_by_id(
            &state.pool,
            cid,
            user.role.is_admin(),
            Some(user.id),
        )
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;
        if !crate::routes::contests::user_has_contest_access(&contest, Some(user), Some(session)) {
            return Err(
                AppError::forbidden("contest_password_required", "该比赛需要密码验证").into(),
            );
        }
        if let Some(ref allowed) = contest.allowed_language_ids {
            if !allowed.is_empty() && !allowed.contains(&req.language_id) {
                return Err(AppError::bad_request(
                    "language_disabled",
                    "本场比赛不允许使用该编程语言",
                )
                .into());
            }
        }
        let round = hgoj_db::virtual_contests::get_virtual_round(&state.pool, rid, Some(user.id))
            .await?
            .filter(|r| r.contest_id == cid)
            .ok_or_else(|| AppError::not_found("虚拟赛场次不存在"))?;
        if !round.is_member {
            return Err(AppError::forbidden("virtual_not_member", "请先加入该虚拟赛场次").into());
        }
        let now = Utc::now();
        if now < round.start_at || now > round.end_at {
            return Err(AppError::forbidden("virtual_ended", "该虚拟赛场次已结束").into());
        }
        let in_contest =
            hgoj_db::contests::is_problem_in_contest(&state.pool, cid, req.problem_id).await?;
        if !in_contest {
            return Err(AppError::not_found("该题目不属于本场比赛").into());
        }
        let problem = get_problem_by_id(&state.pool, req.problem_id, true)
            .await?
            .ok_or_else(|| AppError::not_found("题目不存在"))?;
        let lang = get_language_by_id(&state.pool, req.language_id)
            .await?
            .ok_or_else(|| AppError::bad_request("language_disabled", "不支持的编程语言"))?;
        if !lang.enabled {
            return Err(AppError::bad_request("language_disabled", "该语言当前未启用").into());
        }
        let ip = client_ip(&headers);
        let sub_id = db_create_submission(
            &state.pool,
            CreateSubmissionInput {
                user_id: user.id,
                problem_id: problem.id,
                contest_id: Some(cid),
                language_id: lang.id,
                source: &req.source,
                ip: Some(&ip),
                priority: 25,
                virtual_round_id: Some(rid),
                homework_id: None,
            },
        )
        .await?;
        state
            .redis
            .publish_dispatch(hgoj_domain::DispatchHint {
                job_type: hgoj_domain::JudgeJobType::Submission,
                problem_id: Some(problem.id),
                testdata_sha256: problem.testdata_sha256.clone(),
                language_id: Some(lang.id),
                priority: 25,
            })
            .await;
        let mut resp = (
            StatusCode::CREATED,
            Json(CreateSubmissionResponse {
                id: sub_id,
                status: SubmissionStatus::Queued,
            }),
        )
            .into_response();
        resp.headers_mut().insert(
            header::LOCATION,
            format!("/api/v1/submissions/{sub_id}").parse().unwrap(),
        );
        return Ok(resp);
    }

    if let Some(cid) = req.contest_id {
        if hgoj_db::virtual_contests::active_virtual_round_for_user(&state.pool, cid, user.id)
            .await?
            .is_some()
        {
            return Err(AppError::bad_request(
                "virtual_round_required",
                "你有进行中的虚拟赛场次，请从虚拟赛入口提交",
            )
            .into());
        }
    }

    let problem = if let Some(cid) = req.contest_id {
        let contest = hgoj_db::contests::get_contest_by_id(
            &state.pool,
            cid,
            user.role.is_admin(),
            Some(user.id),
        )
        .await?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

        if !crate::routes::contests::user_has_contest_access(&contest, Some(user), Some(session)) {
            return Err(
                AppError::forbidden("contest_password_required", "该比赛需要密码验证").into(),
            );
        }

        if let Some(ref allowed) = contest.allowed_language_ids {
            if !allowed.is_empty() && !allowed.contains(&req.language_id) {
                return Err(AppError::bad_request(
                    "language_disabled",
                    "本场比赛不允许使用该编程语言",
                )
                .into());
            }
        }

        let now = Utc::now();
        let can_bypass_time = hgoj_db::contests::can_manage_contest(&contest, user);
        if !can_bypass_time {
            if now < contest.start_at {
                return Err(AppError::forbidden("contest_not_started", "比赛尚未开始").into());
            }
            if now > contest.end_at {
                return Err(AppError::forbidden("contest_ended", "比赛已结束").into());
            }
        }
        let in_contest =
            hgoj_db::contests::is_problem_in_contest(&state.pool, cid, req.problem_id).await?;
        if !in_contest {
            return Err(AppError::not_found("该题目不属于本场比赛").into());
        }
        // Hidden problems are intentionally submittable while inside an active contest
        get_problem_by_id(&state.pool, req.problem_id, true)
            .await?
            .ok_or_else(|| AppError::not_found("题目不存在"))?
    } else {
        get_problem_by_id(&state.pool, req.problem_id, user.role.is_admin())
            .await?
            .ok_or_else(|| AppError::not_found("题目不存在或未开放"))?
    };

    let lang = get_language_by_id(&state.pool, req.language_id)
        .await?
        .ok_or_else(|| AppError::bad_request("language_disabled", "不支持的编程语言"))?;
    if !lang.enabled {
        return Err(AppError::bad_request("language_disabled", "该语言当前未启用").into());
    }

    let ip = client_ip(&headers);
    let priority: i16 = if req.contest_id.is_some() { 30 } else { 20 };
    let sub_id = db_create_submission(
        &state.pool,
        CreateSubmissionInput {
            user_id: user.id,
            problem_id: problem.id,
            contest_id: req.contest_id,
            language_id: lang.id,
            source: &req.source,
            ip: Some(&ip),
            priority,
            virtual_round_id: None,
            homework_id: None,
        },
    )
    .await?;

    state
        .redis
        .publish_dispatch(hgoj_domain::DispatchHint {
            job_type: hgoj_domain::JudgeJobType::Submission,
            problem_id: Some(problem.id),
            testdata_sha256: problem.testdata_sha256.clone(),
            language_id: Some(lang.id),
            priority,
        })
        .await;

    let mut resp = (
        StatusCode::CREATED,
        Json(CreateSubmissionResponse {
            id: sub_id,
            status: SubmissionStatus::Queued,
        }),
    )
        .into_response();
    resp.headers_mut().insert(
        header::LOCATION,
        format!("/api/v1/submissions/{}", sub_id).parse().unwrap(),
    );
    Ok(resp)
}

#[utoipa::path(
    get,
    path = "/api/v1/submissions",
    tag = "Submissions",
    params(ListSubmissionsQuery),
    responses((status = 200, body = PaginatedResponse<SubmissionSummary>))
)]
pub async fn list_submissions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListSubmissionsQuery>,
) -> ApiResult<Json<PaginatedResponse<SubmissionSummary>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);

    // During an active virtual round, hide other users' submissions for that contest/problem
    // on the public Status endpoint as well (FR-3.4).
    let mut effective_user_id = query.user_id;
    let mut effective_username = query.username.as_deref().filter(|s| !s.trim().is_empty());
    if !is_admin {
        if let Some(viewer) = ctx.user.as_ref() {
            let mut in_virtual = false;
            if let Some(cid) = query.contest_id {
                in_virtual |= hgoj_db::virtual_contests::active_virtual_round_for_user(
                    &state.pool,
                    cid,
                    viewer.id,
                )
                .await?
                .is_some();
            }
            if !in_virtual {
                if let Some(pid) = query.problem_id {
                    in_virtual |= hgoj_db::virtual_contests::user_active_virtual_round_for_problem(
                        &state.pool,
                        viewer.id,
                        pid,
                    )
                    .await?;
                }
            }
            if in_virtual {
                if let Some(req_uid) = effective_user_id {
                    if req_uid != viewer.id {
                        return Ok(Json(PaginatedResponse {
                            items: Vec::new(),
                            total: 0,
                            page,
                            page_size,
                        }));
                    }
                }
                if let Some(req_uname) = effective_username {
                    if !req_uname.eq_ignore_ascii_case(&viewer.username) {
                        return Ok(Json(PaginatedResponse {
                            items: Vec::new(),
                            total: 0,
                            page,
                            page_size,
                        }));
                    }
                }
                effective_user_id = Some(viewer.id);
                effective_username = None;
            }
        }
    }

    let (rows, total) = db_list_submissions(
        &state.pool,
        ListSubmissionsFilter {
            include_hidden_problems: is_admin,
            viewer_user_id: ctx.user.as_ref().map(|u| u.id),
            user_id: effective_user_id,
            username: effective_username,
            problem_id: query.problem_id,
            contest_id: query.contest_id,
            language_id: query.language_id,
            status: query.status,
            result: query.result,
            query: query.q.as_deref().filter(|s| !s.trim().is_empty()),
            virtual_round_id: None,
            page,
            page_size,
        },
    )
    .await?;

    let now = Utc::now();
    let viewer = ctx.user.as_ref();
    let items = rows
        .into_iter()
        .map(|r| to_submission_summary(r, viewer, now))
        .collect();

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/submissions/{id}",
    tag = "Submissions",
    params(("id" = i64, Path, description = "Submission ID")),
    responses((status = 200, body = SubmissionDetail))
)]
pub async fn get_submission(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<SubmissionDetail>> {
    let ctx = load_session_context(&state, &headers).await?;
    let row = get_submission_detail(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("提交记录不存在"))?;

    let privileged = can_view_privileged_details(&row, ctx.user.as_ref());
    if !row.problem_is_visible && !privileged {
        return Err(AppError::not_found("提交记录不存在").into());
    }
    let masked = submission_row_is_masked(&row, ctx.user.as_ref(), Utc::now());
    let show_judge_details = privileged && !masked;

    Ok(Json(SubmissionDetail {
        id: row.id,
        user_id: row.user_id,
        username: row.username,
        nickname: row.nickname,
        problem_id: row.problem_id,
        problem_title: row.problem_title,
        contest_id: row.contest_id,
        language_id: row.language_id,
        language_code: row.language_code,
        language_name: row.language_name,
        status: row.status,
        result: if masked { None } else { row.result },
        time_ms: if masked { None } else { row.time_ms },
        memory_kb: if masked { None } else { row.memory_kb },
        pass_rate: if masked { None } else { row.pass_rate },
        score: if masked { None } else { row.score },
        score_max: if masked { None } else { row.score_max },
        subtask_scores: if show_judge_details {
            row.subtask_scores.map(|v| v.0).unwrap_or_default()
        } else {
            vec![]
        },
        code_length: row.code_length,
        can_view_source: privileged,
        is_masked: masked,
        judge_detail: if show_judge_details {
            row.judge_detail.0
        } else {
            vec![]
        },
        compile_output: if show_judge_details {
            row.compile_output
        } else {
            None
        },
        runtime_output: if show_judge_details {
            row.runtime_output
        } else {
            None
        },
        error_message: if show_judge_details {
            row.error_message
        } else {
            None
        },
        queued_at: row.queued_at,
        judge_started_at: row.judge_started_at,
        judged_at: row.judged_at,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/submissions/{id}/source",
    tag = "Submissions",
    params(("id" = i64, Path, description = "Submission ID")),
    responses((status = 200, body = SubmissionSourceResponse))
)]
pub async fn get_source(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<SubmissionSourceResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, user) = require_user(&ctx, false)?;
    let row = get_submission_detail(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("提交记录不存在"))?;

    if !can_view_privileged_details(&row, Some(user)) {
        return Err(AppError::forbidden("forbidden", "无权查看该提交源码").into());
    }

    let source = get_submission_source(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("源码不存在"))?;

    Ok(Json(SubmissionSourceResponse {
        submission_id: row.id,
        language_id: row.language_id,
        language_code: row.language_code,
        source,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/submissions/{id}/events",
    tag = "Submissions",
    params(("id" = i64, Path, description = "Submission ID")),
    responses((status = 200, description = "Server-Sent Events stream of submission judge progress"))
)]
pub async fn submission_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let row = get_submission_detail(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("提交记录不存在"))?;

    let privileged = can_view_privileged_details(&row, ctx.user.as_ref());
    if !row.problem_is_visible && !privileged {
        return Err(AppError::not_found("提交记录不存在").into());
    }
    let masked = submission_row_is_masked(&row, ctx.user.as_ref(), Utc::now());
    let show_judge_details = privileged && !masked;

    // Subscribe BEFORE checking current DB state so we never miss an update race.
    let rx = state.redis.submission_tx.subscribe();
    let pool = state.pool.clone();

    let initial_event = SubmissionEvent {
        id: row.id,
        status: row.status,
        result: if masked { None } else { row.result },
        time_ms: if masked { None } else { row.time_ms },
        memory_kb: if masked { None } else { row.memory_kb },
        pass_rate: if masked { None } else { row.pass_rate },
        score: if masked { None } else { row.score },
        score_max: if masked { None } else { row.score_max },
        subtask_scores: if show_judge_details {
            row.subtask_scores.map(|v| v.0).unwrap_or_default()
        } else {
            vec![]
        },
        judge_detail: if show_judge_details {
            row.judge_detail.0
        } else {
            vec![]
        },
        compile_output: if show_judge_details {
            row.compile_output
        } else {
            None
        },
        runtime_output: if show_judge_details {
            row.runtime_output
        } else {
            None
        },
        error_message: if show_judge_details {
            row.error_message
        } else {
            None
        },
        stage: None,
        completed_cases: None,
        total_cases: None,
    };

    let s = stream::unfold(
        (rx, Some(initial_event), false),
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
                        Ok(Ok(mut ev)) => {
                            if ev.id != id {
                                continue;
                            }
                            if masked {
                                ev.result = None;
                                ev.time_ms = None;
                                ev.memory_kb = None;
                                ev.pass_rate = None;
                                ev.score = None;
                                ev.score_max = None;
                                ev.completed_cases = None;
                                ev.total_cases = None;
                            }
                            if !show_judge_details {
                                ev.subtask_scores.clear();
                                ev.judge_detail.clear();
                                ev.compile_output = None;
                                ev.runtime_output = None;
                                ev.error_message = None;
                            }
                            let is_term = ev.status.is_terminal();
                            let ev_name = if is_term {
                                "finished"
                            } else if ev.stage.is_some() {
                                "progress"
                            } else {
                                "status"
                            };
                            let data = serde_json::to_string(&ev).unwrap_or_default();
                            return Some((
                                Ok(Event::default().event(ev_name).data(data)),
                                (rx, None, is_term),
                            ));
                        }
                        Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => {
                            if let Ok(Some(fresh)) = get_submission_detail(&pool, id).await {
                                let is_term = fresh.status.is_terminal();
                                let ev = SubmissionEvent {
                                    id: fresh.id,
                                    status: fresh.status,
                                    result: if masked { None } else { fresh.result },
                                    time_ms: if masked { None } else { fresh.time_ms },
                                    memory_kb: if masked { None } else { fresh.memory_kb },
                                    pass_rate: if masked { None } else { fresh.pass_rate },
                                    score: if masked { None } else { fresh.score },
                                    score_max: if masked { None } else { fresh.score_max },
                                    subtask_scores: if show_judge_details {
                                        fresh.subtask_scores.map(|v| v.0).unwrap_or_default()
                                    } else {
                                        vec![]
                                    },
                                    judge_detail: if show_judge_details {
                                        fresh.judge_detail.0
                                    } else {
                                        vec![]
                                    },
                                    compile_output: if show_judge_details {
                                        fresh.compile_output
                                    } else {
                                        None
                                    },
                                    runtime_output: if show_judge_details {
                                        fresh.runtime_output
                                    } else {
                                        None
                                    },
                                    error_message: if show_judge_details {
                                        fresh.error_message
                                    } else {
                                        None
                                    },
                                    stage: None,
                                    completed_cases: None,
                                    total_cases: None,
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
                            // Heartbeat + fallback DB check
                            if let Ok(Some(fresh)) = get_submission_detail(&pool, id).await {
                                if fresh.status.is_terminal() {
                                    let ev = SubmissionEvent {
                                        id: fresh.id,
                                        status: fresh.status,
                                        result: if masked { None } else { fresh.result },
                                        time_ms: if masked { None } else { fresh.time_ms },
                                        memory_kb: if masked { None } else { fresh.memory_kb },
                                        pass_rate: if masked { None } else { fresh.pass_rate },
                                        score: if masked { None } else { fresh.score },
                                        score_max: if masked { None } else { fresh.score_max },
                                        subtask_scores: if show_judge_details {
                                            fresh.subtask_scores.map(|v| v.0).unwrap_or_default()
                                        } else {
                                            vec![]
                                        },
                                        judge_detail: if show_judge_details {
                                            fresh.judge_detail.0
                                        } else {
                                            vec![]
                                        },
                                        compile_output: if show_judge_details {
                                            fresh.compile_output
                                        } else {
                                            None
                                        },
                                        runtime_output: if show_judge_details {
                                            fresh.runtime_output
                                        } else {
                                            None
                                        },
                                        error_message: if show_judge_details {
                                            fresh.error_message
                                        } else {
                                            None
                                        },
                                        stage: None,
                                        completed_cases: None,
                                        total_cases: None,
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
