use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use crate::docker;
use crate::error::Result;
use crate::models::BackupInfo;

pub fn list_backups(dir: &Path) -> Result<Vec<BackupInfo>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut backups = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("sql") {
            continue;
        }
        let metadata = entry.metadata()?;
        let modified = metadata.modified().ok();
        let created_at = modified
            .map(DateTime::<Utc>::from)
            .map(|time| time.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default();
        backups.push(BackupInfo {
            name: path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("backup.sql")
                .to_string(),
            path: path.to_string_lossy().into_owned(),
            size: metadata.len(),
            created_at,
        });
    }
    backups.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(backups)
}

pub fn next_backup_path(dir: &Path) -> PathBuf {
    dir.join(format!("hgoj-{}.sql", Utc::now().format("%Y%m%d-%H%M%S")))
}

pub async fn create_backup(
    compose_dir: &Path,
    project: &str,
    backup_dir: &Path,
) -> Result<BackupInfo> {
    let path = next_backup_path(backup_dir);
    docker::backup_database(compose_dir, project, &path).await?;
    let metadata = fs::metadata(&path)?;
    let created_at = metadata
        .modified()
        .map(DateTime::<Utc>::from)
        .map(|time| time.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default();
    Ok(BackupInfo {
        name: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("backup.sql")
            .to_string(),
        path: path.to_string_lossy().into_owned(),
        size: metadata.len(),
        created_at,
    })
}

pub async fn restore_backup(compose_dir: &Path, project: &str, path: &Path) -> Result<()> {
    docker::restore_database(compose_dir, project, path).await
}

pub fn delete_backup(backup_dir: &Path, path: &Path) -> Result<()> {
    let canonical_dir = fs::canonicalize(backup_dir)?;
    let canonical_file = fs::canonicalize(path)?;
    if !canonical_file.starts_with(&canonical_dir)
        || canonical_file.extension().and_then(|ext| ext.to_str()) != Some("sql")
        || !canonical_file.is_file()
    {
        return Err(crate::error::AppError::new(
            "backup.file_not_found",
            "Backup file was not found",
        )
        .with_param("path", path.to_string_lossy().into_owned()));
    }
    fs::remove_file(canonical_file)?;
    Ok(())
}
