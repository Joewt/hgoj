#!/usr/bin/env bash
# HGOJ 本地 Docker Linux CI 统一入口（支持 linux/arm64 与 linux/amd64 双架构，与 .github/workflows/{ci,desktop-ci}.yml 对齐）
#
# 用法：
#   bash scripts/local-ci.sh                          # 默认本机原生架构全量：static + backend + integration + frontend + desktop
#   bash scripts/local-ci.sh --arch amd64             # 按生产/GitHub Actions 同款 linux/amd64 架构跑全量（含 x86_64 seccomp 沙箱回归）
#   bash scripts/local-ci.sh --arch arm64             # 显式按 linux/arm64 架构跑全量
#   bash scripts/local-ci.sh --arch both backend      # 同时在 arm64 与 amd64 上跑后端（双架构 seccomp/syscall 回归）
#   bash scripts/local-ci.sh backend                  # 仅跑 Linux 后端（fmt/audit/clippy/unit/sandbox_regression/OpenAPI diff）
#   bash scripts/local-ci.sh integration              # 仅跑 PG18 + Redis7 后端集成测试（db_integration + api_integration）
#   bash scripts/local-ci.sh frontend                 # 仅跑前端（pnpm audit/style/i18n/typecheck/vitest/build）
#   bash scripts/local-ci.sh desktop                  # 仅跑桌面端 Linux CI（fmt/clippy/全6语言E2E/build）
#   bash scripts/local-ci.sh static                   # 仅跑快速静态与发版资源检查（5处版本一致/icon.ico/icon.icns/ACL）
#   bash scripts/local-ci.sh --rebuild-image          # 强制重建对应架构的本地 CI 镜像后运行
#
# 缓存策略：
#   - 镜像按架构隔离：hgoj-local-ci:arm64 与 hgoj-local-ci:amd64
#   - 编译产物与 node_modules 按架构隔离卷（hgoj-ci-<arch>-*），绝不污染 macOS 宿主机的 target/ 与 node_modules/
#   - Cargo 注册表与 pnpm store 在双架构间共享复用，避免重复下载依赖。

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
IMAGE_REPO="${HGOJ_CI_IMAGE_REPO:-hgoj-local-ci}"
REBUILD_IMAGE=0
ARCH_MODE="native"
STAGES=()

while [ $# -gt 0 ]; do
  case "$1" in
    --rebuild-image)
      REBUILD_IMAGE=1
      shift
      ;;
    --arch)
      [ $# -ge 2 ] || { echo "--arch 需要参数: native|arm64|amd64|both" >&2; exit 2; }
      ARCH_MODE="$2"
      shift 2
      ;;
    --arch=*)
      ARCH_MODE="${1#*=}"
      shift
      ;;
    static|backend|integration|frontend|desktop|all)
      STAGES+=("$1")
      shift
      ;;
    -h|--help)
      sed -n '2,22p' "$0"
      exit 0
      ;;
    *)
      echo "未知参数: $1" >&2
      exit 2
      ;;
  esac
done

if [ ${#STAGES[@]} -eq 0 ] || [[ " ${STAGES[*]} " == *" all "* ]]; then
  STAGES=(static backend integration frontend desktop)
fi

native_arch() {
  case "$(uname -m)" in
    arm64|aarch64) echo "arm64" ;;
    *) echo "amd64" ;;
  esac
}

TARGET_ARCHS=()
case "$ARCH_MODE" in
  native) TARGET_ARCHS=("$(native_arch)") ;;
  arm64|amd64) TARGET_ARCHS=("$ARCH_MODE") ;;
  both) TARGET_ARCHS=(arm64 amd64) ;;
  *)
    echo "不支持的 --arch 值: $ARCH_MODE（可选 native | arm64 | amd64 | both）" >&2
    exit 2
    ;;
esac

ensure_image() {
  local arch="$1"
  local image_tag="${IMAGE_REPO}:${arch}"
  if [ "$REBUILD_IMAGE" -eq 1 ] || ! docker image inspect "$image_tag" >/dev/null 2>&1; then
    echo "==> Building reusable Linux CI image: ${image_tag} (platform=linux/${arch})"
    docker build --pull --platform "linux/${arch}" \
      -f "$ROOT_DIR/scripts/Dockerfile.ci" \
      -t "$image_tag" \
      "$ROOT_DIR/scripts"
  fi
}

# 统一容器执行封装：显式指定 --platform linux/<arch> 并按架构隔离 ELF target / node_modules 卷
run_in_ci() {
  local arch="$1"
  shift
  local image_tag="${IMAGE_REPO}:${arch}"
  docker run --rm \
    --platform "linux/${arch}" \
    -v "$ROOT_DIR:/workspace" \
    -v hgoj-ci-cargo-home:/usr/local/cargo-cache \
    -v "hgoj-ci-${arch}-backend-target:/cache/backend-target" \
    -v "hgoj-ci-${arch}-desktop-target:/cache/desktop-target" \
    -v hgoj-ci-pnpm-store:/cache/pnpm-store \
    -v "hgoj-ci-${arch}-frontend-nm:/workspace/frontend/node_modules" \
    -e CARGO_HOME=/usr/local/cargo-cache \
    -e CARGO_INCREMENTAL=0 \
    -e CARGO_TERM_COLOR=always \
    "$@" \
    "$image_tag"
}

run_static_stage() {
  echo ""
  echo "================ [Stage: static] 发版资源与 5 处版本号一致性检查 ================"
  python3 - "$ROOT_DIR" <<'PY'
import json, re, sys, tomllib
from pathlib import Path

root = Path(sys.argv[1])
v_backend = tomllib.loads((root / "backend/Cargo.toml").read_text())["workspace"]["package"]["version"]
v_frontend = json.loads((root / "frontend/package.json").read_text())["version"]
v_desktop = tomllib.loads((root / "desktop/Cargo.toml").read_text())["workspace"]["package"]["version"]
v_tauri = json.loads((root / "desktop/hgoj-tauri/tauri.conf.json").read_text())["version"]
openapi_src = (root / "backend/crates/api/src/openapi.rs").read_text()
m = re.search(r'info\([\s\S]*?version\s*=\s*"([^"]+)"', openapi_src)
v_openapi = m.group(1) if m else None

versions = {
    "backend/Cargo.toml": v_backend,
    "backend/crates/api/src/openapi.rs": v_openapi,
    "frontend/package.json": v_frontend,
    "desktop/Cargo.toml": v_desktop,
    "desktop/hgoj-tauri/tauri.conf.json": v_tauri,
}
for k, v in versions.items():
    print(f"  {k}: {v}")
assert len(set(versions.values())) == 1, f"版本号不一致: {versions}"

required_assets = [
    "desktop/hgoj-tauri/icons/icon.png",
    "desktop/hgoj-tauri/icons/32x32.png",
    "desktop/hgoj-tauri/icons/128x128.png",
    "desktop/hgoj-tauri/icons/icon.ico",
    "desktop/hgoj-tauri/icons/icon.icns",
    "desktop/hgoj-tauri/capabilities/default.json",
    "desktop/hgoj-tauri/permissions/desktop-commands.toml",
    "desktop/hgoj-tauri/resources/toolchains/manifest.json",
]
for rel in required_assets:
    p = root / rel
    assert p.is_file() and p.stat().st_size > 0, f"缺少桌面端必需打包文件: {rel}"

doc_ver = json.loads((root / "docs/openapi.json").read_text()).get("info", {}).get("version")
assert doc_ver == v_openapi, f"docs/openapi.json version={doc_ver} != openapi.rs {v_openapi}"
print(f"✓ 静态资源与 5 处版本号检查通过 ({v_backend})")
PY
}

run_backend_stage() {
  local arch="$1"
  local host_arch
  host_arch="$(native_arch)"
  local emulated_rosetta=0
  if [ "$host_arch" != "$arch" ] && [ "${HGOJ_FORCE_FULL_SANDBOX:-0}" != "1" ]; then
    emulated_rosetta=1
  fi
  echo ""
  echo "================ [Stage: backend | linux/${arch}] 后端 fmt / audit / clippy / unit / sandbox_regression / OpenAPI ================"
  # sandbox_regression 需要 --privileged（Linux seccomp/landlock/rlimit + uid=1536 降权）
  docker run --rm \
    --platform "linux/${arch}" \
    --privileged \
    -v "$ROOT_DIR:/workspace" \
    -v hgoj-ci-cargo-home:/usr/local/cargo-cache \
    -v "hgoj-ci-${arch}-backend-target:/cache/backend-target" \
    -e CARGO_HOME=/usr/local/cargo-cache \
    -e CARGO_TARGET_DIR=/cache/backend-target \
    -e CARGO_INCREMENTAL=0 \
    -e CARGO_TERM_COLOR=always \
    -e HGOJ_EMULATED_ARCH="$emulated_rosetta" \
    "${IMAGE_REPO}:${arch}" bash -euo pipefail -c '
      echo "--> [backend] uname=$(uname -m) rustc=$(rustc --version)"
      cd /workspace/backend
      echo "--> [backend] cargo fmt --check"
      cargo fmt --all -- --check
      echo "--> [backend] cargo audit (RustSec)"
      cargo audit
      echo "--> [backend] cargo clippy --workspace --all-targets -- -D warnings"
      cargo clippy --workspace --all-targets -- -D warnings
      echo "--> [backend] cargo test --workspace --lib"
      cargo test --workspace --lib
      if [ "${HGOJ_EMULATED_ARCH:-0}" = "1" ]; then
        echo "--> [backend] Linux x86_64 seccomp/landlock test (跨架构 Rosetta 模拟会占用额外 RLIMIT_AS 虚拟地址，跳过紧内存上限用例；完整 5 项在原生架构或真实 x86_64 宿主执行)"
        cargo test -p hgoj-judge --test sandbox_regression seccomp_blocks_socket -- --nocapture
      else
        echo "--> [backend] Linux sandbox_regression (rlimit/seccomp/landlock)"
        cargo test -p hgoj-judge --test sandbox_regression -- --nocapture
      fi
      echo "--> [backend] OpenAPI contract diff check"
      cargo run -p hgoj-api --bin hgoj-admin -- export-openapi --output /tmp/openapi.json
      diff -u /workspace/docs/openapi.json /tmp/openapi.json
      echo "✓ Linux ($(uname -m)) 后端全量门禁通过"
    '
}

run_integration_stage() {
  local arch="$1"
  echo ""
  echo "================ [Stage: integration | linux/${arch}] Docker PG18 + Redis7 + SILO 后端集成测试 ================"
  local net="hgoj-ci-net-${arch}-$$"
  local pg="hgoj-ci-pg-${arch}-$$"
  local rds="hgoj-ci-redis-${arch}-$$"
  local silo="hgoj-ci-silo-${arch}-$$"

  cleanup_int() {
    docker rm -f "$pg" "$rds" "$silo" >/dev/null 2>&1 || true
    docker network rm "$net" >/dev/null 2>&1 || true
  }
  trap cleanup_int RETURN

  docker network create "$net" >/dev/null
  docker run -d --name "$pg" --network "$net" \
    -e POSTGRES_USER=hgoj -e POSTGRES_PASSWORD=hgoj -e POSTGRES_DB=hgoj_test \
    postgres:18-alpine >/dev/null
  docker run -d --name "$rds" --network "$net" \
    redis:7-alpine >/dev/null
  docker run -d --name "$silo" --network "$net" \
    -e MINIO_ROOT_USER=minioadmin -e MINIO_ROOT_PASSWORD=minioadmin \
    pgsty/silo:latest server /data --address :9000 --console-address :9001 >/dev/null

  echo "--> Waiting for PostgreSQL 18, Redis 7 & SILO..."
  for _ in $(seq 1 30); do
    if docker exec "$pg" pg_isready -U hgoj -d hgoj_test >/dev/null 2>&1 && \
       docker exec "$rds" redis-cli ping >/dev/null 2>&1 && \
       docker exec "$silo" mc alias set local http://127.0.0.1:9000 minioadmin minioadmin >/dev/null 2>&1; then
      break
    fi
    sleep 1
  done

  echo "--> Creating SILO test bucket hgoj-test..."
  docker exec "$silo" mc mb --ignore-existing local/hgoj-test >/dev/null

  docker run --rm \
    --platform "linux/${arch}" \
    --network "$net" \
    -v "$ROOT_DIR:/workspace" \
    -v hgoj-ci-cargo-home:/usr/local/cargo-cache \
    -v "hgoj-ci-${arch}-backend-target:/cache/backend-target" \
    -e CARGO_HOME=/usr/local/cargo-cache \
    -e CARGO_TARGET_DIR=/cache/backend-target \
    -e CARGO_INCREMENTAL=0 \
    -e CARGO_TERM_COLOR=always \
    -e CI_REQUIRE_INTEGRATION=1 \
    -e TEST_DATABASE_URL="postgres://hgoj:hgoj@${pg}:5432/hgoj_test" \
    -e TEST_REDIS_URL="redis://${rds}:6379" \
    -e TEST_S3_ENDPOINT="http://${silo}:9000" \
    -e TEST_S3_BUCKET=hgoj-test \
    -e TEST_S3_REGION=us-east-1 \
    -e TEST_S3_ACCESS_KEY=minioadmin \
    -e TEST_S3_SECRET_KEY=minioadmin \
    -e STORAGE_MATRIX_TARGET=s3 \
    "${IMAGE_REPO}:${arch}" bash -euo pipefail -c '
      cd /workspace/backend
      echo "--> [integration] hgoj-db db_integration"
      cargo test -p hgoj-db --test db_integration -- --test-threads=1
      echo "--> [integration] hgoj-api api_integration"
      cargo test -p hgoj-api --test api_integration -- --test-threads=1
      echo "--> [integration] SILO storage matrix"
      cargo test -p hgoj-api --test storage_matrix -- --test-threads=1
      echo "✓ PG18 + Redis7 + SILO 集成测试通过"
    '
}

run_frontend_stage() {
  local arch="$1"
  echo ""
  echo "================ [Stage: frontend | linux/${arch}] Docker 前端 audit / style / i18n / typecheck / vitest / build ================"
  docker run --rm \
    --platform "linux/${arch}" \
    -v "$ROOT_DIR:/workspace" \
    -v hgoj-ci-pnpm-store:/cache/pnpm-store \
    -v "hgoj-ci-${arch}-frontend-nm:/workspace/frontend/node_modules" \
    -e PNPM_HOME=/cache/pnpm-store \
    "${IMAGE_REPO}:${arch}" bash -euo pipefail -c '
      cd /workspace/frontend
      pnpm config set store-dir /cache/pnpm-store
      echo "--> [frontend] pnpm install --frozen-lockfile"
      pnpm install --frozen-lockfile
      echo "--> [frontend] pnpm audit --prod --audit-level moderate"
      pnpm audit --prod --audit-level moderate
      echo "--> [frontend] pnpm style:check"
      pnpm style:check
      echo "--> [frontend] pnpm i18n:check"
      pnpm i18n:check
      echo "--> [frontend] pnpm typecheck"
      pnpm typecheck
      echo "--> [frontend] pnpm test"
      pnpm test
      echo "--> [frontend] pnpm build"
      pnpm build
      echo "✓ 前端全量门禁通过"
    '
}

run_desktop_stage() {
  local arch="$1"
  echo ""
  echo "================ [Stage: desktop | linux/${arch}] Docker 桌面端 fmt / clippy / 6语言E2E / build ================"
  docker run --rm \
    --platform "linux/${arch}" \
    -v "$ROOT_DIR:/workspace" \
    -v hgoj-ci-cargo-home:/usr/local/cargo-cache \
    -v "hgoj-ci-${arch}-desktop-target:/cache/desktop-target" \
    -v hgoj-ci-pnpm-store:/cache/pnpm-store \
    -v "hgoj-ci-${arch}-frontend-nm:/workspace/frontend/node_modules" \
    -e CARGO_HOME=/usr/local/cargo-cache \
    -e CARGO_TARGET_DIR=/cache/desktop-target \
    -e CARGO_INCREMENTAL=0 \
    -e CARGO_TERM_COLOR=always \
    -e HGOJ_REQUIRE_ALL_LANGS=1 \
    "${IMAGE_REPO}:${arch}" bash -euo pipefail -c '
      if [ ! -f /workspace/frontend/dist/index.html ]; then
        cd /workspace/frontend
        pnpm config set store-dir /cache/pnpm-store
        pnpm install --frozen-lockfile
        pnpm build
      fi
      bash /workspace/desktop/scripts/prepare-desktop.sh --skip-build
      cd /workspace/desktop
      echo "--> [desktop] uname=$(uname -m) cargo fmt --check"
      cargo fmt --all -- --check
      echo "--> [desktop] cargo clippy --workspace --all-targets -- -D warnings"
      cargo clippy --workspace --all-targets -- -D warnings
      echo "--> [desktop] cargo test (unit + proxy + ALL 6 languages workbench_e2e)"
      cargo test -p hgoj-client -p hgoj-debug -p hgoj-tauri -- --nocapture
      echo "--> [desktop] cargo build -p hgoj-tauri"
      cargo build -p hgoj-tauri
      echo "✓ 桌面端 Linux ($(uname -m)) CI 与全 6 语言 E2E 通过"
    '
}

# static 阶段与架构无关，只跑一次
for s in "${STAGES[@]}"; do
  if [ "$s" = "static" ]; then
    run_static_stage
    break
  fi
done

# 对每个目标架构执行 Docker 阶段
for arch in "${TARGET_ARCHS[@]}"; do
  need_docker=0
  for s in "${STAGES[@]}"; do
    if [ "$s" != "static" ]; then
      need_docker=1
      break
    fi
  done
  if [ "$need_docker" -eq 1 ]; then
    ensure_image "$arch"
  fi

  for s in "${STAGES[@]}"; do
    case "$s" in
      static) ;;
      backend) run_backend_stage "$arch" ;;
      integration) run_integration_stage "$arch" ;;
      frontend) run_frontend_stage "$arch" ;;
      desktop) run_desktop_stage "$arch" ;;
    esac
  done
done

echo ""
echo "==> ALL REQUESTED LOCAL DOCKER CI STAGES PASSED: archs=[${TARGET_ARCHS[*]}] stages=[${STAGES[*]}]"
