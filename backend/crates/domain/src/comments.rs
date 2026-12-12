use crate::AppError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "comment_target_type", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum CommentTargetType {
    Problem,
    Contest,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommentFeedScope {
    #[default]
    All,
    Global,
    Problem,
    Contest,
}

impl CommentFeedScope {
    pub fn to_target_type(self) -> Option<CommentTargetType> {
        match self {
            Self::All => None,
            Self::Global => Some(CommentTargetType::Global),
            Self::Problem => Some(CommentTargetType::Problem),
            Self::Contest => Some(CommentTargetType::Contest),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommentFeedSort {
    #[default]
    Newest,
    Hot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum AdminCommentSort {
    #[default]
    Newest,
    MostLiked,
    MostReported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommentEligibilityReason {
    Ok,
    Muted,
    Points,
    EmailUnverified,
    Readonly,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CommentEligibility {
    pub can_comment: bool,
    pub reason: CommentEligibilityReason,
    pub mute_until: Option<DateTime<Utc>>,
    pub mute_reason: Option<String>,
    pub min_points_required: i32,
    pub my_lifetime_points: i32,
    pub email_verified: bool,
}

pub const DISCUSSION_CHANNEL_ACCENTS: &[&str] =
    &["blue", "emerald", "purple", "amber", "rose", "cyan"];
pub const MAX_DISCUSSION_CHANNELS: i64 = 20;
pub const COMMENT_FEED_PAGE_SIZE_MAX: i64 = 20;
pub const COMMENT_ME_PAGE_SIZE_MAX: i64 = 50;
pub const ADMIN_COMMENT_PAGE_SIZE_MAX: i64 = 100;

/// Validate and normalize a discussion channel slug: 2..=32 lowercase alphanumeric / hyphen,
/// must start and end with alphanumeric, and cannot use reserved words (`feed`, `all`).
pub fn validate_channel_slug(raw: &str) -> Result<String, AppError> {
    let s = raw.trim().to_ascii_lowercase();
    let len = s.len();
    if !(2..=32).contains(&len) {
        return Err(AppError::validation(
            "频道标识（slug）长度须在 2 到 32 个字符之间",
            None,
        ));
    }
    let bytes = s.as_bytes();
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return Err(AppError::validation(
            "频道标识须以小写字母或数字开头和结尾",
            None,
        ));
    }
    if !bytes[len - 1].is_ascii_lowercase() && !bytes[len - 1].is_ascii_digit() {
        return Err(AppError::validation(
            "频道标识须以小写字母或数字开头和结尾",
            None,
        ));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    {
        return Err(AppError::validation(
            "频道标识仅允许小写字母、数字和连字符（-）",
            None,
        ));
    }
    if matches!(s.as_str(), "feed" | "all") {
        return Err(AppError::validation(
            "频道标识不能使用保留字（feed / all）",
            None,
        ));
    }
    Ok(s)
}

/// Validate discussion channel accent token against the design-token whitelist.
pub fn validate_channel_accent(raw: &str) -> Result<String, AppError> {
    let s = raw.trim().to_ascii_lowercase();
    if DISCUSSION_CHANNEL_ACCENTS.contains(&s.as_str()) {
        Ok(s)
    } else {
        Err(AppError::validation(
            "频道色标仅支持 blue / emerald / purple / amber / rose / cyan",
            None,
        ))
    }
}

/// Validate bilingual channel names (`name`: 1..=40 chars, `name_en`: 1..=60 chars).
pub fn validate_channel_name(name: &str, name_en: &str) -> Result<(String, String), AppError> {
    let zh = name.trim();
    let en = name_en.trim();
    let zh_len = zh.chars().count();
    let en_len = en.chars().count();
    if !(1..=40).contains(&zh_len) {
        return Err(AppError::validation(
            "频道中文名称长度须在 1 到 40 个字符之间",
            None,
        ));
    }
    if !(1..=60).contains(&en_len) {
        return Err(AppError::validation(
            "频道英文名称长度须在 1 到 60 个字符之间",
            None,
        ));
    }
    Ok((zh.to_string(), en.to_string()))
}

/// Build a safe plain-text excerpt for feed / list views.
/// Always returns an empty string when `contains_spoiler` is true to prevent spoiler leaks.
pub fn build_comment_excerpt(content_md: &str, contains_spoiler: bool, max_chars: usize) -> String {
    if contains_spoiler || max_chars == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(content_md.len().min(max_chars * 4));
    let mut in_fence = false;
    for raw_line in content_md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            if in_fence {
                out.push_str(" [code] ");
            }
            continue;
        }
        if in_fence {
            continue;
        }
        let line = trimmed.trim_start_matches(['#', '>', '-', '*', '+']).trim();
        if line.is_empty() {
            continue;
        }
        // Strip basic inline Markdown link syntax `[label](url)` -> `label`
        let mut chars = line.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '[' {
                let mut label = String::new();
                let mut closed = false;
                for c2 in chars.by_ref() {
                    if c2 == ']' {
                        closed = true;
                        break;
                    }
                    label.push(c2);
                }
                if closed && chars.peek() == Some(&'(') {
                    chars.next();
                    for c3 in chars.by_ref() {
                        if c3 == ')' {
                            break;
                        }
                    }
                    out.push_str(&label);
                } else {
                    out.push('[');
                    out.push_str(&label);
                    if closed {
                        out.push(']');
                    }
                }
            } else if matches!(ch, '`' | '*' | '_' | '~') {
                // Skip emphasis / inline code delimiters while keeping text
            } else {
                out.push(ch);
            }
        }
        out.push(' ');
    }

    // Collapse whitespace
    let mut collapsed = String::with_capacity(out.len());
    let mut prev_space = true;
    for ch in out.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                collapsed.push(' ');
                prev_space = true;
            }
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }
    let clean = collapsed.trim();
    let count = clean.chars().count();
    if count <= max_chars {
        clean.to_string()
    } else {
        let truncated: String = clean.chars().take(max_chars).collect();
        format!("{}…", truncated.trim_end())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "comment_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum CommentStatus {
    Published,
    PendingReview,
    HiddenByReports,
    DeletedByAuthor,
    DeletedByAdmin,
}

impl CommentStatus {
    pub fn is_deleted(self) -> bool {
        matches!(self, Self::DeletedByAuthor | Self::DeletedByAdmin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "comment_report_reason", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum CommentReportReason {
    Spam,
    Abuse,
    Illegal,
    Spoiler,
    OffTopic,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "comment_report_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum CommentReportStatus {
    Open,
    Resolved,
    Dismissed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "sensitive_word_action", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum SensitiveWordAction {
    Block,
    Review,
    Mask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommentModerationMode {
    #[default]
    Auto,
    PreModerate,
    Readonly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommentSort {
    #[default]
    Hot,
    Newest,
    Oldest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CommentConfig {
    pub enabled: bool,
    pub moderation_mode: CommentModerationMode,
    pub min_length: i32,
    pub max_length: i32,
    pub max_lines: i32,
    pub max_links: i32,
    pub cooldown_seconds: i32,
    pub rate_limit_10m_user: i32,
    pub rate_limit_daily_user: i32,
    pub rate_limit_10m_ip: i32,
    pub daily_report_limit: i32,
    pub edit_window_minutes: i32,
    pub review_external_links: bool,
    pub auto_hide_report_threshold: i32,
    pub lock_during_active_contest: bool,
}

impl Default for CommentConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            moderation_mode: CommentModerationMode::Auto,
            min_length: 2,
            max_length: 2000,
            max_lines: 40,
            max_links: 2,
            cooldown_seconds: 15,
            rate_limit_10m_user: 5,
            rate_limit_daily_user: 30,
            rate_limit_10m_ip: 15,
            daily_report_limit: 10,
            edit_window_minutes: 15,
            review_external_links: true,
            auto_hide_report_threshold: 3,
            lock_during_active_contest: true,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct PartialCommentConfig {
    enabled: Option<bool>,
    moderation_mode: Option<CommentModerationMode>,
    min_length: Option<i32>,
    max_length: Option<i32>,
    max_lines: Option<i32>,
    max_links: Option<i32>,
    cooldown_seconds: Option<i32>,
    rate_limit_10m_user: Option<i32>,
    rate_limit_daily_user: Option<i32>,
    rate_limit_10m_ip: Option<i32>,
    daily_report_limit: Option<i32>,
    edit_window_minutes: Option<i32>,
    review_external_links: Option<bool>,
    auto_hide_report_threshold: Option<i32>,
    lock_during_active_contest: Option<bool>,
}

impl CommentConfig {
    pub fn from_json_with_defaults(raw: &serde_json::Value) -> Self {
        let mut cfg = Self::default();
        if let Ok(p) = serde_json::from_value::<PartialCommentConfig>(raw.clone()) {
            if let Some(v) = p.enabled {
                cfg.enabled = v;
            }
            if let Some(v) = p.moderation_mode {
                cfg.moderation_mode = v;
            }
            if let Some(v) = p.min_length {
                cfg.min_length = v;
            }
            if let Some(v) = p.max_length {
                cfg.max_length = v;
            }
            if let Some(v) = p.max_lines {
                cfg.max_lines = v;
            }
            if let Some(v) = p.max_links {
                cfg.max_links = v;
            }
            if let Some(v) = p.cooldown_seconds {
                cfg.cooldown_seconds = v;
            }
            if let Some(v) = p.rate_limit_10m_user {
                cfg.rate_limit_10m_user = v;
            }
            if let Some(v) = p.rate_limit_daily_user {
                cfg.rate_limit_daily_user = v;
            }
            if let Some(v) = p.rate_limit_10m_ip {
                cfg.rate_limit_10m_ip = v;
            }
            if let Some(v) = p.daily_report_limit {
                cfg.daily_report_limit = v;
            }
            if let Some(v) = p.edit_window_minutes {
                cfg.edit_window_minutes = v;
            }
            if let Some(v) = p.review_external_links {
                cfg.review_external_links = v;
            }
            if let Some(v) = p.auto_hide_report_threshold {
                cfg.auto_hide_report_threshold = v;
            }
            if let Some(v) = p.lock_during_active_contest {
                cfg.lock_during_active_contest = v;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if !(1..=200).contains(&self.min_length) {
            return Err(AppError::validation("最短评论长度须在 1 到 200 之间", None));
        }
        if !(50..=10_000).contains(&self.max_length) || self.max_length < self.min_length {
            return Err(AppError::validation(
                "最长评论长度须在 50 到 10000 之间且不小于最短长度",
                None,
            ));
        }
        if !(5..=200).contains(&self.max_lines) {
            return Err(AppError::validation("最大换行数须在 5 到 200 之间", None));
        }
        if !(0..=20).contains(&self.max_links) {
            return Err(AppError::validation("最大外链数须在 0 到 20 之间", None));
        }
        if !(0..=3600).contains(&self.cooldown_seconds) {
            return Err(AppError::validation("发评冷却须在 0 到 3600 秒之间", None));
        }
        if !(1..=200).contains(&self.rate_limit_10m_user) {
            return Err(AppError::validation(
                "用户 10 分钟限频须在 1 到 200 之间",
                None,
            ));
        }
        if !(1..=1000).contains(&self.rate_limit_daily_user) {
            return Err(AppError::validation(
                "用户每日发评上限须在 1 到 1000 之间",
                None,
            ));
        }
        if !(1..=1000).contains(&self.rate_limit_10m_ip) {
            return Err(AppError::validation(
                "同 IP 10 分钟限频须在 1 到 1000 之间",
                None,
            ));
        }
        if !(1..=200).contains(&self.daily_report_limit) {
            return Err(AppError::validation("每日举报上限须在 1 到 200 之间", None));
        }
        if !(0..=1440).contains(&self.edit_window_minutes) {
            return Err(AppError::validation(
                "评论编辑窗口须在 0 到 1440 分钟之间",
                None,
            ));
        }
        if !(0..=50).contains(&self.auto_hide_report_threshold) {
            return Err(AppError::validation(
                "自动折叠举报阈值须在 0 到 50 之间",
                None,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveWordRule {
    pub word: String,
    pub normalized: String,
    pub action: SensitiveWordAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModerationAction {
    Publish,
    PendingReview,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModerationOutcome {
    pub action: ModerationAction,
    pub sanitized_md: String,
    pub content_hash: String,
    pub matched_rules: Vec<String>,
}

fn is_invisible_char(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{00AD}'
    ) || (c.is_control() && c != '\n' && c != '\r' && c != '\t')
}

fn fold_fullwidth(c: char) -> char {
    match c {
        '\u{3000}' => ' ',
        '\u{FF01}'..='\u{FF5E}' => char::from_u32((c as u32) - 0xFEE0).unwrap_or(c),
        _ => c,
    }
}

fn is_noise_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '*' | '.'
                | '_'
                | '-'
                | '~'
                | '/'
                | '\\'
                | '|'
                | '`'
                | ','
                | ';'
                | ':'
                | '!'
                | '?'
                | '@'
                | '#'
                | '$'
                | '%'
                | '^'
                | '&'
                | '+'
                | '='
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '<'
                | '>'
                | '\''
                | '"'
                | '·'
                | '•'
                | '。'
                | '，'
                | '、'
                | '；'
                | '：'
                | '！'
                | '？'
                | '（'
                | '）'
                | '【'
                | '】'
                | '《'
                | '》'
                | '—'
                | '…'
        )
}

pub fn is_ascii_only_word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii())
}

/// Normalize a sensitive word for storage & unique deduplication.
pub fn normalize_sensitive_word(raw: &str) -> String {
    let mut std_buf = String::new();
    for c in raw.chars() {
        if is_invisible_char(c) {
            continue;
        }
        let folded = fold_fullwidth(c);
        for lc in folded.to_lowercase() {
            std_buf.push(lc);
        }
    }
    let trimmed = std_buf.trim();
    if is_ascii_only_word(trimmed) {
        // Collapse internal whitespace for pure ASCII terms
        trimmed.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        trimmed
            .chars()
            .filter(|c| !is_noise_separator(*c))
            .collect()
    }
}

struct MappedView {
    text: String,
    /// Original byte span (start, end) for each byte offset in `text` (only valid on char boundaries).
    char_spans: Vec<(usize, usize)>,
    /// Mapping from byte offset in `text` -> index in `char_spans`.
    byte_to_char_idx: Vec<usize>,
}

impl MappedView {
    fn from_source(src: &str, strip_noise: bool) -> Self {
        let mut text = String::with_capacity(src.len());
        let mut char_spans = Vec::new();
        let mut byte_to_char_idx = Vec::with_capacity(src.len() + 1);

        for (orig_start, ch) in src.char_indices() {
            let orig_end = orig_start + ch.len_utf8();
            if is_invisible_char(ch) {
                continue;
            }
            let folded = fold_fullwidth(ch);
            if strip_noise && is_noise_separator(folded) {
                continue;
            }
            for lc in folded.to_lowercase() {
                let idx = char_spans.len();
                char_spans.push((orig_start, orig_end));
                let mut buf = [0u8; 4];
                let encoded = lc.encode_utf8(&mut buf);
                for _ in 0..encoded.len() {
                    byte_to_char_idx.push(idx);
                }
                text.push(lc);
            }
        }
        byte_to_char_idx.push(char_spans.len());

        Self {
            text,
            char_spans,
            byte_to_char_idx,
        }
    }

    fn orig_span_for_match(&self, start_byte: usize, end_byte: usize) -> Option<(usize, usize)> {
        if start_byte >= end_byte || end_byte > self.text.len() {
            return None;
        }
        let first_idx = *self.byte_to_char_idx.get(start_byte)?;
        let last_byte = end_byte.checked_sub(1)?;
        let last_idx = *self.byte_to_char_idx.get(last_byte)?;
        let (orig_start, _) = *self.char_spans.get(first_idx)?;
        let (_, orig_end) = *self.char_spans.get(last_idx)?;
        Some((orig_start, orig_end))
    }
}

fn find_ascii_word_matches(view: &MappedView, needle: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    if needle.is_empty() {
        return spans;
    }
    let hay = view.text.as_bytes();
    let mut offset = 0;
    while let Some(pos) = view.text[offset..].find(needle) {
        let start = offset + pos;
        let end = start + needle.len();
        let left_ok = start == 0 || !hay[start - 1].is_ascii_alphanumeric();
        let right_ok = end == hay.len() || !hay[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            if let Some(span) = view.orig_span_for_match(start, end) {
                spans.push(span);
            }
        }
        offset = start + needle.len().max(1);
    }
    spans
}

fn find_substring_matches(view: &MappedView, needle: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    if needle.is_empty() {
        return spans;
    }
    let mut offset = 0;
    while let Some(pos) = view.text[offset..].find(needle) {
        let start = offset + pos;
        let end = start + needle.len();
        if let Some(span) = view.orig_span_for_match(start, end) {
            spans.push(span);
        }
        offset = end;
    }
    spans
}

fn apply_mask_spans(src: &str, mut spans: Vec<(usize, usize)>) -> String {
    if spans.is_empty() {
        return src.to_string();
    }
    spans.sort_by_key(|&(s, e)| (s, e));
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    for (s, e) in spans {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }

    let mut out = String::with_capacity(src.len());
    let mut cursor = 0;
    for (s, e) in merged {
        if s > cursor {
            out.push_str(&src[cursor..s]);
        }
        out.push_str("***");
        cursor = e;
    }
    if cursor < src.len() {
        out.push_str(&src[cursor..]);
    }
    out
}

/// Replace fenced ```...``` markdown code blocks with spaces so heuristic phone/contact checks
/// do not false-positive on numeric test samples inside code blocks.
pub fn strip_markdown_code_fences(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut in_fence = false;
    for line in src.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            out.push('\n');
            continue;
        }
        if !in_fence {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

pub fn count_external_urls(src: &str) -> usize {
    let lower = src.to_lowercase();
    lower.matches("http://").count() + lower.matches("https://").count()
}

fn contains_china_mobile_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let run = &bytes[start..i];
            if run.len() == 11 && run[0] == b'1' && (b'3'..=b'9').contains(&run[1]) {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

fn contains_contact_solicitation(text: &str) -> bool {
    let lower = text.to_lowercase();
    let triggers = [
        "微信",
        "wechat",
        "vx",
        "qq群",
        "加qq",
        "加群",
        "企鹅群",
        "联系qq",
    ];
    for trigger in triggers {
        let mut offset = 0;
        while let Some(pos) = lower[offset..].find(trigger) {
            let after = offset + pos + trigger.len();
            // Inspect up to 32 bytes after the trigger for a 5+ digit contact ID
            let window_end = (after + 32).min(lower.len());
            let mut slice_end = window_end;
            while slice_end > after && !lower.is_char_boundary(slice_end) {
                slice_end -= 1;
            }
            let window = &lower[after..slice_end];
            let digit_count = window.bytes().filter(|b| b.is_ascii_digit()).count();
            if digit_count >= 5 {
                return true;
            }
            offset = after;
        }
    }
    false
}

pub fn compute_content_hash(src: &str) -> String {
    let std_view = MappedView::from_source(src, false);
    let compact: String = std_view
        .text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut hasher = Sha256::new();
    hasher.update(compact.as_bytes());
    hex::encode(hasher.finalize())
}

/// Outcome of screening a short single-field profile text (e.g. user bio) against the sensitive word library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileTextScreen {
    /// Text is acceptable; contains the (possibly masked) text to persist.
    Accept(String),
    /// Text hits a `block` or `review` rule. Profile fields have no moderation queue, so both are rejected.
    Reject,
}

/// Screen a short profile text (bio / signature) with the same anti-bypass normalization as comments.
/// `mask` rules are replaced with `***`; `block` / `review` rules reject the text.
pub fn screen_profile_text(raw: &str, words: &[SensitiveWordRule]) -> ProfileTextScreen {
    let trimmed = raw.trim();
    let std_view = MappedView::from_source(trimmed, false);
    let stripped_view = MappedView::from_source(trimmed, true);
    let mut mask_spans: Vec<(usize, usize)> = Vec::new();

    for rule in words {
        if rule.normalized.is_empty() {
            continue;
        }
        let spans = if is_ascii_only_word(&rule.normalized) {
            find_ascii_word_matches(&std_view, &rule.normalized)
        } else {
            find_substring_matches(&stripped_view, &rule.normalized)
        };
        if spans.is_empty() {
            continue;
        }
        match rule.action {
            SensitiveWordAction::Block | SensitiveWordAction::Review => {
                return ProfileTextScreen::Reject
            }
            SensitiveWordAction::Mask => mask_spans.extend(spans),
        }
    }
    ProfileTextScreen::Accept(apply_mask_spans(trimmed, mask_spans))
}

/// Result of scanning a single text string against the sensitive word library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveTextScan {
    pub has_block: bool,
    pub has_review: bool,
    pub masked_text: String,
    pub matched_rules: Vec<String>,
}

/// Reusable sensitive-word scanner shared by comments, solutions, and other community content.
pub fn screen_sensitive_text(trimmed: &str, words: &[SensitiveWordRule]) -> SensitiveTextScan {
    let std_view = MappedView::from_source(trimmed, false);
    let stripped_view = MappedView::from_source(trimmed, true);

    let mut matched_rules: Vec<String> = Vec::new();
    let mut has_block = false;
    let mut has_review = false;
    let mut mask_spans: Vec<(usize, usize)> = Vec::new();

    for rule in words {
        if rule.normalized.is_empty() {
            continue;
        }
        let spans = if is_ascii_only_word(&rule.normalized) {
            find_ascii_word_matches(&std_view, &rule.normalized)
        } else {
            find_substring_matches(&stripped_view, &rule.normalized)
        };
        if spans.is_empty() {
            continue;
        }
        match rule.action {
            SensitiveWordAction::Block => {
                has_block = true;
                matched_rules.push(format!("block:{}", rule.word));
            }
            SensitiveWordAction::Review => {
                has_review = true;
                matched_rules.push(format!("review:{}", rule.word));
            }
            SensitiveWordAction::Mask => {
                mask_spans.extend(spans);
                matched_rules.push(format!("mask:{}", rule.word));
            }
        }
    }

    let masked_text = apply_mask_spans(trimmed, mask_spans);
    SensitiveTextScan {
        has_block,
        has_review,
        masked_text,
        matched_rules,
    }
}

/// Pure, deterministic content-safety evaluation for a comment submission or edit.
pub fn evaluate_comment_content(
    raw_content: &str,
    cfg: &CommentConfig,
    words: &[SensitiveWordRule],
    is_staff: bool,
) -> Result<ModerationOutcome, AppError> {
    let trimmed = raw_content.trim();
    let char_len = trimmed.chars().count() as i32;
    if char_len < cfg.min_length {
        return Err(AppError::validation(
            format!("评论内容不能少于 {} 个字符", cfg.min_length),
            None,
        ));
    }
    if char_len > cfg.max_length {
        return Err(AppError::validation(
            format!("评论内容不能超过 {} 个字符", cfg.max_length),
            None,
        ));
    }
    let line_count = trimmed.lines().count() as i32;
    if line_count > cfg.max_lines {
        return Err(AppError::validation(
            format!("评论行数不能超过 {} 行", cfg.max_lines),
            None,
        ));
    }

    let url_count = count_external_urls(trimmed) as i32;
    if !is_staff && url_count > cfg.max_links {
        return Err(AppError::validation(
            format!("单条评论最多包含 {} 个外部链接", cfg.max_links),
            None,
        ));
    }

    let scan = screen_sensitive_text(trimmed, words);
    let mut matched_rules = scan.matched_rules;
    let has_block = scan.has_block;
    let mut has_review = scan.has_review;

    let content_hash = compute_content_hash(trimmed);

    if has_block && !is_staff {
        return Ok(ModerationOutcome {
            action: ModerationAction::Block,
            sanitized_md: String::new(),
            content_hash,
            matched_rules,
        });
    }

    if cfg.review_external_links && !is_staff {
        let prose = strip_markdown_code_fences(trimmed);
        let prose_std = MappedView::from_source(&prose, false);
        if count_external_urls(&prose_std.text) > 0 {
            has_review = true;
            matched_rules.push("heuristic:external_url".to_string());
        }
        if contains_china_mobile_number(&prose_std.text) {
            has_review = true;
            matched_rules.push("heuristic:phone_number".to_string());
        }
        if contains_contact_solicitation(&prose_std.text) {
            has_review = true;
            matched_rules.push("heuristic:contact_solicitation".to_string());
        }
    }

    if !is_staff && cfg.moderation_mode == CommentModerationMode::PreModerate {
        has_review = true;
        matched_rules.push("mode:pre_moderate".to_string());
    }

    let sanitized_md = scan.masked_text;
    let action = if has_review && !is_staff {
        ModerationAction::PendingReview
    } else {
        ModerationAction::Publish
    };

    Ok(ModerationOutcome {
        action,
        sanitized_md,
        content_hash,
        matched_rules,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(word: &str, action: SensitiveWordAction) -> SensitiveWordRule {
        SensitiveWordRule {
            word: word.to_string(),
            normalized: normalize_sensitive_word(word),
            action,
        }
    }

    #[test]
    fn profile_text_screen_masks_and_rejects() {
        let rules = vec![
            rule("赌博", SensitiveWordAction::Block),
            rule("代写", SensitiveWordAction::Review),
            rule("垃圾", SensitiveWordAction::Mask),
        ];
        assert_eq!(
            screen_profile_text("  热爱算法 · 拒绝垃*圾代码  ", &rules),
            ProfileTextScreen::Accept("热爱算法 · 拒绝***代码".to_string())
        );
        assert_eq!(
            screen_profile_text("承接代\u{200B}写", &rules),
            ProfileTextScreen::Reject
        );
        assert_eq!(
            screen_profile_text("赌 博", &rules),
            ProfileTextScreen::Reject
        );
        assert_eq!(
            screen_profile_text("ACM 校队", &rules),
            ProfileTextScreen::Accept("ACM 校队".to_string())
        );
    }

    #[test]
    fn anti_evasion_chinese_obfuscation_and_block_priority() {
        let cfg = CommentConfig::default();
        let rules = vec![
            rule("赌博", SensitiveWordAction::Block),
            rule("代写", SensitiveWordAction::Review),
            rule("垃圾", SensitiveWordAction::Mask),
        ];

        // Zero-width + asterisk obfuscation hits block
        let res =
            evaluate_comment_content("欢迎参加赌\u{200B}*博项目，垃圾代写", &cfg, &rules, false)
                .unwrap();
        assert_eq!(res.action, ModerationAction::Block);

        // Mask replaces obfuscated original slice cleanly
        let res2 = evaluate_comment_content("这道题真是垃*圾题啊", &cfg, &rules, false).unwrap();
        assert_eq!(res2.action, ModerationAction::Publish);
        assert_eq!(res2.sanitized_md, "这道题真是***题啊");
    }

    #[test]
    fn ascii_word_boundary_prevents_code_false_positives() {
        let cfg = CommentConfig::default();
        let rules = vec![rule("sb", SensitiveWordAction::Block)];

        // Code identifier containing "sb" must NOT trigger
        let ok = evaluate_comment_content(
            "使用 `std::substr` 和变量 `asb` 就能 AC",
            &cfg,
            &rules,
            false,
        )
        .unwrap();
        assert_eq!(ok.action, ModerationAction::Publish);

        // Standalone word (including fullwidth) MUST trigger
        let blocked = evaluate_comment_content("你真是个 ＳＢ 啊", &cfg, &rules, false).unwrap();
        assert_eq!(blocked.action, ModerationAction::Block);
    }

    #[test]
    fn heuristics_detect_links_and_contacts_while_ignoring_code_blocks() {
        let cfg = CommentConfig::default();

        // 11-digit number inside fenced code block should NOT trigger review
        let code_comment = "样例测试数据：\n```\n13800138000\n```\n这样就能过了";
        let ok = evaluate_comment_content(code_comment, &cfg, &[], false).unwrap();
        assert_eq!(ok.action, ModerationAction::Publish);

        // Mobile number in prose triggers review
        let phone =
            evaluate_comment_content("加我电话 13800138000 一起讨论", &cfg, &[], false).unwrap();
        assert_eq!(phone.action, ModerationAction::PendingReview);
        assert!(phone
            .matched_rules
            .contains(&"heuristic:phone_number".to_string()));

        // WeChat solicitation triggers review
        let wx = evaluate_comment_content("有偿解题加微信 12345678", &cfg, &[], false).unwrap();
        assert_eq!(wx.action, ModerationAction::PendingReview);
        assert!(wx
            .matched_rules
            .contains(&"heuristic:contact_solicitation".to_string()));

        // External URL within max_links triggers review; exceeding max_links errors
        let url_one =
            evaluate_comment_content("参考 https://example.com/a", &cfg, &[], false).unwrap();
        assert_eq!(url_one.action, ModerationAction::PendingReview);

        let url_many = evaluate_comment_content(
            "https://a.com https://b.com https://c.com",
            &cfg,
            &[],
            false,
        );
        assert!(url_many.is_err());
    }

    #[test]
    fn pre_moderate_and_config_validation() {
        let mut cfg = CommentConfig::default();
        assert!(cfg.validate().is_ok());

        cfg.moderation_mode = CommentModerationMode::PreModerate;
        let user_res = evaluate_comment_content("很棒的一道动态规划题", &cfg, &[], false).unwrap();
        assert_eq!(user_res.action, ModerationAction::PendingReview);

        let staff_res =
            evaluate_comment_content("官方提示：注意 long long", &cfg, &[], true).unwrap();
        assert_eq!(staff_res.action, ModerationAction::Publish);

        cfg.max_length = 10;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn channel_slug_accent_and_name_validation() {
        assert_eq!(validate_channel_slug("General").unwrap(), "general");
        assert_eq!(validate_channel_slug("icpc-2026").unwrap(), "icpc-2026");
        assert_eq!(validate_channel_slug("a1").unwrap(), "a1");
        // Reject too short, leading/trailing hyphen, reserved words, invalid chars
        assert!(validate_channel_slug("a").is_err());
        assert!(validate_channel_slug("-abc").is_err());
        assert!(validate_channel_slug("abc-").is_err());
        assert!(validate_channel_slug("feed").is_err());
        assert!(validate_channel_slug("all").is_err());
        assert!(validate_channel_slug("bad_slug").is_err());

        for a in DISCUSSION_CHANNEL_ACCENTS {
            assert_eq!(validate_channel_accent(a).unwrap(), *a);
        }
        assert!(validate_channel_accent("red").is_err());

        let (zh, en) = validate_channel_name(" 综合交流 ", " General ").unwrap();
        assert_eq!(zh, "综合交流");
        assert_eq!(en, "General");
        assert!(validate_channel_name("", "General").is_err());
        assert!(validate_channel_name("综合", "   ").is_err());
    }

    #[test]
    fn comment_excerpt_redacts_spoiler_and_strips_markdown() {
        assert_eq!(build_comment_excerpt("完整 AC 代码在这里", true, 120), "");
        let md = "## 思路\n使用 **Dijkstra** 参考 [OI Wiki](https://oi-wiki.org)\n```cpp\nint x = 1;\n```\n复杂度 `O(m log n)`";
        let ex = build_comment_excerpt(md, false, 180);
        assert!(ex.contains("Dijkstra"));
        assert!(ex.contains("OI Wiki"));
        assert!(!ex.contains("https://oi-wiki.org"));
        assert!(!ex.contains("int x = 1"));
        assert!(ex.contains("[code]"));

        let short = build_comment_excerpt("一二三四五六七八九十", false, 5);
        assert_eq!(short, "一二三四五…");
    }
}
