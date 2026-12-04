use anyhow::{bail, Context, Result};
use reqwest::header::{AUTHORIZATION, IF_NONE_MATCH};
use reqwest::StatusCode;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{info, warn};
use zip::ZipArchive;

const VERSION_FILE: &str = ".version";

#[derive(Debug, Clone)]
struct CacheEntry {
    sha256: String,
    size_bytes: u64,
    last_used: Instant,
}

#[derive(Default)]
struct CacheState {
    entries: HashMap<i64, CacheEntry>,
    total_bytes: u64,
    hits: u64,
    misses: u64,
}

pub struct TestdataCache {
    cache_dir: PathBuf,
    max_bytes: u64,
    api_base_url: String,
    token: String,
    http: reqwest::Client,
    state: Mutex<CacheState>,
    problem_locks: Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
}

impl TestdataCache {
    pub fn new(
        cache_dir: PathBuf,
        max_bytes: u64,
        api_base_url: String,
        token: String,
    ) -> Result<Self> {
        std::fs::create_dir_all(&cache_dir)
            .with_context(|| format!("failed to create judge cache dir {:?}", cache_dir))?;

        let timeout_secs: u64 = std::env::var("JUDGE_HTTP_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0)
            .unwrap_or(300);
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(timeout_secs))
            .build()?;

        let cache = Self {
            cache_dir,
            max_bytes: max_bytes.max(64 * 1024 * 1024),
            api_base_url: api_base_url.trim_end_matches('/').to_string(),
            token,
            http,
            state: Mutex::new(CacheState::default()),
            problem_locks: Mutex::new(HashMap::new()),
        };
        cache.scan_existing();
        Ok(cache)
    }

    fn scan_existing(&self) {
        let Ok(entries) = std::fs::read_dir(&self.cache_dir) else {
            return;
        };
        let mut guard = self.state.lock().unwrap();
        let now = Instant::now();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if name.starts_with('.') {
                let _ = std::fs::remove_dir_all(&path);
                continue;
            }
            let Ok(problem_id) = name.parse::<i64>() else {
                continue;
            };
            let ver_path = path.join(VERSION_FILE);
            let Ok(sha) = std::fs::read_to_string(&ver_path) else {
                continue;
            };
            let sha = sha.trim().to_string();
            if sha.is_empty() {
                continue;
            }
            let size = dir_size(&path);
            guard.total_bytes = guard.total_bytes.saturating_add(size);
            guard.entries.insert(
                problem_id,
                CacheEntry {
                    sha256: sha,
                    size_bytes: size,
                    last_used: now,
                },
            );
        }
        info!(
            cached_problems = guard.entries.len(),
            total_bytes = guard.total_bytes,
            "Loaded existing local testdata cache"
        );
    }

    pub fn cached_versions(&self) -> Vec<(i64, String)> {
        let guard = self.state.lock().unwrap();
        guard
            .entries
            .iter()
            .map(|(&pid, e)| (pid, e.sha256.clone()))
            .collect()
    }

    /// Returns `(cache_bytes, cache_entries, hits, misses)`.
    pub fn stats(&self) -> (u64, usize, u64, u64) {
        let guard = self.state.lock().unwrap();
        (
            guard.total_bytes,
            guard.entries.len(),
            guard.hits,
            guard.misses,
        )
    }

    fn lock_for_problem(&self, problem_id: i64) -> Arc<tokio::sync::Mutex<()>> {
        let mut map = self.problem_locks.lock().unwrap();
        map.entry(problem_id)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    /// Ensure problem testdata is cached locally and matches `expected_sha256`.
    /// Returns `(problem_dir, Option<(new_sha256, evicted_problem_ids)>)`.
    pub async fn ensure_problem_testdata(
        &self,
        problem_id: i64,
        expected_sha256: Option<&str>,
    ) -> Result<(PathBuf, Option<(String, Vec<i64>)>)> {
        let plock = self.lock_for_problem(problem_id);
        let _guard = plock.lock().await;

        let target_dir = self.cache_dir.join(problem_id.to_string());

        // Fast path: version matches expected SHA256
        let local_sha = {
            let mut st = self.state.lock().unwrap();
            if let Some(entry) = st.entries.get_mut(&problem_id) {
                if let Some(exp) = expected_sha256 {
                    if !exp.is_empty() && entry.sha256 == exp && target_dir.is_dir() {
                        entry.last_used = Instant::now();
                        st.hits += 1;
                        return Ok((target_dir, None));
                    }
                }
                Some(entry.sha256.clone())
            } else {
                None
            }
        };

        let url = format!(
            "{}/api/v1/internal/problems/{}/testdata",
            self.api_base_url, problem_id
        );
        let mut req = self
            .http
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.token));
        if let Some(ref sha) = local_sha {
            if target_dir.is_dir() {
                req = req.header(IF_NONE_MATCH, format!("\"{}\"", sha));
            }
        }

        let resp = req
            .send()
            .await
            .with_context(|| format!("failed to fetch testdata from {}", url))?;

        if resp.status() == StatusCode::NOT_MODIFIED {
            let mut st = self.state.lock().unwrap();
            if let Some(entry) = st.entries.get_mut(&problem_id) {
                entry.last_used = Instant::now();
            }
            st.hits += 1;
            return Ok((target_dir, None));
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!(
                "拉取题目 {} 测试数据失败 (HTTP {}): {}",
                problem_id,
                status,
                body
            );
        }

        let server_sha = resp
            .headers()
            .get("x-testdata-sha256")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
            .or_else(|| expected_sha256.map(str::to_string))
            .unwrap_or_else(|| format!("ts-{}", chrono::Utc::now().timestamp_millis()));

        let zip_bytes = resp
            .bytes()
            .await
            .with_context(|| format!("failed to read testdata body from {}", url))?
            .to_vec();
        let cache_dir = self.cache_dir.clone();
        let sha_for_unpack = server_sha.clone();

        let (final_dir, dir_bytes) =
            tokio::task::spawn_blocking(move || -> Result<(PathBuf, u64)> {
                unpack_testdata_atomic(&cache_dir, problem_id, &zip_bytes, &sha_for_unpack)
            })
            .await??;

        let evicted = {
            let mut st = self.state.lock().unwrap();
            st.misses += 1;
            if let Some(old) = st.entries.remove(&problem_id) {
                st.total_bytes = st.total_bytes.saturating_sub(old.size_bytes);
            }
            st.total_bytes = st.total_bytes.saturating_add(dir_bytes);
            st.entries.insert(
                problem_id,
                CacheEntry {
                    sha256: server_sha.clone(),
                    size_bytes: dir_bytes,
                    last_used: Instant::now(),
                },
            );

            // LRU eviction if over budget
            let mut evicted = Vec::new();
            while st.total_bytes > self.max_bytes && st.entries.len() > 1 {
                let victim = st
                    .entries
                    .iter()
                    .filter(|(&pid, _)| pid != problem_id)
                    .min_by_key(|(_, e)| e.last_used)
                    .map(|(&pid, _)| pid);
                let Some(vpid) = victim else { break };
                if let Some(removed) = st.entries.remove(&vpid) {
                    st.total_bytes = st.total_bytes.saturating_sub(removed.size_bytes);
                    let vpath = self.cache_dir.join(vpid.to_string());
                    if let Err(e) = std::fs::remove_dir_all(&vpath) {
                        warn!(problem_id = vpid, error = %e, "Failed to remove evicted cache dir");
                    }
                    evicted.push(vpid);
                }
            }
            evicted
        };

        info!(
            problem_id,
            sha = %server_sha,
            bytes = dir_bytes,
            evicted = ?evicted,
            "Synced problem testdata into local cache"
        );
        Ok((final_dir, Some((server_sha, evicted))))
    }
}

fn unpack_testdata_atomic(
    cache_dir: &Path,
    problem_id: i64,
    zip_bytes: &[u8],
    sha256: &str,
) -> Result<(PathBuf, u64)> {
    let ts = chrono::Utc::now().timestamp_millis();
    let staging = cache_dir.join(format!(".stage_{}_{}", problem_id, ts));
    let target = cache_dir.join(problem_id.to_string());
    let backup = cache_dir.join(format!(".bak_{}_{}", problem_id, ts));

    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;

    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))
        .context("failed to open downloaded testdata zip")?;

    let mut total_size = 0u64;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        if file.is_dir() {
            continue;
        }
        let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
            let _ = std::fs::remove_dir_all(&staging);
            bail!("illegal path traversal in testdata zip");
        };
        let Some(fname) = enclosed.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if fname.starts_with('.') {
            continue;
        }
        let out_path = staging.join(fname);
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        total_size = total_size.saturating_add(buf.len() as u64);
        std::fs::write(&out_path, &buf)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let is_exec = fname == "spj"
                || fname == "tpj"
                || file.unix_mode().map(|m| (m & 0o111) != 0).unwrap_or(false);
            let mode = if is_exec { 0o755 } else { 0o644 };
            let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(mode));
        }
    }

    std::fs::write(staging.join(VERSION_FILE), sha256.as_bytes())?;

    if target.exists() {
        std::fs::rename(&target, &backup)?;
    }
    if let Err(e) = std::fs::rename(&staging, &target) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, &target);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e.into());
    }
    if backup.exists() {
        let _ = std::fs::remove_dir_all(&backup);
    }

    Ok((target, total_size))
}

fn dir_size(dir: &Path) -> u64 {
    let mut sum = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if let Ok(meta) = e.metadata() {
                if meta.is_file() {
                    sum = sum.saturating_add(meta.len());
                }
            }
        }
    }
    sum
}
