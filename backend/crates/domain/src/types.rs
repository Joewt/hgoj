use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "user_role", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    User,
    Teacher,
    Admin,
}

impl UserRole {
    pub fn is_admin(self) -> bool {
        matches!(self, Self::Admin)
    }

    pub fn is_teacher_or_admin(self) -> bool {
        matches!(self, Self::Teacher | Self::Admin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "submission_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum SubmissionStatus {
    Queued,
    Judging,
    Finished,
    Failed,
}

impl SubmissionStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Finished | Self::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "judge_result", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum JudgeResult {
    Accepted,
    PresentationError,
    WrongAnswer,
    TimeLimitExceeded,
    MemoryLimitExceeded,
    OutputLimitExceeded,
    RuntimeError,
    CompileError,
    InternalError,
}

impl JudgeResult {
    /// Severity rank for aggregating multi-testcase outcomes (higher = worse).
    pub fn severity(self) -> u8 {
        match self {
            Self::Accepted => 0,
            Self::PresentationError => 1,
            Self::WrongAnswer => 2,
            Self::TimeLimitExceeded => 3,
            Self::MemoryLimitExceeded => 4,
            Self::OutputLimitExceeded => 5,
            Self::RuntimeError => 6,
            Self::CompileError => 7,
            Self::InternalError => 8,
        }
    }

    /// Map from legacy HUSTOJ/C numeric result code for C oracle differential testing.
    pub fn from_c_code(code: i32) -> Option<Self> {
        match code {
            4 => Some(Self::Accepted),
            5 => Some(Self::PresentationError),
            6 => Some(Self::WrongAnswer),
            7 => Some(Self::TimeLimitExceeded),
            8 => Some(Self::MemoryLimitExceeded),
            9 => Some(Self::OutputLimitExceeded),
            10 => Some(Self::RuntimeError),
            11 => Some(Self::CompileError),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "scoring_rule", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ScoringRule {
    Acm,
    Oi,
    Leetcode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "judge_node_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum JudgeNodeStatus {
    Online,
    Draining,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "problem_list_kind", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ProblemListKind {
    Official,
    Course,
    Personal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "problem_list_visibility", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ProblemListVisibility {
    Public,
    Unlisted,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "user_problem_solve_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum UserProblemSolveStatus {
    Attempted,
    Solved,
}

/// Standard sparse difficulty levels: 0=unrated, 100=intro, 200=easy, 300=medium, 400=hard.
pub const DIFFICULTY_UNRATED: i16 = 0;
pub const DIFFICULTY_INTRO: i16 = 100;
pub const DIFFICULTY_EASY: i16 = 200;
pub const DIFFICULTY_MEDIUM: i16 = 300;
pub const DIFFICULTY_HARD: i16 = 400;

/// Parse a difficulty token from query string (supports both semantic code and numeric value).
pub fn parse_difficulty_token(raw: &str) -> Option<i16> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.as_str() {
        "unrated" => Some(DIFFICULTY_UNRATED),
        "intro" => Some(DIFFICULTY_INTRO),
        "easy" => Some(DIFFICULTY_EASY),
        "medium" => Some(DIFFICULTY_MEDIUM),
        "hard" => Some(DIFFICULTY_HARD),
        _ => trimmed
            .parse::<i16>()
            .ok()
            .filter(|v| (0..=1000).contains(v)),
    }
}

pub fn difficulty_code(value: i16) -> &'static str {
    match value {
        0 => "unrated",
        1..=149 => "intro",
        150..=249 => "easy",
        250..=349 => "medium",
        _ => "hard",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_token_parsing_and_codes() {
        assert_eq!(parse_difficulty_token("intro"), Some(100));
        assert_eq!(parse_difficulty_token("EASY"), Some(200));
        assert_eq!(parse_difficulty_token("300"), Some(300));
        assert_eq!(parse_difficulty_token("hard"), Some(400));
        assert_eq!(parse_difficulty_token("unrated"), Some(0));
        assert_eq!(parse_difficulty_token("1001"), None);
        assert_eq!(parse_difficulty_token("invalid"), None);
        assert_eq!(difficulty_code(0), "unrated");
        assert_eq!(difficulty_code(100), "intro");
        assert_eq!(difficulty_code(200), "easy");
        assert_eq!(difficulty_code(300), "medium");
        assert_eq!(difficulty_code(400), "hard");
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct JudgeCaseDetail {
    pub case: String,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SubmissionEvent {
    pub id: i64,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub pass_rate: Option<f64>,
    pub judge_detail: Vec<JudgeCaseDetail>,
    pub compile_output: Option<String>,
    pub runtime_output: Option<String>,
    pub error_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<crate::judge_protocol::JudgeStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_cases: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_cases: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaptchaProvider {
    None,
    #[default]
    Image,
    Turnstile,
}

impl CaptchaProvider {
    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Image => "image",
            Self::Turnstile => "turnstile",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "image" => Some(Self::Image),
            "turnstile" => Some(Self::Turnstile),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}
