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
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}
