#!/usr/bin/env bash
# v3.19.0 storage backend matrix: local + SILO (MinIO-compatible) + Alibaba OSS (real bucket).
#
#   bash scripts/storage-matrix.sh local
#   bash scripts/storage-matrix.sh silo
#   bash scripts/storage-matrix.sh rustfs   # optional
#   bash scripts/storage-matrix.sh oss
#   bash scripts/storage-matrix.sh all
#
# SILO replaced MinIO Community after upstream archived the repository and removed its
# Docker Hub images in 2026. The old `minio` target remains as an alias.
#
# OSS credentials are read from the environment only. Never commit them.
# The OSS run uses only TEST_OSS_PREFIX (default hgoj-ci/<timestamp>/) and never deletes the
# bucket. Set CI_REQUIRE_INTEGRATION=1 to turn skipped backends into failures.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TARGET="${1:-all}"
MATRIX_MODE=""

run_matrix() {
  echo "==> storage matrix: ${MATRIX_MODE}"
  (cd "$ROOT_DIR/backend" && \
    STORAGE_MATRIX_TARGET="${MATRIX_MODE}" \
    cargo test -p hgoj-api --test storage_matrix -- --nocapture --test-threads=1)
}

run_local() {
  MATRIX_MODE=local
  run_matrix
}

run_silo() {
  : "${TEST_S3_ENDPOINT:=http://127.0.0.1:9000}"
  : "${TEST_S3_BUCKET:=hgoj-test}"
  : "${TEST_S3_REGION:=us-east-1}"
  : "${TEST_S3_ACCESS_KEY:=minioadmin}"
  : "${TEST_S3_SECRET_KEY:=minioadmin}"
  export TEST_S3_ENDPOINT TEST_S3_BUCKET TEST_S3_REGION TEST_S3_ACCESS_KEY TEST_S3_SECRET_KEY
  MATRIX_MODE=s3
  run_matrix
}

run_rustfs() {
  : "${TEST_S3_ENDPOINT:=${TEST_RUSTFS_ENDPOINT:-http://127.0.0.1:9000}}"
  : "${TEST_S3_BUCKET:=${TEST_RUSTFS_BUCKET:-hgoj-test}}"
  : "${TEST_S3_REGION:=${TEST_RUSTFS_REGION:-us-east-1}}"
  : "${TEST_S3_ACCESS_KEY:=${TEST_RUSTFS_ACCESS_KEY:-rustfsadmin}}"
  : "${TEST_S3_SECRET_KEY:=${TEST_RUSTFS_SECRET_KEY:-rustfsadmin}}"
  export TEST_S3_ENDPOINT TEST_S3_BUCKET TEST_S3_REGION TEST_S3_ACCESS_KEY TEST_S3_SECRET_KEY
  MATRIX_MODE=s3
  run_matrix
}

run_oss() {
  : "${TEST_OSS_REGION:=cn-hongkong}"
  : "${TEST_OSS_BUCKET:=hgoj}"
  : "${TEST_OSS_PREFIX:=hgoj-ci/$(date +%s)/}"
  if [[ -z "${TEST_OSS_ACCESS_KEY_ID:-}" || -z "${TEST_OSS_SECRET_ACCESS_KEY:-}" ]]; then
    echo "TEST_OSS_ACCESS_KEY_ID / TEST_OSS_SECRET_ACCESS_KEY are required" >&2
    exit 2
  fi
  export TEST_S3_PROVIDER=aliyun_oss
  export TEST_S3_ENDPOINT="${TEST_S3_ENDPOINT:-https://s3.oss-${TEST_OSS_REGION}.aliyuncs.com}"
  export TEST_S3_BUCKET="$TEST_OSS_BUCKET"
  export TEST_S3_REGION="$TEST_OSS_REGION"
  export TEST_S3_PREFIX="$TEST_OSS_PREFIX"
  export TEST_S3_ACCESS_KEY="$TEST_OSS_ACCESS_KEY_ID"
  export TEST_S3_SECRET_KEY="$TEST_OSS_SECRET_ACCESS_KEY"
  export TEST_S3_DISABLE_BULK_DELETE=1
  MATRIX_MODE=oss
  run_matrix
}

case "$TARGET" in
  local) run_local ;;
  silo) run_silo ;;
  rustfs) run_rustfs ;;
  minio) echo "==> \"minio\" target is now SILO (MinIO-compatible)" >&2; run_silo ;;
  oss) run_oss ;;
  all)
    run_local
    run_silo
    if [[ -n "${TEST_OSS_ACCESS_KEY_ID:-}" ]]; then
      run_oss
    else
      echo "==> OSS skipped (TEST_OSS_ACCESS_KEY_ID not set; run manually at pre-release)"
    fi
    ;;
  *)
    echo "usage: $0 {local|silo|rustfs|oss|all}" >&2
    exit 2
    ;;
esac
