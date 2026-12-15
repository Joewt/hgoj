use crate::{AppError, JudgeResult, ScoringRule};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// How time penalty is computed across solved problems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PenaltyMode {
    /// ACM/ICPC: sum of (ac_time + wrong_attempts * penalty_per_wrong_sec) over all solved problems.
    Cumulative,
    /// LeetCode: max(ac_time) + sum(wrong_attempts * penalty_per_wrong_sec) over all solved problems.
    MaxAcPlusPenalty,
    /// No time penalty (rank purely by solved count / total score).
    None,
}

/// Time granularity used when computing and displaying solve/penalty time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TimePrecision {
    /// Truncate relative solve time to whole minutes (classic ICPC).
    Minute,
    /// Keep exact second precision, displayed as HH:MM:SS (HUSTOJ / LeetCode).
    Second,
}

/// Tie-breaking rule when primary and secondary metrics are identical.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TieBreaker {
    /// Exact ties share the same rank (standard competition ranking: 1, 1, 3).
    Standard,
    /// ICPC style: compare last effective AC/score time ascending; still tied -> share rank.
    LastAcTime,
}

/// Score aggregation strategy for OI / IOI contests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OiScoreStrategy {
    /// IOI: keep highest score across submissions.
    Best,
    /// Traditional OI: keep last non-ignored submission within contest window.
    Last,
}

/// Medal cutoff calculation mode (inspired by HUSTOJ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MedalMode {
    None,
    Ratio,
    Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MedalKind {
    Gold,
    Silver,
    Bronze,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ContestRuleConfig {
    pub penalty_per_wrong_sec: i32,
    pub penalty_mode: PenaltyMode,
    pub time_precision: TimePrecision,
    pub ignored_penalty_results: Vec<JudgeResult>,
    pub tie_breaker: TieBreaker,
    pub show_zero_solved: bool,
    pub exclude_managers_from_rank: bool,
    pub starred_can_first_blood: bool,
    pub oi_score_strategy: OiScoreStrategy,
    pub oi_hide_feedback_during_contest: bool,
    pub freeze_after_end: bool,
    pub show_frozen_pending: bool,
    pub medal_mode: MedalMode,
    pub medal_gold: u32,
    pub medal_silver: u32,
    pub medal_bronze: u32,
    pub medal_require_solved: bool,
    pub show_balloon: bool,
    pub show_school: bool,
}

/// Partial JSON representation used to overlay persisted `contests.rule_config` onto rule defaults.
#[derive(Debug, Default, Deserialize)]
struct PartialContestRuleConfig {
    penalty_per_wrong_sec: Option<i32>,
    penalty_mode: Option<PenaltyMode>,
    time_precision: Option<TimePrecision>,
    ignored_penalty_results: Option<Vec<JudgeResult>>,
    tie_breaker: Option<TieBreaker>,
    show_zero_solved: Option<bool>,
    exclude_managers_from_rank: Option<bool>,
    starred_can_first_blood: Option<bool>,
    oi_score_strategy: Option<OiScoreStrategy>,
    oi_hide_feedback_during_contest: Option<bool>,
    freeze_after_end: Option<bool>,
    show_frozen_pending: Option<bool>,
    medal_mode: Option<MedalMode>,
    medal_gold: Option<u32>,
    medal_silver: Option<u32>,
    medal_bronze: Option<u32>,
    medal_require_solved: Option<bool>,
    show_balloon: Option<bool>,
    show_school: Option<bool>,
}

impl ContestRuleConfig {
    pub fn defaults_for(rule: ScoringRule) -> Self {
        let base_ignored = vec![JudgeResult::CompileError, JudgeResult::InternalError];
        match rule {
            ScoringRule::Acm => Self {
                penalty_per_wrong_sec: 1200,
                penalty_mode: PenaltyMode::Cumulative,
                time_precision: TimePrecision::Minute,
                ignored_penalty_results: base_ignored,
                tie_breaker: TieBreaker::Standard,
                show_zero_solved: true,
                exclude_managers_from_rank: false,
                starred_can_first_blood: false,
                oi_score_strategy: OiScoreStrategy::Best,
                oi_hide_feedback_during_contest: false,
                freeze_after_end: false,
                show_frozen_pending: true,
                medal_mode: MedalMode::None,
                medal_gold: 10,
                medal_silver: 20,
                medal_bronze: 30,
                medal_require_solved: true,
                show_balloon: true,
                show_school: true,
            },
            ScoringRule::Leetcode => Self {
                penalty_per_wrong_sec: 300,
                penalty_mode: PenaltyMode::MaxAcPlusPenalty,
                time_precision: TimePrecision::Second,
                ignored_penalty_results: base_ignored,
                tie_breaker: TieBreaker::Standard,
                show_zero_solved: true,
                exclude_managers_from_rank: false,
                starred_can_first_blood: false,
                oi_score_strategy: OiScoreStrategy::Best,
                oi_hide_feedback_during_contest: false,
                freeze_after_end: false,
                show_frozen_pending: true,
                medal_mode: MedalMode::None,
                medal_gold: 10,
                medal_silver: 20,
                medal_bronze: 30,
                medal_require_solved: true,
                show_balloon: false,
                show_school: true,
            },
            ScoringRule::Oi => Self {
                penalty_per_wrong_sec: 0,
                penalty_mode: PenaltyMode::None,
                time_precision: TimePrecision::Second,
                ignored_penalty_results: base_ignored,
                tie_breaker: TieBreaker::Standard,
                show_zero_solved: true,
                exclude_managers_from_rank: false,
                starred_can_first_blood: false,
                oi_score_strategy: OiScoreStrategy::Best,
                oi_hide_feedback_during_contest: false,
                freeze_after_end: false,
                show_frozen_pending: true,
                medal_mode: MedalMode::None,
                medal_gold: 10,
                medal_silver: 20,
                medal_bronze: 30,
                medal_require_solved: true,
                show_balloon: false,
                show_school: true,
            },
        }
    }

    /// Merge persisted JSONB config onto the defaults for `rule`.
    pub fn from_json_with_defaults(rule: ScoringRule, raw: &serde_json::Value) -> Self {
        let mut cfg = Self::defaults_for(rule);
        if let Ok(partial) = serde_json::from_value::<PartialContestRuleConfig>(raw.clone()) {
            if let Some(v) = partial.penalty_per_wrong_sec {
                cfg.penalty_per_wrong_sec = v;
            }
            if let Some(v) = partial.penalty_mode {
                cfg.penalty_mode = v;
            }
            if let Some(v) = partial.time_precision {
                cfg.time_precision = v;
            }
            if let Some(v) = partial.ignored_penalty_results {
                cfg.ignored_penalty_results = v;
            }
            if let Some(v) = partial.tie_breaker {
                cfg.tie_breaker = v;
            }
            if let Some(v) = partial.show_zero_solved {
                cfg.show_zero_solved = v;
            }
            if let Some(v) = partial.exclude_managers_from_rank {
                cfg.exclude_managers_from_rank = v;
            }
            if let Some(v) = partial.starred_can_first_blood {
                cfg.starred_can_first_blood = v;
            }
            if let Some(v) = partial.oi_score_strategy {
                cfg.oi_score_strategy = v;
            }
            if let Some(v) = partial.oi_hide_feedback_during_contest {
                cfg.oi_hide_feedback_during_contest = v;
            }
            if let Some(v) = partial.freeze_after_end {
                cfg.freeze_after_end = v;
            }
            if let Some(v) = partial.show_frozen_pending {
                cfg.show_frozen_pending = v;
            }
            if let Some(v) = partial.medal_mode {
                cfg.medal_mode = v;
            }
            if let Some(v) = partial.medal_gold {
                cfg.medal_gold = v;
            }
            if let Some(v) = partial.medal_silver {
                cfg.medal_silver = v;
            }
            if let Some(v) = partial.medal_bronze {
                cfg.medal_bronze = v;
            }
            if let Some(v) = partial.medal_require_solved {
                cfg.medal_require_solved = v;
            }
            if let Some(v) = partial.show_balloon {
                cfg.show_balloon = v;
            }
            if let Some(v) = partial.show_school {
                cfg.show_school = v;
            }
        }
        cfg.dedup_ignored();
        cfg
    }

    pub fn dedup_ignored(&mut self) {
        let mut deduped = Vec::with_capacity(self.ignored_penalty_results.len());
        for r in &self.ignored_penalty_results {
            if !deduped.contains(r) {
                deduped.push(*r);
            }
        }
        self.ignored_penalty_results = deduped;
    }

    pub fn validate(&mut self) -> Result<(), AppError> {
        self.dedup_ignored();
        if !(0..=7200).contains(&self.penalty_per_wrong_sec) {
            return Err(AppError::validation(
                "单次错误罚时必须在 0 到 7200 秒（120 分钟）之间",
                None,
            ));
        }
        if self
            .ignored_penalty_results
            .contains(&JudgeResult::Accepted)
        {
            return Err(AppError::validation("豁免罚时结果不能包含 Accepted", None));
        }
        match self.medal_mode {
            MedalMode::None => {}
            MedalMode::Ratio => {
                if self.medal_gold > 100
                    || self.medal_silver > 100
                    || self.medal_bronze > 100
                    || self.medal_gold + self.medal_silver + self.medal_bronze > 100
                {
                    return Err(AppError::validation(
                        "按比例配置奖牌时，金/银/铜百分比之和不能超过 100%",
                        None,
                    ));
                }
            }
            MedalMode::Count => {
                if self.medal_gold > 10000 || self.medal_silver > 10000 || self.medal_bronze > 10000
                {
                    return Err(AppError::validation("奖牌固定名额不能超过 10000", None));
                }
            }
        }
        Ok(())
    }
}

/// Unified freeze & traditional-OI visibility state for a contest at `now`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContestVisibilityState {
    pub freeze_at: Option<DateTime<Utc>>,
    pub is_contest_frozen: bool,
    pub is_oi_feedback_hidden: bool,
}

/// Effective time window for a contest view. Virtual rounds replace the original
/// window with `[round.start_at, round.end_at)` while keeping the contest rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContestEffectiveWindow {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub freeze_at: Option<DateTime<Utc>>,
    pub is_virtual: bool,
}

impl ContestEffectiveWindow {
    pub fn new(
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        freeze_minutes: i32,
        is_virtual: bool,
    ) -> Self {
        let freeze_at = if freeze_minutes > 0 {
            let candidate = end - Duration::minutes(freeze_minutes as i64);
            Some(if candidate < start { start } else { candidate })
        } else {
            None
        };
        Self {
            start,
            end,
            freeze_at,
            is_virtual,
        }
    }

    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        now >= self.start && now <= self.end
    }
}

impl ContestVisibilityState {
    pub fn evaluate(
        scoring_rule: ScoringRule,
        rule_config: &ContestRuleConfig,
        start_at: DateTime<Utc>,
        end_at: DateTime<Utc>,
        freeze_minutes: i32,
        unfrozen_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        let window = ContestEffectiveWindow::new(start_at, end_at, freeze_minutes, false);
        Self::evaluate_window(scoring_rule, rule_config, &window, unfrozen_at, now)
    }

    pub fn evaluate_window(
        scoring_rule: ScoringRule,
        rule_config: &ContestRuleConfig,
        window: &ContestEffectiveWindow,
        unfrozen_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        let freeze_at = window.freeze_at;
        let end_at = window.end;

        let is_contest_frozen = match freeze_at {
            None => false,
            Some(_) if unfrozen_at.is_some() => false,
            Some(fa) if now < fa => false,
            Some(_) if now <= end_at => true,
            Some(_) => rule_config.freeze_after_end,
        };

        let is_oi_feedback_hidden = scoring_rule == ScoringRule::Oi
            && rule_config.oi_hide_feedback_during_contest
            && now <= end_at
            && !window.is_virtual;

        Self {
            freeze_at,
            is_contest_frozen,
            is_oi_feedback_hidden,
        }
    }

    /// Whether a submission's verdict/score/details should be masked for a non-manager viewer.
    pub fn should_mask_submission(
        &self,
        viewer_is_manager: bool,
        viewer_is_owner: bool,
        submission_queued_at: DateTime<Utc>,
    ) -> bool {
        if viewer_is_manager {
            return false;
        }
        if self.is_oi_feedback_hidden {
            return true;
        }
        if self.is_contest_frozen && !viewer_is_owner {
            if let Some(fa) = self.freeze_at {
                if submission_queued_at >= fa {
                    return true;
                }
            }
        }
        false
    }
}

/// Validate optional `#RRGGBB` hex color string.
pub fn is_valid_hex_color(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_partial_json_overlay() {
        let acm = ContestRuleConfig::from_json_with_defaults(
            ScoringRule::Acm,
            &serde_json::json!({ "penalty_per_wrong_sec": 600, "medal_mode": "ratio" }),
        );
        assert_eq!(acm.penalty_per_wrong_sec, 600);
        assert_eq!(acm.penalty_mode, PenaltyMode::Cumulative);
        assert_eq!(acm.medal_mode, MedalMode::Ratio);
        assert!(acm.show_balloon);

        let lc = ContestRuleConfig::from_json_with_defaults(
            ScoringRule::Leetcode,
            &serde_json::json!({}),
        );
        assert_eq!(lc.penalty_per_wrong_sec, 300);
        assert_eq!(lc.penalty_mode, PenaltyMode::MaxAcPlusPenalty);
        assert_eq!(lc.time_precision, TimePrecision::Second);
    }

    #[test]
    fn validation_catches_bad_values() {
        let mut cfg = ContestRuleConfig::defaults_for(ScoringRule::Acm);
        cfg.penalty_per_wrong_sec = -1;
        assert!(cfg.validate().is_err());

        cfg.penalty_per_wrong_sec = 1200;
        cfg.medal_mode = MedalMode::Ratio;
        cfg.medal_gold = 40;
        cfg.medal_silver = 40;
        cfg.medal_bronze = 30;
        assert!(cfg.validate().is_err());

        cfg.medal_bronze = 20;
        cfg.ignored_penalty_results.push(JudgeResult::Accepted);
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn visibility_freeze_and_oi_masking() {
        let start = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end = start + Duration::hours(3);
        let mut cfg = ContestRuleConfig::defaults_for(ScoringRule::Acm);
        cfg.freeze_after_end = true;

        // Before freeze (t = 1h)
        let st1 = ContestVisibilityState::evaluate(
            ScoringRule::Acm,
            &cfg,
            start,
            end,
            60,
            None,
            start + Duration::hours(1),
        );
        assert!(!st1.is_contest_frozen);

        // During freeze (t = 2h30m)
        let st2 = ContestVisibilityState::evaluate(
            ScoringRule::Acm,
            &cfg,
            start,
            end,
            60,
            None,
            start + Duration::minutes(150),
        );
        assert!(st2.is_contest_frozen);
        assert!(st2.should_mask_submission(false, false, start + Duration::minutes(130)));
        assert!(!st2.should_mask_submission(false, true, start + Duration::minutes(130)));
        assert!(!st2.should_mask_submission(true, false, start + Duration::minutes(130)));
        assert!(!st2.should_mask_submission(false, false, start + Duration::minutes(100)));

        // After end with freeze_after_end=true, still frozen until manual unfreeze
        let st3 = ContestVisibilityState::evaluate(
            ScoringRule::Acm,
            &cfg,
            start,
            end,
            60,
            None,
            end + Duration::minutes(10),
        );
        assert!(st3.is_contest_frozen);

        // Manually unfrozen
        let st4 = ContestVisibilityState::evaluate(
            ScoringRule::Acm,
            &cfg,
            start,
            end,
            60,
            Some(end + Duration::minutes(5)),
            end + Duration::minutes(10),
        );
        assert!(!st4.is_contest_frozen);

        // Traditional OI hidden feedback
        let mut oi_cfg = ContestRuleConfig::defaults_for(ScoringRule::Oi);
        oi_cfg.oi_hide_feedback_during_contest = true;
        let st_oi = ContestVisibilityState::evaluate(
            ScoringRule::Oi,
            &oi_cfg,
            start,
            end,
            0,
            None,
            start + Duration::hours(1),
        );
        assert!(st_oi.is_oi_feedback_hidden);
        assert!(st_oi.should_mask_submission(false, true, start + Duration::minutes(10)));
        assert!(!st_oi.should_mask_submission(true, false, start + Duration::minutes(10)));
    }
}
