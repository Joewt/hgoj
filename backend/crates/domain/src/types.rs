use crate::AppError;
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
    /// Partial score (0 < score < score_max); never counted as solved / AC.
    PartiallyAccepted,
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
            Self::PartiallyAccepted => 1,
            Self::PresentationError => 2,
            Self::WrongAnswer => 3,
            Self::TimeLimitExceeded => 4,
            Self::MemoryLimitExceeded => 5,
            Self::OutputLimitExceeded => 6,
            Self::RuntimeError => 7,
            Self::CompileError => 8,
            Self::InternalError => 9,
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
        assert_eq!(parse_difficulty_token("  medium "), Some(300));
        assert_eq!(parse_difficulty_token("300"), Some(300));
        assert_eq!(parse_difficulty_token("hard"), Some(400));
        assert_eq!(parse_difficulty_token("unrated"), Some(0));
        assert_eq!(parse_difficulty_token("0"), Some(0));
        assert_eq!(parse_difficulty_token("1000"), Some(1000));
        assert_eq!(parse_difficulty_token("-1"), None);
        assert_eq!(parse_difficulty_token("1001"), None);
        assert_eq!(parse_difficulty_token(""), None);
        assert_eq!(parse_difficulty_token("   "), None);
        assert_eq!(parse_difficulty_token("invalid"), None);
        assert_eq!(difficulty_code(0), "unrated");
        assert_eq!(difficulty_code(1), "intro");
        assert_eq!(difficulty_code(100), "intro");
        assert_eq!(difficulty_code(149), "intro");
        assert_eq!(difficulty_code(150), "easy");
        assert_eq!(difficulty_code(200), "easy");
        assert_eq!(difficulty_code(249), "easy");
        assert_eq!(difficulty_code(250), "medium");
        assert_eq!(difficulty_code(300), "medium");
        assert_eq!(difficulty_code(349), "medium");
        assert_eq!(difficulty_code(350), "hard");
        assert_eq!(difficulty_code(400), "hard");
        assert_eq!(difficulty_code(999), "hard");
    }

    #[test]
    fn user_role_predicates() {
        assert!(!UserRole::User.is_admin());
        assert!(!UserRole::User.is_teacher_or_admin());
        assert!(!UserRole::Teacher.is_admin());
        assert!(UserRole::Teacher.is_teacher_or_admin());
        assert!(UserRole::Admin.is_admin());
        assert!(UserRole::Admin.is_teacher_or_admin());
    }

    #[test]
    fn submission_status_terminal_and_judge_result_severity() {
        assert!(!SubmissionStatus::Queued.is_terminal());
        assert!(!SubmissionStatus::Judging.is_terminal());
        assert!(SubmissionStatus::Finished.is_terminal());
        assert!(SubmissionStatus::Failed.is_terminal());

        let ordered = [
            JudgeResult::Accepted,
            JudgeResult::PartiallyAccepted,
            JudgeResult::PresentationError,
            JudgeResult::WrongAnswer,
            JudgeResult::TimeLimitExceeded,
            JudgeResult::MemoryLimitExceeded,
            JudgeResult::OutputLimitExceeded,
            JudgeResult::RuntimeError,
            JudgeResult::CompileError,
            JudgeResult::InternalError,
        ];
        for pair in ordered.windows(2) {
            assert!(pair[0].severity() < pair[1].severity());
        }

        assert_eq!(JudgeResult::from_c_code(4), Some(JudgeResult::Accepted));
        assert_eq!(
            JudgeResult::from_c_code(5),
            Some(JudgeResult::PresentationError)
        );
        assert_eq!(JudgeResult::from_c_code(6), Some(JudgeResult::WrongAnswer));
        assert_eq!(
            JudgeResult::from_c_code(7),
            Some(JudgeResult::TimeLimitExceeded)
        );
        assert_eq!(
            JudgeResult::from_c_code(8),
            Some(JudgeResult::MemoryLimitExceeded)
        );
        assert_eq!(
            JudgeResult::from_c_code(9),
            Some(JudgeResult::OutputLimitExceeded)
        );
        assert_eq!(
            JudgeResult::from_c_code(10),
            Some(JudgeResult::RuntimeError)
        );
        assert_eq!(
            JudgeResult::from_c_code(11),
            Some(JudgeResult::CompileError)
        );
        assert_eq!(JudgeResult::from_c_code(0), None);
        assert_eq!(JudgeResult::from_c_code(12), None);
    }

    #[test]
    fn captcha_provider_helpers_and_serde() {
        assert_eq!(CaptchaProvider::default(), CaptchaProvider::Image);
        assert!(!CaptchaProvider::None.is_enabled());
        assert!(CaptchaProvider::Image.is_enabled());
        assert!(CaptchaProvider::Turnstile.is_enabled());

        for p in [
            CaptchaProvider::None,
            CaptchaProvider::Image,
            CaptchaProvider::Turnstile,
        ] {
            assert_eq!(CaptchaProvider::parse(p.as_str()), Some(p));
            let s = serde_json::to_string(&p).unwrap();
            let decoded: CaptchaProvider = serde_json::from_str(&s).unwrap();
            assert_eq!(decoded, p);
        }
        assert_eq!(
            CaptchaProvider::parse(" TURNSTILE "),
            Some(CaptchaProvider::Turnstile)
        );
        assert_eq!(CaptchaProvider::parse("recaptcha"), None);
    }

    #[test]
    fn problem_samples_validation_and_normalization() {
        let (list, sin, sout) = normalize_problem_samples(None, "1 2\n", "3\n").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].input, "1 2\n");
        assert_eq!(list[0].output, "3\n");
        assert_eq!(sin, "1 2\n");
        assert_eq!(sout, "3\n");

        let (empty, esin, esout) = normalize_problem_samples(None, "", "").unwrap();
        assert!(empty.is_empty());
        assert!(esin.is_empty() && esout.is_empty());

        let multi = vec![
            ProblemSample {
                input: "1 2".into(),
                output: "3".into(),
                explanation: "sum".into(),
            },
            ProblemSample {
                input: "10 20".into(),
                output: "30".into(),
                explanation: String::new(),
            },
        ];
        let (list2, sin2, sout2) = normalize_problem_samples(Some(multi), "old", "old").unwrap();
        assert_eq!(list2.len(), 2);
        assert_eq!(sin2, "1 2");
        assert_eq!(sout2, "3");

        // Reject empty item
        assert!(validate_problem_samples(&[ProblemSample {
            input: String::new(),
            output: String::new(),
            explanation: "   ".into(),
        }])
        .is_err());

        // Reject > 20 items
        let too_many: Vec<ProblemSample> = (0..21)
            .map(|i| ProblemSample {
                input: i.to_string(),
                output: i.to_string(),
                explanation: String::new(),
            })
            .collect();
        assert!(validate_problem_samples(&too_many).is_err());

        // Reject > 512 KB total
        let huge: Vec<ProblemSample> = (0..10)
            .map(|_| ProblemSample {
                input: "a".repeat(60_000),
                output: "b".repeat(1000),
                explanation: String::new(),
            })
            .collect();
        assert!(validate_problem_samples(&huge).is_err());
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct JudgeCaseDetail {
    pub case: String,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_points: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SubmissionEvent {
    pub id: i64,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub pass_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_max: Option<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtask_scores: Vec<crate::judge_protocol::SubtaskResult>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProblemSample {
    pub input: String,
    pub output: String,
    #[serde(default)]
    pub explanation: String,
}

pub const MAX_PROBLEM_SAMPLES: usize = 20;
pub const MAX_SAMPLE_IO_BYTES: usize = 65_536;
pub const MAX_SAMPLE_EXPLANATION_CHARS: usize = 2_000;
pub const MAX_PROBLEM_SAMPLES_TOTAL_BYTES: usize = 524_288;

/// Validate structured problem samples (count, per-sample size, total payload size).
pub fn validate_problem_samples(samples: &[ProblemSample]) -> Result<(), AppError> {
    if samples.len() > MAX_PROBLEM_SAMPLES {
        return Err(AppError::validation(
            format!("单题最多支持 {} 组样例", MAX_PROBLEM_SAMPLES),
            None,
        ));
    }
    let mut total_bytes: usize = 0;
    for (idx, s) in samples.iter().enumerate() {
        if s.input.is_empty() && s.output.is_empty() && s.explanation.trim().is_empty() {
            return Err(AppError::validation(
                format!("第 {} 组样例输入、输出和说明不能同时为空", idx + 1),
                None,
            ));
        }
        if s.input.len() > MAX_SAMPLE_IO_BYTES {
            return Err(AppError::validation(
                format!("第 {} 组样例输入不能超过 64 KB", idx + 1),
                None,
            ));
        }
        if s.output.len() > MAX_SAMPLE_IO_BYTES {
            return Err(AppError::validation(
                format!("第 {} 组样例输出不能超过 64 KB", idx + 1),
                None,
            ));
        }
        if s.explanation.chars().count() > MAX_SAMPLE_EXPLANATION_CHARS {
            return Err(AppError::validation(
                format!(
                    "第 {} 组样例说明不能超过 {} 个字符",
                    idx + 1,
                    MAX_SAMPLE_EXPLANATION_CHARS
                ),
                None,
            ));
        }
        total_bytes = total_bytes
            .saturating_add(s.input.len())
            .saturating_add(s.output.len())
            .saturating_add(s.explanation.len());
    }
    if total_bytes > MAX_PROBLEM_SAMPLES_TOTAL_BYTES {
        return Err(AppError::validation(
            "单题所有样例总大小不能超过 512 KB",
            None,
        ));
    }
    Ok(())
}

/// Normalize structured `samples` and legacy single `sample_input`/`sample_output` fields so both stay in sync.
pub fn normalize_problem_samples(
    samples: Option<Vec<ProblemSample>>,
    sample_input: &str,
    sample_output: &str,
) -> Result<(Vec<ProblemSample>, String, String), AppError> {
    match samples {
        Some(list) => {
            validate_problem_samples(&list)?;
            let (first_in, first_out) = list
                .first()
                .map(|s| (s.input.clone(), s.output.clone()))
                .unwrap_or_default();
            Ok((list, first_in, first_out))
        }
        None => {
            let list = if !sample_input.is_empty() || !sample_output.is_empty() {
                vec![ProblemSample {
                    input: sample_input.to_string(),
                    output: sample_output.to_string(),
                    explanation: String::new(),
                }]
            } else {
                Vec::new()
            };
            validate_problem_samples(&list)?;
            Ok((list, sample_input.to_string(), sample_output.to_string()))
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
