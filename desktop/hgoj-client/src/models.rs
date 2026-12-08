//! HGOJ v3 公共数据模型（对应 docs/openapi.json 的 components.schemas）。
//!
//! 这里刻意只手工实现桌面端原型需要的子集，字段保持宽松（大量 Option），
//! 以便后端继续演进时不至于让客户端直接反序列化失败。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserInfo {
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub email_verified: bool,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub points_balance: i32,
    #[serde(default)]
    pub lifetime_points: i32,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub school: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SiteSettings {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub registration_enabled: bool,
    #[serde(default)]
    pub captcha_enabled: bool,
    #[serde(default)]
    pub captcha_provider: String,
    #[serde(default)]
    pub email_verification_required: bool,
    #[serde(default)]
    pub passkey_active: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct MeResponse {
    #[serde(default)]
    pub user: Option<UserInfo>,
    #[serde(default)]
    pub csrf_token: String,
    #[serde(default)]
    pub site: Option<SiteSettings>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TagBrief {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProblemBankBrief {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProblemSummary {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub difficulty: i32,
    #[serde(default)]
    pub bank: Option<ProblemBankBrief>,
    #[serde(default)]
    pub tags: Vec<TagBrief>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub time_limit_ms: i32,
    #[serde(default)]
    pub memory_limit_kb: i32,
    #[serde(default)]
    pub is_special_judge: bool,
    #[serde(default)]
    pub test_case_count: i32,
    #[serde(default)]
    pub accepted_count: i32,
    #[serde(default)]
    pub submission_count: i32,
    #[serde(default)]
    pub user_status: String,
    #[serde(default)]
    pub is_favorited: bool,
}

impl ProblemSummary {
    /// 题库列表里的通过率（0..=1），无提交时为 None。
    pub fn acceptance(&self) -> Option<f64> {
        if self.submission_count <= 0 {
            None
        } else {
            Some(self.accepted_count as f64 / self.submission_count as f64)
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProblemDetail {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub statement_md: String,
    #[serde(default)]
    pub input_md: String,
    #[serde(default)]
    pub output_md: String,
    #[serde(default)]
    pub hint_md: String,
    #[serde(default)]
    pub sample_input: String,
    #[serde(default)]
    pub sample_output: String,
    #[serde(default)]
    pub difficulty: i32,
    #[serde(default)]
    pub bank: Option<ProblemBankBrief>,
    #[serde(default)]
    pub tags: Vec<TagBrief>,
    #[serde(default)]
    pub time_limit_ms: i32,
    #[serde(default)]
    pub memory_limit_kb: i32,
    #[serde(default)]
    pub is_special_judge: bool,
    #[serde(default)]
    pub test_case_count: i32,
    #[serde(default)]
    pub accepted_count: i32,
    #[serde(default)]
    pub submission_count: i32,
    #[serde(default)]
    pub is_favorited: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Language {
    #[serde(default)]
    pub id: i32,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub extension: String,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Page<T> {
    #[serde(default)]
    pub items: Vec<T>,
    #[serde(default)]
    pub total: i64,
    #[serde(default = "one")]
    pub page: i64,
    #[serde(default)]
    pub page_size: i64,
}

fn one() -> i64 {
    1
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreateSubmissionResponse {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct JudgeCaseDetail {
    #[serde(default)]
    pub case: String,
    #[serde(default)]
    pub result: String,
    #[serde(default)]
    pub time_ms: i32,
    #[serde(default)]
    pub memory_kb: i32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SubmissionSummary {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub problem_id: i64,
    #[serde(default)]
    pub problem_title: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub language_name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub time_ms: Option<i32>,
    #[serde(default)]
    pub memory_kb: Option<i32>,
    #[serde(default)]
    pub pass_rate: Option<f64>,
    #[serde(default)]
    pub queued_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SubmissionDetail {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub problem_id: i64,
    #[serde(default)]
    pub problem_title: String,
    #[serde(default)]
    pub language_name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub time_ms: Option<i32>,
    #[serde(default)]
    pub memory_kb: Option<i32>,
    #[serde(default)]
    pub pass_rate: Option<f64>,
    #[serde(default)]
    pub compile_output: Option<String>,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub judge_detail: Vec<JudgeCaseDetail>,
    #[serde(default)]
    pub can_view_source: bool,
    #[serde(default)]
    pub queued_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SubmissionEvent {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub stage: Option<String>,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub time_ms: Option<i32>,
    #[serde(default)]
    pub memory_kb: Option<i32>,
    #[serde(default)]
    pub pass_rate: Option<f64>,
    #[serde(default)]
    pub compile_output: Option<String>,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub judge_detail: Vec<JudgeCaseDetail>,
    #[serde(default)]
    pub completed_cases: Option<i32>,
    #[serde(default)]
    pub total_cases: Option<i32>,
}

impl SubmissionEvent {
    pub fn finished(&self) -> bool {
        self.status == "finished" || self.status == "failed"
    }
}

/// 判题状态 → 中文短标签（与 Web 端 ResultBadge 语义一致）。
pub fn verdict_label(result: Option<&str>, status: &str) -> &'static str {
    if status == "queued" {
        return "排队中";
    }
    if status == "judging" {
        return "评测中";
    }
    match result {
        Some("accepted") => "通过",
        Some("presentation_error") => "格式错误",
        Some("wrong_answer") => "答案错误",
        Some("time_limit_exceeded") => "超时",
        Some("memory_limit_exceeded") => "内存超限",
        Some("output_limit_exceeded") => "输出超限",
        Some("runtime_error") => "运行错误",
        Some("compile_error") => "编译错误",
        Some("internal_error") => "系统错误",
        _ => "未知",
    }
}

pub fn verdict_color(result: Option<&str>, status: &str) -> u32 {
    if status == "queued" || status == "judging" {
        return 0x2563eb;
    }
    match result {
        Some("accepted") => 0x16a34a,
        Some("presentation_error") => 0xca8a04,
        Some("wrong_answer") => 0xdc2626,
        Some("time_limit_exceeded")
        | Some("memory_limit_exceeded")
        | Some("output_limit_exceeded") => 0xd97706,
        Some("runtime_error") | Some("compile_error") => 0x9333ea,
        _ => 0x6b7280,
    }
}
