#!/usr/bin/env bash
# Executed on the target server by .github/workflows/deploy-demo.yml
# Stdin receives GHCR_TOKEN (for pulling images via self-hosted HK mirror ghcr.hgoj.ac).
# Usage: bash /opt/hgoj-demo/deploy-demo-remote.sh <ghcr_user> <image_tag> <skip_seed>
set -euo pipefail

GHCR_USER="${1:?ghcr_user required}"
IMAGE_TAG="${2:?image_tag required}"
SKIP_SEED="${3:-0}"
GHCR_MIRROR="${GHCR_MIRROR:-ghcr.hgoj.ac}"
GHCR_MIRROR_FALLBACK="${GHCR_MIRROR_FALLBACK:-ghcr.nju.edu.cn}"
GHCR_OWNER="${GHCR_OWNER:-joewt}"
PULL_TIMEOUT="${PULL_TIMEOUT:-1800}"

read -r GHCR_TOKEN || true

cd /opt/hgoj-demo

if [ ! -f .env ]; then
  echo "ERROR: /opt/hgoj-demo/.env not found. Please bootstrap demo .env first." >&2
  exit 1
fi

DOCKER_CONFIG_DIR="$(mktemp -d /tmp/hgoj-demo-docker-cfg.XXXXXX)"
export DOCKER_CONFIG="$DOCKER_CONFIG_DIR"
trap 'rm -rf "$DOCKER_CONFIG_DIR"' EXIT

login_mirror() {
  local registry="$1"
  if [ -n "${GHCR_TOKEN:-}" ]; then
    printf '%s' "$GHCR_TOKEN" | timeout 30 docker login "$registry" -u "$GHCR_USER" --password-stdin
  fi
}

login_mirror "$GHCR_MIRROR" || echo "WARN: docker login to $GHCR_MIRROR failed; continuing to pull/fallback..." >&2

pull_and_tag() {
  local repo_and_tag="$1" dst="$2"
  local primary="$GHCR_MIRROR/$repo_and_tag"
  echo "==> Pulling $primary (timeout=${PULL_TIMEOUT}s)"
  if timeout "$PULL_TIMEOUT" docker pull "$primary"; then
    docker tag "$primary" "$dst"
    return 0
  fi

  if [ -n "${GHCR_MIRROR_FALLBACK:-}" ] && [ "$GHCR_MIRROR_FALLBACK" != "$GHCR_MIRROR" ]; then
    local fallback="$GHCR_MIRROR_FALLBACK/$repo_and_tag"
    echo "WARN: Pull from $primary failed or timed out; falling back to $fallback..." >&2
    login_mirror "$GHCR_MIRROR_FALLBACK" || true
    timeout "$PULL_TIMEOUT" docker pull "$fallback"
    docker tag "$fallback" "$dst"
    return 0
  fi

  echo "ERROR: Failed to pull $primary" >&2
  return 1
}

ensure_base_image() {
  local repo_and_tag="$1" dst="$2"
  if docker image inspect "$dst" >/dev/null 2>&1; then
    echo "==> Base image already present locally: $dst (skipping pull)"
  else
    pull_and_tag "$repo_and_tag" "$dst"
  fi
}

pull_and_tag "$GHCR_OWNER/hgoj-api:$IMAGE_TAG" "ghcr.io/$GHCR_OWNER/hgoj-api:$IMAGE_TAG"
pull_and_tag "$GHCR_OWNER/hgoj-judge:$IMAGE_TAG" "ghcr.io/$GHCR_OWNER/hgoj-judge:$IMAGE_TAG"
ensure_base_image "$GHCR_OWNER/hgoj-mirror/postgres:18-alpine" "ghcr.io/$GHCR_OWNER/hgoj-mirror/postgres:18-alpine"
ensure_base_image "$GHCR_OWNER/hgoj-mirror/redis:7-alpine" "ghcr.io/$GHCR_OWNER/hgoj-mirror/redis:7-alpine"
ensure_base_image "$GHCR_OWNER/hgoj-mirror/rustfs:latest" "ghcr.io/$GHCR_OWNER/hgoj-mirror/rustfs:latest"

# Idempotently bootstrap v3.19.0 asset storage (RustFS S3) variables in .env without overwriting existing values.
[ -s .env ] && [ -n "$(tail -c1 .env)" ] && printf '\n' >> .env
ensure_env() {
  local key="$1" val="$2"
  if ! grep -q "^${key}=" .env; then
    printf '%s=%s\n' "$key" "$val" >> .env
  fi
}

rand_hex() {
  local bytes="$1"
  if command -v openssl >/dev/null 2>&1; then
    openssl rand -hex "$bytes"
  else
    python3 -c "import secrets; print(secrets.token_hex($bytes))"
  fi
}

if ! grep -q '^STORAGE_ENCRYPTION_KEY=.\+' .env; then
  sed -i '/^STORAGE_ENCRYPTION_KEY=/d' .env
  printf 'STORAGE_ENCRYPTION_KEY=%s\n' "$(rand_hex 32)" >> .env
fi
ensure_env STORAGE_BACKEND "s3"
ensure_env S3_PROVIDER "generic"
ensure_env S3_ENDPOINT "http://infra-rustfs:9000"
# Migrate legacy per-stack endpoints/credentials to the shared infra stack.
sed -i 's|^S3_ENDPOINT=http://rustfs:9000$|S3_ENDPOINT=http://infra-rustfs:9000|' .env
sed -i '/^RUSTFS_BIND=/d' .env
ensure_env S3_BUCKET "hgoj-demo-assets"
ensure_env S3_REGION "us-east-1"
ensure_env S3_PREFIX "assets"
ensure_env S3_ADDRESSING_STYLE "path"
ensure_env S3_DISABLE_BULK_DELETE "true"
ensure_env PACKAGE_DIRECT_BASE_URL "https://demo-api.hgoj.ac"
ensure_env PACKAGE_DIRECT_ORIGINS "https://demo.hgoj.ac"

# Update HGOJ_IMAGE_TAG in .env
if grep -q '^HGOJ_IMAGE_TAG=' .env; then
  sed -i "s|^HGOJ_IMAGE_TAG=.*|HGOJ_IMAGE_TAG=${IMAGE_TAG}|" .env
else
  printf '\nHGOJ_IMAGE_TAG=%s\n' "$IMAGE_TAG" >> .env
fi

# Shared PostgreSQL / Redis / RustFS live in /opt/hgoj-infra and are never restarted by app deploys.
INFRA_DIR="${INFRA_DIR:-/opt/hgoj-infra}"
if [ ! -f "$INFRA_DIR/infra-remote.sh" ]; then
  echo "ERROR: shared infra not bootstrapped ($INFRA_DIR/infra-remote.sh missing). See deploy/README.md." >&2
  exit 1
fi
echo "==> Checking shared infra (hgoj-infra)..."
bash "$INFRA_DIR/infra-remote.sh" check

# RustFS credentials belong to the shared infra; keep the demo .env in sync (compose falls back
# from S3_ACCESS_KEY_ID/S3_SECRET_ACCESS_KEY to RUSTFS_ACCESS_KEY/RUSTFS_SECRET_KEY).
read_infra_env() {
  local key="$1" default_val="${2:-}" val
  val="$(grep -E "^${key}=" "$INFRA_DIR/.env" 2>/dev/null | tail -n 1 | cut -d= -f2- | tr -d '\r' || true)"
  val="${val%\"}"; val="${val#\"}"; val="${val%\'}"; val="${val#\'}"
  printf '%s' "${val:-$default_val}"
}
set_env() {
  local key="$1" val="$2"
  [ -n "$val" ] || return 0
  if grep -q "^${key}=" .env; then
    sed -i "s|^${key}=.*|${key}=${val}|" .env
  else
    printf '%s=%s\n' "$key" "$val" >> .env
  fi
}
set_env RUSTFS_ACCESS_KEY "$(read_infra_env RUSTFS_ACCESS_KEY)"
set_env RUSTFS_SECRET_KEY "$(read_infra_env RUSTFS_SECRET_KEY)"
# Shared Redis: demo must always land on DB 1 (Pub/Sub channels auto-namespaced to `hgoj:db1:*`).
set_env REDIS_URL "redis://infra-redis:6379/1"
# Always use the shared RustFS instance (internal DNS); never the legacy per-stack hostname.
set_env S3_ENDPOINT "http://infra-rustfs:9000"
chmod 600 .env
DEMO_BUCKET="$(grep '^S3_BUCKET=' .env | tail -n1 | cut -d= -f2- || true)"
bash "$INFRA_DIR/infra-remote.sh" ensure-bucket "${DEMO_BUCKET:-hgoj-demo-assets}"

echo "==> Starting hgoj-demo stack (tag=$IMAGE_TAG)..."
docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env up -d --remove-orphans

echo "==> Waiting for http://127.0.0.1:8081/api/v1/health ..."
for i in $(seq 1 40); do
  if curl -sf http://127.0.0.1:8081/api/v1/health | grep -q '"status":"ok"'; then
    echo "    hgoj-demo API is healthy!"
    break
  fi
  if [ "$i" -eq 40 ]; then
    echo "ERROR: hgoj-demo API failed to become healthy." >&2
    docker compose -p hgoj-demo -f docker-compose.demo-prod.yml ps
    docker logs --tail 60 hgoj-demo-api-1 || true
    exit 1
  fi
  sleep 2
done

# Seed classic problem bank once when demo database has 0 problems
if [ "$SKIP_SEED" != "1" ] && [ -f /opt/hgoj-demo/seed-problem-bank.py ]; then
  PROB_TOTAL=$(curl -sf http://127.0.0.1:8081/api/v1/problems | python3 -c 'import sys,json; print(json.load(sys.stdin).get("total", 0))')
  if [ "$PROB_TOTAL" = "0" ]; then
    echo "==> Demo DB is empty (0 problems); seeding 33 classic problems..."
    sed -i 's/^COOKIE_SECURE=.*/COOKIE_SECURE=false/' .env
    docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env up -d api
    for i in $(seq 1 30); do
      curl -sf http://127.0.0.1:8081/api/v1/health | grep -q '"status":"ok"' && break
      sleep 1
    done

    docker exec -i hgoj-infra-postgres-1 psql -U hgoj_demo -d hgoj_demo <<'SQL'
INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb)
ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;
SQL

    python3 - <<'PY' || echo "WARN: seed-problem-bank.py returned non-zero; restoring secure settings anyway"
import os, subprocess

env = os.environ.copy()
with open("/opt/hgoj-demo/.env", "r", encoding="utf-8") as fh:
    for raw in fh:
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        if k.startswith("export "):
            k = k[7:].strip()
        v = v.strip()
        if len(v) >= 2 and v[0] == v[-1] and v[0] in ("'", '"'):
            v = v[1:-1]
        env[k] = v

env["API_URL"] = "http://127.0.0.1:8081"
env["TOGGLE_DOCKER_CAPTCHA"] = "0"
env.setdefault("INIT_ADMIN_USERNAME", "admin")
env.setdefault("INIT_ADMIN_PASSWORD", "")
subprocess.run(["python3", "/opt/hgoj-demo/seed-problem-bank.py"], env=env, check=True)
PY

    docker exec -i hgoj-infra-postgres-1 psql -U hgoj_demo -d hgoj_demo <<'SQL'
INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'true'::jsonb)
ON CONFLICT (key) DO UPDATE SET value = 'true'::jsonb;
SQL
    sed -i 's/^COOKIE_SECURE=.*/COOKIE_SECURE=true/' .env
    docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env up -d api
    for i in $(seq 1 30); do
      curl -sf http://127.0.0.1:8081/api/v1/health | grep -q '"status":"ok"' && break
      sleep 1
    done
    echo "==> Seeding completed and COOKIE_SECURE=true restored!"
  else
    echo "==> Demo DB already has $PROB_TOTAL problems; skipping seed."
  fi
fi

# Clean up old dangling images to preserve disk space
docker image prune -f >/dev/null 2>&1 || true

docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env ps
