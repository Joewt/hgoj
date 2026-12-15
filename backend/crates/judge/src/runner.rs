use crate::compare::compare_files;
use crate::testdata::{load_problem_dir_testdata, subtask_prefix};
use anyhow::{bail, Context, Result};
use hgoj_domain::language::{LANG_JAVA, LANG_PYTHON};
use hgoj_domain::{
    CustomRunDispatchPayload, CustomRunOutcome, JudgeCaseDetail, JudgeResult, JudgeStage,
    LanguageSpec, ScoringMode, SubmissionDispatchPayload, SubmissionJudgeOutcome, SubtaskResult,
    TestdataRegenDispatchPayload, TestdataRegenOutcome,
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
                score: 0.0,
                score_max: compile_error_score_max(job, cfg),
                subtasks: vec![],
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

    let effective_time_limit_ms = job.time_limit_ms.saturating_add(lang.time_bonus_ms);
    let total_time_budget_ms = cfg
        .max_total_time_ms
        .max(effective_time_limit_ms.saturating_mul(5));

    let has_explicit = !job.subtasks.is_empty();
    let mode = job.scoring_mode.unwrap_or(if cfg.oi_mode {
        ScoringMode::Oi
    } else {
        ScoringMode::Acm
    });
    let subtask_mode = mode == ScoringMode::Subtask || has_explicit;

    // Group specification: explicit payload groups win; otherwise infer from name prefix
    // (`subN.case`) with one point per group, matching the legacy OI behaviour.
    let groups: Vec<ScoreGroup> = if has_explicit {
        job.subtasks
            .iter()
            .map(|sp| ScoreGroup {
                key: sp.key.clone(),
                points: sp.points.max(0),
                depends_on: sp.depends_on.clone(),
                cases: sp.cases.clone(),
            })
            .collect()
    } else if subtask_mode {
        let mut by_prefix: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for tc in &testdata.cases {
            let key = subtask_prefix(&tc.name).unwrap_or(&tc.name).to_string();
            by_prefix.entry(key).or_default().push(tc.name.clone());
        }
        by_prefix
            .into_iter()
            .map(|(key, cases)| ScoreGroup {
                key,
                points: 1,
                depends_on: Vec::new(),
                cases,
            })
            .collect()
    } else {
        Vec::new()
    };

    let case_index: BTreeMap<&str, usize> = testdata
        .cases
        .iter()
        .enumerate()
        .map(|(idx, tc)| (tc.name.as_str(), idx))
        .collect();

    let mut assigned: HashSet<usize> = HashSet::new();
    let mut group_case_idx: Vec<Vec<usize>> = Vec::with_capacity(groups.len());
    for group in &groups {
        let mut idxs = Vec::new();
        for name in &group.cases {
            if let Some(&idx) = case_index.get(name.as_str()) {
                if assigned.insert(idx) {
                    idxs.push(idx);
                }
            }
        }
        group_case_idx.push(idxs);
    }
    if subtask_mode && has_explicit {
        let unassigned: Vec<&str> = testdata
            .cases
            .iter()
            .enumerate()
            .filter(|(idx, _)| !assigned.contains(idx))
            .map(|(_, tc)| tc.name.as_str())
            .collect();
        if !unassigned.is_empty() {
            warn!(
                submission_id = job.id,
                problem_id = job.problem_id,
                cases = ?unassigned,
                "unassigned testcases are excluded from subtask scoring"
            );
        }
    }

    let score_max: i32 = if subtask_mode {
        groups.iter().map(|g| g.points.max(0)).sum()
    } else if mode == ScoringMode::Oi {
        100
    } else {
        1
    };

    let mut details = Vec::with_capacity(testdata.cases.len());
    let mut final_result = JudgeResult::Accepted;
    let mut total_or_max_time_ms: i32 = 0;
    let mut cumulative_time_ms: i32 = 0;
    let mut max_memory_kb: i32 = 0;
    let mut runtime_output: Option<String> = None;
    let mut completed_cases: u32 = 0;
    let total_cases = testdata.cases.len() as u32;

    let mut case_scores: Vec<(String, f64)> = Vec::with_capacity(testdata.cases.len());
    let mut subtask_results: Vec<SubtaskResult> = Vec::with_capacity(groups.len());
    let mut group_full: BTreeMap<String, bool> = BTreeMap::new();
    let mut subtask_score_total: f64 = 0.0;

    if subtask_mode {
        let exec_order = topo_order_groups(&groups);
        let mut results_by_idx: Vec<Option<SubtaskResult>> = vec![None; groups.len()];
        for g_idx in exec_order {
            let group = &groups[g_idx];
            if cancel.load(Ordering::Relaxed) {
                bail!("job cancelled");
            }
            let depends_met = group
                .depends_on
                .iter()
                .all(|dep| group_full.get(dep).copied().unwrap_or(false));
            if !depends_met {
                for name in &group.cases {
                    case_scores.push((name.clone(), 0.0));
                }
                results_by_idx[g_idx] = Some(SubtaskResult {
                    key: group.key.clone(),
                    points: 0.0,
                    max_points: group.points,
                    solved: false,
                    depends_on_met: false,
                });
                group_full.insert(group.key.clone(), false);
                continue;
            }

            let mut group_min = 1.0_f64;
            let mut executed = 0usize;
            for &c_idx in &group_case_idx[g_idx] {
                let tc = &testdata.cases[c_idx];
                if cancel.load(Ordering::Relaxed) {
                    bail!("job cancelled");
                }
                if cumulative_time_ms >= total_time_budget_ms
                    && final_result == JudgeResult::TimeLimitExceeded
                {
                    case_scores.push((tc.name.clone(), 0.0));
                    group_min = 0.0;
                    continue;
                }

                let run = run_case(cfg, job, &lang, tc, &testdata, &run_dir)?;
                executed += 1;
                cumulative_time_ms = cumulative_time_ms.saturating_add(run.time_ms.max(1));
                if cfg.use_max_time {
                    total_or_max_time_ms = total_or_max_time_ms.max(run.time_ms);
                } else {
                    total_or_max_time_ms = total_or_max_time_ms.saturating_add(run.time_ms);
                }
                max_memory_kb = max_memory_kb.max(run.memory_kb);
                if run.result == JudgeResult::RuntimeError && runtime_output.is_none() {
                    runtime_output = run.runtime_output.clone();
                }
                if run.result != JudgeResult::Accepted
                    && run.result.severity() > final_result.severity()
                {
                    final_result = run.result;
                }
                group_min = group_min.min(run.score);
                case_scores.push((tc.name.clone(), run.score));

                completed_cases += 1;
                let case_detail = JudgeCaseDetail {
                    subtask: Some(group.key.clone()),
                    points: Some(run.score),
                    max_points: Some(1.0),
                    ..run.detail
                };
                on_progress(
                    JudgeStage::RunningCase,
                    completed_cases,
                    total_cases,
                    Some(case_detail.clone()),
                );
                details.push(case_detail);
            }

            let solved = executed > 0 && group_min >= 1.0 - 1e-9;
            let points = if executed > 0 {
                (group_min * group.points as f64 * 100.0).round() / 100.0
            } else {
                0.0
            };
            subtask_score_total += points;
            group_full.insert(group.key.clone(), solved);
            results_by_idx[g_idx] = Some(SubtaskResult {
                key: group.key.clone(),
                points,
                max_points: group.points,
                solved,
                depends_on_met: true,
            });
        }
        subtask_results.extend(results_by_idx.into_iter().flatten());
    } else {
        for tc in testdata.cases.iter() {
            if cancel.load(Ordering::Relaxed) {
                bail!("job cancelled");
            }
            if cumulative_time_ms >= total_time_budget_ms
                && final_result == JudgeResult::TimeLimitExceeded
            {
                case_scores.push((tc.name.clone(), 0.0));
                continue;
            }

            let run = run_case(cfg, job, &lang, tc, &testdata, &run_dir)?;
            cumulative_time_ms = cumulative_time_ms.saturating_add(run.time_ms.max(1));
            if cfg.use_max_time {
                total_or_max_time_ms = total_or_max_time_ms.max(run.time_ms);
            } else {
                total_or_max_time_ms = total_or_max_time_ms.saturating_add(run.time_ms);
            }
            max_memory_kb = max_memory_kb.max(run.memory_kb);
            if run.result == JudgeResult::RuntimeError && runtime_output.is_none() {
                runtime_output = run.runtime_output.clone();
            }
            if run.result != JudgeResult::Accepted
                && run.result.severity() > final_result.severity()
            {
                final_result = run.result;
            }
            case_scores.push((tc.name.clone(), run.score));

            completed_cases += 1;
            on_progress(
                JudgeStage::RunningCase,
                completed_cases,
                total_cases,
                Some(run.detail.clone()),
            );
            details.push(run.detail.clone());

            if run.result != JudgeResult::Accepted && mode != ScoringMode::Oi {
                break;
            }
        }
    }

    let (score, pass_rate) = if subtask_mode {
        let score = (subtask_score_total * 100.0).round() / 100.0;
        let rate = if score_max > 0 {
            (score / score_max as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (score, Some(rate))
    } else if mode == ScoringMode::Oi {
        let has_prefixes = testdata
            .cases
            .iter()
            .any(|c| subtask_prefix(&c.name).is_some());
        let rate = aggregate_pass_rate(&case_scores, has_prefixes);
        ((rate * 100.0 * 100.0).round() / 100.0, Some(rate))
    } else {
        let accepted = final_result == JudgeResult::Accepted;
        (if accepted { 1.0 } else { 0.0 }, None)
    };

    let full_score = score_max > 0 && score >= score_max as f64 - 1e-9;
    if subtask_mode {
        final_result = if full_score {
            JudgeResult::Accepted
        } else if score > 0.0 {
            JudgeResult::PartiallyAccepted
        } else if final_result == JudgeResult::Accepted {
            JudgeResult::WrongAnswer
        } else {
            final_result
        };
    }

    info!(
        submission_id = job.id,
        problem_id = job.problem_id,
        lang = lang.code,
        result = ?final_result,
        score,
        score_max,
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
        score,
        score_max,
        subtasks: subtask_results,
        compile_output: None,
        runtime_output,
        error_message: None,
    })
}

#[derive(Debug, Clone)]
struct ScoreGroup {
    key: String,
    points: i32,
    depends_on: Vec<String>,
    cases: Vec<String>,
}

/// Deterministic Kahn topological sort over `groups`, preserving original ordinal order as tie-breaker.
/// Any cyclic/unreachable tail is appended in original order so every group still produces a result.
fn topo_order_groups(groups: &[ScoreGroup]) -> Vec<usize> {
    let key_to_idx: BTreeMap<&str, usize> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| (g.key.as_str(), i))
        .collect();
    let mut indegree = vec![0usize; groups.len()];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
    for (i, g) in groups.iter().enumerate() {
        let mut seen = HashSet::new();
        for dep in &g.depends_on {
            if let Some(&dep_idx) = key_to_idx.get(dep.as_str()) {
                if dep_idx != i && seen.insert(dep_idx) {
                    indegree[i] += 1;
                    dependents[dep_idx].push(i);
                }
            }
        }
    }
    // Min-heap by original index for deterministic tie-breaking.
    let mut ready: std::collections::BinaryHeap<std::cmp::Reverse<usize>> = indegree
        .iter()
        .enumerate()
        .filter(|(_, &deg)| deg == 0)
        .map(|(i, _)| std::cmp::Reverse(i))
        .collect();
    let mut order = Vec::with_capacity(groups.len());
    let mut visited = vec![false; groups.len()];
    while let Some(std::cmp::Reverse(idx)) = ready.pop() {
        if visited[idx] {
            continue;
        }
        visited[idx] = true;
        order.push(idx);
        for &next in &dependents[idx] {
            indegree[next] = indegree[next].saturating_sub(1);
            if indegree[next] == 0 {
                ready.push(std::cmp::Reverse(next));
            }
        }
    }
    for (i, &done) in visited.iter().enumerate() {
        if !done {
            order.push(i);
        }
    }
    order
}

struct CaseRun {
    detail: JudgeCaseDetail,
    result: JudgeResult,
    score: f64,
    time_ms: i32,
    memory_kb: i32,
    runtime_output: Option<String>,
}

fn run_case(
    cfg: &JudgeRunnerConfig,
    job: &SubmissionDispatchPayload,
    lang: &LanguageSpec,
    tc: &crate::testdata::TestCase,
    testdata: &crate::testdata::ProblemTestData,
    run_dir: &Path,
) -> Result<CaseRun> {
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
        work_dir: run_dir.to_path_buf(),
        cmd: lang.run_cmd.iter().map(|s| (*s).to_string()).collect(),
        input_path: local_in.clone(),
        output_path: local_out.clone(),
        error_path: local_err.clone(),
        time_limit_ms: job.time_limit_ms.saturating_add(lang.time_bonus_ms),
        memory_limit_kb: job.memory_limit_kb.saturating_add(lang.memory_bonus_kb),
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
                run_dir,
                10,
            )?;
            if spj_out.accepted {
                case_result = JudgeResult::Accepted;
                case_score = 1.0;
            } else {
                case_result = JudgeResult::WrongAnswer;
                case_score = spj_out.partial_score.unwrap_or(0.0).clamp(0.0, 1.0);
            }
        } else {
            case_result = compare_files(&tc.out_path, &local_out)?;
            if case_result == JudgeResult::Accepted {
                case_score = 1.0;
            }
        }
    }

    let mut runtime_output = None;
    if case_result == JudgeResult::RuntimeError {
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

    Ok(CaseRun {
        detail: JudgeCaseDetail {
            case: tc.name.clone(),
            result: case_result,
            time_ms: run_out.time_ms,
            memory_kb: run_out.memory_kb,
            subtask: None,
            points: None,
            max_points: None,
        },
        result: case_result,
        score: case_score,
        time_ms: run_out.time_ms,
        memory_kb: run_out.memory_kb,
        runtime_output,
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

fn compile_error_score_max(job: &SubmissionDispatchPayload, cfg: &JudgeRunnerConfig) -> i32 {
    if !job.subtasks.is_empty() {
        job.subtasks.iter().map(|s| s.points.max(0)).sum()
    } else if cfg.oi_mode || job.scoring_mode == Some(ScoringMode::Oi) {
        100
    } else {
        1
    }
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
        score: 0.0,
        score_max: if !job.subtasks.is_empty() {
            job.subtasks.iter().map(|s| s.points.max(0)).sum()
        } else if job.scoring_mode == Some(ScoringMode::Oi) {
            100
        } else {
            1
        },
        subtasks: vec![],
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

/// Execute a model-solution generator against one input file and return its stdout.
pub fn execute_testdata_regen(
    cfg: &JudgeRunnerConfig,
    problem_dir: &Path,
    job: &TestdataRegenDispatchPayload,
) -> Result<TestdataRegenOutcome> {
    let Some(lang) = LanguageSpec::by_id(job.language_id) else {
        return Ok(TestdataRegenOutcome {
            id: job.id,
            result: JudgeResult::InternalError,
            time_ms: 0,
            memory_kb: 0,
            output: None,
            error_message: Some(format!("不支持的语言 ID: {}", job.language_id)),
        });
    };

    let name = job.input_name.trim();
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.contains("..")
        || !name.ends_with(".in")
    {
        return Ok(TestdataRegenOutcome {
            id: job.id,
            result: JudgeResult::InternalError,
            time_ms: 0,
            memory_kb: 0,
            output: None,
            error_message: Some("输入文件名非法".into()),
        });
    }
    let input_path = problem_dir.join(name);
    let meta = match std::fs::symlink_metadata(&input_path) {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() => m,
        _ => {
            return Ok(TestdataRegenOutcome {
                id: job.id,
                result: JudgeResult::InternalError,
                time_ms: 0,
                memory_kb: 0,
                output: None,
                error_message: Some("输入文件不存在或不是普通文件".into()),
            })
        }
    };
    if meta.len() > 64 * 1024 * 1024 {
        return Ok(TestdataRegenOutcome {
            id: job.id,
            result: JudgeResult::InternalError,
            time_ms: 0,
            memory_kb: 0,
            output: None,
            error_message: Some("输入文件超过 64 MiB".into()),
        });
    }

    let run_dir = cfg
        .work_root_dir
        .join(format!("run_regen_{}_{}", job.id, job.judge_attempts));
    if run_dir.exists() {
        let _ = std::fs::remove_dir_all(&run_dir);
    }
    std::fs::create_dir_all(&run_dir)?;
    let _cleanup = DirCleanup(run_dir.clone());
    #[cfg(unix)]
    prepare_dir_permissions(&run_dir, cfg.sandbox.judge_uid, cfg.sandbox.judge_gid);

    std::fs::write(run_dir.join(lang.source_file), job.source.as_bytes())?;
    if let Some(compile_cmd) = lang.compile_cmd {
        let compiled = compile_command(&run_dir, compile_cmd, lang.compile_time_limit_sec)?;
        if !compiled.success {
            return Ok(TestdataRegenOutcome {
                id: job.id,
                result: JudgeResult::CompileError,
                time_ms: 0,
                memory_kb: 0,
                output: None,
                error_message: Some(compiled.output),
            });
        }
    }

    let local_in = run_dir.join("data.in");
    let local_out = run_dir.join("user.out");
    let local_err = run_dir.join("error.out");
    std::fs::copy(&input_path, &local_in)?;
    let _ = std::fs::remove_file(&local_out);
    let _ = std::fs::remove_file(&local_err);

    let req = RunRequest {
        work_dir: run_dir.clone(),
        cmd: lang.run_cmd.iter().map(|s| (*s).to_string()).collect(),
        input_path: local_in,
        output_path: local_out.clone(),
        error_path: local_err.clone(),
        time_limit_ms: job.time_limit_ms.saturating_add(lang.time_bonus_ms),
        memory_limit_kb: job.memory_limit_kb.saturating_add(lang.memory_bonus_kb),
        max_output_bytes: job.max_output_bytes,
        memory_mode: lang.memory_mode,
        language_id: lang.id,
        relaxed_as: lang.relaxed_as,
        max_procs: lang.max_procs,
    };
    let run_out = run_sandboxed(&cfg.sandbox, &req)?;
    let stdout_bytes = std::fs::read(&local_out).unwrap_or_default();
    let stderr_bytes = std::fs::read(&local_err).unwrap_or_default();
    let result = match run_out.status {
        RunStatus::Ok => JudgeResult::Accepted,
        RunStatus::TimeLimitExceeded => JudgeResult::TimeLimitExceeded,
        RunStatus::MemoryLimitExceeded => JudgeResult::MemoryLimitExceeded,
        RunStatus::OutputLimitExceeded => JudgeResult::OutputLimitExceeded,
        RunStatus::RuntimeError => JudgeResult::RuntimeError,
    };
    let output = if result == JudgeResult::Accepted {
        Some(String::from_utf8_lossy(&stdout_bytes).into_owned())
    } else {
        None
    };
    let error_message = if result == JudgeResult::Accepted {
        None
    } else {
        let text = truncate_utf8(&stderr_bytes, MAX_DIAGNOSTIC_BYTES);
        Some(if text.trim().is_empty() {
            format!("标程运行失败：{result:?}")
        } else {
            text
        })
    };
    Ok(TestdataRegenOutcome {
        id: job.id,
        result,
        time_ms: run_out.time_ms,
        memory_kb: run_out.memory_kb,
        output,
        error_message,
    })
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
            scoring_mode: None,
            subtasks: vec![],
        };
        let err = internal_err(&job, "boom".into());
        assert_eq!(err.submission_id, 77);
        assert_eq!(err.problem_id, 1001);
        assert_eq!(err.result, JudgeResult::InternalError);
        assert_eq!(err.error_message.as_deref(), Some("boom"));
    }

    #[test]
    fn topo_order_groups_respects_reverse_declared_dependencies() {
        let groups = vec![
            ScoreGroup {
                key: "sub1".into(),
                points: 40,
                depends_on: vec!["sub2".into()],
                cases: vec!["01".into()],
            },
            ScoreGroup {
                key: "sub2".into(),
                points: 60,
                depends_on: vec![],
                cases: vec!["02".into()],
            },
        ];
        let order = topo_order_groups(&groups);
        assert_eq!(order, vec![1, 0]);
    }
}
