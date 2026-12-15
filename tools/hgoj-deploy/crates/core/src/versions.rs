use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use chrono::Utc;
use flate2::read::GzDecoder;
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, Result};

const REPO: &str = "Joewt/hgoj";
const API: &str = "https://api.github.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HgojVersion {
    pub tag: String,
    pub name: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub source: String,
    pub notes_url: Option<String>,
    pub api_image: String,
    pub judge_image: String,
    pub web_image: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionCatalog {
    pub versions: Vec<HgojVersion>,
    pub source: String,
    pub fetched_at: String,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSource {
    pub tag: String,
    pub path: String,
    pub downloaded: bool,
}

fn parse_version(tag: &str) -> Option<Version> {
    Version::parse(tag.trim_start_matches('v')).ok()
}

fn image_ref(kind: &str, tag: &str) -> String {
    format!("ghcr.io/joewt/hgoj-{kind}:{tag}")
}

fn supported_tag(tag: &str) -> bool {
    parse_version(tag)
        .map(|version| version.major >= 3)
        .unwrap_or(false)
}

fn sort_versions(versions: &mut [HgojVersion]) {
    versions.sort_by(
        |left, right| match (parse_version(&left.tag), parse_version(&right.tag)) {
            (Some(a), Some(b)) => b.cmp(&a),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => right.tag.cmp(&left.tag),
        },
    );
}

fn local_tags(dir: &Path) -> Vec<HgojVersion> {
    if !dir.join(".git").exists() {
        return Vec::new();
    }
    let Ok(output) = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["tag", "--list", "--sort=-v:refname"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let mut versions = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let tag = line.trim();
        if !supported_tag(tag) {
            continue;
        }
        versions.push(HgojVersion {
            tag: tag.to_string(),
            name: tag.to_string(),
            published_at: None,
            prerelease: false,
            source: "tag".into(),
            notes_url: Some(format!("https://github.com/{REPO}/releases/tag/{tag}")),
            api_image: image_ref("api", tag),
            judge_image: image_ref("judge", tag),
            web_image: image_ref("web", tag),
        });
    }
    sort_versions(&mut versions);
    versions
}

async fn curl_json(url: &str) -> Result<Value> {
    let output = tokio::time::timeout(
        Duration::from_secs(14),
        tokio::process::Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "12",
                "-H",
                "User-Agent: HGOJ-Deploy/0.1",
                "-H",
                "Accept: application/vnd.github+json",
                url,
            ])
            .output(),
    )
    .await
    .map_err(|_| AppError::new("github.timeout", "GitHub request timed out"))??;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(
            AppError::new("github.request_failed", "GitHub API request failed")
                .with_param("url", url.to_string())
                .with_detail(stderr.trim().to_string()),
        );
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn merge_release(merged: &mut BTreeMap<String, HgojVersion>, item: &Value) {
    let Some(tag) = item.get("tag_name").and_then(Value::as_str) else {
        return;
    };
    if !supported_tag(tag) {
        return;
    }
    merged.insert(
        tag.to_string(),
        HgojVersion {
            tag: tag.to_string(),
            name: item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(tag)
                .to_string(),
            published_at: item
                .get("published_at")
                .and_then(Value::as_str)
                .map(str::to_string),
            prerelease: item
                .get("prerelease")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            source: "release".into(),
            notes_url: item
                .get("html_url")
                .and_then(Value::as_str)
                .map(str::to_string),
            api_image: image_ref("api", tag),
            judge_image: image_ref("judge", tag),
            web_image: image_ref("web", tag),
        },
    );
}

fn merge_tag(merged: &mut BTreeMap<String, HgojVersion>, item: &Value) {
    let Some(tag) = item.get("name").and_then(Value::as_str) else {
        return;
    };
    if !supported_tag(tag) {
        return;
    }
    merged
        .entry(tag.to_string())
        .or_insert_with(|| HgojVersion {
            tag: tag.to_string(),
            name: tag.to_string(),
            published_at: None,
            prerelease: false,
            source: "tag".into(),
            notes_url: Some(format!("https://github.com/{REPO}/releases/tag/{tag}")),
            api_image: image_ref("api", tag),
            judge_image: image_ref("judge", tag),
            web_image: image_ref("web", tag),
        });
}

pub async fn list_versions(current_source: Option<&Path>) -> Result<VersionCatalog> {
    let mut merged: BTreeMap<String, HgojVersion> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let local = current_source.map(local_tags).unwrap_or_default();
    let local_count = local.len();
    for version in local {
        merged.insert(version.tag.clone(), version);
    }

    let releases_url = format!("{API}/repos/{REPO}/releases?per_page=100");
    let tags_url = format!("{API}/repos/{REPO}/tags?per_page=100");
    let (releases, tags) = tokio::join!(curl_json(&releases_url), curl_json(&tags_url));
    let mut api_ok = false;
    match releases {
        Ok(Value::Array(items)) => {
            api_ok = true;
            for item in items {
                merge_release(&mut merged, &item);
            }
        }
        Ok(_) => warnings.push("GitHub Releases returned an unexpected format".into()),
        Err(error) => warnings.push(format!("Releases: {error}")),
    }
    match tags {
        Ok(Value::Array(items)) => {
            api_ok = true;
            for item in items {
                merge_tag(&mut merged, &item);
            }
        }
        Ok(_) => warnings.push("GitHub Tags returned an unexpected format".into()),
        Err(error) => warnings.push(format!("Tags: {error}")),
    }

    if merged.is_empty() {
        let warnings_text = warnings.join("; ");
        return Err(AppError::new(
            "versions.empty",
            format!("Unable to read HGOJ versions: {warnings_text}"),
        )
        .with_param("warnings", warnings_text));
    }
    let source = match (local_count > 0, api_ok) {
        (true, true) => "local+github",
        (true, false) => "local",
        (false, true) => "github",
        (false, false) => "local",
    };
    let mut versions: Vec<HgojVersion> = merged.into_values().collect();
    sort_versions(&mut versions);
    Ok(VersionCatalog {
        versions,
        source: source.into(),
        fetched_at: Utc::now().to_rfc3339(),
        warning: if warnings.is_empty() {
            None
        } else {
            Some(warnings.join("; "))
        },
    })
}

pub fn validate_tag(tag: &str) -> Result<()> {
    if !tag.starts_with('v') || !supported_tag(tag) {
        return Err(AppError::new(
            "version.invalid_tag",
            format!("Invalid HGOJ version tag: {tag}"),
        )
        .with_param("tag", tag.to_string()));
    }
    Ok(())
}

fn source_matches(dir: &Path, tag: &str) -> bool {
    if !dir.join("backend/Cargo.toml").is_file() {
        return false;
    }
    let Ok(cargo) = fs::read_to_string(dir.join("backend/Cargo.toml")) else {
        return false;
    };
    let expected = tag.trim_start_matches('v');
    cargo
        .lines()
        .any(|line| line.trim() == format!("version = \"{expected}\""))
}

async fn download_source(tag: &str, data_dir: &Path) -> Result<PathBuf> {
    let sources = data_dir.join("sources");
    fs::create_dir_all(&sources)?;
    let target = sources.join(tag);
    if target.join("backend/Cargo.toml").is_file() {
        return Ok(target);
    }
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    let url = format!("https://github.com/{REPO}/archive/refs/tags/{tag}.tar.gz");
    let tar_path = sources.join(format!(
        ".download-{}.tar.gz",
        uuid::Uuid::new_v4().simple()
    ));
    let output = tokio::time::timeout(
        Duration::from_secs(320),
        tokio::process::Command::new("curl")
            .args([
                "-fL",
                "--retry",
                "2",
                "--max-time",
                "300",
                "-o",
                &tar_path.to_string_lossy(),
                &url,
            ])
            .output(),
    )
    .await
    .map_err(|_| AppError::new("version.download_timeout", "Source download timed out"))??;
    if !output.status.success() {
        let _ = fs::remove_file(&tar_path);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::new(
            "version.download_failed",
            format!("Failed to download {tag} source"),
        )
        .with_param("tag", tag.to_string())
        .with_detail(stderr));
    }
    let temp = sources.join(format!(".tmp-{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir_all(&temp)?;
    let file = fs::File::open(&tar_path)?;
    let decoder = GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(&temp)?;
    let mut entries: Vec<PathBuf> = fs::read_dir(&temp)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    let extracted = if entries.len() == 1 && entries[0].is_dir() {
        entries.remove(0)
    } else {
        temp.clone()
    };
    if !extracted.join("backend/Cargo.toml").is_file() {
        let _ = fs::remove_dir_all(&temp);
        let _ = fs::remove_file(&tar_path);
        return Err(AppError::new(
            "version.source_invalid",
            format!("{tag} source archive has an unexpected structure"),
        )
        .with_param("tag", tag.to_string()));
    }
    fs::rename(&extracted, &target)?;
    if temp.exists() {
        fs::remove_dir_all(&temp)?;
    }
    let _ = fs::remove_file(&tar_path);
    Ok(target)
}

pub async fn ensure_source(
    tag: &str,
    data_dir: &Path,
    current_source: Option<&Path>,
) -> Result<VersionSource> {
    validate_tag(tag)?;
    if let Some(current) = current_source {
        if source_matches(current, tag) {
            return Ok(VersionSource {
                tag: tag.to_string(),
                path: current.to_string_lossy().into_owned(),
                downloaded: false,
            });
        }
    }
    let cached = data_dir.join("sources").join(tag);
    if cached.join("backend/Cargo.toml").is_file() {
        return Ok(VersionSource {
            tag: tag.to_string(),
            path: cached.to_string_lossy().into_owned(),
            downloaded: false,
        });
    }
    let path = download_source(tag, data_dir).await?;
    Ok(VersionSource {
        tag: tag.to_string(),
        path: path.to_string_lossy().into_owned(),
        downloaded: true,
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    fn version(tag: &str) -> HgojVersion {
        HgojVersion {
            tag: tag.into(),
            name: tag.into(),
            published_at: None,
            prerelease: false,
            source: "tag".into(),
            notes_url: None,
            api_image: image_ref("api", tag),
            judge_image: image_ref("judge", tag),
            web_image: image_ref("web", tag),
        }
    }

    #[test]
    fn filters_old_major_versions() {
        assert!(supported_tag("v3.23.0"));
        assert!(supported_tag("v3.0.0"));
        assert!(!supported_tag("v2.0.0"));
        assert!(!supported_tag("v1.9.0"));
        assert!(!supported_tag("latest"));
    }

    #[test]
    fn sorts_semver_descending() {
        let mut versions = vec![version("v3.9.2"), version("v3.23.0"), version("v3.10.0")];
        sort_versions(&mut versions);
        assert_eq!(versions[0].tag, "v3.23.0");
        assert_eq!(versions[1].tag, "v3.10.0");
        assert_eq!(versions[2].tag, "v3.9.2");
    }

    #[test]
    fn rejects_invalid_tag() {
        assert!(validate_tag("v3.16.3").is_ok());
        assert!(validate_tag("../../etc").is_err());
        assert!(validate_tag("v2.0.0").is_err());
    }
}
