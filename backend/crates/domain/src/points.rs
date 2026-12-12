use crate::{AppError, UserRole};
use chrono::{DateTime, FixedOffset, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Append-only ledger reason taxonomy (extensible for future community/bounty/shop flows).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "point_reason", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum PointReason {
    ProblemFirstAc,
    DailyFirstAc,
    ContestParticipation,
    ContestMedal,
    EmailVerified,
    HistoricalBackfill,
    AdminGrant,
    AdminSpend,
    AdminPenalty,
    PlagiarismClawback,
    ContestDqClawback,
    SolutionTipSent,
    SolutionTipReceived,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PointsConfig {
    pub enabled: bool,
    pub first_ac_unrated: i32,
    pub first_ac_intro: i32,
    pub first_ac_easy: i32,
    pub first_ac_medium: i32,
    pub first_ac_hard: i32,
    pub daily_first_ac_bonus: i32,
    pub daily_practice_cap: i32,
    pub contest_participation_bonus: i32,
    pub contest_gold_bonus: i32,
    pub contest_silver_bonus: i32,
    pub contest_bronze_bonus: i32,
    #[serde(default = "default_email_verified_bonus")]
    pub email_verified_bonus: i32,
    // Reserved community capability gates for v3.7.0 (pure lifetime_points thresholds)
    pub comment_min_lifetime_points: i32,
    pub solution_min_lifetime_points: i32,
    pub bounty_min_lifetime_points: i32,
}

fn default_email_verified_bonus() -> i32 {
    1
}

impl Default for PointsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            first_ac_unrated: 2,
            first_ac_intro: 2,
            first_ac_easy: 5,
            first_ac_medium: 10,
            first_ac_hard: 20,
            daily_first_ac_bonus: 5,
            daily_practice_cap: 60,
            contest_participation_bonus: 15,
            contest_gold_bonus: 50,
            contest_silver_bonus: 30,
            contest_bronze_bonus: 15,
            email_verified_bonus: default_email_verified_bonus(),
            comment_min_lifetime_points: 10,
            solution_min_lifetime_points: 50,
            bounty_min_lifetime_points: 100,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct PartialPointsConfig {
    enabled: Option<bool>,
    first_ac_unrated: Option<i32>,
    first_ac_intro: Option<i32>,
    first_ac_easy: Option<i32>,
    first_ac_medium: Option<i32>,
    first_ac_hard: Option<i32>,
    daily_first_ac_bonus: Option<i32>,
    daily_practice_cap: Option<i32>,
    contest_participation_bonus: Option<i32>,
    contest_gold_bonus: Option<i32>,
    contest_silver_bonus: Option<i32>,
    contest_bronze_bonus: Option<i32>,
    email_verified_bonus: Option<i32>,
    comment_min_lifetime_points: Option<i32>,
    solution_min_lifetime_points: Option<i32>,
    bounty_min_lifetime_points: Option<i32>,
}

impl PointsConfig {
    pub fn from_json_with_defaults(raw: &serde_json::Value) -> Self {
        let mut cfg = Self::default();
        if let Ok(p) = serde_json::from_value::<PartialPointsConfig>(raw.clone()) {
            if let Some(v) = p.enabled {
                cfg.enabled = v;
            }
            if let Some(v) = p.first_ac_unrated {
                cfg.first_ac_unrated = v;
            }
            if let Some(v) = p.first_ac_intro {
                cfg.first_ac_intro = v;
            }
            if let Some(v) = p.first_ac_easy {
                cfg.first_ac_easy = v;
            }
            if let Some(v) = p.first_ac_medium {
                cfg.first_ac_medium = v;
            }
            if let Some(v) = p.first_ac_hard {
                cfg.first_ac_hard = v;
            }
            if let Some(v) = p.daily_first_ac_bonus {
                cfg.daily_first_ac_bonus = v;
            }
            if let Some(v) = p.daily_practice_cap {
                cfg.daily_practice_cap = v;
            }
            if let Some(v) = p.contest_participation_bonus {
                cfg.contest_participation_bonus = v;
            }
            if let Some(v) = p.contest_gold_bonus {
                cfg.contest_gold_bonus = v;
            }
            if let Some(v) = p.contest_silver_bonus {
                cfg.contest_silver_bonus = v;
            }
            if let Some(v) = p.contest_bronze_bonus {
                cfg.contest_bronze_bonus = v;
            }
            if let Some(v) = p.email_verified_bonus {
                cfg.email_verified_bonus = v;
            }
            if let Some(v) = p.comment_min_lifetime_points {
                cfg.comment_min_lifetime_points = v;
            }
            if let Some(v) = p.solution_min_lifetime_points {
                cfg.solution_min_lifetime_points = v;
            }
            if let Some(v) = p.bounty_min_lifetime_points {
                cfg.bounty_min_lifetime_points = v;
            }
        }
        cfg
    }

    pub fn points_for_difficulty(&self, difficulty: i16) -> i32 {
        match difficulty {
            0 => self.first_ac_unrated,
            1..=149 => self.first_ac_intro,
            150..=249 => self.first_ac_easy,
            250..=349 => self.first_ac_medium,
            _ => self.first_ac_hard,
        }
    }

    pub fn validate(&self) -> Result<(), AppError> {
        let bounded_1k = [
            self.first_ac_unrated,
            self.first_ac_intro,
            self.first_ac_easy,
            self.first_ac_medium,
            self.first_ac_hard,
            self.daily_first_ac_bonus,
            self.contest_participation_bonus,
            self.contest_gold_bonus,
            self.contest_silver_bonus,
            self.contest_bronze_bonus,
            self.email_verified_bonus,
        ];
        if bounded_1k.iter().any(|&v| !(0..=1000).contains(&v)) {
            return Err(AppError::validation(
                "单项奖励积分须在 0 到 1000 之间",
                None,
            ));
        }
        if !(0..=10_000).contains(&self.daily_practice_cap) {
            return Err(AppError::validation(
                "每日刷题积分上限须在 0 到 10000 之间",
                None,
            ));
        }
        let gates = [
            self.comment_min_lifetime_points,
            self.solution_min_lifetime_points,
            self.bounty_min_lifetime_points,
        ];
        if gates.iter().any(|&v| !(0..=100_000).contains(&v)) {
            return Err(AppError::validation(
                "社区成长值门槛须在 0 到 100000 之间",
                None,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GrowthLevelInfo {
    pub level: u8,
    pub code: String,
    pub min_points: i32,
    pub next_level_points: Option<i32>,
}

/// 7-tier growth level derived strictly from `lifetime_points` (spending balance never demotes level).
/// Thresholds (v3.9.1+): 0 / 150 / 600 / 2000 / 5500 / 14000 / 36000
/// Step increments:      +150 / +450 / +1400 / +3500 / +8500 / +22000
pub fn growth_level_for(lifetime_points: i32) -> GrowthLevelInfo {
    let pts = lifetime_points.max(0);
    let (level, code, min_points, next_level_points) = match pts {
        0..=149 => (0, "novice", 0, Some(150)),
        150..=599 => (1, "apprentice", 150, Some(600)),
        600..=1999 => (2, "solver", 600, Some(2000)),
        2000..=5499 => (3, "specialist", 2000, Some(5500)),
        5500..=13999 => (4, "veteran", 5500, Some(14000)),
        14000..=35999 => (5, "master", 14000, Some(36000)),
        _ => (6, "legend", 36000, None),
    };
    GrowthLevelInfo {
        level,
        code: code.to_string(),
        min_points,
        next_level_points,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PointsCapabilities {
    pub can_comment: bool,
    pub can_post_solution: bool,
    pub can_create_bounty: bool,
    pub comment_min_points: i32,
    pub solution_min_points: i32,
    pub bounty_min_points: i32,
}

/// Evaluate capability gates (reusable directly by future v3.7.0 discussion/solution/bounty routes).
pub fn evaluate_capabilities(
    cfg: &PointsConfig,
    lifetime_points: i32,
    role: UserRole,
) -> PointsCapabilities {
    let staff = role.is_teacher_or_admin();
    let pts = lifetime_points.max(0);
    PointsCapabilities {
        can_comment: staff || pts >= cfg.comment_min_lifetime_points,
        can_post_solution: staff || pts >= cfg.solution_min_lifetime_points,
        can_create_bounty: staff || pts >= cfg.bounty_min_lifetime_points,
        comment_min_points: cfg.comment_min_lifetime_points,
        solution_min_points: cfg.solution_min_lifetime_points,
        bounty_min_points: cfg.bounty_min_lifetime_points,
    }
}

impl PointsCapabilities {
    /// Apply verified-email restriction (when `site.email_verification_required` is enabled and a
    /// regular user's email is unverified).
    pub fn with_email_restriction(mut self, restricted: bool) -> Self {
        if restricted {
            self.can_comment = false;
            self.can_post_solution = false;
            self.can_create_bounty = false;
        }
        self
    }
}

/// Compute UTC+8 (Asia/Shanghai) business day label `YYYY-MM-DD` and day-start timestamp in UTC.
pub fn business_day_window_utc(now: DateTime<Utc>) -> (String, DateTime<Utc>) {
    let tz = FixedOffset::east_opt(8 * 3600).expect("valid UTC+8 offset");
    let local = now.with_timezone(&tz);
    let date = local.date_naive();
    let date_label = date.format("%Y-%m-%d").to_string();
    let midnight_local = tz
        .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight"))
        .single()
        .expect("fixed offset has no DST ambiguity");
    (date_label, midnight_local.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_levels_cover_all_tiers() {
        assert_eq!(growth_level_for(-5).level, 0);
        assert_eq!(growth_level_for(0).code, "novice");
        assert_eq!(growth_level_for(0).next_level_points, Some(150));
        assert_eq!(growth_level_for(149).level, 0);
        assert_eq!(growth_level_for(150).level, 1);
        assert_eq!(growth_level_for(599).level, 1);
        assert_eq!(growth_level_for(600).level, 2);
        assert_eq!(growth_level_for(1999).level, 2);
        assert_eq!(growth_level_for(2000).level, 3);
        assert_eq!(growth_level_for(5499).level, 3);
        assert_eq!(growth_level_for(5500).level, 4);
        assert_eq!(growth_level_for(13999).level, 4);
        assert_eq!(growth_level_for(14000).level, 5);
        assert_eq!(growth_level_for(35999).level, 5);
        assert_eq!(growth_level_for(36000).level, 6);
        assert_eq!(growth_level_for(36000).code, "legend");
        assert_eq!(growth_level_for(99999).next_level_points, None);

        // Verify tier step increments are strictly increasing (steeper curve at higher tiers)
        let thresholds = [0, 150, 600, 2000, 5500, 14000, 36000];
        let mut prev_step = 0;
        for pair in thresholds.windows(2) {
            let step = pair[1] - pair[0];
            assert!(
                step > prev_step,
                "expected strictly increasing step, got {step} <= {prev_step}"
            );
            prev_step = step;
        }
    }

    #[test]
    fn capability_gates_and_staff_bypass() {
        let cfg = PointsConfig::default();
        let u0 = evaluate_capabilities(&cfg, 5, UserRole::User);
        assert!(!u0.can_comment);
        assert!(!u0.can_post_solution);
        assert!(!u0.can_create_bounty);

        let u1 = evaluate_capabilities(&cfg, 10, UserRole::User);
        assert!(u1.can_comment);
        assert!(!u1.can_post_solution);

        let u2 = evaluate_capabilities(&cfg, 100, UserRole::User);
        assert!(u2.can_comment && u2.can_post_solution && u2.can_create_bounty);

        let teacher = evaluate_capabilities(&cfg, 0, UserRole::Teacher);
        assert!(teacher.can_comment && teacher.can_post_solution && teacher.can_create_bounty);

        let restricted = u2.with_email_restriction(true);
        assert!(!restricted.can_comment);
        assert!(!restricted.can_post_solution);
        assert!(!restricted.can_create_bounty);
    }

    #[test]
    fn email_verified_reason_and_bonus_config() {
        let json = serde_json::to_string(&PointReason::EmailVerified).unwrap();
        assert_eq!(json, "\"email_verified\"");
        let parsed: PointReason = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, PointReason::EmailVerified);

        let default_cfg = PointsConfig::default();
        assert_eq!(default_cfg.email_verified_bonus, 1);

        let overlaid = PointsConfig::from_json_with_defaults(&serde_json::json!({
            "email_verified_bonus": 5
        }));
        assert_eq!(overlaid.email_verified_bonus, 5);
        assert!(overlaid.validate().is_ok());

        let mut invalid = overlaid;
        invalid.email_verified_bonus = -1;
        assert!(invalid.validate().is_err());
        invalid.email_verified_bonus = 1001;
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn config_overlay_and_validation() {
        let cfg = PointsConfig::from_json_with_defaults(&serde_json::json!({
            "daily_practice_cap": 100,
            "first_ac_hard": 25
        }));
        assert_eq!(cfg.daily_practice_cap, 100);
        assert_eq!(cfg.first_ac_hard, 25);
        assert_eq!(cfg.points_for_difficulty(0), 2);
        assert_eq!(cfg.points_for_difficulty(200), 5);
        assert_eq!(cfg.points_for_difficulty(400), 25);
        assert!(cfg.validate().is_ok());

        let mut bad = cfg.clone();
        bad.first_ac_easy = -1;
        assert!(bad.validate().is_err());

        let mut bad_cap = cfg;
        bad_cap.daily_practice_cap = 20_000;
        assert!(bad_cap.validate().is_err());
    }

    #[test]
    fn solution_tip_reasons_serde() {
        for (variant, expected) in [
            (PointReason::SolutionTipSent, "\"solution_tip_sent\""),
            (
                PointReason::SolutionTipReceived,
                "\"solution_tip_received\"",
            ),
        ] {
            let s = serde_json::to_string(&variant).unwrap();
            assert_eq!(s, expected);
            let decoded: PointReason = serde_json::from_str(&s).unwrap();
            assert_eq!(decoded, variant);
        }
    }

    #[test]
    fn utc8_business_day_boundary() {
        // 2026-12-01T16:30:00Z == 2026-12-02T00:30:00+08:00
        let ts = DateTime::parse_from_rfc3339("2026-12-01T16:30:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let (label, start_utc) = business_day_window_utc(ts);
        assert_eq!(label, "2026-12-02");
        assert_eq!(start_utc.to_rfc3339(), "2026-12-01T16:00:00+00:00");
    }
}
