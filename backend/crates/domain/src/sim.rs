//! Pure-Rust token-normalized N-gram code similarity engine (SIM).
//! Strips comments/whitespace, normalizes user identifiers, numbers, and string literals,
//! then computes Sørensen–Dice similarity over 5-token shingles (0..=100%).

use std::collections::HashSet;

const SHINGLE_SIZE: usize = 5;

const KEYWORDS: &[&str] = &[
    "if",
    "else",
    "for",
    "while",
    "do",
    "switch",
    "case",
    "default",
    "break",
    "continue",
    "return",
    "struct",
    "class",
    "enum",
    "union",
    "typedef",
    "using",
    "namespace",
    "template",
    "typename",
    "public",
    "private",
    "protected",
    "static",
    "const",
    "constexpr",
    "void",
    "bool",
    "char",
    "short",
    "int",
    "long",
    "float",
    "double",
    "unsigned",
    "signed",
    "auto",
    "new",
    "delete",
    "try",
    "catch",
    "throw",
    "true",
    "false",
    "nullptr",
    "null",
    "None",
    "True",
    "False",
    "def",
    "lambda",
    "import",
    "from",
    "as",
    "pass",
    "yield",
    "with",
    "in",
    "is",
    "not",
    "and",
    "or",
    "elif",
    "func",
    "package",
    "var",
    "range",
    "chan",
    "go",
    "defer",
    "select",
    "interface",
    "map",
    "vector",
    "string",
    "include",
    "define",
    "cin",
    "cout",
    "printf",
    "scanf",
];

fn is_keyword(ident: &str) -> bool {
    KEYWORDS.contains(&ident)
}

/// Tokenize source code into canonical structural tokens (immune to renaming & formatting).
pub fn tokenize_normalized(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < n {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
        if b == b'#' {
            let start = i + 1;
            let mut j = start;
            while j < n && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            let directive = &source[start..j];
            if matches!(
                directive,
                "include" | "define" | "ifdef" | "ifndef" | "endif" | "pragma"
            ) {
                tokens.push(format!("#{}", directive));
                i = j;
            } else {
                while i < n && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            tokens.push("STR".to_string());
            continue;
        }
        if b.is_ascii_digit() {
            while i < n
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            tokens.push("NUM".to_string());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &source[start..i];
            if is_keyword(word) {
                tokens.push(word.to_string());
            } else {
                tokens.push("ID".to_string());
            }
            continue;
        }
        if i + 1 < n {
            let two = &source[i..i + 2];
            if matches!(
                two,
                "==" | "!="
                    | "<="
                    | ">="
                    | "&&"
                    | "||"
                    | "++"
                    | "--"
                    | "<<"
                    | ">>"
                    | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "->"
                    | "::"
                    | ":="
            ) {
                tokens.push(two.to_string());
                i += 2;
                continue;
            }
        }
        tokens.push((b as char).to_string());
        i += 1;
    }
    tokens
}

fn fnv1a_shingle(window: &[String]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for tok in window {
        for b in tok.as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn shingle_set(tokens: &[String]) -> HashSet<u64> {
    if tokens.len() < SHINGLE_SIZE {
        if tokens.is_empty() {
            return HashSet::new();
        }
        let mut s = HashSet::new();
        s.insert(fnv1a_shingle(tokens));
        return s;
    }
    tokens.windows(SHINGLE_SIZE).map(fnv1a_shingle).collect()
}

/// Compute token-normalized similarity percentage (0..=100) between two source files.
pub fn compute_similarity_pct(src_a: &str, src_b: &str) -> i16 {
    let tok_a = tokenize_normalized(src_a);
    let tok_b = tokenize_normalized(src_b);
    if tok_a.len() < 12 || tok_b.len() < 12 {
        return 0;
    }
    let set_a = shingle_set(&tok_a);
    let set_b = shingle_set(&tok_b);
    if set_a.is_empty() || set_b.is_empty() {
        return 0;
    }
    let inter = set_a.intersection(&set_b).count();
    let dice = (2.0 * inter as f64) / ((set_a.len() + set_b.len()) as f64);
    (dice * 100.0).round().clamp(0.0, 100.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renamed_variables_and_comments_still_score_high() {
        let a = r#"
        #include <iostream>
        using namespace std;
        int main() {
            int n; cin >> n;
            long long sum = 0;
            for (int i = 0; i < n; ++i) {
                long long x; cin >> x;
                sum += x;
            }
            cout << sum << "\n";
            return 0;
        }
        "#;
        let b = r#"
        // Completely different variable names and comments!
        #include <iostream>
        using namespace std;
        int main() {
            int cnt; cin >> cnt;
            long long total_ans = 0; /* accumulate */
            for (int idx = 0; idx < cnt; ++idx) {
                long long val; cin >> val;
                total_ans += val;
            }
            cout << total_ans << "\n";
            return 0;
        }
        "#;
        let sim = compute_similarity_pct(a, b);
        assert!(sim >= 95, "expected >=95%, got {}%", sim);
    }

    #[test]
    fn different_algorithms_score_low() {
        let a = r#"
        #include <iostream>
        int main() {
            int n; std::cin >> n;
            long long res = 1;
            for (int i = 1; i <= n; i++) res *= i;
            std::cout << res << "\n";
        }
        "#;
        let b = r#"
        #include <vector>
        #include <algorithm>
        #include <iostream>
        int main() {
            int m; std::cin >> m;
            std::vector<int> arr(m);
            for (int &v : arr) std::cin >> v;
            std::sort(arr.begin(), arr.end());
            while (m-- > 0) { if (arr[m] % 2 == 0) std::cout << arr[m] << " "; }
        }
        "#;
        let sim = compute_similarity_pct(a, b);
        assert!(sim < 50, "expected <50%, got {}%", sim);
    }

    #[test]
    fn short_or_empty_sources_return_zero_and_identical_returns_100() {
        assert_eq!(compute_similarity_pct("", ""), 0);
        assert_eq!(compute_similarity_pct("int x = 1;", "int x = 1;"), 0);

        let py_a = r#"
# hash comment ignored
def solve(n):
    total = 0
    for idx in range(n):
        if idx % 2 == 0:
            total += idx * 3 + 1
    return "done\n"
"#;
        let py_b = r#"
# another comment
def compute(limit):
    acc = 0
    for k in range(limit):
        if k % 2 == 0:
            acc += k * 3 + 1
    return 'other\'s'
"#;
        assert_eq!(compute_similarity_pct(py_a, py_a), 100);
        assert!(compute_similarity_pct(py_a, py_b) >= 90);
    }
}
