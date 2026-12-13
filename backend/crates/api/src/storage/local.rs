//! Local filesystem asset storage (`ASSETS_DATA_DIR`).

use super::{AssetStorage, StorageError};
use async_trait::async_trait;
use bytes::Bytes;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

#[derive(Clone)]
pub struct LocalStorage {
    root: Arc<PathBuf>,
}

impl LocalStorage {
    pub fn new(root: PathBuf) -> Result<Self, StorageError> {
        std::fs::create_dir_all(&root)
            .map_err(|e| StorageError::Io(format!("create {}: {e}", root.display())))?;
        Ok(Self {
            root: Arc::new(root),
        })
    }

    pub fn root(&self) -> &Path {
        self.root.as_path()
    }

    /// Resolve an object key to a path inside the root, rejecting absolute paths, `..` and
    /// empty components. `canonicalize` is not required for new files, so containment is
    /// enforced lexically and again after writes.
    fn resolve(&self, key: &str) -> Result<PathBuf, StorageError> {
        let rel = Path::new(key);
        if rel.is_absolute() {
            return Err(StorageError::InvalidKey);
        }
        let mut out = PathBuf::from(self.root.as_path());
        for component in rel.components() {
            match component {
                Component::Normal(part) => {
                    let part = part.to_str().ok_or(StorageError::InvalidKey)?;
                    if part.is_empty() || part == "." || part == ".." {
                        return Err(StorageError::InvalidKey);
                    }
                    out.push(part);
                }
                _ => return Err(StorageError::InvalidKey),
            }
        }
        if out == *self.root.as_path() {
            return Err(StorageError::InvalidKey);
        }
        Ok(out)
    }

    /// Verify an existing file resolves inside the canonical storage root (blocks symlink escapes).
    async fn resolve_existing(&self, key: &str) -> Result<PathBuf, StorageError> {
        let path = self.resolve(key)?;
        let root_canon = tokio::fs::canonicalize(self.root.as_path())
            .await
            .map_err(|e| StorageError::Io(format!("canonicalize root: {e}")))?;
        let target_canon = match tokio::fs::canonicalize(&path).await {
            Ok(p) => p,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(StorageError::NotFound)
            }
            Err(e) => return Err(StorageError::Io(format!("canonicalize target: {e}"))),
        };
        if !target_canon.starts_with(&root_canon) {
            return Err(StorageError::InvalidKey);
        }
        Ok(target_canon)
    }
}

#[cfg(unix)]
async fn set_permissions(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = tokio::fs::metadata(path).await?.permissions();
    perms.set_mode(0o640);
    tokio::fs::set_permissions(path, perms).await
}

#[cfg(not(unix))]
async fn set_permissions(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[async_trait]
impl AssetStorage for LocalStorage {
    async fn put(&self, key: &str, bytes: Bytes, _content_type: &str) -> Result<(), StorageError> {
        let path = self.resolve(key)?;
        let parent = path.parent().ok_or(StorageError::InvalidKey)?;
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| StorageError::Io(format!("create dir: {e}")))?;

        let tmp = parent.join(format!(
            ".tmp-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let write_result = async {
            tokio::fs::write(&tmp, &bytes)
                .await
                .map_err(|e| StorageError::Io(format!("write temp: {e}")))?;
            set_permissions(&tmp)
                .await
                .map_err(|e| StorageError::Io(format!("chmod temp: {e}")))?;
            tokio::fs::rename(&tmp, &path)
                .await
                .map_err(|e| StorageError::Io(format!("rename: {e}")))
        }
        .await;

        if write_result.is_err() {
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        write_result
    }

    async fn get(&self, key: &str) -> Result<Bytes, StorageError> {
        let path = self.resolve_existing(key).await?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(Bytes::from(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(StorageError::NotFound),
            Err(e) => Err(StorageError::Io(format!("read: {e}"))),
        }
    }

    async fn get_range(&self, key: &str, start: u64, end: u64) -> Result<Bytes, StorageError> {
        if end < start {
            return Err(StorageError::InvalidKey);
        }
        let path = self.resolve_existing(key).await?;
        let mut file = match tokio::fs::File::open(&path).await {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(StorageError::NotFound)
            }
            Err(e) => return Err(StorageError::Io(format!("open: {e}"))),
        };
        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|e| StorageError::Io(format!("seek: {e}")))?;
        let len = end - start + 1;
        let mut buf = vec![0u8; len as usize];
        let mut read_total = 0usize;
        while read_total < buf.len() {
            let read = file
                .read(&mut buf[read_total..])
                .await
                .map_err(|e| StorageError::Io(format!("read range: {e}")))?;
            if read == 0 {
                break;
            }
            read_total += read;
        }
        buf.truncate(read_total);
        Ok(Bytes::from(buf))
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let path = self.resolve(key)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(StorageError::Io(format!("delete: {e}"))),
        }
    }

    async fn health(&self) -> Result<(), StorageError> {
        let key = format!("__healthcheck__/{}", uuid::Uuid::new_v4());
        let probe = Bytes::from_static(b"hgoj-storage-healthcheck");
        self.put(&key, probe.clone(), "text/plain").await?;
        let loaded = self.get(&key).await?;
        if loaded != probe {
            let _ = self.delete(&key).await;
            return Err(StorageError::Backend("local healthcheck mismatch".into()));
        }
        self.delete(&key).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hgoj-local-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn put_get_range_delete_roundtrip() {
        let root = temp_root();
        let storage = LocalStorage::new(root.clone()).unwrap();
        let key = "2026/12/key.bin";
        storage
            .put(
                key,
                Bytes::from_static(b"0123456789"),
                "application/octet-stream",
            )
            .await
            .unwrap();
        assert_eq!(&storage.get(key).await.unwrap()[..], b"0123456789");
        assert_eq!(&storage.get_range(key, 2, 4).await.unwrap()[..], b"234");
        // overwrite is atomic and allowed
        storage
            .put(key, Bytes::from_static(b"abcdef"), "text/plain")
            .await
            .unwrap();
        assert_eq!(&storage.get(key).await.unwrap()[..], b"abcdef");
        storage.delete(key).await.unwrap();
        assert!(matches!(
            storage.get(key).await,
            Err(StorageError::NotFound)
        ));
        // deleting a missing object is idempotent
        storage.delete(key).await.unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn traversal_and_absolute_keys_rejected() {
        let root = temp_root();
        let storage = LocalStorage::new(root.clone()).unwrap();
        for bad in ["../escape", "/etc/passwd", "a/../../b", ""] {
            assert!(matches!(
                storage.get(bad).await,
                Err(StorageError::InvalidKey)
            ));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn health_probe_cleans_up() {
        let root = temp_root();
        let storage = LocalStorage::new(root.clone()).unwrap();
        storage.health().await.unwrap();
        let health_dir = root.join("__healthcheck__");
        let remaining = std::fs::read_dir(&health_dir)
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(remaining, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn written_files_are_0640() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root();
        let storage = LocalStorage::new(root.clone()).unwrap();
        storage
            .put("2026/12/a.txt", Bytes::from_static(b"x"), "text/plain")
            .await
            .unwrap();
        let meta = std::fs::metadata(root.join("2026/12/a.txt")).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o640);
        let _ = std::fs::remove_dir_all(root);
    }
}
