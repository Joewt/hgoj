use chrono::{DateTime, Utc};
use hgoj_domain::{
    JudgeCaseDetail, JudgeResult, ProblemSample, ScoringMode, ScoringRule, SubmissionStatus,
    SubtaskResult, SubtaskSpec, UserRole,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: i64,
    pub webauthn_user_id: Uuid,
    pub username: String,
    pub email: String,
    pub email_verified: bool,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub password_hash: String,
    pub nickname: String,
    pub school: Option<String>,
    pub role: UserRole,
    pub is_active: bool,
    pub must_change_password: bool,
    pub rating: i32,
    pub max_rating: i32,
    pub rated_contest_count: i32,
    pub points_balance: i32,
    pub lifetime_points: i32,
    pub comment_muted_until: Option<DateTime<Utc>>,
    pub comment_mute_reason: String,
    pub bio: Option<String>,
    /// Currently approved custom avatar asset (internal FK, never exposed).
    pub avatar_asset_id: Option<i64>,
    /// Denormalized external avatar asset id (only approved avatars).
    pub avatar_asset_public_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SessionRow {
    pub id: String,
    pub public_id: Uuid,
    pub user_id: Option<i64>,
    pub csrf_token: String,
    pub data: Json<serde_json::Value>,
    pub ip: String,
    pub user_agent: String,
    pub auth_method: String,
    pub client_type: String,
    pub device_label: String,
    pub last_seen_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct LanguageRow {
    pub id: i16,
    pub code: String,
    pub name: String,
    pub extension: String,
    pub enabled: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProblemBankBrief {
    pub id: i64,
    pub slug: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProblemBankRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub sort_order: i32,
    pub is_visible: bool,
    pub problem_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct TagBrief {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub group_name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct TagRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub group_name: String,
    pub color: String,
    pub sort_order: i32,
    pub problem_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DifficultyProgressItem {
    pub difficulty: i16,
    pub total: i64,
    pub solved: i64,
    pub attempted: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProblemStatsResponse {
    pub total_problems: i64,
    pub solved_total: i64,
    pub attempted_total: i64,
    pub by_difficulty: Vec<DifficultyProgressItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProblemRow {
    pub id: i64,
    pub title: String,
    pub statement_md: String,
    pub input_md: String,
    pub output_md: String,
    pub sample_input: String,
    pub sample_output: String,
    #[sqlx(json)]
    pub samples: Vec<ProblemSample>,
    pub hint_md: String,
    pub source: Option<String>,
    pub difficulty: i16,
    pub bank_id: Option<i64>,
    #[sqlx(skip)]
    pub bank: Option<ProblemBankBrief>,
    #[sqlx(skip)]
    pub tags: Vec<TagBrief>,
    #[sqlx(skip)]
    pub is_favorited: bool,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub spj_type: String,
    pub spj_sha256: Option<String>,
    pub testdata_sha256: Option<String>,
    pub is_visible: bool,
    pub solutions_locked: bool,
    pub test_case_count: i32,
    pub data_updated_at: Option<DateTime<Utc>>,
    pub accepted_count: i32,
    pub submission_count: i32,
    pub created_by: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProblemSummaryRow {
    pub id: i64,
    pub title: String,
    pub difficulty: i16,
    pub bank_id: Option<i64>,
    #[sqlx(skip)]
    pub bank: Option<ProblemBankBrief>,
    #[sqlx(skip)]
    pub tags: Vec<TagBrief>,
    pub source: Option<String>,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub is_visible: bool,
    pub test_case_count: i32,
    pub accepted_count: i32,
    pub submission_count: i32,
    /// Per-user status when logged in: "solved", "attempted", or "none".
    pub user_status: String,
    pub is_favorited: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SubmissionDetailRow {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub problem_id: i64,
    pub problem_title: String,
    pub problem_is_visible: bool,
    pub contest_id: Option<i64>,
    pub contest_created_by: Option<i64>,
    pub contest_scoring_rule: Option<ScoringRule>,
    pub contest_start_at: Option<DateTime<Utc>>,
    pub contest_end_at: Option<DateTime<Utc>>,
    pub contest_freeze_minutes: Option<i32>,
    pub contest_unfrozen_at: Option<DateTime<Utc>>,
    pub contest_rule_config: Option<Json<serde_json::Value>>,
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
    pub subtask_scores: Option<Json<Vec<SubtaskResult>>>,
    pub code_length: i32,
    pub judge_detail: Json<Vec<JudgeCaseDetail>>,
    pub compile_output: Option<String>,
    pub runtime_output: Option<String>,
    pub error_message: Option<String>,
    pub queued_at: DateTime<Utc>,
    pub judge_started_at: Option<DateTime<Utc>>,
    pub judged_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ClaimedJudgeJob {
    pub id: i64,
    pub user_id: i64,
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub language_id: i16,
    pub source: String,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub spj_type: String,
    pub spj_sha256: Option<String>,
    pub testdata_sha256: Option<String>,
    pub judge_attempts: i32,
    pub dispatch_token: String,
    pub queued_at: DateTime<Utc>,
    pub scoring_mode: Option<ScoringMode>,
    pub subtasks: Vec<SubtaskSpec>,
    pub virtual_round_id: Option<i64>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserPasskeyRow {
    pub id: i64,
    pub user_id: i64,
    pub credential_id: String,
    pub passkey_json: Json<serde_json::Value>,
    pub name: String,
    pub aaguid: Option<String>,
    pub provider_name: String,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub transports: Vec<String>,
    pub device_os: String,
    pub device_browser: String,
    pub created_ip: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SiteSettings {
    pub name: String,
    pub registration_enabled: bool,
    pub captcha_enabled: bool,
    #[serde(default)]
    pub captcha_provider: hgoj_domain::CaptchaProvider,
    #[serde(default)]
    pub turnstile_configured: bool,
    #[serde(default)]
    pub turnstile_site_key: Option<String>,
    pub email_verification_required: bool,
    #[serde(default)]
    pub mail_configured: bool,
    #[serde(default)]
    pub ranklist_exclude_staff: bool,
    #[serde(default)]
    pub avatar_provider: hgoj_domain::AvatarProvider,
    #[serde(default = "default_passkey_enabled")]
    pub passkey_enabled: bool,
    #[serde(default)]
    pub passkey_configured: bool,
    #[serde(default)]
    pub passkey_active: bool,
    #[serde(default)]
    pub default_theme: hgoj_domain::ThemeId,
}

fn default_passkey_enabled() -> bool {
    true
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            name: "HGOJ".to_string(),
            registration_enabled: true,
            captcha_enabled: true,
            captcha_provider: hgoj_domain::CaptchaProvider::Image,
            turnstile_configured: false,
            turnstile_site_key: None,
            email_verification_required: false,
            mail_configured: false,
            ranklist_exclude_staff: false,
            avatar_provider: hgoj_domain::AvatarProvider::Cravatar,
            passkey_enabled: true,
            passkey_configured: false,
            passkey_active: false,
            default_theme: hgoj_domain::ThemeId::Classic,
        }
    }
}
