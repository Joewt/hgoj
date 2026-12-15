use hgoj_domain::AppError;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn collect_problem_files(dir: &Path) -> Result<BTreeMap<String, PathBuf>, AppError> {
    let mut files = BTreeMap::new();
    if !dir.is_dir() {
        return Ok(files);
    }
    for entry in std::fs::read_dir(dir).map_err(|e| AppError::Internal(e.to_string()))? {
        let entry = entry.map_err(|e| AppError::Internal(e.to_string()))?;
        let ft = entry
            .file_type()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        if ft.is_symlink() || !ft.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        files.insert(name, entry.path());
    }
    Ok(files)
}

/// Compute a deterministic SHA256 digest over all regular files in a problem's data directory.
pub fn compute_problem_dir_sha256(dir: &Path) -> Result<Option<String>, AppError> {
    let files = collect_problem_files(dir)?;
    if files.is_empty() {
        return Ok(None);
    }
    let mut hasher = Sha256::new();
    for (name, path) in files {
        let bytes = std::fs::read(&path).map_err(|e| AppError::Internal(e.to_string()))?;
        hasher.update(name.as_bytes());
        hasher.update([0u8]);
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update([0u8]);
        hasher.update(&bytes);
    }
    Ok(Some(hex::encode(hasher.finalize())))
}

/// Build an in-memory ZIP bundle of all regular files in a problem directory alongside its deterministic SHA256.
pub fn build_problem_testdata_zip(dir: &Path) -> Result<(Vec<u8>, String), AppError> {
    let files = collect_problem_files(dir)?;
    if files.is_empty() {
        return Err(AppError::not_found("该题目暂无测试数据"));
    }

    let mut hasher = Sha256::new();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        for (name, path) in files {
            let bytes = std::fs::read(&path).map_err(|e| AppError::Internal(e.to_string()))?;
            hasher.update(name.as_bytes());
            hasher.update([0u8]);
            hasher.update((bytes.len() as u64).to_be_bytes());
            hasher.update([0u8]);
            hasher.update(&bytes);

            let is_exec = name == "spj" || name == "tpj";
            let opts = if is_exec {
                SimpleFileOptions::default().unix_permissions(0o755)
            } else {
                SimpleFileOptions::default().unix_permissions(0o644)
            };
            zip.start_file(&name, opts)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            zip.write_all(&bytes)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        zip.finish()
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }

    let sha256 = hex::encode(hasher.finalize());
    Ok((buf.into_inner(), sha256))
}

/// Directory hash sidecar (`<dir>/.version`) keeps the authoritative hash on the shared volume,
/// so a stale DB row cannot serve a wrong 304 after a concurrent replacement.
pub fn read_version_sidecar(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(".version")).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

pub fn write_version_sidecar(dir: &Path, sha: Option<&str>) {
    let Some(sha) = sha.filter(|s| !s.is_empty()) else {
        let _ = std::fs::remove_file(dir.join(".version"));
        return;
    };
    let tmp = dir.join(".version.tmp");
    if std::fs::write(&tmp, sha.as_bytes()).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join(".version"));
    }
}

/// Vendored testlib.h (MikeMirzayanov/testlib) written next to a checker before compilation.
pub const TESTLIB_H: &str = include_str!("../assets/testlib.h");

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use zip::ZipArchive;

    #[test]
    fn sha256_and_zip_bundle_are_deterministic_and_filter_dotfiles_and_symlinks() {
        let dir = std::env::temp_dir().join(format!("hgoj-bundle-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        // Missing or empty directory
        assert_eq!(compute_problem_dir_sha256(&dir).unwrap(), None);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(compute_problem_dir_sha256(&dir).unwrap(), None);
        assert_eq!(
            build_problem_testdata_zip(&dir)
                .unwrap_err()
                .status_and_envelope()
                .0,
            404
        );

        std::fs::write(dir.join("01.in"), b"1 2\n").unwrap();
        std::fs::write(dir.join("01.out"), b"3\n").unwrap();
        std::fs::write(dir.join(".hidden"), b"ignore").unwrap();
        std::fs::write(dir.join("spj"), b"#!/bin/sh\n").unwrap();

        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("01.in"), dir.join("link.in")).unwrap();

        let sha = compute_problem_dir_sha256(&dir).unwrap().unwrap();
        assert_eq!(sha.len(), 64);

        let (zip_bytes, zip_sha) = build_problem_testdata_zip(&dir).unwrap();
        assert_eq!(sha, zip_sha);

        let mut archive = ZipArchive::new(Cursor::new(zip_bytes)).unwrap();
        let mut names = Vec::new();
        for i in 0..archive.len() {
            let mut f = archive.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut content = Vec::new();
            f.read_to_end(&mut content).unwrap();
            if name == "spj" {
                assert_eq!(f.unix_mode().unwrap() & 0o777, 0o755);
            } else {
                assert_eq!(f.unix_mode().unwrap() & 0o777, 0o644);
            }
            names.push(name);
        }
        assert_eq!(names, vec!["01.in", "01.out", "spj"]);

        // Modifying content changes SHA256
        std::fs::write(dir.join("01.out"), b"4\n").unwrap();
        let sha2 = compute_problem_dir_sha256(&dir).unwrap().unwrap();
        assert_ne!(sha, sha2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
