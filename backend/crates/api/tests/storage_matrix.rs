//! v3.19.0 storage backend matrix: local, MinIO (S3 path-style) and Alibaba OSS (virtual-host).
//!
//! Set `STORAGE_MATRIX_TARGET=local|s3|oss`. S3/OSS credentials come from `TEST_S3_*` /
//! `TEST_OSS_*` environment variables only; without them the backend is skipped unless
//! `CI_REQUIRE_INTEGRATION=1`. OSS tests only touch `TEST_S3_PREFIX` and never delete the bucket.

use bytes::Bytes;
use hgoj_api::storage::s3::{effective_endpoint, S3RuntimeConfig, S3Storage};
use hgoj_api::storage::{AssetStorage, LocalStorage};
use hgoj_domain::{S3AddressingStyle, S3Provider};

fn required(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn skipped(name: &str) -> bool {
    if std::env::var("CI_REQUIRE_INTEGRATION").ok().as_deref() == Some("1") {
        panic!("{name} matrix requested but credentials are missing");
    }
    eprintln!("skipping {name} matrix: credentials not configured");
    true
}

async fn exercise(storage: &dyn AssetStorage, label: &str) {
    storage.health().await.expect("health probe");

    let key = format!("matrix/{}.bin", uuid::Uuid::new_v4());
    let payload = Bytes::from_static(b"hgoj-storage-matrix-0123456789");
    storage
        .put(&key, payload.clone(), "application/octet-stream")
        .await
        .expect("put");
    let loaded = storage.get(&key).await.expect("get");
    assert_eq!(loaded, payload, "{label}: get mismatch");
    let range = storage.get_range(&key, 6, 12).await.expect("range");
    assert_eq!(&range[..], &payload[6..=12], "{label}: range mismatch");

    // Overwrite then delete; deletion must be idempotent.
    storage
        .put(&key, Bytes::from_static(b"v2"), "text/plain")
        .await
        .expect("overwrite");
    storage.delete(&key).await.expect("delete");
    storage.delete(&key).await.expect("idempotent delete");
    assert!(
        storage.get(&key).await.is_err(),
        "{label}: object still readable"
    );
}

#[tokio::test]
async fn local_backend_matrix() {
    if std::env::var("STORAGE_MATRIX_TARGET").ok().as_deref() != Some("local") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("hgoj-matrix-{}", uuid::Uuid::new_v4()));
    let storage = LocalStorage::new(dir.clone()).expect("local storage");
    exercise(&storage, "local").await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn s3_or_oss_backend_matrix() {
    let target = std::env::var("STORAGE_MATRIX_TARGET").unwrap_or_default();
    if target != "s3" && target != "oss" {
        return;
    }

    let Some(endpoint) = required("TEST_S3_ENDPOINT") else {
        if skipped(&target) {
            return;
        }
        return;
    };
    let Some(bucket) = required("TEST_S3_BUCKET") else {
        if skipped(&target) {
            return;
        }
        return;
    };
    let (Some(access), Some(secret)) = (
        required("TEST_S3_ACCESS_KEY"),
        required("TEST_S3_SECRET_KEY"),
    ) else {
        if skipped(&target) {
            return;
        }
        return;
    };

    let provider = required("TEST_S3_PROVIDER")
        .as_deref()
        .and_then(S3Provider::parse)
        .unwrap_or(if target == "oss" {
            S3Provider::AliyunOss
        } else {
            S3Provider::Generic
        });
    let region = required("TEST_S3_REGION").unwrap_or_else(|| "us-east-1".to_string());
    let prefix =
        required("TEST_S3_PREFIX").unwrap_or_else(|| format!("hgoj-ci/{}", uuid::Uuid::new_v4()));
    let style = if target == "oss" {
        S3AddressingStyle::Virtual
    } else {
        S3AddressingStyle::Path
    };
    let (endpoint, addressing_style) =
        effective_endpoint(provider, &endpoint, &bucket, &region, style);

    let storage = S3Storage::build(&S3RuntimeConfig {
        endpoint,
        bucket,
        region,
        prefix,
        access_key: access,
        secret_key: secret,
        addressing_style,
        disable_bulk_delete: target == "oss"
            || std::env::var("TEST_S3_DISABLE_BULK_DELETE").ok().as_deref() == Some("1"),
        unsigned_payload: std::env::var("TEST_S3_UNSIGNED_PAYLOAD").ok().as_deref() == Some("1"),
    })
    .expect("build s3 client");

    exercise(&storage, &target).await;
}
