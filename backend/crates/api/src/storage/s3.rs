//! S3-compatible object storage (AWS S3, MinIO, Alibaba OSS) via `object_store`.

use super::{AssetStorage, StorageError};
use async_trait::async_trait;
use bytes::Bytes;
use hgoj_domain::S3AddressingStyle;
use object_store::aws::AmazonS3Builder;
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStore, ObjectStoreExt};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct S3RuntimeConfig {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub prefix: String,
    pub access_key: String,
    pub secret_key: String,
    pub addressing_style: S3AddressingStyle,
    pub disable_bulk_delete: bool,
    pub unsigned_payload: bool,
}

pub struct S3Storage {
    store: Arc<dyn ObjectStore>,
    prefix: String,
}

impl S3Storage {
    pub fn build(config: &S3RuntimeConfig) -> Result<Self, StorageError> {
        if config.bucket.trim().is_empty() {
            return Err(StorageError::Unavailable(
                "S3 bucket is not configured".into(),
            ));
        }
        if config.access_key.trim().is_empty() || config.secret_key.is_empty() {
            return Err(StorageError::Unavailable(
                "S3 credentials are not configured".into(),
            ));
        }

        let mut builder = AmazonS3Builder::new()
            .with_bucket_name(config.bucket.trim())
            .with_region(if config.region.trim().is_empty() {
                "us-east-1"
            } else {
                config.region.trim()
            })
            .with_access_key_id(config.access_key.trim())
            .with_secret_access_key(config.secret_key.as_str())
            .with_virtual_hosted_style_request(matches!(
                config.addressing_style,
                S3AddressingStyle::Virtual
            ))
            .with_disable_bulk_delete(config.disable_bulk_delete)
            .with_unsigned_payload(config.unsigned_payload);

        if !config.endpoint.trim().is_empty() {
            let endpoint = config.endpoint.trim();
            builder = builder
                .with_endpoint(endpoint)
                .with_allow_http(endpoint.starts_with("http://"));
        }

        let store = builder
            .build()
            .map_err(|e| StorageError::Unavailable(format!("build S3 client: {e}")))?;
        Ok(Self {
            store: Arc::new(store),
            prefix: config.prefix.trim().trim_matches('/').to_string(),
        })
    }

    fn full_key(&self, key: &str) -> ObjectPath {
        if self.prefix.is_empty() {
            ObjectPath::from(key)
        } else {
            ObjectPath::from(format!("{}/{}", self.prefix, key.trim_start_matches('/')))
        }
    }
}

fn map_error(error: object_store::Error) -> StorageError {
    match error {
        object_store::Error::NotFound { .. } => StorageError::NotFound,
        other => StorageError::Backend(other.to_string()),
    }
}

#[async_trait]
impl AssetStorage for S3Storage {
    async fn put(&self, key: &str, bytes: Bytes, _content_type: &str) -> Result<(), StorageError> {
        let path = self.full_key(key);
        self.store
            .put(&path, bytes.into())
            .await
            .map_err(map_error)?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Bytes, StorageError> {
        let path = self.full_key(key);
        let result = self.store.get(&path).await.map_err(map_error)?;
        result.bytes().await.map_err(map_error)
    }

    async fn get_range(&self, key: &str, start: u64, end: u64) -> Result<Bytes, StorageError> {
        if end < start {
            return Err(StorageError::InvalidKey);
        }
        let path = self.full_key(key);
        self.store
            .get_range(&path, start..end + 1)
            .await
            .map_err(map_error)
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let path = self.full_key(key);
        match self.store.delete(&path).await {
            Ok(()) => Ok(()),
            Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(e) => Err(map_error(e)),
        }
    }

    async fn health(&self) -> Result<(), StorageError> {
        let key = format!("__healthcheck__/{}", uuid::Uuid::new_v4());
        let path = self.full_key(&key);
        let probe = Bytes::from_static(b"hgoj-storage-healthcheck");
        self.store
            .put(&path, probe.clone().into())
            .await
            .map_err(map_error)?;
        let head = self.store.head(&path).await.map_err(map_error)?;
        if head.size != probe.len() as u64 {
            let _ = self.store.delete(&path).await;
            return Err(StorageError::Backend("S3 healthcheck size mismatch".into()));
        }
        let loaded = self
            .store
            .get(&path)
            .await
            .map_err(map_error)?
            .bytes()
            .await
            .map_err(map_error)?;
        let _ = self.store.delete(&path).await;
        if loaded != probe {
            return Err(StorageError::Backend(
                "S3 healthcheck content mismatch".into(),
            ));
        }
        Ok(())
    }
}

/// Resolve the effective endpoint and addressing style for a provider.
///
/// Alibaba OSS only accepts virtual-hosted-style requests and object_store uses the endpoint
/// verbatim in that mode, so the endpoint must carry the bucket sub-domain:
/// `https://s3.oss-cn-hongkong.aliyuncs.com` → `https://hgoj.s3.oss-cn-hongkong.aliyuncs.com`.
pub fn effective_endpoint(
    provider: hgoj_domain::S3Provider,
    raw_endpoint: &str,
    bucket: &str,
    region: &str,
    requested_style: S3AddressingStyle,
) -> (String, S3AddressingStyle) {
    use hgoj_domain::S3Provider;
    let endpoint = raw_endpoint.trim().trim_end_matches('/');
    let bucket = bucket.trim();
    let region = region.trim();

    if provider == S3Provider::AliyunOss {
        let derived = if endpoint.is_empty() {
            if region.is_empty() {
                String::new()
            } else {
                format!("https://s3.oss-{region}.aliyuncs.com")
            }
        } else {
            endpoint.to_string()
        };
        if derived.is_empty() || bucket.is_empty() {
            return (derived, S3AddressingStyle::Virtual);
        }
        let host_start = derived.find("://").map(|i| i + 3).unwrap_or(0);
        let host = &derived[host_start..];
        if host.starts_with(&format!("{bucket}.")) {
            return (derived, S3AddressingStyle::Virtual);
        }
        let scheme = &derived[..host_start];
        return (
            format!("{scheme}{bucket}.{host}"),
            S3AddressingStyle::Virtual,
        );
    }

    (endpoint.to_string(), requested_style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hgoj_domain::S3Provider;

    #[test]
    fn aliyun_endpoint_gets_bucket_subdomain_and_virtual_style() {
        let (endpoint, style) = effective_endpoint(
            S3Provider::AliyunOss,
            "https://s3.oss-cn-hongkong.aliyuncs.com",
            "hgoj",
            "cn-hongkong",
            S3AddressingStyle::Path,
        );
        assert_eq!(endpoint, "https://hgoj.s3.oss-cn-hongkong.aliyuncs.com");
        assert_eq!(style, S3AddressingStyle::Virtual);

        let (endpoint, style) = effective_endpoint(
            S3Provider::AliyunOss,
            "https://hgoj.s3.oss-cn-hongkong.aliyuncs.com",
            "hgoj",
            "cn-hongkong",
            S3AddressingStyle::Path,
        );
        assert_eq!(endpoint, "https://hgoj.s3.oss-cn-hongkong.aliyuncs.com");
        assert_eq!(style, S3AddressingStyle::Virtual);

        let (endpoint, _) = effective_endpoint(
            S3Provider::AliyunOss,
            "",
            "hgoj",
            "cn-hongkong",
            S3AddressingStyle::Path,
        );
        assert_eq!(endpoint, "https://hgoj.s3.oss-cn-hongkong.aliyuncs.com");
    }

    #[test]
    fn minio_and_generic_keep_style() {
        let (endpoint, style) = effective_endpoint(
            S3Provider::Minio,
            "http://127.0.0.1:9000",
            "hgoj",
            "us-east-1",
            S3AddressingStyle::Path,
        );
        assert_eq!(endpoint, "http://127.0.0.1:9000");
        assert_eq!(style, S3AddressingStyle::Path);

        let (_, style) = effective_endpoint(
            S3Provider::Generic,
            "https://s3.example.com",
            "b",
            "r",
            S3AddressingStyle::Virtual,
        );
        assert_eq!(style, S3AddressingStyle::Virtual);
    }
}
