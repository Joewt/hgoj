use crate::contest_rules::{
    ContestEffectiveWindow, ContestRuleConfig, ContestVisibilityState, MedalKind, MedalMode,
    OiScoreStrategy, PenaltyMode, TieBreaker, TimePrecision,
};
use crate::{JudgeResult, ScoringRule, SubmissionStatus, UserRole};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use utoipa::ToSchema;

#[derive(Debug, Clone)]
pub struct ScoreboardProblemMeta {
    pub problem_id: i64,
    pub label: String,
    pub score: i32,
}

#[derive(Debug, Clone)]
pub struct ScoreboardParticipantOverride {
    pub is_starred: bool,
    pub is_disqualified: bool,
    pub remark: String,
}

#[derive(Debug, Clone)]
pub struct ScoreboardSubmissionInput {
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub user_role: UserRole,
    pub problem_id: i64,
    pub status: SubmissionStatus,
    pub result: Option<JudgeResult>,
    pub pass_rate: Option<f64>,
    /// Real score reported by the judge (`None` for legacy submissions).
    pub score: Option<f64>,
    pub score_max: Option<i32>,
    pub queued_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardProblemCell {
    pub label: String,
    pub problem_id: i64,
    pub solved: bool,
    pub first_blood: bool,
    pub ac_time_min: Option<i64>,
    pub ac_time_sec: Option<i64>,
    pub wrong_attempts: i32,
    pub pending_attempts: i32,
    pub attempt_count: i32,
    pub score: Option<f64>,
    pub max_score: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardRow {
    /// 1-based competition rank for official contestants (ties share rank); 0 for starred / DQ.
    pub rank: i32,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub solved_count: i32,
    pub penalty_min: i64,
    pub penalty_sec: i64,
    pub finish_time_sec: Option<i64>,
    pub total_score: f64,
    pub medal: Option<MedalKind>,
    pub is_starred: bool,
    pub is_disqualified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remark: Option<String>,
    pub problems: Vec<ScoreboardProblemCell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MedalCutoffs {
    pub gold: i32,
    pub silver: i32,
    pub bronze: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardProblemStat {
    pub problem_id: i64,
    pub label: String,
    pub ac_count: i32,
    pub attempted_count: i32,
    pub submission_count: i32,
    pub pending_count: i32,
    pub first_blood_user_id: Option<i64>,
    pub first_blood_time_sec: Option<i64>,
}

pub struct ScoreboardComputeParams<'a> {
    pub scoring_rule: ScoringRule,
    pub rule_config: &'a ContestRuleConfig,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub freeze_minutes: i32,
    pub unfrozen_at: Option<DateTime<Utc>>,
    pub created_by: Option<i64>,
    pub now: DateTime<Utc>,
    pub viewer_is_manager: bool,
    /// When `viewer_is_manager` is true and `preview_frozen` is true, render the public frozen view.
    pub preview_frozen: bool,
    /// Virtual rounds keep the same rules but never hide OI feedback.
    pub is_virtual: bool,
    pub problems: &'a [ScoreboardProblemMeta],
    pub overrides: &'a HashMap<i64, ScoreboardParticipantOverride>,
    /// Submissions MUST be sorted chronologically by `(queued_at ASC, id ASC)`.
    pub submissions: &'a [ScoreboardSubmissionInput],
}

pub struct ScoreboardComputeOutput {
    pub is_frozen: bool,
    pub scoreboard_hidden: bool,
    pub freeze_at: Option<DateTime<Utc>>,
    pub is_manager_live_view: bool,
    pub total_official_count: i32,
    pub medal_cutoffs: Option<MedalCutoffs>,
    pub problem_stats: Vec<ScoreboardProblemStat>,
    pub rows: Vec<ScoreboardRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RankSortKey {
    primary: i64,
    secondary: i64,
    tertiary: i64,
}

pub fn compute_scoreboard_pure(params: &ScoreboardComputeParams<'_>) -> ScoreboardComputeOutput {
    let window = ContestEffectiveWindow::new(
        params.start_at,
        params.end_at,
        params.freeze_minutes,
        params.is_virtual,
    );
    let vis = ContestVisibilityState::evaluate_window(
        params.scoring_rule,
        params.rule_config,
        &window,
        params.unfrozen_at,
        params.now,
    );

    let is_manager_live_view = params.viewer_is_manager && !params.preview_frozen;
    let effective_frozen = if is_manager_live_view {
        false
    } else {
        vis.is_contest_frozen
    };
    let scoreboard_hidden = !params.viewer_is_manager && vis.is_oi_feedback_hidden;
    let include_dq = is_manager_live_view;

    let mut problem_stats: Vec<ScoreboardProblemStat> = params
        .problems
        .iter()
        .map(|p| ScoreboardProblemStat {
            problem_id: p.problem_id,
            label: p.label.clone(),
            ac_count: 0,
            attempted_count: 0,
            submission_count: 0,
            pending_count: 0,
            first_blood_user_id: None,
            first_blood_time_sec: None,
        })
        .collect();

    if scoreboard_hidden {
        return ScoreboardComputeOutput {
            is_frozen: effective_frozen,
            scoreboard_hidden: true,
            freeze_at: vis.freeze_at,
            is_manager_live_view,
            total_official_count: 0,
            medal_cutoffs: None,
            problem_stats,
            rows: vec![],
        };
    }

    let problem_index: HashMap<i64, usize> = params
        .problems
        .iter()
        .enumerate()
        .map(|(idx, p)| (p.problem_id, idx))
        .collect();

    struct UserAcc {
        username: String,
        nickname: String,
        school: Option<String>,
        is_starred: bool,
        is_disqualified: bool,
        remark: Option<String>,
        cells: Vec<ScoreboardProblemCell>,
        oi_has_valid_submission: Vec<bool>,
    }

    let mut users: BTreeMap<i64, UserAcc> = BTreeMap::new();

    for sub in params.submissions {
        if sub.status == SubmissionStatus::Failed {
            continue;
        }
        if sub.queued_at < params.start_at || sub.queued_at > params.end_at {
            continue;
        }
        let Some(&p_idx) = problem_index.get(&sub.problem_id) else {
            continue;
        };

        let ov = params.overrides.get(&sub.user_id);
        let is_disqualified = ov.map(|o| o.is_disqualified).unwrap_or(false);
        if is_disqualified && !include_dq {
            continue;
        }
        let is_manager_user = sub.user_role.is_admin() || params.created_by == Some(sub.user_id);
        let is_starred = ov.map(|o| o.is_starred).unwrap_or(false)
            || (params.rule_config.exclude_managers_from_rank && is_manager_user);
        let remark = if include_dq {
            ov.map(|o| o.remark.trim())
                .filter(|r| !r.is_empty())
                .map(str::to_string)
        } else {
            None
        };

        let entry = users.entry(sub.user_id).or_insert_with(|| UserAcc {
            username: sub.username.clone(),
            nickname: sub.nickname.clone(),
            school: sub.school.clone(),
            is_starred,
            is_disqualified,
            remark,
            cells: params
                .problems
                .iter()
                .map(|p| ScoreboardProblemCell {
                    label: p.label.clone(),
                    problem_id: p.problem_id,
                    solved: false,
                    first_blood: false,
                    ac_time_min: None,
                    ac_time_sec: None,
                    wrong_attempts: 0,
                    pending_attempts: 0,
                    attempt_count: 0,
                    score: None,
                    max_score: p.score,
                })
                .collect(),
            oi_has_valid_submission: vec![false; params.problems.len()],
        });

        let cell = &mut entry.cells[p_idx];
        let stat = &mut problem_stats[p_idx];
        let prob_meta = &params.problems[p_idx];

        let raw_sec = (sub.queued_at - params.start_at).num_seconds().max(0);
        let eff_sec = match params.rule_config.time_precision {
            TimePrecision::Minute => (raw_sec / 60) * 60,
            TimePrecision::Second => raw_sec,
        };

        let is_in_flight = matches!(
            sub.status,
            SubmissionStatus::Queued | SubmissionStatus::Judging
        );
        let is_frozen_sub =
            effective_frozen && vis.freeze_at.map(|fa| sub.queued_at >= fa).unwrap_or(false);

        if is_in_flight {
            if params.scoring_rule == ScoringRule::Oi || !cell.solved {
                cell.pending_attempts += 1;
                if !is_disqualified {
                    stat.pending_count += 1;
                }
            }
            continue;
        }

        if is_frozen_sub {
            if params.rule_config.show_frozen_pending
                && (params.scoring_rule == ScoringRule::Oi || !cell.solved)
            {
                cell.pending_attempts += 1;
                if !is_disqualified {
                    stat.pending_count += 1;
                }
            }
            continue;
        }

        let Some(result) = sub.result else {
            continue;
        };

        if !is_disqualified {
            stat.submission_count += 1;
        }

        let can_first_blood = !is_disqualified
            && (!is_starred || params.rule_config.starred_can_first_blood)
            && stat.first_blood_user_id.is_none();

        match params.scoring_rule {
            ScoringRule::Acm | ScoringRule::Leetcode => {
                if cell.solved {
                    continue;
                }
                cell.attempt_count += 1;
                if result == JudgeResult::Accepted {
                    cell.solved = true;
                    cell.ac_time_sec = Some(eff_sec);
                    cell.ac_time_min = Some(eff_sec / 60);
                    cell.score = Some(prob_meta.score as f64);
                    if can_first_blood {
                        cell.first_blood = true;
                        stat.first_blood_user_id = Some(sub.user_id);
                        stat.first_blood_time_sec = Some(eff_sec);
                    }
                } else if !params.rule_config.ignored_penalty_results.contains(&result) {
                    cell.wrong_attempts += 1;
                }
            }
            ScoringRule::Oi => {
                cell.attempt_count += 1;
                let ignored = params.rule_config.ignored_penalty_results.contains(&result);
                let s = if ignored {
                    0.0
                } else {
                    let ratio = match (sub.score, sub.score_max) {
                        (Some(score), Some(max)) if max > 0 => (score / max as f64).clamp(0.0, 1.0),
                        _ if result == JudgeResult::Accepted => 1.0,
                        _ => sub.pass_rate.unwrap_or(0.0).clamp(0.0, 1.0),
                    };
                    let raw = ratio * (prob_meta.score as f64);
                    (raw * 10.0).round() / 10.0
                };

                match params.rule_config.oi_score_strategy {
                    OiScoreStrategy::Best => {
                        if cell.score.map(|prev| s > prev).unwrap_or(true) {
                            cell.score = Some(s);
                            cell.ac_time_sec = Some(eff_sec);
                            cell.ac_time_min = Some(eff_sec / 60);
                        }
                    }
                    OiScoreStrategy::Last => {
                        if !ignored {
                            entry.oi_has_valid_submission[p_idx] = true;
                            cell.score = Some(s);
                            cell.ac_time_sec = Some(eff_sec);
                            cell.ac_time_min = Some(eff_sec / 60);
                        } else if !entry.oi_has_valid_submission[p_idx] {
                            cell.score = Some(0.0);
                            cell.ac_time_sec = Some(eff_sec);
                            cell.ac_time_min = Some(eff_sec / 60);
                        }
                    }
                }

                let is_full = cell
                    .score
                    .map(|v| prob_meta.score > 0 && v >= prob_meta.score as f64 - 1e-6)
                    .unwrap_or(false)
                    || (prob_meta.score == 0 && result == JudgeResult::Accepted);

                if is_full && !cell.solved {
                    cell.solved = true;
                    if can_first_blood {
                        cell.first_blood = true;
                        stat.first_blood_user_id = Some(sub.user_id);
                        stat.first_blood_time_sec = Some(eff_sec);
                    }
                } else if !is_full && params.rule_config.oi_score_strategy == OiScoreStrategy::Last
                {
                    cell.solved = false;
                }
            }
        }
    }

    // Aggregate per-problem stats (non-DQ users only)
    for acc in users.values() {
        if acc.is_disqualified {
            continue;
        }
        for (p_idx, cell) in acc.cells.iter().enumerate() {
            if cell.solved {
                problem_stats[p_idx].ac_count += 1;
            }
            if cell.attempt_count > 0 || cell.pending_attempts > 0 {
                problem_stats[p_idx].attempted_count += 1;
            }
        }
    }

    let mut rows: Vec<ScoreboardRow> = users
        .into_iter()
        .filter_map(|(user_id, acc)| {
            let solved_count = acc.cells.iter().filter(|c| c.solved).count() as i32;
            let total_score_raw: f64 = acc.cells.iter().filter_map(|c| c.score).sum();
            let total_score = (total_score_raw * 10.0).round() / 10.0;

            let has_positive = match params.scoring_rule {
                ScoringRule::Acm => solved_count > 0,
                ScoringRule::Leetcode | ScoringRule::Oi => total_score > 0.0 || solved_count > 0,
            };

            if !params.rule_config.show_zero_solved && !acc.is_disqualified && !has_positive {
                return None;
            }

            let finish_time_sec = match params.scoring_rule {
                ScoringRule::Acm | ScoringRule::Leetcode => acc
                    .cells
                    .iter()
                    .filter(|c| c.solved)
                    .filter_map(|c| c.ac_time_sec)
                    .max(),
                ScoringRule::Oi => acc
                    .cells
                    .iter()
                    .filter(|c| c.score.unwrap_or(0.0) > 0.0)
                    .filter_map(|c| c.ac_time_sec)
                    .max(),
            };

            let wrong_penalty_sec: i64 = acc
                .cells
                .iter()
                .filter(|c| c.solved)
                .map(|c| {
                    (c.wrong_attempts as i64) * (params.rule_config.penalty_per_wrong_sec as i64)
                })
                .sum();

            let penalty_sec: i64 = match params.rule_config.penalty_mode {
                PenaltyMode::None => 0,
                PenaltyMode::Cumulative => acc
                    .cells
                    .iter()
                    .filter(|c| c.solved)
                    .map(|c| {
                        c.ac_time_sec.unwrap_or(0)
                            + (c.wrong_attempts as i64)
                                * (params.rule_config.penalty_per_wrong_sec as i64)
                    })
                    .sum(),
                PenaltyMode::MaxAcPlusPenalty => {
                    if solved_count == 0 {
                        0
                    } else {
                        finish_time_sec.unwrap_or(0) + wrong_penalty_sec
                    }
                }
            };

            Some(ScoreboardRow {
                rank: 0,
                user_id,
                username: acc.username,
                nickname: acc.nickname,
                school: acc.school,
                solved_count,
                penalty_min: penalty_sec / 60,
                penalty_sec,
                finish_time_sec,
                total_score,
                medal: None,
                is_starred: acc.is_starred,
                is_disqualified: acc.is_disqualified,
                remark: acc.remark,
                problems: acc.cells,
            })
        })
        .collect();

    let make_sort_key = |r: &ScoreboardRow| -> RankSortKey {
        let score_x10 = (r.total_score * 10.0).round() as i64;
        let tertiary = match params.rule_config.tie_breaker {
            TieBreaker::Standard => 0,
            TieBreaker::LastAcTime => r.finish_time_sec.unwrap_or(i64::MAX),
        };
        match params.scoring_rule {
            ScoringRule::Acm => RankSortKey {
                primary: -(r.solved_count as i64),
                secondary: r.penalty_sec,
                tertiary,
            },
            ScoringRule::Leetcode => RankSortKey {
                primary: -score_x10,
                secondary: r.penalty_sec,
                tertiary,
            },
            ScoringRule::Oi => RankSortKey {
                primary: -score_x10,
                secondary: -(r.solved_count as i64),
                tertiary,
            },
        }
    };

    rows.sort_by(|a, b| {
        a.is_disqualified
            .cmp(&b.is_disqualified)
            .then_with(|| {
                let ka = make_sort_key(a);
                let kb = make_sort_key(b);
                ka.primary
                    .cmp(&kb.primary)
                    .then_with(|| ka.secondary.cmp(&kb.secondary))
                    .then_with(|| ka.tertiary.cmp(&kb.tertiary))
            })
            .then_with(|| a.is_starred.cmp(&b.is_starred))
            .then_with(|| a.user_id.cmp(&b.user_id))
    });

    // Standard competition ranking (1, 1, 3) skipping starred and DQ contestants
    let mut official_seen: i32 = 0;
    let mut last_official_key: Option<RankSortKey> = None;
    let mut last_official_rank: i32 = 0;

    for row in &mut rows {
        if row.is_disqualified || row.is_starred {
            row.rank = 0;
            continue;
        }
        official_seen += 1;
        let key = make_sort_key(row);
        if last_official_key == Some(key) {
            row.rank = last_official_rank;
        } else {
            row.rank = official_seen;
            last_official_key = Some(key);
            last_official_rank = official_seen;
        }
    }

    // Medal calculation (never shown on frozen public view; visible on unfrozen or manager live view)
    let row_has_positive = |r: &ScoreboardRow| -> bool {
        match params.scoring_rule {
            ScoringRule::Acm => r.solved_count > 0,
            ScoringRule::Leetcode | ScoringRule::Oi => r.total_score > 0.0 || r.solved_count > 0,
        }
    };

    let medal_cutoffs = if params.rule_config.medal_mode != MedalMode::None && !effective_frozen {
        let eligible_count = rows
            .iter()
            .filter(|r| {
                !r.is_starred
                    && !r.is_disqualified
                    && (!params.rule_config.medal_require_solved || row_has_positive(r))
            })
            .count() as u64;

        let (g_cnt, s_cnt, b_cnt) = match params.rule_config.medal_mode {
            MedalMode::None => (0, 0, 0),
            MedalMode::Ratio => {
                let ceil_pct = |pct: u32| -> i32 {
                    if pct == 0 || eligible_count == 0 {
                        0
                    } else {
                        (eligible_count * (pct as u64)).div_ceil(100) as i32
                    }
                };
                (
                    ceil_pct(params.rule_config.medal_gold),
                    ceil_pct(params.rule_config.medal_silver),
                    ceil_pct(params.rule_config.medal_bronze),
                )
            }
            MedalMode::Count => (
                params.rule_config.medal_gold as i32,
                params.rule_config.medal_silver as i32,
                params.rule_config.medal_bronze as i32,
            ),
        };

        let g_end = g_cnt;
        let s_end = g_end + s_cnt;
        let b_end = s_end + b_cnt;

        for row in &mut rows {
            if row.is_starred || row.is_disqualified || row.rank <= 0 {
                continue;
            }
            if params.rule_config.medal_require_solved && !row_has_positive(row) {
                continue;
            }
            if row.rank <= g_end {
                row.medal = Some(MedalKind::Gold);
            } else if row.rank <= s_end {
                row.medal = Some(MedalKind::Silver);
            } else if row.rank <= b_end {
                row.medal = Some(MedalKind::Bronze);
            }
        }

        Some(MedalCutoffs {
            gold: g_cnt,
            silver: s_cnt,
            bronze: b_cnt,
        })
    } else {
        None
    };

    ScoreboardComputeOutput {
        is_frozen: effective_frozen,
        scoreboard_hidden: false,
        freeze_at: vis.freeze_at,
        is_manager_live_view,
        total_official_count: official_seen,
        medal_cutoffs,
        problem_stats,
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn t0() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn mk_sub(
        uid: i64,
        pid: i64,
        res: JudgeResult,
        offset_sec: i64,
        pass_rate: Option<f64>,
    ) -> ScoreboardSubmissionInput {
        ScoreboardSubmissionInput {
            user_id: uid,
            username: format!("u{uid}"),
            nickname: format!("User {uid}"),
            school: Some("HNIT".into()),
            user_role: UserRole::User,
            problem_id: pid,
            status: SubmissionStatus::Finished,
            result: Some(res),
            pass_rate,
            score: None,
            score_max: None,
            queued_at: t0() + Duration::seconds(offset_sec),
        }
    }

    #[test]
    fn acm_ties_medals_and_first_blood() {
        let problems = vec![
            ScoreboardProblemMeta {
                problem_id: 1,
                label: "A".into(),
                score: 100,
            },
            ScoreboardProblemMeta {
                problem_id: 2,
                label: "B".into(),
                score: 100,
            },
        ];
        let mut cfg = ContestRuleConfig::defaults_for(ScoringRule::Acm);
        cfg.medal_mode = MedalMode::Count;
        cfg.medal_gold = 1;
        cfg.medal_silver = 1;
        cfg.medal_bronze = 1;

        // User 1 & User 2 both solve A at 10m with 0 WA -> tied rank 1, both Gold!
        // User 3 solves A at 15m -> rank 3 (competition ranking: 1, 1, 3), Bronze!
        // User 4 is starred and solves A+B at 5m -> rank 0 (*), no medal, no first blood!
        let mut overrides = HashMap::new();
        overrides.insert(
            4,
            ScoreboardParticipantOverride {
                is_starred: true,
                is_disqualified: false,
                remark: "Senior".into(),
            },
        );
        let subs = vec![
            mk_sub(4, 1, JudgeResult::Accepted, 300, None),
            mk_sub(4, 2, JudgeResult::Accepted, 310, None),
            mk_sub(1, 1, JudgeResult::Accepted, 600, None),
            mk_sub(2, 1, JudgeResult::Accepted, 620, None), // same minute (10m) in Minute precision
            mk_sub(3, 1, JudgeResult::Accepted, 900, None),
        ];

        let out = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Acm,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(3),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::hours(1),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &overrides,
            submissions: &subs,
        });

        assert_eq!(out.total_official_count, 3);
        assert_eq!(out.rows[0].user_id, 4);
        assert_eq!(out.rows[0].rank, 0);
        assert!(out.rows[0].is_starred);
        assert_eq!(out.rows[0].medal, None);
        assert!(!out.rows[0].problems[0].first_blood);

        assert_eq!(out.rows[1].user_id, 1);
        assert_eq!(out.rows[1].rank, 1);
        assert_eq!(out.rows[1].medal, Some(MedalKind::Gold));
        assert!(out.rows[1].problems[0].first_blood);

        assert_eq!(out.rows[2].user_id, 2);
        assert_eq!(out.rows[2].rank, 1);
        assert_eq!(out.rows[2].medal, Some(MedalKind::Gold));

        assert_eq!(out.rows[3].user_id, 3);
        assert_eq!(out.rows[3].rank, 3);
        assert_eq!(out.rows[3].medal, Some(MedalKind::Bronze));
    }

    #[test]
    fn leetcode_weighted_score_and_max_ac_finish_time() {
        let problems = vec![
            ScoreboardProblemMeta {
                problem_id: 1,
                label: "Q1".into(),
                score: 3,
            },
            ScoreboardProblemMeta {
                problem_id: 2,
                label: "Q2".into(),
                score: 4,
            },
            ScoreboardProblemMeta {
                problem_id: 3,
                label: "Q3".into(),
                score: 5,
            },
        ];
        let cfg = ContestRuleConfig::defaults_for(ScoringRule::Leetcode);
        // User 1: Q1 AC at 100s, Q2 1 WA + AC at 500s -> score 7, finish = 500 + 300 = 800s
        // User 2: Q1 AC at 200s, Q3 AC at 900s, Q2 2 WA (unsolved -> no penalty!) -> score 8, finish = 900s
        let subs = vec![
            mk_sub(1, 1, JudgeResult::Accepted, 100, None),
            mk_sub(2, 1, JudgeResult::Accepted, 200, None),
            mk_sub(1, 2, JudgeResult::WrongAnswer, 300, None),
            mk_sub(1, 2, JudgeResult::Accepted, 500, None),
            mk_sub(2, 2, JudgeResult::WrongAnswer, 600, None),
            mk_sub(2, 2, JudgeResult::WrongAnswer, 700, None),
            mk_sub(2, 3, JudgeResult::Accepted, 900, None),
        ];

        let out = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Leetcode,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::minutes(90),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::minutes(60),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });

        assert_eq!(out.rows[0].user_id, 2);
        assert_eq!(out.rows[0].total_score, 8.0);
        assert_eq!(out.rows[0].penalty_sec, 900);

        assert_eq!(out.rows[1].user_id, 1);
        assert_eq!(out.rows[1].total_score, 7.0);
        assert_eq!(out.rows[1].penalty_sec, 800);
    }

    #[test]
    fn oi_last_strategy_and_hidden_feedback() {
        let problems = vec![ScoreboardProblemMeta {
            problem_id: 1,
            label: "T1".into(),
            score: 100,
        }];
        let mut cfg = ContestRuleConfig::defaults_for(ScoringRule::Oi);
        cfg.oi_score_strategy = OiScoreStrategy::Last;
        cfg.oi_hide_feedback_during_contest = true;

        // User 1 gets 80 then submits 50 then CE (ignored -> stays 50)
        let subs = vec![
            mk_sub(1, 1, JudgeResult::WrongAnswer, 100, Some(0.8)),
            mk_sub(1, 1, JudgeResult::WrongAnswer, 200, Some(0.5)),
            mk_sub(1, 1, JudgeResult::CompileError, 300, Some(0.0)),
        ];

        // During contest for contestant -> hidden
        let hidden = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Oi,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(2),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::hours(1),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });
        assert!(hidden.scoreboard_hidden);
        assert!(hidden.rows.is_empty());

        // After contest -> visible with score 50.0 (last non-CE)
        let after = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Oi,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(2),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::hours(3),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });
        assert!(!after.scoreboard_hidden);
        assert_eq!(after.rows[0].total_score, 50.0);
    }

    #[test]
    fn freeze_pending_marks_and_no_medals_until_unfrozen() {
        let problems = vec![
            ScoreboardProblemMeta {
                problem_id: 1,
                label: "A".into(),
                score: 100,
            },
            ScoreboardProblemMeta {
                problem_id: 2,
                label: "B".into(),
                score: 100,
            },
        ];
        let mut cfg = ContestRuleConfig::defaults_for(ScoringRule::Acm);
        cfg.medal_mode = MedalMode::Count;
        cfg.medal_gold = 1;
        cfg.freeze_after_end = true;

        // 3h contest, freeze last 60m (freeze_at = t0 + 2h)
        // User 1 solves A at 1h, submits B at 2h15m (frozen!)
        let subs = vec![
            mk_sub(1, 1, JudgeResult::Accepted, 3600, None),
            mk_sub(1, 2, JudgeResult::Accepted, 8100, None),
        ];

        let frozen_pub = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Acm,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(3),
            freeze_minutes: 60,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::minutes(150),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });
        assert!(frozen_pub.is_frozen);
        assert_eq!(frozen_pub.medal_cutoffs, None);
        assert_eq!(frozen_pub.rows[0].medal, None);
        assert_eq!(frozen_pub.rows[0].solved_count, 1);
        assert_eq!(frozen_pub.rows[0].problems[1].pending_attempts, 1);
        assert!(!frozen_pub.rows[0].problems[1].solved);

        // Manager live view sees real AC and medals
        let mgr_live = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Acm,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(3),
            freeze_minutes: 60,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::minutes(150),
            viewer_is_manager: true,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });
        assert!(!mgr_live.is_frozen);
        assert!(mgr_live.is_manager_live_view);
        assert_eq!(mgr_live.rows[0].solved_count, 2);
        assert_eq!(mgr_live.rows[0].medal, Some(MedalKind::Gold));
    }

    #[test]
    fn tie_breaker_last_ac_time_and_ignored_pe() {
        let problems = vec![
            ScoreboardProblemMeta {
                problem_id: 1,
                label: "A".into(),
                score: 100,
            },
            ScoreboardProblemMeta {
                problem_id: 2,
                label: "B".into(),
                score: 100,
            },
        ];
        let mut cfg = ContestRuleConfig::defaults_for(ScoringRule::Acm);
        cfg.tie_breaker = TieBreaker::LastAcTime;
        cfg.ignored_penalty_results
            .push(JudgeResult::PresentationError);

        // User 1: A at 10m, B at 30m -> solved=2, penalty=40m, last_ac=30m
        // User 2: A at 20m, B at 20m (with 1 PE ignored) -> solved=2, penalty=40m, last_ac=20m -> wins tie!
        let subs = vec![
            mk_sub(1, 1, JudgeResult::Accepted, 600, None),
            mk_sub(2, 1, JudgeResult::PresentationError, 1100, None),
            mk_sub(2, 1, JudgeResult::Accepted, 1200, None),
            mk_sub(2, 2, JudgeResult::Accepted, 1205, None),
            mk_sub(1, 2, JudgeResult::Accepted, 1800, None),
        ];

        let out = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Acm,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(2),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::hours(1),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });

        assert_eq!(out.rows[0].user_id, 2);
        assert_eq!(out.rows[0].rank, 1);
        assert_eq!(out.rows[0].penalty_min, 40);
        assert_eq!(out.rows[1].user_id, 1);
        assert_eq!(out.rows[1].rank, 2);
        assert_eq!(out.rows[1].penalty_min, 40);
    }

    #[test]
    fn oi_prefers_real_subtask_score_and_only_full_score_is_solved() {
        let problems = vec![ScoreboardProblemMeta {
            problem_id: 1,
            label: "T1".into(),
            score: 100,
        }];
        let cfg = ContestRuleConfig::defaults_for(ScoringRule::Oi);
        let mut partial = mk_sub(1, 1, JudgeResult::PartiallyAccepted, 100, Some(0.9));
        partial.score = Some(60.0);
        partial.score_max = Some(100);
        let mut full = mk_sub(2, 1, JudgeResult::Accepted, 200, Some(0.1));
        full.score = Some(100.0);
        full.score_max = Some(100);
        let subs = vec![partial, full];
        let out = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Oi,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(2),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::hours(3),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &subs,
        });
        let p_row = out.rows.iter().find(|r| r.user_id == 1).unwrap();
        assert_eq!(p_row.total_score, 60.0);
        assert!(!p_row.problems[0].solved);
        let f_row = out.rows.iter().find(|r| r.user_id == 2).unwrap();
        assert_eq!(f_row.total_score, 100.0);
        assert!(f_row.problems[0].solved);
    }

    #[test]
    fn oi_score_max_zero_and_missing_score_falls_back_to_pass_rate() {
        let problems = vec![ScoreboardProblemMeta {
            problem_id: 1,
            label: "T1".into(),
            score: 100,
        }];
        let cfg = ContestRuleConfig::defaults_for(ScoringRule::Oi);
        let mut legacy = mk_sub(1, 1, JudgeResult::WrongAnswer, 100, Some(0.4));
        legacy.score = Some(50.0);
        legacy.score_max = Some(0);
        let out = compute_scoreboard_pure(&ScoreboardComputeParams {
            scoring_rule: ScoringRule::Oi,
            rule_config: &cfg,
            start_at: t0(),
            end_at: t0() + Duration::hours(2),
            freeze_minutes: 0,
            unfrozen_at: None,
            created_by: None,
            now: t0() + Duration::hours(3),
            viewer_is_manager: false,
            preview_frozen: false,
            is_virtual: false,
            problems: &problems,
            overrides: &HashMap::new(),
            submissions: &[legacy],
        });
        assert_eq!(out.rows[0].total_score, 40.0);
    }
}
