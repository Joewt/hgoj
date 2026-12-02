//! Shared helpers for SQL keyword search.

/// Build a `%keyword%` pattern for `ILIKE`, escaping the LIKE wildcard characters
/// (`\`, `%`, `_`) so user input is always matched literally.
///
/// PostgreSQL's `LIKE` / `ILIKE` uses backslash as the default escape character, so
/// no explicit `ESCAPE` clause is required.
pub fn like_pattern(input: &str) -> String {
    let mut pattern = String::with_capacity(input.len() + 2);
    pattern.push('%');
    for ch in input.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn plain_text_is_wrapped() {
        assert_eq!(like_pattern("区间求和"), "%区间求和%");
    }

    #[test]
    fn wildcard_characters_are_escaped() {
        assert_eq!(like_pattern("100%"), "%100\\%%");
        assert_eq!(like_pattern("a_b"), "%a\\_b%");
        assert_eq!(like_pattern("a\\b"), "%a\\\\b%");
    }
}
