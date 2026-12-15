use crate::types::{JudgeCaseDetail, JudgeResult, SubmissionStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JudgeJobType {
    Submission,
    CustomRun,
    TestdataRegen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JudgeStage {
    FetchingData,
    Compiling,
    RunningCase,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct JudgeNodeMetrics {
    pub cpu_pct: f32,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub load_1m: f32,
    pub cache_bytes: u64,
    pub cache_entries: usize,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub uptime_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RunningJobSnapshot {
    pub job_type: JudgeJobType,
    pub job_id: i64,
    pub problem_id: Option<i64>,
    pub language_id: i16,
    pub started_at: DateTime<Utc>,
    pub stage: JudgeStage,
    pub completed_cases: u32,
    pub total_cases: u32,
}

/// How the judge should aggregate per-case results into a submission score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScoringMode {
    Acm,
    Oi,
    Leetcode,
    /// Explicit subtask groups supplied in [`SubmissionDispatchPayload::subtasks`].
    Subtask,
}

/// One subtask group: a set of testcase names and the points awarded when the
/// weakest case in the group passes. `depends_on` gates execution on prior groups.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SubtaskSpec {
    pub key: String,
    pub points: i32,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub cases: Vec<String>,
}

/// Per-group outcome reported back to the API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SubtaskResult {
    pub key: String,
    pub points: f64,
    pub max_points: i32,
    pub solved: bool,
    pub depends_on_met: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionDispatchPayload {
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
    /// Explicit aggregation mode. `None` falls back to the legacy `JUDGE_OI_MODE`
    /// environment variable for one release.
    #[serde(default)]
    pub scoring_mode: Option<ScoringMode>,
    /// Explicit subtask configuration; empty means flat scoring / prefix inference.
    #[serde(default)]
    pub subtasks: Vec<SubtaskSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestdataRegenDispatchPayload {
    pub id: i64,
    pub problem_id: i64,
    pub input_name: String,
    pub language_id: i16,
    pub source: String,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub testdata_sha256: Option<String>,
    pub judge_attempts: i32,
    /// Hard cap for generated stdout (16 MiB).
    pub max_output_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestdataRegenOutcome {
    pub id: i64,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
    pub output: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRunDispatchPayload {
    pub id: i64,
    pub user_id: i64,
    pub language_id: i16,
    pub source: String,
    pub input_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionJudgeOutcome {
    pub submission_id: i64,
    pub problem_id: i64,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
    pub pass_rate: Option<f64>,
    pub judge_detail: Vec<JudgeCaseDetail>,
    #[serde(default)]
    pub score: f64,
    #[serde(default)]
    pub score_max: i32,
    #[serde(default)]
    pub subtasks: Vec<SubtaskResult>,
    pub compile_output: Option<String>,
    pub runtime_output: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRunOutcome {
    pub id: i64,
    pub result: JudgeResult,
    pub time_ms: i32,
    pub memory_kb: i32,
    pub stdout_text: Option<String>,
    pub stderr_text: Option<String>,
    pub compile_output: Option<String>,
    pub error_message: Option<String>,
}

/// Messages sent from `hgoj-judge` to `hgoj-api` (`JudgeHub`) over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JudgeToHub {
    Hello {
        node_id: String,
        display_name: String,
        hostname: String,
        version: String,
        max_concurrency: usize,
        supported_languages: Vec<i16>,
        /// `(problem_id, testdata_sha256)` pairs (Vec instead of HashMap<i64,_> for serde internal-tag compatibility)
        cached_problems: Vec<(i64, String)>,
    },
    Heartbeat {
        active_jobs: usize,
        metrics: JudgeNodeMetrics,
        running_jobs: Vec<RunningJobSnapshot>,
    },
    JobAck {
        job_type: JudgeJobType,
        job_id: i64,
        dispatch_token: String,
    },
    JobReject {
        job_type: JudgeJobType,
        job_id: i64,
        dispatch_token: String,
        reason: String,
    },
    JobProgress {
        job_type: JudgeJobType,
        job_id: i64,
        dispatch_token: String,
        stage: JudgeStage,
        completed_cases: u32,
        total_cases: u32,
        latest_case: Option<JudgeCaseDetail>,
    },
    SubmissionFinished {
        submission_id: i64,
        dispatch_token: String,
        outcome: SubmissionJudgeOutcome,
    },
    CustomRunFinished {
        run_id: i64,
        dispatch_token: String,
        outcome: CustomRunOutcome,
    },
    TestdataRegenFinished {
        job_id: i64,
        dispatch_token: String,
        outcome: TestdataRegenOutcome,
    },
    CacheUpdated {
        problem_id: i64,
        testdata_sha256: String,
        evicted_problem_ids: Vec<i64>,
    },
}

/// Messages sent from `hgoj-api` (`JudgeHub`) to `hgoj-judge` over WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HubToJudge {
    Welcome {
        api_instance_id: String,
        heartbeat_interval_secs: u64,
        draining: bool,
    },
    DispatchSubmission {
        dispatch_token: String,
        job: SubmissionDispatchPayload,
    },
    DispatchCustomRun {
        dispatch_token: String,
        job: CustomRunDispatchPayload,
    },
    DispatchTestdataRegen {
        dispatch_token: String,
        job: TestdataRegenDispatchPayload,
    },
    CancelJob {
        job_type: JudgeJobType,
        job_id: i64,
        dispatch_token: String,
    },
    SetDraining {
        draining: bool,
    },
    ForceDisconnect {
        reason: String,
    },
}

/// Cross-replica dispatch hint broadcast over Redis Pub/Sub (`hgoj:dispatch`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchHint {
    pub job_type: JudgeJobType,
    pub problem_id: Option<i64>,
    pub testdata_sha256: Option<String>,
    pub language_id: Option<i16>,
    pub priority: i16,
}

/// Cross-replica admin control command over Redis Pub/Sub (`hgoj:judge_control`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum JudgeControlCommand {
    Drain {
        node_id: String,
        draining: bool,
    },
    Disconnect {
        node_id: String,
        reason: String,
    },
    CancelJob {
        node_id: String,
        job_type: JudgeJobType,
        job_id: i64,
        dispatch_token: String,
    },
}

/// Live custom run event pushed over Redis (`hgoj:run_events`) -> SSE (`/api/v1/runs/{id}/events`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomRunEvent {
    pub id: i64,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub time_ms: Option<i32>,
    pub memory_kb: Option<i32>,
    pub stdout_text: Option<String>,
    pub stderr_text: Option<String>,
    pub compile_output: Option<String>,
    pub error_message: Option<String>,
}

/// Ephemeral runtime telemetry stored in Redis (`hgoj:node:rt:{node_id}`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JudgeNodeRuntime {
    pub node_id: String,
    pub api_instance_id: String,
    pub status: crate::types::JudgeNodeStatus,
    pub max_concurrency: usize,
    pub active_jobs: usize,
    pub metrics: JudgeNodeMetrics,
    pub running_jobs: Vec<RunningJobSnapshot>,
    pub last_heartbeat_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_with_cached_problems_roundtrips_json() {
        let msg = JudgeToHub::Hello {
            node_id: "judge-1".into(),
            display_name: "Judge 1".into(),
            hostname: "host-1".into(),
            version: "3.0.0".into(),
            max_concurrency: 4,
            supported_languages: vec![0, 1, 6],
            cached_problems: vec![(1, "abc".into()), (42, "def".into())],
        };
        let json = serde_json::to_string(&msg).unwrap();
        let decoded: JudgeToHub = serde_json::from_str(&json).unwrap();
        match decoded {
            JudgeToHub::Hello {
                cached_problems, ..
            } => {
                assert_eq!(cached_problems.len(), 2);
                assert_eq!(cached_problems[1], (42, "def".to_string()));
            }
            _ => panic!("expected Hello"),
        }
    }

    #[test]
    fn all_protocol_messages_roundtrip_json() {
        let now = Utc::now();
        let case_detail = JudgeCaseDetail {
            case: "01".into(),
            result: JudgeResult::Accepted,
            time_ms: 12,
            memory_kb: 1024,
            subtask: None,
            points: None,
            max_points: None,
        };

        let to_hub_msgs = vec![
            JudgeToHub::Heartbeat {
                active_jobs: 1,
                metrics: JudgeNodeMetrics {
                    cpu_pct: 25.5,
                    mem_used_mb: 512,
                    mem_total_mb: 2048,
                    load_1m: 0.75,
                    cache_bytes: 4096,
                    cache_entries: 2,
                    cache_hits: 10,
                    cache_misses: 1,
                    uptime_sec: 120,
                },
                running_jobs: vec![RunningJobSnapshot {
                    job_type: JudgeJobType::Submission,
                    job_id: 99,
                    problem_id: Some(1001),
                    language_id: 1,
                    started_at: now,
                    stage: JudgeStage::RunningCase,
                    completed_cases: 3,
                    total_cases: 10,
                }],
            },
            JudgeToHub::JobAck {
                job_type: JudgeJobType::Submission,
                job_id: 10,
                dispatch_token: "tok-1".into(),
            },
            JudgeToHub::JobReject {
                job_type: JudgeJobType::CustomRun,
                job_id: 11,
                dispatch_token: "tok-2".into(),
                reason: "draining".into(),
            },
            JudgeToHub::JobProgress {
                job_type: JudgeJobType::Submission,
                job_id: 10,
                dispatch_token: "tok-1".into(),
                stage: JudgeStage::Compiling,
                completed_cases: 0,
                total_cases: 5,
                latest_case: Some(case_detail.clone()),
            },
            JudgeToHub::SubmissionFinished {
                submission_id: 10,
                dispatch_token: "tok-1".into(),
                outcome: SubmissionJudgeOutcome {
                    submission_id: 10,
                    problem_id: 1001,
                    result: JudgeResult::Accepted,
                    time_ms: 12,
                    memory_kb: 1024,
                    pass_rate: Some(1.0),
                    judge_detail: vec![case_detail],
                    score: 100.0,
                    score_max: 100,
                    subtasks: vec![],
                    compile_output: None,
                    runtime_output: None,
                    error_message: None,
                },
            },
            JudgeToHub::CustomRunFinished {
                run_id: 22,
                dispatch_token: "tok-run".into(),
                outcome: CustomRunOutcome {
                    id: 22,
                    result: JudgeResult::Accepted,
                    time_ms: 5,
                    memory_kb: 512,
                    stdout_text: Some("42\n".into()),
                    stderr_text: None,
                    compile_output: None,
                    error_message: None,
                },
            },
            JudgeToHub::CacheUpdated {
                problem_id: 1001,
                testdata_sha256: "deadbeef".into(),
                evicted_problem_ids: vec![1000],
            },
        ];

        for msg in to_hub_msgs {
            let s = serde_json::to_string(&msg).unwrap();
            let _: JudgeToHub = serde_json::from_str(&s).unwrap();
        }

        let from_hub_msgs = vec![
            HubToJudge::Welcome {
                api_instance_id: "api-1".into(),
                heartbeat_interval_secs: 5,
                draining: false,
            },
            HubToJudge::DispatchSubmission {
                dispatch_token: "tok-s".into(),
                job: SubmissionDispatchPayload {
                    id: 1,
                    user_id: 2,
                    problem_id: 3,
                    contest_id: Some(4),
                    language_id: 21,
                    source: "fn main() {}".into(),
                    time_limit_ms: 1000,
                    memory_limit_kb: 65536,
                    is_special_judge: false,
                    spj_type: "hustoj".into(),
                    spj_sha256: None,
                    testdata_sha256: Some("abc".into()),
                    judge_attempts: 1,
                    scoring_mode: Some(ScoringMode::Subtask),
                    subtasks: vec![SubtaskSpec {
                        key: "sub1".into(),
                        points: 30,
                        depends_on: vec![],
                        cases: vec!["sub1.01".into()],
                    }],
                },
            },
            HubToJudge::DispatchCustomRun {
                dispatch_token: "tok-r".into(),
                job: CustomRunDispatchPayload {
                    id: 7,
                    user_id: 2,
                    language_id: 6,
                    source: "print(1)".into(),
                    input_text: "".into(),
                },
            },
            HubToJudge::CancelJob {
                job_type: JudgeJobType::Submission,
                job_id: 1,
                dispatch_token: "tok-s".into(),
            },
            HubToJudge::SetDraining { draining: true },
            HubToJudge::ForceDisconnect {
                reason: "kicked".into(),
            },
        ];

        for msg in from_hub_msgs {
            let s = serde_json::to_string(&msg).unwrap();
            let _: HubToJudge = serde_json::from_str(&s).unwrap();
        }

        let controls = vec![
            JudgeControlCommand::Drain {
                node_id: "n1".into(),
                draining: true,
            },
            JudgeControlCommand::Disconnect {
                node_id: "n1".into(),
                reason: "maint".into(),
            },
            JudgeControlCommand::CancelJob {
                node_id: "n1".into(),
                job_type: JudgeJobType::CustomRun,
                job_id: 7,
                dispatch_token: "t".into(),
            },
        ];
        for c in controls {
            let s = serde_json::to_string(&c).unwrap();
            let _: JudgeControlCommand = serde_json::from_str(&s).unwrap();
        }

        let hint = DispatchHint {
            job_type: JudgeJobType::Submission,
            problem_id: Some(1001),
            testdata_sha256: Some("abc".into()),
            language_id: Some(1),
            priority: 10,
        };
        let _: DispatchHint = serde_json::from_str(&serde_json::to_string(&hint).unwrap()).unwrap();

        let rt = JudgeNodeRuntime {
            node_id: "n1".into(),
            api_instance_id: "api-1".into(),
            status: crate::types::JudgeNodeStatus::Online,
            max_concurrency: 4,
            active_jobs: 0,
            metrics: JudgeNodeMetrics::default(),
            running_jobs: vec![],
            last_heartbeat_at: now,
        };
        let _: JudgeNodeRuntime =
            serde_json::from_str(&serde_json::to_string(&rt).unwrap()).unwrap();
    }
}
