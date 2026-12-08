//! `hgoj://` 深链白名单解析器（与前端路由表严格对齐）。

use url::Url;

/// 将 `hgoj://...` 映射为站内前端路由路径；非法路径一律回落 `/`。
pub fn parse_deep_link(uri: &str) -> String {
    let Ok(parsed) = Url::parse(uri.trim()) else {
        return "/".to_string();
    };
    if !parsed.scheme().eq_ignore_ascii_case("hgoj") {
        return "/".to_string();
    }

    let Some(host) = parsed.host_str() else {
        return "/".to_string();
    };
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|seg| !seg.is_empty()).collect())
        .unwrap_or_default();

    match host.to_ascii_lowercase().as_str() {
        "problem" => {
            if segments.len() == 1 && is_positive_int(segments[0]) {
                format!("/problems/{}", segments[0])
            } else {
                "/".to_string()
            }
        }
        "contest" => {
            if segments.len() == 1 && is_positive_int(segments[0]) {
                format!("/contests/{}", segments[0])
            } else {
                "/".to_string()
            }
        }
        "submission" => {
            if segments.len() == 1 && is_positive_int(segments[0]) {
                format!("/submissions/{}", segments[0])
            } else {
                "/".to_string()
            }
        }
        "discussion" => match segments.as_slice() {
            [channel] if is_valid_channel_slug(channel) => {
                format!("/discussions?channel={channel}")
            }
            [channel, comment_id]
                if is_valid_channel_slug(channel) && is_positive_int(comment_id) =>
            {
                format!("/discussions?channel={channel}#comment-{comment_id}")
            }
            _ => "/".to_string(),
        },
        "workbench" => match segments.as_slice() {
            ["problem", id] if is_positive_int(id) => format!("/workbench/problem/{id}"),
            ["contest", cid, label] if is_positive_int(cid) && is_valid_contest_label(label) => {
                format!("/workbench/contest/{cid}/{label}")
            }
            _ => "/".to_string(),
        },
        _ => "/".to_string(),
    }
}

pub fn extract_deep_link_from_args(args: &[String]) -> Option<String> {
    args.iter()
        .find(|arg| arg.trim().to_ascii_lowercase().starts_with("hgoj://"))
        .map(|uri| parse_deep_link(uri))
}

fn is_positive_int(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u64>().is_ok_and(|n| n > 0)
}

fn is_valid_channel_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn is_valid_contest_label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 8 && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_whitelisted_deep_links_and_rejects_invalid_ones() {
        assert_eq!(parse_deep_link("hgoj://problem/42"), "/problems/42");
        assert_eq!(parse_deep_link("hgoj://contest/7"), "/contests/7");
        assert_eq!(parse_deep_link("hgoj://submission/31"), "/submissions/31");
        assert_eq!(
            parse_deep_link("hgoj://discussion/general"),
            "/discussions?channel=general"
        );
        assert_eq!(
            parse_deep_link("hgoj://discussion/qa-help/128"),
            "/discussions?channel=qa-help#comment-128"
        );
        assert_eq!(
            parse_deep_link("hgoj://workbench/problem/42"),
            "/workbench/problem/42"
        );
        assert_eq!(
            parse_deep_link("hgoj://workbench/contest/5/A"),
            "/workbench/contest/5/A"
        );

        // Reject invalid / malicious targets
        assert_eq!(parse_deep_link("hgoj://problem/0"), "/");
        assert_eq!(parse_deep_link("hgoj://problem/../admin"), "/");
        assert_eq!(parse_deep_link("hgoj://discussion/BadSlug!"), "/");
        assert_eq!(parse_deep_link("hgoj://unknown/1"), "/");
        assert_eq!(parse_deep_link("https://hgoj.ac/problems/1"), "/");
    }
}
