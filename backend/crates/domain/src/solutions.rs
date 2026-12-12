use crate::{
    compute_content_hash, count_external_urls, screen_sensitive_text, AppError,
    CommentModerationMode, ModerationAction, SensitiveWordRule,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const SOLUTION_TITLE_MIN_CHARS: usize = 4;
pub const SOLUTION_TITLE_MAX_CHARS: usize = 120;
pub const SOLUTION_SUMMARY_MAX_CHARS: usize = 200;
pub const SOLUTION_TIP_MESSAGE_MAX_CHARS: usize = 120;
pub const SOLUTION_PAGE_SIZE_MAX: i64 = 50;
pub const ADMIN_SOLUTION_PAGE_SIZE_MAX: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum SolutionSort {
    #[default]
    Recommended,
    Newest,
    MostLiked,
    MostTipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SolutionEligibilityReason {
    Ok,
    Disabled,
    Readonly,
    Muted,
    EmailUnverified,
    InsufficientPoints,
    AcRequired,
    ProblemLocked,
    ActiveContest,
    LimitReached,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SolutionEligibility {
    pub can_post: bool,
    pub reason: SolutionEligibilityReason,
    pub mute_until: Option<DateTime<Utc>>,
    pub mute_reason: Option<String>,
    pub min_points_required: i32,
    pub my_lifetime_points: i32,
    pub email_verified: bool,
    pub require_ac_to_post: bool,
    pub has_solved_problem: bool,
    pub my_solution_count: i64,
    pub max_solutions_per_problem: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SolutionModerationAction {
    Approve,
    Delete,
    Restore,
    Feature,
    Unfeature,
    Pin,
    Unpin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SolutionConfig {
    pub enabled: bool,
    pub moderation_mode: CommentModerationMode,
    pub require_ac_to_post: bool,
    pub max_solutions_per_user_per_problem: i32,
    pub min_content_len: i32,
    pub max_content_len: i32,
    /// 0 means unlimited lines.
    pub max_lines: i32,
    pub max_links: i32,
    pub auto_hide_report_threshold: i32,
    pub tip_enabled: bool,
    pub tip_min_amount: i32,
    pub tip_max_single: i32,
    pub tip_max_per_solution_per_user: i32,
    pub tip_daily_cap_per_user: i32,
}

impl Default for SolutionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            moderation_mode: CommentModerationMode::Auto,
            require_ac_to_post: true,
            max_solutions_per_user_per_problem: 3,
            min_content_len: 20,
            max_content_len: 30_000,
            max_lines: 0,
            max_links: 20,
            auto_hide_report_threshold: 3,
            tip_enabled: true,
            tip_min_amount: 1,
            tip_max_single: 100,
            tip_max_per_solution_per_user: 200,
            tip_daily_cap_per_user: 500,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct PartialSolutionConfig {
    enabled: Option<bool>,
    moderation_mode: Option<CommentModerationMode>,
    require_ac_to_post: Option<bool>,
    max_solutions_per_user_per_problem: Option<i32>,
    min_content_len: Option<i32>,
    max_content_len: Option<i32>,
    max_lines: Option<i32>,
    max_links: Option<i32>,
    auto_hide_report_threshold: Option<i32>,
    tip_enabled: Option<bool>,
    tip_min_amount: Option<i32>,
    tip_max_single: Option<i32>,
    tip_max_per_solution_per_user: Option<i32>,
    tip_daily_cap_per_user: Option<i32>,
}

impl SolutionConfig {
    pub fn from_json_with_defaults(raw: &serde_json::Value) -> Self {
        let mut cfg = Self::default();
        if let Ok(p) = serde_json::from_value::<PartialSolutionConfig>(raw.clone()) {
            if let Some(v) = p.enabled {
                cfg.enabled = v;
            }
            if let Some(v) = p.moderation_mode {
                cfg.moderation_mode = v;
            }
            if let Some(v) = p.require_ac_to_post {
                cfg.require_ac_to_post = v;
            }
            if let Some(v) = p.max_solutions_per_user_per_problem {
                cfg.max_solutions_per_user_per_problem = v;
            }
            if let Some(v) = p.min_content_len {
                cfg.min_content_len = v;
            }
            if let Some(v) = p.max_content_len {
                cfg.max_content_len = v;
            }
            if let Some(v) = p.max_lines {
                cfg.max_lines = v;
            }
            if let Some(v) = p.max_links {
                cfg.max_links = v;
            }
            if let Some(v) = p.auto_hide_report_threshold {
                cfg.auto_hide_report_threshold = v;
            }
            if let Some(v) = p.tip_enabled {
                cfg.tip_enabled = v;
            }
            if let Some(v) = p.tip_min_amount {
                cfg.tip_min_amount = v;
            }
            if let Some(v) = p.tip_max_single {
                cfg.tip_max_single = v;
            }
            if let Some(v) = p.tip_max_per_solution_per_user {
                cfg.tip_max_per_solution_per_user = v;
            }
            if let Some(v) = p.tip_daily_cap_per_user {
                cfg.tip_daily_cap_per_user = v;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if !(1..=20).contains(&self.max_solutions_per_user_per_problem) {
            return Err(AppError::validation(
                "单用户单题最多题解数须在 1 到 20 之间",
                None,
            ));
        }
        if !(10..=500).contains(&self.min_content_len) {
            return Err(AppError::validation(
                "题解最短正文长度须在 10 到 500 之间",
                None,
            ));
        }
        if !(1_000..=100_000).contains(&self.max_content_len)
            || self.max_content_len < self.min_content_len
        {
            return Err(AppError::validation(
                "题解最长正文长度须在 1000 到 100000 之间且不小于最短长度",
                None,
            ));
        }
        if !(0..=5_000).contains(&self.max_lines) {
            return Err(AppError::validation(
                "题解最大行数须在 0 到 5000 之间（0 表示不限）",
                None,
            ));
        }
        if !(0..=100).contains(&self.max_links) {
            return Err(AppError::validation(
                "题解最大外部链接数须在 0 到 100 之间",
                None,
            ));
        }
        if !(0..=50).contains(&self.auto_hide_report_threshold) {
            return Err(AppError::validation(
                "自动折叠举报阈值须在 0 到 50 之间",
                None,
            ));
        }
        if !(1..=100).contains(&self.tip_min_amount) {
            return Err(AppError::validation(
                "单次打赏最小积分须在 1 到 100 之间",
                None,
            ));
        }
        if !(1..=5_000).contains(&self.tip_max_single) || self.tip_max_single < self.tip_min_amount
        {
            return Err(AppError::validation(
                "单次打赏最大积分须在 1 到 5000 之间且不小于最小打赏积分",
                None,
            ));
        }
        if !(1..=10_000).contains(&self.tip_max_per_solution_per_user)
            || self.tip_max_per_solution_per_user < self.tip_max_single
        {
            return Err(AppError::validation(
                "单人对单篇题解累计打赏上限须在 1 到 10000 之间且不小于单次上限",
                None,
            ));
        }
        if !(1..=50_000).contains(&self.tip_daily_cap_per_user)
            || self.tip_daily_cap_per_user < self.tip_max_single
        {
            return Err(AppError::validation(
                "单人每日打赏上限须在 1 到 50000 之间且不小于单次上限",
                None,
            ));
        }
        Ok(())
    }
}

/// Public subset of `SolutionConfig` exposed to browsers for tip presets & editor hints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PublicSolutionConfig {
    pub enabled: bool,
    pub moderation_mode: CommentModerationMode,
    pub require_ac_to_post: bool,
    pub max_solutions_per_user_per_problem: i32,
    pub min_content_len: i32,
    pub max_content_len: i32,
    pub tip_enabled: bool,
    pub tip_min_amount: i32,
    pub tip_max_single: i32,
    pub tip_max_per_solution_per_user: i32,
    pub tip_daily_cap_per_user: i32,
}

impl From<&SolutionConfig> for PublicSolutionConfig {
    fn from(c: &SolutionConfig) -> Self {
        Self {
            enabled: c.enabled,
            moderation_mode: c.moderation_mode,
            require_ac_to_post: c.require_ac_to_post,
            max_solutions_per_user_per_problem: c.max_solutions_per_user_per_problem,
            min_content_len: c.min_content_len,
            max_content_len: c.max_content_len,
            tip_enabled: c.tip_enabled,
            tip_min_amount: c.tip_min_amount,
            tip_max_single: c.tip_max_single,
            tip_max_per_solution_per_user: c.tip_max_per_solution_per_user,
            tip_daily_cap_per_user: c.tip_daily_cap_per_user,
        }
    }
}

/// Validate a solution title (`4..=120` chars after trimming).
pub fn validate_solution_title(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if !(SOLUTION_TITLE_MIN_CHARS..=SOLUTION_TITLE_MAX_CHARS).contains(&count) {
        return Err(AppError::validation(
            format!(
                "题解标题长度须在 {} 到 {} 个字符之间",
                SOLUTION_TITLE_MIN_CHARS, SOLUTION_TITLE_MAX_CHARS
            ),
            None,
        ));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionModerationOutcome {
    pub action: ModerationAction,
    pub sanitized_title: String,
    pub sanitized_summary: String,
    pub sanitized_md: String,
    pub content_hash: String,
    pub matched_rules: Vec<String>,
}

/// Evaluate solution title, optional summary, and markdown content using `SolutionConfig`
/// limits (never comment limits) while reusing the sensitive-word scanner.
pub fn evaluate_solution_content(
    raw_title: &str,
    raw_summary: &str,
    raw_content: &str,
    cfg: &SolutionConfig,
    words: &[SensitiveWordRule],
    is_staff: bool,
) -> Result<SolutionModerationOutcome, AppError> {
    let title = validate_solution_title(raw_title)?;
    let summary = raw_summary.trim();
    if summary.chars().count() > SOLUTION_SUMMARY_MAX_CHARS {
        return Err(AppError::validation(
            format!("题解摘要不能超过 {} 个字符", SOLUTION_SUMMARY_MAX_CHARS),
            None,
        ));
    }

    let trimmed = raw_content.trim();
    let char_len = trimmed.chars().count() as i32;
    if char_len < cfg.min_content_len {
        return Err(AppError::validation(
            format!("题解正文不能少于 {} 个字符", cfg.min_content_len),
            None,
        ));
    }
    if char_len > cfg.max_content_len {
        return Err(AppError::validation(
            format!("题解正文不能超过 {} 个字符", cfg.max_content_len),
            None,
        ));
    }
    if cfg.max_lines > 0 {
        let line_count = trimmed.lines().count() as i32;
        if line_count > cfg.max_lines {
            return Err(AppError::validation(
                format!("题解正文行数不能超过 {} 行", cfg.max_lines),
                None,
            ));
        }
    }

    let url_count = count_external_urls(trimmed) as i32;
    if !is_staff && url_count > cfg.max_links {
        return Err(AppError::validation(
            format!("题解正文最多包含 {} 个外部链接", cfg.max_links),
            None,
        ));
    }

    let title_scan = screen_sensitive_text(&title, words);
    let summary_scan = screen_sensitive_text(summary, words);
    let body_scan = screen_sensitive_text(trimmed, words);

    let mut matched_rules = Vec::new();
    matched_rules.extend(title_scan.matched_rules);
    matched_rules.extend(summary_scan.matched_rules);
    matched_rules.extend(body_scan.matched_rules);

    let has_block = title_scan.has_block || summary_scan.has_block || body_scan.has_block;
    let mut has_review = title_scan.has_review || summary_scan.has_review || body_scan.has_review;

    let content_hash = compute_content_hash(&format!("{}\n{}", title, trimmed));

    if has_block && !is_staff {
        return Ok(SolutionModerationOutcome {
            action: ModerationAction::Block,
            sanitized_title: String::new(),
            sanitized_summary: String::new(),
            sanitized_md: String::new(),
            content_hash,
            matched_rules,
        });
    }

    if !is_staff && cfg.moderation_mode == CommentModerationMode::PreModerate {
        has_review = true;
        matched_rules.push("mode:pre_moderate".to_string());
    }

    let action = if has_review && !is_staff {
        ModerationAction::PendingReview
    } else {
        ModerationAction::Publish
    };

    Ok(SolutionModerationOutcome {
        action,
        sanitized_title: title_scan.masked_text,
        sanitized_summary: summary_scan.masked_text,
        sanitized_md: body_scan.masked_text,
        content_hash,
        matched_rules,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{normalize_sensitive_word, SensitiveWordAction};

    fn rule(word: &str, action: SensitiveWordAction) -> SensitiveWordRule {
        SensitiveWordRule {
            word: word.to_string(),
            normalized: normalize_sensitive_word(word),
            action,
        }
    }

    #[test]
    fn solution_config_defaults_overlay_and_validation() {
        let cfg = SolutionConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.max_lines, 0);
        assert_eq!(cfg.max_links, 20);
        assert_eq!(cfg.tip_min_amount, 1);
        assert_eq!(cfg.tip_max_single, 100);

        let overlaid = SolutionConfig::from_json_with_defaults(&serde_json::json!({
            "require_ac_to_post": false,
            "tip_max_single": 50,
            "moderation_mode": "readonly"
        }));
        assert!(!overlaid.require_ac_to_post);
        assert_eq!(overlaid.tip_max_single, 50);
        assert_eq!(overlaid.moderation_mode, CommentModerationMode::Readonly);
        assert!(overlaid.validate().is_ok());

        let mut bad = cfg.clone();
        bad.tip_max_single = 300;
        bad.tip_max_per_solution_per_user = 200;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn solution_title_and_long_markdown_evaluation() {
        assert!(validate_solution_title("abc").is_err());
        assert!(validate_solution_title("  DP O(n) 解法  ").is_ok());
        assert!(validate_solution_title(&"a".repeat(121)).is_err());

        let cfg = SolutionConfig::default();
        // Long solution with 100 lines and 5000 chars should pass (not capped by CommentConfig's 2000 chars / 40 lines)
        let long_md = (0..100)
            .map(|i| {
                format!(
                    "Line {}: explanation about dynamic programming state transition.",
                    i
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let words = vec![
            rule("badword", SensitiveWordAction::Block),
            rule("maskme", SensitiveWordAction::Mask),
            rule("checkme", SensitiveWordAction::Review),
        ];

        let ok = evaluate_solution_content(
            "动态规划 O(n) 题解",
            "O(n) 时间",
            &long_md,
            &cfg,
            &words,
            false,
        )
        .unwrap();
        assert_eq!(ok.action, ModerationAction::Publish);

        // Sensitive word in title blocks non-staff
        let blocked = evaluate_solution_content(
            "这是一个 badword 标题",
            "",
            "足够长的正文内容，用于测试标题敏感词拦截逻辑。",
            &cfg,
            &words,
            false,
        )
        .unwrap();
        assert_eq!(blocked.action, ModerationAction::Block);

        // Mask word gets replaced
        let masked = evaluate_solution_content(
            "正常标题测试",
            "包含 maskme 摘要",
            "正文也包含 maskme 并且长度足够二十个字符以上。",
            &cfg,
            &words,
            false,
        )
        .unwrap();
        assert_eq!(masked.action, ModerationAction::Publish);
        assert!(masked.sanitized_summary.contains("***"));
        assert!(masked.sanitized_md.contains("***"));

        // Review word queues for review for regular users, publishes for staff
        let review = evaluate_solution_content(
            "正常标题测试",
            "",
            "正文包含 checkme 需要人工审核并且长度足够二十字。",
            &cfg,
            &words,
            false,
        )
        .unwrap();
        assert_eq!(review.action, ModerationAction::PendingReview);

        let staff = evaluate_solution_content(
            "正常标题测试",
            "",
            "正文包含 badword 但管理员豁免拦截并且长度足够。",
            &cfg,
            &words,
            true,
        )
        .unwrap();
        assert_eq!(staff.action, ModerationAction::Publish);
    }
}
