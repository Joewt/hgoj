use crate::auth_extract::{
    load_session_context, require_admin, require_teacher_or_admin, require_user,
    require_verified_email, verify_csrf,
};
use crate::error::ApiResult;
use crate::mail::{extract_email_domain, EmailPurpose};
use crate::routes::auth::{enrich_site_settings, load_site_settings, UserInfo};
use crate::routes::contests::PageQuery;
use crate::routes::submissions::{to_submission_summary, SubmissionSummary};
use crate::security::hash_password;
use crate::state::AppState;
use crate::storage::service::{cascade_content_delete_tx, sync_content_references_tx};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, Utc};
use hgoj_db::announcements::{
    create_announcement_tx, delete_announcement_tx, get_announcement_by_id, list_announcements,
    update_announcement_tx, AnnouncementRow,
};
use hgoj_db::comments::{get_comment_config, list_enabled_sensitive_word_rules};
use hgoj_db::contests::{get_home_contest_spotlight, HomeContestSpotlight};
use hgoj_db::discussions::{list_public_comment_feed, CommentFeedItem};
use hgoj_db::models::ProblemStatsResponse;
use hgoj_db::models::SiteSettings;
use hgoj_db::passkeys::count_user_passkeys;
use hgoj_db::problem_lists::{
    count_user_created_lists, list_admin_problem_lists_by_owner, list_problem_lists,
    ProblemListSummaryRow,
};
use hgoj_db::problems::get_user_problem_stats;
use hgoj_db::profile::{get_user_activity_days, get_user_language_stats, UserLanguageStat};
use hgoj_db::sessions::delete_all_user_sessions;
use hgoj_db::settings::{
    get_site_settings, get_stats_overview, get_submission_trend, update_site_settings,
    DailySubmissionStat, StatsOverview,
};
use hgoj_db::submissions::{list_submissions as db_list_submissions, ListSubmissionsFilter};
use hgoj_db::users::{
    count_admins, exists_by_email_excluding_user, find_by_id, get_admin_user_list_row,
    get_user_submission_stats, list_admin_users, update_password, update_user_admin,
    update_user_profile, AdminUserListFilter, AdminUserListRow,
};
use hgoj_domain::{
    activity_streaks, growth_level_for, screen_profile_text, AppError, AssetScope, AvatarProvider,
    CaptchaProvider, CommentFeedScope, CommentFeedSort, GrowthLevelInfo, PaginatedResponse,
    ProfileTextScreen, ThemeId, UserRole, BIO_MAX_CHARS,
};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
pub struct TrendQuery {
    pub days: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicUserProfile {
    pub id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub rating: i32,
    pub max_rating: i32,
    pub rated_contest_count: i32,
    pub global_solved_rank: Option<i32>,
    pub global_rating_rank: Option<i32>,
    pub lifetime_points: i32,
    pub growth_level: GrowthLevelInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points_balance: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub total_submissions: i64,
    pub accepted_submissions: i64,
    pub solved_problem_ids: Vec<i64>,
    /// Gravatar-compatible avatar URL (`d=404`); `null` when the site avatar provider is `none`.
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    /// Solved / attempted / total visible problems grouped by difficulty (v3.9.0 home page ring).
    pub problem_stats: ProblemStatsResponse,
    /// Top languages by accepted submissions (max 5).
    pub language_stats: Vec<UserLanguageStat>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProfileRequest {
    pub nickname: String,
    pub school: Option<String>,
    /// Personal bio (<= 160 chars). Omit to keep unchanged; empty string clears it.
    #[serde(default)]
    pub bio: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct UserActivityQuery {
    /// Calendar year (e.g. 2026). Omit for the trailing 365 days ending today.
    pub year: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserActivityResponse {
    /// Inclusive local start date of the range.
    pub range_start: NaiveDate,
    /// Inclusive local end date of the range.
    pub range_end: NaiveDate,
    /// Non-zero days only, ascending.
    pub days: Vec<UserActivityDayItem>,
    pub total_submissions: i64,
    pub active_days: i32,
    pub max_streak: i32,
    pub current_streak: i32,
    /// Years selectable in the UI (registration year ..= current year, descending).
    pub available_years: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserActivityDayItem {
    pub date: NaiveDate,
    pub submissions: i64,
    pub accepted: i64,
}

/// Site-local time zone for activity bucketing (mainland China, no DST).
const ACTIVITY_TZ: &str = "Asia/Shanghai";
const ACTIVITY_TZ_OFFSET_SECS: i32 = 8 * 3600;
const ACTIVITY_CACHE_TTL_SECS: u64 = 600;

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminUserItem {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub email_verified: bool,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub is_active: bool,
    pub must_change_password: bool,
    pub passkey_count: i64,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub points_balance: i32,
    pub lifetime_points: i32,
    pub growth_level: GrowthLevelInfo,
    pub rating: i32,
    pub max_rating: i32,
    pub rated_contest_count: i32,
    pub submission_count: i64,
    pub solved_count: i64,
    pub problem_list_count: i64,
    pub comment_muted_until: Option<DateTime<Utc>>,
    pub is_muted: bool,
}

impl AdminUserItem {
    pub fn from_list_row(u: AdminUserListRow) -> Self {
        let is_muted = u
            .comment_muted_until
            .is_some_and(|until| until > Utc::now());
        Self {
            id: u.id,
            username: u.username,
            email: u.email,
            email_verified: u.email_verified,
            nickname: u.nickname,
            school: u.school,
            role: u.role,
            is_active: u.is_active,
            must_change_password: u.must_change_password,
            passkey_count: u.passkey_count,
            created_at: u.created_at,
            last_login_at: u.last_login_at,
            points_balance: u.points_balance,
            lifetime_points: u.lifetime_points,
            growth_level: growth_level_for(u.lifetime_points),
            rating: u.rating,
            max_rating: u.max_rating,
            rated_contest_count: u.rated_contest_count,
            submission_count: u.submission_count,
            solved_count: u.solved_count,
            problem_list_count: u.problem_list_count,
            comment_muted_until: u.comment_muted_until,
            is_muted,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminUserDetail {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub email_verified: bool,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub is_active: bool,
    pub must_change_password: bool,
    pub bio: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub avatar_url: Option<String>,
    pub avatar_is_custom: bool,
    pub points_balance: i32,
    pub lifetime_points: i32,
    pub growth_level: GrowthLevelInfo,
    pub rating: i32,
    pub max_rating: i32,
    pub rated_contest_count: i32,
    pub global_solved_rank: Option<i32>,
    pub global_rating_rank: Option<i32>,
    pub total_submissions: i64,
    pub accepted_submissions: i64,
    pub accepted_rate: f64,
    pub solved_problem_count: i64,
    pub passkey_count: i64,
    pub problem_list_count: i64,
    pub problem_stats: ProblemStatsResponse,
    pub language_stats: Vec<UserLanguageStat>,
    pub comment_muted_until: Option<DateTime<Utc>>,
    pub comment_mute_reason: String,
    pub is_muted: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListUsersQuery {
    pub q: Option<String>,
    pub role: Option<UserRole>,
    pub active: Option<bool>,
    pub email_verified: Option<bool>,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminUpdateUserRequest {
    pub role: Option<UserRole>,
    pub is_active: Option<bool>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ResetPasswordResponse {
    pub user_id: i64,
    pub temporary_password: String,
    pub must_change_password: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateAnnouncementRequest {
    pub title: String,
    pub content_md: String,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default = "default_true")]
    pub is_visible: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAnnouncementRequest {
    pub title: Option<String>,
    pub content_md: Option<String>,
    pub is_pinned: Option<bool>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSiteSettingsRequest {
    pub name: Option<String>,
    pub registration_enabled: Option<bool>,
    pub captcha_enabled: Option<bool>,
    pub captcha_provider: Option<CaptchaProvider>,
    pub email_verification_required: Option<bool>,
    pub ranklist_exclude_staff: Option<bool>,
    pub avatar_provider: Option<AvatarProvider>,
    pub passkey_enabled: Option<bool>,
    pub default_theme: Option<ThemeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminSiteSettings {
    pub name: String,
    pub registration_enabled: bool,
    pub captcha_enabled: bool,
    pub captcha_provider: CaptchaProvider,
    pub turnstile_configured: bool,
    pub turnstile_site_key: Option<String>,
    pub email_verification_required: bool,
    pub mail_configured: bool,
    pub ranklist_exclude_staff: bool,
    pub avatar_provider: AvatarProvider,
    pub passkey_enabled: bool,
    pub passkey_configured: bool,
    pub passkey_active: bool,
    pub passkey_rp_id: Option<String>,
    pub passkey_rp_origins: Vec<String>,
    pub default_theme: ThemeId,
}

impl AdminSiteSettings {
    pub fn from_site_and_state(site: SiteSettings, state: &AppState) -> Self {
        Self {
            name: site.name,
            registration_enabled: site.registration_enabled,
            captcha_enabled: site.captcha_enabled,
            captcha_provider: site.captcha_provider,
            turnstile_configured: site.turnstile_configured,
            turnstile_site_key: site.turnstile_site_key,
            email_verification_required: site.email_verification_required,
            mail_configured: site.mail_configured,
            ranklist_exclude_staff: site.ranklist_exclude_staff,
            avatar_provider: site.avatar_provider,
            passkey_enabled: site.passkey_enabled,
            passkey_configured: site.passkey_configured,
            passkey_active: site.passkey_active,
            passkey_rp_id: state.passkey.as_ref().map(|s| s.rp_id().to_string()),
            passkey_rp_origins: state
                .passkey
                .as_ref()
                .map(|s| s.rp_origins().to_vec())
                .unwrap_or_default(),
            default_theme: site.default_theme,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListEmailLogsQuery {
    pub status: Option<String>,
    pub provider_id: Option<String>,
    pub purpose: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchGenerateUsersRequest {
    pub prefix: String,
    #[serde(default = "default_one")]
    pub start: i32,
    pub count: i32,
    pub school: Option<String>,
    pub email_domain: Option<String>,
}

fn default_one() -> i32 {
    1
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GeneratedUserCredential {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub nickname: String,
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BatchGenerateUsersResponse {
    pub created_count: usize,
    pub users: Vec<GeneratedUserCredential>,
}

#[utoipa::path(
    get,
    path = "/api/v1/stats/overview",
    tag = "Stats",
    responses((status = 200, body = StatsOverview))
)]
pub async fn stats_overview(State(state): State<AppState>) -> ApiResult<Json<StatsOverview>> {
    let overview = get_stats_overview(&state.pool).await?;
    Ok(Json(overview))
}

#[utoipa::path(
    get,
    path = "/api/v1/stats/submissions",
    tag = "Stats",
    params(TrendQuery),
    responses((status = 200, body = [DailySubmissionStat]))
)]
pub async fn stats_submissions(
    State(state): State<AppState>,
    Query(query): Query<TrendQuery>,
) -> ApiResult<Json<Vec<DailySubmissionStat>>> {
    let days = query.days.unwrap_or(7).clamp(1, 90);
    let trend = get_submission_trend(&state.pool, days).await?;
    Ok(Json(trend))
}

/// Aggregated payload for the public home page: one round trip for all dashboard sections.
/// Every section reuses the same visibility rules as its standalone endpoint.
#[derive(Debug, Serialize, ToSchema)]
pub struct HomeStatsResponse {
    pub overview: StatsOverview,
    pub trend: Vec<DailySubmissionStat>,
    pub announcements: Vec<AnnouncementRow>,
    pub spotlight: Option<HomeContestSpotlight>,
    pub recent_submissions: Vec<SubmissionSummary>,
    pub featured_lists: Vec<ProblemListSummaryRow>,
    pub comments_enabled: bool,
    pub recent_discussions: Vec<CommentFeedItem>,
}

#[utoipa::path(
    get,
    path = "/api/v1/stats/home",
    tag = "Stats",
    responses((status = 200, body = HomeStatsResponse))
)]
pub async fn home_stats(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<HomeStatsResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let viewer_id = ctx.user.as_ref().map(|u| u.id);
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);

    let cfg = get_comment_config(&state.pool).await?;
    let site = get_site_settings(&state.pool).await?;
    let (
        overview,
        trend,
        (announcements, _),
        spotlight,
        (recent_rows, _),
        featured_lists,
        (discussions, _),
    ) = tokio::try_join!(
        get_stats_overview(&state.pool),
        get_submission_trend(&state.pool, 7),
        list_announcements(&state.pool, false, 1, 5),
        get_home_contest_spotlight(&state.pool),
        db_list_submissions(
            &state.pool,
            ListSubmissionsFilter {
                include_hidden_problems: false,
                viewer_user_id: viewer_id,
                user_id: None,
                username: None,
                problem_id: None,
                contest_id: None,
                language_id: None,
                status: None,
                result: None,
                query: None,
                virtual_round_id: None,
                page: 1,
                page_size: 10,
            },
        ),
        list_problem_lists(&state.pool, None, true, false, viewer_id, is_admin),
        list_public_comment_feed(
            &state.pool,
            CommentFeedScope::All,
            CommentFeedSort::Newest,
            None,
            1,
            5,
            site.avatar_provider,
            cfg.lock_during_active_contest,
        ),
    )?;

    let now = Utc::now();
    let viewer = ctx.user.as_ref();
    let recent_submissions = recent_rows
        .into_iter()
        .map(|row| to_submission_summary(row, viewer, now))
        .collect();

    Ok(Json(HomeStatsResponse {
        overview,
        trend,
        announcements,
        spotlight,
        recent_submissions,
        featured_lists: featured_lists.into_iter().take(3).collect(),
        comments_enabled: cfg.enabled,
        recent_discussions: if cfg.enabled { discussions } else { Vec::new() },
    }))
}

const GLOBAL_RANKS_CACHE_TTL_SECS: u64 = 60;

async fn load_user_global_ranks_cached(
    state: &AppState,
    user_id: i64,
    exclude_staff: bool,
) -> Result<(Option<i32>, Option<i32>), sqlx::Error> {
    if !state.redis.is_redis_enabled() {
        return hgoj_db::ranklist::get_user_global_ranks(&state.pool, user_id, exclude_staff).await;
    }
    if let Some(hit) = state
        .redis
        .get_global_user_rank(exclude_staff, user_id)
        .await
    {
        return Ok(hit);
    }
    // Singleflight per replica so a cache miss under load only runs one full-table rank pass.
    let _guard = state.redis.global_ranks_refresh_lock.lock().await;
    if let Some(hit) = state
        .redis
        .get_global_user_rank(exclude_staff, user_id)
        .await
    {
        return Ok(hit);
    }
    let all = hgoj_db::ranklist::get_all_user_global_ranks(&state.pool, exclude_staff).await?;
    let mine = all
        .iter()
        .find(|&&(uid, _, _)| uid == user_id)
        .map(|&(_, sr, rr)| (sr, rr))
        .unwrap_or((None, None));
    state
        .redis
        .set_global_user_ranks(exclude_staff, &all, GLOBAL_RANKS_CACHE_TTL_SECS)
        .await;
    Ok(mine)
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}",
    tag = "Users",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = PublicUserProfile))
)]
pub async fn get_public_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<PublicUserProfile>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (user_opt, site) =
        tokio::try_join!(find_by_id(&state.pool, id), get_site_settings(&state.pool))?;
    let user = user_opt.ok_or_else(|| AppError::not_found("用户不存在"))?;

    // Red line 1: home page aggregates never count hidden problems, regardless of viewer.
    let (
        (total_submissions, accepted_submissions, solved_problem_ids),
        (global_solved_rank, global_rating_rank),
        problem_stats,
        language_stats,
    ) = tokio::try_join!(
        get_user_submission_stats(&state.pool, user.id),
        load_user_global_ranks_cached(&state, user.id, site.ranklist_exclude_staff),
        get_user_problem_stats(&state.pool, None, Some(user.id), false),
        get_user_language_stats(&state.pool, user.id, false, 5),
    )?;

    let show_private_balance = ctx
        .user
        .as_ref()
        .map(|v| v.id == user.id || v.role.is_admin())
        .unwrap_or(false);
    let avatar = hgoj_domain::avatar_url(
        site.avatar_provider,
        &user.email,
        user.avatar_asset_public_id,
    );

    Ok(Json(PublicUserProfile {
        id: user.id,
        username: user.username,
        nickname: user.nickname,
        school: user.school,
        role: user.role,
        rating: user.rating,
        max_rating: user.max_rating,
        rated_contest_count: user.rated_contest_count,
        global_solved_rank,
        global_rating_rank,
        lifetime_points: user.lifetime_points,
        growth_level: growth_level_for(user.lifetime_points),
        points_balance: show_private_balance.then_some(user.points_balance),
        created_at: user.created_at,
        total_submissions,
        accepted_submissions,
        solved_problem_ids,
        avatar_url: avatar,
        bio: user.bio,
        problem_stats,
        language_stats,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}/activity",
    tag = "Users",
    params(("id" = i64, Path, description = "User ID"), UserActivityQuery),
    responses((status = 200, body = UserActivityResponse))
)]
pub async fn get_user_activity(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<UserActivityQuery>,
) -> ApiResult<Json<UserActivityResponse>> {
    let user = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;

    let offset = FixedOffset::east_opt(ACTIVITY_TZ_OFFSET_SECS).expect("valid offset");
    let today = Utc::now().with_timezone(&offset).date_naive();
    let reg_year = user.created_at.with_timezone(&offset).year();
    let cur_year = today.year();

    let (range_start, range_end) = match query.year {
        Some(y) => {
            if y < reg_year.min(cur_year) || y > cur_year {
                return Err(AppError::validation("年份超出可选范围", None).into());
            }
            let start = NaiveDate::from_ymd_opt(y, 1, 1).expect("valid date");
            let end = NaiveDate::from_ymd_opt(y, 12, 31).expect("valid date");
            (start, end.min(today))
        }
        None => (today - Duration::days(364), today),
    };

    let cache_key = format!(
        "user_activity:v1:{}:{}",
        user.id,
        query
            .year
            .map(|y| y.to_string())
            .unwrap_or_else(|| "last".into())
    );
    if let Some(Some(cached)) = state.redis.get_kv(&cache_key).await {
        if let Ok(resp) = serde_json::from_str::<UserActivityResponse>(&cached) {
            if resp.range_end == range_end {
                return Ok(Json(resp));
            }
        }
    }

    let to_utc = |d: NaiveDate| {
        d.and_hms_opt(0, 0, 0)
            .expect("valid time")
            .and_local_timezone(offset)
            .single()
            .expect("fixed offset is unambiguous")
            .with_timezone(&Utc)
    };
    let rows = get_user_activity_days(
        &state.pool,
        user.id,
        to_utc(range_start),
        to_utc(range_end + Duration::days(1)),
        ACTIVITY_TZ,
        false,
    )
    .await?;

    let active_dates: Vec<NaiveDate> = rows.iter().map(|r| r.date).collect();
    let (max_streak, current_streak) = activity_streaks(&active_dates, today);
    let current_streak = if range_end == today {
        current_streak
    } else {
        0
    };
    let resp = UserActivityResponse {
        range_start,
        range_end,
        total_submissions: rows.iter().map(|r| r.submissions).sum(),
        active_days: rows.len() as i32,
        max_streak,
        current_streak,
        available_years: (reg_year.min(cur_year)..=cur_year).rev().collect(),
        days: rows
            .into_iter()
            .map(|r| UserActivityDayItem {
                date: r.date,
                submissions: r.submissions,
                accepted: r.accepted,
            })
            .collect(),
    };
    if let Ok(json) = serde_json::to_string(&resp) {
        let _ = state
            .redis
            .set_kv_ex(&cache_key, &json, ACTIVITY_CACHE_TTL_SECS)
            .await;
    }
    Ok(Json(resp))
}

#[utoipa::path(
    patch,
    path = "/api/v1/users/me",
    tag = "Users",
    request_body = UpdateProfileRequest,
    responses((status = 200, body = UserInfo))
)]
pub async fn update_my_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateProfileRequest>,
) -> ApiResult<Json<UserInfo>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_user(&ctx, false)?;
    verify_csrf(&headers, session)?;
    let site = get_site_settings(&state.pool).await?;
    require_verified_email(user, &site)?;

    let nickname = req.nickname.trim();
    if nickname.is_empty() || nickname.chars().count() > 64 {
        return Err(AppError::validation("昵称不能为空且不超过 64 字符", None).into());
    }
    let school = req
        .school
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let bio: Option<String> = match req.bio.as_deref() {
        None => user.bio.clone(),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                if trimmed.chars().count() > BIO_MAX_CHARS {
                    return Err(AppError::validation(
                        format!("个性签名不能超过 {BIO_MAX_CHARS} 个字符"),
                        None,
                    )
                    .into());
                }
                let words = list_enabled_sensitive_word_rules(&state.pool).await?;
                match screen_profile_text(trimmed, &words) {
                    ProfileTextScreen::Accept(text) => Some(text),
                    ProfileTextScreen::Reject => {
                        return Err(AppError::bad_request(
                            "bio_blocked_by_policy",
                            "个性签名包含违反社区规范的内容",
                        )
                        .into())
                    }
                }
            }
        }
    };

    let updated = update_user_profile(&state.pool, user.id, nickname, school, bio.as_deref())
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;

    Ok(Json(UserInfo::with_site(&updated, &site)))
}

#[utoipa::path(
    get,
    path = "/api/v1/announcements",
    tag = "Announcements",
    params(PageQuery),
    responses((status = 200, body = PaginatedResponse<AnnouncementRow>))
)]
pub async fn list_public_announcements(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<PaginatedResponse<AnnouncementRow>>> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(10).clamp(1, 50);
    let (items, total) = list_announcements(&state.pool, false, page, page_size).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/announcements/{id}",
    tag = "Announcements",
    params(("id" = i64, Path, description = "Announcement ID")),
    responses((status = 200, body = AnnouncementRow))
)]
pub async fn get_public_announcement(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<AnnouncementRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let is_admin = ctx
        .user
        .as_ref()
        .map(|u| u.role.is_admin())
        .unwrap_or(false);
    let item = get_announcement_by_id(&state.pool, id, is_admin)
        .await?
        .ok_or_else(|| AppError::not_found("公告不存在"))?;
    Ok(Json(item))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users",
    tag = "Admin",
    params(ListUsersQuery),
    responses((status = 200, body = PaginatedResponse<AdminUserItem>))
)]
pub async fn admin_list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListUsersQuery>,
) -> ApiResult<Json<PaginatedResponse<AdminUserItem>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let sort = query.sort.as_deref().unwrap_or("id");
    let desc = !query
        .order
        .as_deref()
        .map(|o| o.eq_ignore_ascii_case("asc"))
        .unwrap_or(false);

    let (rows, total) = list_admin_users(
        &state.pool,
        &AdminUserListFilter {
            q: query.q.as_deref().filter(|s| !s.trim().is_empty()),
            role: query.role,
            active: query.active,
            email_verified: query.email_verified,
            sort,
            desc,
            page,
            page_size,
        },
    )
    .await?;

    Ok(Json(PaginatedResponse {
        items: rows.into_iter().map(AdminUserItem::from_list_row).collect(),
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/users/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "User ID")),
    request_body = AdminUpdateUserRequest,
    responses((status = 200, body = AdminUserItem))
)]
pub async fn admin_update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<AdminUpdateUserRequest>,
) -> ApiResult<Json<AdminUserItem>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let target = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;

    if target.id == admin.id && req.is_active == Some(false) {
        return Err(AppError::bad_request("forbidden", "不能禁用当前登录的管理员自身").into());
    }
    if target.role.is_admin()
        && matches!(req.role, Some(r) if !r.is_admin())
        && count_admins(&state.pool).await? <= 1
    {
        return Err(AppError::bad_request("forbidden", "至少需保留一名管理员").into());
    }

    let (next_email, next_verified) = if let Some(ref raw) = req.email {
        let trimmed = raw.trim();
        if trimmed.len() > 128 || extract_email_domain(trimmed).is_none() {
            return Err(AppError::validation("邮箱格式不正确", None).into());
        }
        if !trimmed.eq_ignore_ascii_case(&target.email) {
            if exists_by_email_excluding_user(&state.pool, trimmed, id).await? {
                return Err(AppError::Conflict {
                    code: "email_already_registered",
                    message: "该邮箱已被注册".into(),
                }
                .into());
            }
            (Some(trimmed), Some(req.email_verified.unwrap_or(false)))
        } else {
            (None, req.email_verified)
        }
    } else {
        (None, req.email_verified)
    };

    let updated = update_user_admin(
        &state.pool,
        id,
        req.role,
        req.is_active,
        next_email,
        next_verified,
    )
    .await?
    .ok_or_else(|| AppError::not_found("用户不存在"))?;

    if next_email.is_some() {
        state
            .email_otp
            .clear_otp(EmailPurpose::VerifyEmail, &target.email)
            .await;
        state
            .email_otp
            .clear_otp(EmailPurpose::ResetPassword, &target.email)
            .await;
        state
            .email_otp
            .clear_otp(EmailPurpose::AddPasskey, &target.email)
            .await;
    }

    if !updated.is_active {
        delete_all_user_sessions(&state.pool, updated.id).await?;
    }
    state.redis.invalidate_ranklists().await;

    let row = get_admin_user_list_row(&state.pool, updated.id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    Ok(Json(AdminUserItem::from_list_row(row)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = AdminUserDetail))
)]
pub async fn admin_get_user_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<AdminUserDetail>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;

    let user = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    let site = get_site_settings(&state.pool).await?;

    let (stats, ranks, problem_stats, language_stats, passkey_count, problem_list_count) = tokio::try_join!(
        get_user_submission_stats(&state.pool, user.id),
        load_user_global_ranks_cached(&state, user.id, site.ranklist_exclude_staff),
        get_user_problem_stats(&state.pool, None, Some(user.id), false),
        get_user_language_stats(&state.pool, user.id, false, 5),
        count_user_passkeys(&state.pool, user.id),
        count_user_created_lists(&state.pool, user.id),
    )?;

    let (total_submissions, accepted_submissions, solved_ids) = stats;
    let (global_solved_rank, global_rating_rank) = ranks;
    let accepted_rate = if total_submissions > 0 {
        accepted_submissions as f64 / total_submissions as f64
    } else {
        0.0
    };
    let is_muted = user
        .comment_muted_until
        .is_some_and(|until| until > Utc::now());

    Ok(Json(AdminUserDetail {
        id: user.id,
        username: user.username,
        email: user.email.clone(),
        email_verified: user.email_verified,
        email_verified_at: user.email_verified_at,
        nickname: user.nickname,
        school: user.school,
        role: user.role,
        is_active: user.is_active,
        must_change_password: user.must_change_password,
        bio: user.bio,
        created_at: user.created_at,
        last_login_at: user.last_login_at,
        avatar_url: hgoj_domain::avatar_url(
            site.avatar_provider,
            &user.email,
            user.avatar_asset_public_id,
        ),
        avatar_is_custom: user.avatar_asset_public_id.is_some(),
        points_balance: user.points_balance,
        lifetime_points: user.lifetime_points,
        growth_level: growth_level_for(user.lifetime_points),
        rating: user.rating,
        max_rating: user.max_rating,
        rated_contest_count: user.rated_contest_count,
        global_solved_rank,
        global_rating_rank,
        total_submissions,
        accepted_submissions,
        accepted_rate,
        solved_problem_count: solved_ids.len() as i64,
        passkey_count,
        problem_list_count,
        problem_stats,
        language_stats,
        comment_muted_until: user.comment_muted_until,
        comment_mute_reason: user.comment_mute_reason,
        is_muted,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users/{id}/problem-lists",
    tag = "Admin",
    params(("id" = i64, Path, description = "User ID"), PageQuery),
    responses((status = 200, body = PaginatedResponse<ProblemListSummaryRow>))
)]
pub async fn admin_list_user_problem_lists(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<PaginatedResponse<ProblemListSummaryRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;

    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (items, total) =
        list_admin_problem_lists_by_owner(&state.pool, id, page, page_size).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}
#[utoipa::path(
    post,
    path = "/api/v1/admin/users/{id}/reset-password",
    tag = "Admin",
    params(("id" = i64, Path, description = "User ID")),
    responses((status = 200, body = ResetPasswordResponse))
)]
pub async fn admin_reset_user_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<ResetPasswordResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, actor) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let _target = find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    if !actor.role.is_admin() {
        let target_scope: Option<(UserRole, Option<i64>)> =
            sqlx::query_as("SELECT role, owning_class_id FROM users WHERE id = $1")
                .bind(id)
                .fetch_optional(&state.pool)
                .await?;
        let Some((role, Some(class_id))) = target_scope else {
            return Err(
                AppError::forbidden("not_class_account", "该账号不属于可管理的教学班级").into(),
            );
        };
        if role != UserRole::User {
            return Err(AppError::forbidden("not_class_account", "只能重置本班学生账号").into());
        }
        if !hgoj_db::classes::class_manageable(&state.pool, class_id, actor.id, false).await? {
            return Err(AppError::forbidden("not_class_account", "只能重置本班学生账号").into());
        }
    }

    const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let temp_pwd: String = {
        let mut rng = rand::rng();
        (0..12)
            .map(|_| CHARS[rng.random_range(0..CHARS.len())] as char)
            .collect()
    };

    let hash = hash_password(&temp_pwd)?;
    update_password(&state.pool, id, &hash, true).await?;
    delete_all_user_sessions(&state.pool, id).await?;

    Ok(Json(ResetPasswordResponse {
        user_id: id,
        temporary_password: temp_pwd,
        must_change_password: true,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/announcements",
    tag = "Admin",
    params(PageQuery),
    responses((status = 200, body = PaginatedResponse<AnnouncementRow>))
)]
pub async fn admin_list_announcements(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<PaginatedResponse<AnnouncementRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let (items, total) = list_announcements(&state.pool, true, page, page_size).await?;
    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/announcements",
    tag = "Admin",
    request_body = CreateAnnouncementRequest,
    responses((status = 201, body = AnnouncementRow))
)]
pub async fn admin_create_announcement(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateAnnouncementRequest>,
) -> ApiResult<(StatusCode, Json<AnnouncementRow>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    if req.title.trim().is_empty() || req.content_md.trim().is_empty() {
        return Err(AppError::validation("公告标题和内容不能为空", None).into());
    }

    let fields = [("content_md", req.content_md.as_str())];
    let mut tx = state.pool.begin().await?;
    let id = create_announcement_tx(
        &mut tx,
        admin.id,
        req.title.trim(),
        &req.content_md,
        req.is_pinned,
        req.is_visible,
    )
    .await?;
    sync_content_references_tx(
        &mut tx,
        "announcement",
        id,
        AssetScope::Announcement,
        req.is_visible,
        true,
        &fields,
    )
    .await?;
    tx.commit().await?;
    let created = get_announcement_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::Internal("created announcement missing".to_string()))?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/announcements/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Announcement ID")),
    request_body = UpdateAnnouncementRequest,
    responses((status = 200, body = AnnouncementRow))
)]
pub async fn admin_update_announcement(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<UpdateAnnouncementRequest>,
) -> ApiResult<Json<AnnouncementRow>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let mut tx = state.pool.begin().await?;
    let updated = update_announcement_tx(
        &mut tx,
        id,
        req.title.as_deref().map(str::trim),
        req.content_md.as_deref(),
        req.is_pinned,
        req.is_visible,
    )
    .await?
    .ok_or_else(|| AppError::not_found("公告不存在"))?;
    let content = updated.content_md.clone();
    let fields = [("content_md", content.as_str())];
    sync_content_references_tx(
        &mut tx,
        "announcement",
        id,
        AssetScope::Announcement,
        updated.is_visible,
        true,
        &fields,
    )
    .await?;
    tx.commit().await?;
    let updated = get_announcement_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("公告不存在"))?;
    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/announcements/{id}",
    tag = "Admin",
    params(("id" = i64, Path, description = "Announcement ID")),
    responses((status = 204))
)]
pub async fn admin_delete_announcement(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let mut tx = state.pool.begin().await?;
    cascade_content_delete_tx(&mut tx, "announcement", id, _admin.id).await?;
    let ok = delete_announcement_tx(&mut tx, id).await?;
    tx.commit().await?;
    if !ok {
        return Err(AppError::not_found("公告不存在").into());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/settings",
    tag = "Admin",
    responses((status = 200, body = AdminSiteSettings))
)]
pub async fn admin_get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<AdminSiteSettings>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let cfg = load_site_settings(&state).await?;
    Ok(Json(AdminSiteSettings::from_site_and_state(cfg, &state)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/settings",
    tag = "Admin",
    request_body = UpdateSiteSettingsRequest,
    responses((status = 200, body = AdminSiteSettings))
)]
pub async fn admin_update_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateSiteSettingsRequest>,
) -> ApiResult<Json<AdminSiteSettings>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let target_provider = match (req.captcha_provider, req.captcha_enabled) {
        (Some(provider), Some(enabled)) => {
            if provider.is_enabled() != enabled {
                return Err(AppError::validation(
                    "captcha_provider 与 captcha_enabled 参数冲突",
                    None,
                )
                .into());
            }
            Some(provider)
        }
        (Some(provider), None) => Some(provider),
        (None, Some(false)) => Some(CaptchaProvider::None),
        (None, Some(true)) => {
            let current = get_site_settings(&state.pool).await?;
            if current.captcha_provider == CaptchaProvider::None {
                Some(CaptchaProvider::Image)
            } else {
                Some(current.captcha_provider)
            }
        }
        (None, None) => None,
    };

    if target_provider == Some(CaptchaProvider::Turnstile) && !state.turnstile.is_configured() {
        return Err(AppError::bad_request(
            "turnstile_not_configured",
            "后端尚未配置 Cloudflare Turnstile 凭证，无法启用",
        )
        .into());
    }

    if req.passkey_enabled == Some(true) && state.passkey.is_none() {
        return Err(AppError::bad_request(
            "passkey_not_configured",
            "服务端尚未配置通行密钥域名（WEBAUTHN_RP_ID / WEBAUTHN_RP_ORIGINS）",
        )
        .into());
    }

    let updated = update_site_settings(
        &state.pool,
        req.name.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        req.registration_enabled,
        target_provider,
        req.email_verification_required,
        req.ranklist_exclude_staff,
        req.avatar_provider,
        req.passkey_enabled,
        req.default_theme,
    )
    .await?;
    if req.ranklist_exclude_staff.is_some() {
        state.redis.invalidate_ranklists().await;
    }
    let enriched = enrich_site_settings(&state, updated);
    Ok(Json(AdminSiteSettings::from_site_and_state(
        enriched, &state,
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/email-logs",
    tag = "Admin",
    params(ListEmailLogsQuery),
    responses((status = 200, body = PaginatedResponse<hgoj_db::email_logs::EmailSendLogRow>))
)]
pub async fn admin_list_email_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListEmailLogsQuery>,
) -> ApiResult<Json<PaginatedResponse<hgoj_db::email_logs::EmailSendLogRow>>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _admin) = require_admin(&ctx)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);

    let (items, total) = hgoj_db::email_logs::list_email_send_logs(
        &state.pool,
        query.status.as_deref().filter(|s| !s.trim().is_empty()),
        query
            .provider_id
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
        query.purpose.as_deref().filter(|s| !s.trim().is_empty()),
        page,
        page_size,
    )
    .await?;

    Ok(Json(PaginatedResponse {
        items,
        total,
        page,
        page_size,
    }))
}

/// Generate a 10-character password from an unambiguous alphabet (shared by class imports).
pub(crate) fn generate_plain_password() -> String {
    const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    (0..10)
        .map(|_| CHARS[rng.random_range(0..CHARS.len())] as char)
        .collect()
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/users/batch-generate",
    tag = "Admin",
    request_body = BatchGenerateUsersRequest,
    responses((status = 201, body = BatchGenerateUsersResponse))
)]
pub async fn admin_batch_generate_users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BatchGenerateUsersRequest>,
) -> ApiResult<(StatusCode, Json<BatchGenerateUsersResponse>)> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _admin) = require_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let prefix = req.prefix.trim();
    if prefix.is_empty()
        || prefix.len() > 20
        || !prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(
            AppError::validation("账号前缀须为 1-20 位字母/数字/下划线/连字符", None).into(),
        );
    }
    if !(1..=200).contains(&req.count) {
        return Err(AppError::validation("单次批量生成数量须在 1 到 200 之间", None).into());
    }
    let domain = req
        .email_domain
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("contest.hgoj.local");
    let school = req
        .school
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut created = Vec::with_capacity(req.count as usize);

    for offset in 0..req.count {
        let num = req.start + offset;
        let username = format!("{}_{:03}", prefix, num);
        let email = format!("{}@{}", username, domain);
        let nickname = username.clone();
        let plain_pwd = generate_plain_password();
        let hash = hash_password(&plain_pwd)?;
        let user = hgoj_db::users::create_user(
            &state.pool,
            hgoj_db::users::CreateUserInput {
                username: &username,
                email: &email,
                email_verified: false,
                password_hash: &hash,
                nickname: &nickname,
                school,
                role: UserRole::User,
            },
        )
        .await?;

        // Mark generated accounts as must_change_password = false for exam convenience
        created.push(GeneratedUserCredential {
            id: user.id,
            username: user.username,
            email: user.email,
            nickname: user.nickname,
            password: plain_pwd,
        });
    }

    Ok((
        StatusCode::CREATED,
        Json(BatchGenerateUsersResponse {
            created_count: created.len(),
            users: created,
        }),
    ))
}
