use crate::compare::compare_files;
use crate::testdata::load_problem_testdata;
use anyhow::{Context, Result};
use hgoj_db::models::ClaimedJudgeJob;
use hgoj_db::submissions::FinishSubmissionInput;
use hgoj_domain::language::{LANG_JAVA, LANG_PYTHON};
use hgoj_domain::{JudgeCaseDetail, JudgeResult, LanguageSpec};
use hgoj_sandbox::compile::compile_command;
use hgoj_sandbox::{
    run_sandboxed, run_spj, truncate_utf8, RunRequest, RunStatus, SandboxConfig,
    MAX_DIAGNOSTIC_BYTES,
};
use std::path::{Path, PathBuf};
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct JudgeRunnerConfig {
    pub problems_data_dir: PathBuf,
    pub work_root_dir: PathBuf,
    pub sandbox: SandboxConfig,
    pub oi_mode: bool,
    pub use_max_time: bool,
}

pub fn execute_judge_job(
    cfg: &JudgeRunnerConfig,
    job: &ClaimedJudgeJob,
) -> Result<FinishSubmissionInput> {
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

    // 2. Compile (if language has compile step)
    if let Some(compile_cmd) = lang.compile_cmd {
        let outcome = compile_command(&run_dir, compile_cmd, lang.compile_time_limit_sec)?;
        if !outcome.success {
            info!(submission_id = job.id, lang = lang.code, "Compile Error");
            return Ok(FinishSubmissionInput {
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

    // 3. Load test data
    let testdata = match load_problem_testdata(
        &cfg.problems_data_dir,
        job.problem_id,
        job.is_special_judge,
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

    let effective_time_limit_ms = job.time_limit_ms.saturating_add(lang.time_bonus_ms);
    let effective_memory_limit_kb = job.memory_limit_kb.saturating_add(lang.memory_bonus_kb);

    let mut details = Vec::with_capacity(testdata.cases.len());
    let mut final_result = JudgeResult::Accepted;
    let mut total_or_max_time_ms: i32 = 0;
    let mut max_memory_kb: i32 = 0;
    let mut passed_cases: usize = 0;
    let mut runtime_output: Option<String> = None;

    for tc in &testdata.cases {
        let local_in = run_dir.join("data.in");
        let local_out = run_dir.join("user.out");
        let local_err = run_dir.join("error.out");

        std::fs::copy(&tc.in_path, &local_in)?;
        let _ = std::fs::remove_file(&local_out);
        let _ = std::fs::remove_file(&local_err);

        // HUSTOJ OLE threshold: 2 * expected_out_size + 1024 (relaxed for SPJ)
        let max_output_bytes = if job.is_special_judge {
            64 * 1024 * 1024
        } else {
            tc.out_size.saturating_mul(2).saturating_add(1024).max(64 * 1024)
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

        // Java / Python runtime error correction (aligned with HUSTOJ semantics)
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

        // Compare output when execution succeeded
        if case_result == JudgeResult::Accepted {
            if let Some(spj_bin) = &testdata.spj_bin {
                let ok = run_spj(
                    &cfg.sandbox,
                    spj_bin,
                    &tc.in_path,
                    &tc.out_path,
                    &local_out,
                    &run_dir,
                    10,
                )?;
                case_result = if ok {
                    JudgeResult::Accepted
                } else {
                    JudgeResult::WrongAnswer
                };
            } else {
                case_result = compare_files(&tc.out_path, &local_out)?;
            }
        }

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

        if cfg.use_max_time {
            total_or_max_time_ms = total_or_max_time_ms.max(run_out.time_ms);
        } else {
            total_or_max_time_ms = total_or_max_time_ms.saturating_add(run_out.time_ms);
        }
        max_memory_kb = max_memory_kb.max(run_out.memory_kb);

        if case_result == JudgeResult::Accepted {
            passed_cases += 1;
        } else if case_result.severity() > final_result.severity() {
            final_result = case_result;
        }

        details.push(JudgeCaseDetail {
            case: tc.name.clone(),
            result: case_result,
            time_ms: run_out.time_ms,
            memory_kb: run_out.memory_kb,
        });

        // In ACM mode, short-circuit on first non-AC testcase.
        if !cfg.oi_mode && case_result != JudgeResult::Accepted {
            break;
        }
    }

    let pass_rate = if cfg.oi_mode {
        Some((passed_cases as f64) / (testdata.cases.len() as f64))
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

    Ok(FinishSubmissionInput {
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

fn internal_err(job: &ClaimedJudgeJob, message: String) -> FinishSubmissionInput {
    FinishSubmissionInput {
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
