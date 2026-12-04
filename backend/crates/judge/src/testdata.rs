use anyhow::{bail, Context, Result};
use hgoj_sandbox::SpjMode;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct TestCase {
    pub name: String,
    pub in_path: PathBuf,
    pub out_path: PathBuf,
    pub out_size: u64,
}

#[derive(Debug, Clone)]
pub struct ProblemTestData {
    pub cases: Vec<TestCase>,
    pub spj_bin: Option<(PathBuf, SpjMode)>,
}

/// Extract subtask prefix before the first `.` (mirrors upstream HUSTOJ `same_subtask`).
pub fn subtask_prefix(case_name: &str) -> Option<&str> {
    case_name.split_once('.').map(|(prefix, _)| prefix)
}

/// Discover paired `.in` and `.out` files inside a cached problem testdata directory safely (no symlinks).
pub fn load_problem_dir_testdata(
    problem_dir: &Path,
    problem_id: i64,
    is_special_judge: bool,
    spj_type: &str,
    expected_spj_sha256: Option<&str>,
) -> Result<ProblemTestData> {
    if !problem_dir.exists() {
        bail!("题目 {} 缺少测试数据目录", problem_id);
    }

    let canon_dir = std::fs::canonicalize(problem_dir)
        .with_context(|| format!("failed to canonicalize problem dir {:?}", problem_dir))?;

    let mut cases = Vec::new();
    for entry in std::fs::read_dir(&canon_dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() || !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("in") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let out_path = canon_dir.join(format!("{}.out", stem));
        let out_meta = match std::fs::symlink_metadata(&out_path) {
            Ok(m) if !m.file_type().is_symlink() && m.is_file() => m,
            _ => continue,
        };

        cases.push(TestCase {
            name: stem.to_string(),
            in_path: path,
            out_path,
            out_size: out_meta.len(),
        });
    }

    cases.sort_by(|a, b| natural_cmp(&a.name, &b.name));

    let spj_bin = if is_special_judge {
        let tpj = canon_dir.join("tpj");
        let spj = canon_dir.join("spj");
        let (chosen, mode) = if spj_type == "testlib" || tpj.is_file() {
            let bin = if tpj.is_file() { tpj } else { spj };
            (bin, SpjMode::Testlib)
        } else {
            (spj, SpjMode::Hustoj)
        };

        let meta = std::fs::symlink_metadata(&chosen)
            .with_context(|| format!("题目 {} 启用了 SPJ，但未找到特判可执行文件", problem_id))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            bail!("SPJ 文件必须是常规文件");
        }
        if let Some(expected_hash) = expected_spj_sha256 {
            let bytes = std::fs::read(&chosen)?;
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            let actual = hex::encode(hasher.finalize());
            if actual != expected_hash {
                bail!("SPJ 二进制校验和不匹配");
            }
        }
        Some((chosen, mode))
    } else {
        None
    };

    Ok(ProblemTestData { cases, spj_bin })
}

/// Natural ordering so "2" comes before "10".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ac), Some(&bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut an = String::new();
                while let Some(&c) = ai.peek() {
                    if c.is_ascii_digit() {
                        an.push(c);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut bn = String::new();
                while let Some(&c) = bi.peek() {
                    if c.is_ascii_digit() {
                        bn.push(c);
                        bi.next();
                    } else {
                        break;
                    }
                }
                let ord = an
                    .trim_start_matches('0')
                    .len()
                    .cmp(&bn.trim_start_matches('0').len())
                    .then_with(|| an.trim_start_matches('0').cmp(bn.trim_start_matches('0')))
                    .then_with(|| an.len().cmp(&bn.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(_), Some(_)) => {
                let ac = ai.next().unwrap();
                let bc = bi.next().unwrap();
                let ord = ac.cmp(&bc);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sorting_orders_numbers_correctly() {
        let mut names = vec!["case10", "case2", "case1", "case20", "case3"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["case1", "case2", "case3", "case10", "case20"]);
    }

    #[test]
    fn subtask_prefix_detection() {
        assert_eq!(subtask_prefix("sub1.01"), Some("sub1"));
        assert_eq!(subtask_prefix("sub2.10"), Some("sub2"));
        assert_eq!(subtask_prefix("01"), None);
    }

    #[test]
    fn load_problem_dir_testdata_discovers_pairs_ignores_symlinks_and_verifies_spj() {
        let dir = std::env::temp_dir().join(format!("hgoj-testdata-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Missing dir fails
        assert!(load_problem_dir_testdata(&dir.join("missing"), 1, false, "hustoj", None).is_err());

        std::fs::write(dir.join("case10.in"), b"10\n").unwrap();
        std::fs::write(dir.join("case10.out"), b"100\n").unwrap();
        std::fs::write(dir.join("case2.in"), b"2\n").unwrap();
        std::fs::write(dir.join("case2.out"), b"4\n").unwrap();
        std::fs::write(dir.join("unpaired.in"), b"0\n").unwrap();
        std::fs::write(dir.join("notes.txt"), b"ignored").unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("case2.in"), dir.join("sym.in")).unwrap();
            std::os::unix::fs::symlink(dir.join("case2.out"), dir.join("sym.out")).unwrap();
        }

        let td = load_problem_dir_testdata(&dir, 42, false, "hustoj", None).unwrap();
        let names: Vec<&str> = td.cases.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["case2", "case10"]);
        assert_eq!(td.cases[0].out_size, 2);
        assert!(td.spj_bin.is_none());

        // Missing SPJ binary fails when is_special_judge = true
        assert!(load_problem_dir_testdata(&dir, 42, true, "hustoj", None).is_err());

        // HUSTOJ SPJ with SHA256 verification
        let spj_bytes = b"fake-spj-binary";
        std::fs::write(dir.join("spj"), spj_bytes).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(spj_bytes);
        let expected_sha = hex::encode(hasher.finalize());

        let td_spj =
            load_problem_dir_testdata(&dir, 42, true, "hustoj", Some(&expected_sha)).unwrap();
        assert_eq!(td_spj.spj_bin.as_ref().unwrap().1, SpjMode::Hustoj);

        // Wrong SHA256 fails
        assert!(load_problem_dir_testdata(&dir, 42, true, "hustoj", Some("badhash")).is_err());

        // Testlib tpj auto-detection
        std::fs::write(dir.join("tpj"), b"fake-tpj").unwrap();
        let td_tpj = load_problem_dir_testdata(&dir, 42, true, "hustoj", None).unwrap();
        assert_eq!(td_tpj.spj_bin.as_ref().unwrap().1, SpjMode::Testlib);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn natural_cmp_edge_cases() {
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Greater);
        assert_eq!(natural_cmp("a", "ab"), Ordering::Less);
        assert_eq!(natural_cmp("ab", "a"), Ordering::Greater);
        assert_eq!(natural_cmp("same", "same"), Ordering::Equal);
    }
}
