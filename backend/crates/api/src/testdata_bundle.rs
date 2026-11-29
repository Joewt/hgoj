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
