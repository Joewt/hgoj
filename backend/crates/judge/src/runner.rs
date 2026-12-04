use crate::compare::compare_files;
use crate::testdata::{load_problem_dir_testdata, subtask_prefix};
use anyhow::{bail, Context, Result};
use hgoj_domain::language::{LANG_JAVA, LANG_PYTHON};
use hgoj_domain::{
    CustomRunDispatchPayload, CustomRunOutcome, JudgeCaseDetail, JudgeResult, JudgeStage,
    LanguageSpec, SubmissionDispatchPayload, SubmissionJudgeOutcome,
};
use hgoj_sandbox::compile::compile_command;
use hgoj_sandbox::{
    run_sandboxed, run_spj, truncate_utf8, RunRequest, RunStatus, SandboxConfig,
    MAX_DIAGNOSTIC_BYTES,
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct JudgeRunnerConfig {
    pub work_root_dir: PathBuf,
    pub sandbox: SandboxConfig,
    pub oi_mode: bool,
    pub use_max_time: bool,
    /// Circuit breaker for cumulative execution time across all testcases (protects against multi-case TLE DoS).
    pub max_total_time_ms: i32,
}

pub fn execute_judge_job<F>(
    cfg: &JudgeRunnerConfig,
    problem_data_dir: &Path,
    job: &SubmissionDispatchPayload,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<SubmissionJudgeOutcome>
where
    F: FnMut(JudgeStage, u32, u32, Option<JudgeCaseDetail>),
{
    let Some(lang) = LanguageSpec::by_id(job.language_id) else {
        return Ok(internal_err(
            job,
            format!("不支持的语言 ID: {}", job.language_id),
        ));
    };

    let run_dir = cfg
        .work_root_dir
        .join(format!("run_{}_{}", job.id, job.judge_attempts));
    if run_dir.exists() {
        let _ = std::fs::remove_dir_all(&run_dir);
    }
    std::fs::create_dir_all(&run_dir)
        .with_context(|| format!("failed to create workdir {:?}", run_dir))?;

    let _cleanup = DirCleanup(run_dir.clone());

    #[cfg(unix)]
    prepare_dir_permissions(&run_dir, cfg.sandbox.judge_uid, cfg.sandbox.judge_gid);

    // 1. Write source file
    let source_path = run_dir.join(lang.source_file);
    std::fs::write(&source_path, job.source.as_bytes())?;

    if cancel.load(Ordering::Relaxed) {
        bail!("job cancelled");
    }

    // 2. Compile (protected by compile-time Landlock & rlimits)
    if let Some(compile_cmd) = lang.compile_cmd {
        on_progress(JudgeStage::Compiling, 0, 0, None);
        let outcome = compile_command(&run_dir, compile_cmd, lang.compile_time_limit_sec)?;
        if !outcome.success {
            info!(submission_id = job.id, lang = lang.code, "Compile Error");
            return Ok(SubmissionJudgeOutcome {
                submission_id: job.id,
                problem_id: job.problem_id,
                result: JudgeResult::CompileError,
                time_ms: 0,
                memory_kb: 0,
                pass_rate: cfg.oi_mode.then_some(0.0),
                judge_detail: vec![],
                compile_output: Some(outcome.output),
                runtime_output: None,
                error_message: None,
            });
        }
    }

    if cancel.load(Ordering::Relaxed) {
        bail!("job cancelled");
    }

    // 3. Load test data from cached problem directory
    let testdata = match load_problem_dir_testdata(
        problem_data_dir,
        job.problem_id,
        job.is_special_judge,
        &job.spj_type,
        job.spj_sha256.as_deref(),
    ) {
        Ok(td) => td,
        Err(e) => {
            warn!(submission_id = job.id, error = %e, "failed to load testdata");
            return Ok(internal_err(job, e.to_string()));
        }
    };

    if testdata.cases.is_empty() {
        return Ok(internal_err(
            job,
            format!("题目 {} 没有可用的 .in/.out 测试用例", job.problem_id),
        ));
    }

    let total_cases = testdata.cases.len() as u32;
    let effective_time_limit_ms = job.time_limit_ms.saturating_add(lang.time_bonus_ms);
    let effective_memory_limit_kb = job.memory_limit_kb.saturating_add(lang.memory_bonus_kb);
    let total_time_budget_ms = cfg
        .max_total_time_ms
        .max(effective_time_limit_ms.saturating_mul(5));

    let has_subtasks = testdata
        .cases
        .iter()
        .any(|c| subtask_prefix(&c.name).is_some());
    let mut failed_subtasks: HashSet<String> = HashSet::new();
    let mut case_scores: Vec<(String, f64)> = Vec::with_capacity(testdata.cases.len());

    let mut details = Vec::with_capacity(testdata.cases.len());
    let mut final_result = JudgeResult::Accepted;
    let mut total_or_max_time_ms: i32 = 0;
    let mut cumulative_time_ms: i32 = 0;
    let mut max_memory_kb: i32 = 0;
    let mut runtime_output: Option<String> = None;

    for (idx, tc) in testdata.cases.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            bail!("job cancelled");
        }

        if has_subtasks {
            if let Some(sub) = subtask_prefix(&tc.name) {
                if failed_subtasks.contains(sub) {
                    case_scores.push((tc.name.clone(), 0.0));
                    continue;
                }
            }
        }

        if cumulative_time_ms >= total_time_budget_ms
            && final_result == JudgeResult::TimeLimitExceeded
        {
            case_scores.push((tc.name.clone(), 0.0));
            continue;
        }

        let local_in = run_dir.join("data.in");
        let local_out = run_dir.join("user.out");
        let local_err = run_dir.join("error.out");

        std::fs::copy(&tc.in_path, &local_in)?;
        let _ = std::fs::remove_file(&local_out);
        let _ = std::fs::remove_file(&local_err);

        let max_output_bytes = if job.is_special_judge {
            64 * 1024 * 1024
        } else {
            tc.out_size
                .saturating_mul(2)
                .saturating_add(1024)
                .max(64 * 1024)
        };

        let req = RunRequest {
            work_dir: run_dir.clone(),
            cmd: lang.run_cmd.iter().map(|s| (*s).to_string()).collect(),
            input_path: local_in.clone(),
            output_path: local_out.clone(),
            error_path: local_err.clone(),
            time_limit_ms: effective_time_limit_ms,
            memory_limit_kb: effective_memory_limit_kb,
            max_output_bytes,
            memory_mode: lang.memory_mode,
            language_id: lang.id,
            relaxed_as: lang.relaxed_as,
            max_procs: lang.max_procs,
        };

        let run_out = run_sandboxed(&cfg.sandbox, &req)?;
        let stderr_bytes = std::fs::read(&local_err).unwrap_or_default();
        let stderr_text = truncate_utf8(&stderr_bytes, MAX_DIAGNOSTIC_BYTES);

        let mut case_result = match run_out.status {
            RunStatus::Ok => JudgeResult::Accepted,
            RunStatus::TimeLimitExceeded => JudgeResult::TimeLimitExceeded,
            RunStatus::MemoryLimitExceeded => JudgeResult::MemoryLimitExceeded,
            RunStatus::OutputLimitExceeded => JudgeResult::OutputLimitExceeded,
            RunStatus::RuntimeError => JudgeResult::RuntimeError,
        };

        if case_result == JudgeResult::Accepted || case_result == JudgeResult::RuntimeError {
            if lang.id == LANG_JAVA {
                if stderr_text.contains("OutOfMemoryError") {
                    case_result = JudgeResult::MemoryLimitExceeded;
                } else if stderr_text.contains("Exception") || stderr_text.contains("Error") {
                    case_result = JudgeResult::RuntimeError;
                }
            } else if lang.id == LANG_PYTHON {
                if stderr_text.contains("MemoryError") {
                    case_result = JudgeResult::MemoryLimitExceeded;
                } else if stderr_text.contains("Traceback") {
                    case_result = JudgeResult::RuntimeError;
                }
            }
        }

        let mut case_score: f64 = 0.0;
        if case_result == JudgeResult::Accepted {
            if let Some((spj_bin, spj_mode)) = &testdata.spj_bin {
                let spj_out = run_spj(
                    &cfg.sandbox,
                    spj_bin,
                    *spj_mode,
                    &tc.in_path,
                    &tc.out_path,
                    &local_out,
                    &run_dir,
                    10,
                )?;
                if spj_out.accepted {
                    case_result = JudgeResult::Accepted;
                    case_score = 1.0;
                } else {
                    case_result = JudgeResult::WrongAnswer;
                    case_score = spj_out.partial_score.unwrap_or(0.0);
                }
            } else {
                case_result = compare_files(&tc.out_path, &local_out)?;
                if case_result == JudgeResult::Accepted {
                    case_score = 1.0;
                }
            }
        }

        if case_result != JudgeResult::Accepted {
            if let Some(sub) = subtask_prefix(&tc.name) {
                failed_subtasks.insert(sub.to_string());
            }
        }
        case_scores.push((tc.name.clone(), case_score));

        if case_result == JudgeResult::RuntimeError && runtime_output.is_none() {
            let mut diag = String::new();
            if let Some(note) = &run_out.note {
                diag.push_str(note);
            }
            if !stderr_text.trim().is_empty() {
                if !diag.is_empty() {
                    diag.push('\n');
                }
                diag.push_str(&stderr_text);
            }
            if !diag.is_empty() {
                runtime_output = Some(truncate_utf8(diag.as_bytes(), MAX_DIAGNOSTIC_BYTES));
            }
        }

        cumulative_time_ms = cumulative_time_ms.saturating_add(run_out.time_ms.max(1));
        if cfg.use_max_time {
            total_or_max_time_ms = total_or_max_time_ms.max(run_out.time_ms);
        } else {
            total_or_max_time_ms = total_or_max_time_ms.saturating_add(run_out.time_ms);
        }
        max_memory_kb = max_memory_kb.max(run_out.memory_kb);

        if case_result != JudgeResult::Accepted && case_result.severity() > final_result.severity()
        {
            final_result = case_result;
        }

        let detail = JudgeCaseDetail {
            case: tc.name.clone(),
            result: case_result,
            time_ms: run_out.time_ms,
            memory_kb: run_out.memory_kb,
        };
        details.push(detail.clone());
        on_progress(
            JudgeStage::RunningCase,
            (idx + 1) as u32,
            total_cases,
            Some(detail),
        );

        if !cfg.oi_mode && case_result != JudgeResult::Accepted {
            break;
        }
    }

    let pass_rate = if cfg.oi_mode {
        Some(aggregate_pass_rate(&case_scores, has_subtasks))
    } else {
        None
    };

    info!(
        submission_id = job.id,
        problem_id = job.problem_id,
        lang = lang.code,
        result = ?final_result,
        time_ms = total_or_max_time_ms,
        memory_kb = max_memory_kb,
        cases = details.len(),
        "Finished judging submission"
    );

    Ok(SubmissionJudgeOutcome {
        submission_id: job.id,
        problem_id: job.problem_id,
        result: final_result,
        time_ms: total_or_max_time_ms,
        memory_kb: max_memory_kb,
        pass_rate,
        judge_detail: details,
        compile_output: None,
        runtime_output,
        error_message: None,
    })
}

/// Execute an online Custom Input self-test inside the hardened sandbox.
pub fn execute_custom_run(
    cfg: &JudgeRunnerConfig,
    run: &CustomRunDispatchPayload,
) -> Result<CustomRunOutcome> {
    let Some(lang) = LanguageSpec::by_id(run.language_id) else {
        return Ok(CustomRunOutcome {
            id: run.id,
            result: JudgeResult::InternalError,
            time_ms: 0,
            memory_kb: 0,
            stdout_text: None,
            stderr_text: None,
            compile_output: None,
            error_message: Some(format!("不支持的语言 ID: {}", run.language_id)),
        });
    };

    let run_dir = cfg.work_root_dir.join(format!("run_custom_{}", run.id));
    if run_dir.exists() {
        let _ = std::fs::remove_dir_all(&run_dir);
    }
    std::fs::create_dir_all(&run_dir)?;
    let _cleanup = DirCleanup(run_dir.clone());

    #[cfg(unix)]
    prepare_dir_permissions(&run_dir, cfg.sandbox.judge_uid, cfg.sandbox.judge_gid);

    std::fs::write(run_dir.join(lang.source_file), run.source.as_bytes())?;

    if let Some(compile_cmd) = lang.compile_cmd {
        let outcome = compile_command(&run_dir, compile_cmd, lang.compile_time_limit_sec)?;
        if !outcome.success {
            return Ok(CustomRunOutcome {
                id: run.id,
                result: JudgeResult::CompileError,
                time_ms: 0,
                memory_kb: 0,
                stdout_text: None,
                stderr_text: None,
                compile_output: Some(outcome.output),
                error_message: None,
            });
        }
    }

    let in_path = run_dir.join("data.in");
    let out_path = run_dir.join("user.out");
    let err_path = run_dir.join("error.out");
    std::fs::write(&in_path, run.input_text.as_bytes())?;

    let req = RunRequest {
        work_dir: run_dir.clone(),
        cmd: lang.run_cmd.iter().map(|s| (*s).to_string()).collect(),
        input_path: in_path,
        output_path: out_path.clone(),
        error_path: err_path.clone(),
        time_limit_ms: 2000 + lang.time_bonus_ms,
        memory_limit_kb: 262_144 + lang.memory_bonus_kb,
        max_output_bytes: 256 * 1024,
        memory_mode: lang.memory_mode,
        language_id: lang.id,
        relaxed_as: lang.relaxed_as,
        max_procs: lang.max_procs,
    };

    let run_out = run_sandboxed(&cfg.sandbox, &req)?;
    let stdout_bytes = std::fs::read(&out_path).unwrap_or_default();
    let stderr_bytes = std::fs::read(&err_path).unwrap_or_default();

    let result = match run_out.status {
        RunStatus::Ok => JudgeResult::Accepted,
        RunStatus::TimeLimitExceeded => JudgeResult::TimeLimitExceeded,
        RunStatus::MemoryLimitExceeded => JudgeResult::MemoryLimitExceeded,
        RunStatus::OutputLimitExceeded => JudgeResult::OutputLimitExceeded,
        RunStatus::RuntimeError => JudgeResult::RuntimeError,
    };

    Ok(CustomRunOutcome {
        id: run.id,
        result,
        time_ms: run_out.time_ms,
        memory_kb: run_out.memory_kb,
        stdout_text: Some(truncate_utf8(&stdout_bytes, MAX_DIAGNOSTIC_BYTES)),
        stderr_text: if stderr_bytes.is_empty() {
            run_out.note
        } else {
            Some(truncate_utf8(&stderr_bytes, MAX_DIAGNOSTIC_BYTES))
        },
        compile_output: None,
        error_message: None,
    })
}

pub fn aggregate_pass_rate(case_scores: &[(String, f64)], has_subtasks: bool) -> f64 {
    if case_scores.is_empty() {
        return 0.0;
    }
    if !has_subtasks {
        let sum: f64 = case_scores.iter().map(|(_, s)| *s).sum();
        return (sum / (case_scores.len() as f64)).clamp(0.0, 1.0);
    }

    let mut groups: BTreeMap<String, f64> = BTreeMap::new();
    for (name, score) in case_scores {
        let key = subtask_prefix(name).unwrap_or(name).to_string();
        groups
            .entry(key)
            .and_modify(|min_s| {
                if *score < *min_s {
                    *min_s = *score;
                }
            })
            .or_insert(*score);
    }
    if groups.is_empty() {
        return 0.0;
    }
    let sum: f64 = groups.values().sum();
    (sum / (groups.len() as f64)).clamp(0.0, 1.0)
}

fn internal_err(job: &SubmissionDispatchPayload, message: String) -> SubmissionJudgeOutcome {
    SubmissionJudgeOutcome {
        submission_id: job.id,
        problem_id: job.problem_id,
        result: JudgeResult::InternalError,
        time_ms: 0,
        memory_kb: 0,
        pass_rate: None,
        judge_detail: vec![],
        compile_output: None,
        runtime_output: None,
        error_message: Some(message),
    }
}

#[cfg(unix)]
fn prepare_dir_permissions(dir: &Path, uid: u32, gid: u32) {
    use std::ffi::CString;
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
    if unsafe { libc::geteuid() } == 0 {
        if let Some(s) = dir.to_str() {
            if let Ok(c) = CString::new(s) {
                unsafe {
                    libc::chown(c.as_ptr(), uid, gid);
                }
            }
        }
    }
}

struct DirCleanup(PathBuf);

impl Drop for DirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtask_bundled_scoring_penalizes_partial_group_failure() {
        let scores = vec![
            ("sub1.01".to_string(), 1.0),
            ("sub1.02".to_string(), 0.0),
            ("sub2.01".to_string(), 1.0),
            ("sub2.02".to_string(), 1.0),
        ];
        let rate = aggregate_pass_rate(&scores, true);
        assert!((rate - 0.5).abs() < 1e-6, "expected 0.5, got {}", rate);
    }

    #[test]
    fn flat_oi_scoring_averages_all_cases() {
        let scores = vec![
            ("01".to_string(), 1.0),
            ("02".to_string(), 0.5),
            ("03".to_string(), 0.0),
        ];
        let rate = aggregate_pass_rate(&scores, false);
        assert!((rate - 0.5).abs() < 1e-6);
    }

    #[test]
    fn aggregate_pass_rate_empty_and_dir_cleanup_and_internal_err() {
        assert_eq!(aggregate_pass_rate(&[], false), 0.0);
        assert_eq!(aggregate_pass_rate(&[], true), 0.0);

        let dir = std::env::temp_dir().join(format!("hgoj-cleanup-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(dir.exists());
        {
            let _guard = DirCleanup(dir.clone());
        }
        assert!(!dir.exists());

        let job = SubmissionDispatchPayload {
            id: 77,
            user_id: 1,
            problem_id: 1001,
            contest_id: None,
            language_id: 1,
            source: String::new(),
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            spj_type: "hustoj".into(),
            spj_sha256: None,
            testdata_sha256: None,
            judge_attempts: 1,
        };
        let err = internal_err(&job, "boom".into());
        assert_eq!(err.submission_id, 77);
        assert_eq!(err.problem_id, 1001);
        assert_eq!(err.result, JudgeResult::InternalError);
        assert_eq!(err.error_message.as_deref(), Some("boom"));
    }
}
