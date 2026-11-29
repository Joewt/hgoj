use hgoj_domain::JudgeResult;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// Compare expected output file against user output file using ZOJ / HUSTOJ semantics:
/// - Exact match after normalizing `\r\n` -> `\n` and ignoring trailing whitespace on lines
///   and trailing blank lines -> `Accepted`
/// - Identical sequence of non-whitespace tokens, differing only in whitespace -> `PresentationError`
/// - Any non-whitespace token mismatch -> `WrongAnswer`
pub fn compare_files(expected_path: &Path, user_path: &Path) -> std::io::Result<JudgeResult> {
    let expected = read_all(expected_path)?;
    let user = read_all(user_path)?;
    Ok(compare_bytes(&expected, &user))
}

fn read_all(path: &Path) -> std::io::Result<Vec<u8>> {
    let f = File::open(path)?;
    let mut reader = BufReader::new(f);
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf)?;
    Ok(buf)
}

pub fn compare_bytes(expected: &[u8], user: &[u8]) -> JudgeResult {
    // Pass 1: exact line-by-line comparison ignoring `\r`, trailing spaces per line, and trailing empty lines.
    if lines_equal_relaxed(expected, user) {
        return JudgeResult::Accepted;
    }

    // Pass 2: compare non-whitespace bytes concatenated (ZOJ/HUSTOJ PE semantics:
    // if all non-whitespace tokens/characters match after stripping whitespace, it's PE, else WA).
    let exp_tokens = expected
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace());
    let usr_tokens = user.iter().copied().filter(|b| !b.is_ascii_whitespace());

    if exp_tokens.eq(usr_tokens) {
        JudgeResult::PresentationError
    } else {
        JudgeResult::WrongAnswer
    }
}

fn normalized_lines(bytes: &[u8]) -> Vec<&[u8]> {
    let mut lines: Vec<&[u8]> = bytes
        .split(|&b| b == b'\n')
        .map(|line| {
            let mut end = line.len();
            while end > 0 && matches!(line[end - 1], b' ' | b'\t' | b'\r' | 0x0b | 0x0c) {
                end -= 1;
            }
            &line[..end]
        })
        .collect();

    while matches!(lines.last(), Some(l) if l.is_empty()) {
        lines.pop();
    }
    lines
}

fn lines_equal_relaxed(expected: &[u8], user: &[u8]) -> bool {
    normalized_lines(expected) == normalized_lines(user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_is_ac() {
        assert_eq!(
            compare_bytes(b"1 2 3\n4 5\n", b"1 2 3\n4 5\n"),
            JudgeResult::Accepted
        );
    }

    #[test]
    fn crlf_and_trailing_spaces_and_blank_lines_are_ac() {
        assert_eq!(
            compare_bytes(b"hello world\r\nfoo\r\n", b"hello world   \nfoo\t\n\n\n"),
            JudgeResult::Accepted
        );
    }

    #[test]
    fn missing_trailing_newline_is_ac() {
        assert_eq!(compare_bytes(b"42\n", b"42"), JudgeResult::Accepted);
    }

    #[test]
    fn extra_internal_spaces_or_newlines_are_pe() {
        assert_eq!(
            compare_bytes(b"1 2 3\n", b"1   2\n3\n"),
            JudgeResult::PresentationError
        );
        assert_eq!(
            compare_bytes(b"1\n2\n", b"1\n\n2\n"),
            JudgeResult::PresentationError
        );
    }

    #[test]
    fn different_values_are_wa() {
        assert_eq!(compare_bytes(b"42\n", b"43\n"), JudgeResult::WrongAnswer);
        assert_eq!(
            compare_bytes(b"1 2\n", b"1 2 3\n"),
            JudgeResult::WrongAnswer
        );
        assert_eq!(compare_bytes(b"42\n", b""), JudgeResult::WrongAnswer);
    }

    #[test]
    fn empty_outputs_are_ac() {
        assert_eq!(compare_bytes(b"", b"\n  \r\n"), JudgeResult::Accepted);
    }
}
