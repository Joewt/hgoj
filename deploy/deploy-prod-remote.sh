#!/usr/bin/env bash
# Executed on joe-dev-tx-shanghai by .github/workflows/deploy-prod.yml
# Stdin receives GHCR_TOKEN (for pulling images via self-hosted HK mirror ghcr.hgoj.ac).
# Usage: bash /opt/hgoj/deploy-prod-remote.sh <ghcr_user> <version_tag>
set -euo pipefail

GHCR_USER="${1:?ghcr_user required}"
IMAGE_TAG="${2:?version_tag required (e.g. v3.2.1)}"
DEPLOY_DIR="${DEPLOY_DIR:-/opt/hgoj}"
GHCR_MIRROR="${GHCR_MIRROR:-ghcr.hgoj.ac}"
GHCR_MIRROR_FALLBACK="${GHCR_MIRROR_FALLBACK:-ghcr.nju.edu.cn}"
GHCR_OWNER="${GHCR_OWNER:-joewt}"
PULL_TIMEOUT="${PULL_TIMEOUT:-1800}"

# Production images must always be pinned to a strict SemVer release tag.
if [[ ! "$IMAGE_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "ERROR: Production IMAGE_TAG must match ^vX.Y.Z\$ (e.g. v3.2.1), got: '$IMAGE_TAG'" >&2
  exit 1
fi

read -r GHCR_TOKEN || true

cd "$DEPLOY_DIR"

if [ ! -f .env ]; then
  echo "ERROR: ${DEPLOY_DIR}/.env not found. Please bootstrap production .env first." >&2
  exit 1
fi

if [ ! -f docker-compose.prod.yml ]; then
  echo "ERROR: ${DEPLOY_DIR}/docker-compose.prod.yml not found." >&2
  exit 1
fi

read_env_var() {
  local key="$1" default_val="$2" val
  val="$(grep -E "^${key}=" .env | tail -n 1 | cut -d= -f2- | tr -d '\r' || true)"
  val="${val%\"}"
  val="${val#\"}"
  val="${val%\'}"
  val="${val#\'}"
  printf '%s' "${val:-$default_val}"
}

ensure_env() {
  local key="$1" val="$2"
  [ -n "$val" ] || return 0
  grep -q "^${key}=" .env && return 0
  printf '%s=%s\n' "$key" "$val" >> .env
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

API_PORT="$(read_env_var API_PORT 8080)"
POSTGRES_USER="$(read_env_var POSTGRES_USER hgoj)"
POSTGRES_DB="$(read_env_var POSTGRES_DB hgoj)"
PREV_TAG="$(read_env_var HGOJ_IMAGE_TAG "")"

DOCKER_CONFIG_DIR="$(mktemp -d /tmp/hgoj-docker-cfg.XXXXXX)"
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

# Shared PostgreSQL / Redis / RustFS live in /opt/hgoj-infra and are never restarted by app deploys.
INFRA_DIR="${INFRA_DIR:-/opt/hgoj-infra}"
PG_CONTAINER=hgoj-infra-postgres-1
if [ ! -f "$INFRA_DIR/infra-remote.sh" ]; then
  echo "ERROR: shared infra not bootstrapped ($INFRA_DIR/infra-remote.sh missing). See deploy/README.md." >&2
  exit 1
fi
# Safety: refuse to run a legacy compose file that still bundles its own postgres/redis, which would
# start a second database on the stale pre-migration volume (split brain).
if grep -qE '^  (postgres|redis):' docker-compose.prod.yml; then
  echo "ERROR: docker-compose.prod.yml still defines postgres/redis services; production now uses shared infra." >&2
  exit 1
fi
echo "==> Checking shared infra (hgoj-infra)..."
bash "$INFRA_DIR/infra-remote.sh" check
bash "$INFRA_DIR/infra-remote.sh" ensure-bucket "$(read_env_var S3_BUCKET hgoj-prod-assets)"

# Shared RustFS root credentials live in the infra .env; mirror them into the app .env (600) so the
# API can fall back to env credentials even if the admin storage settings are not configured yet.
read_infra_env() {
  local key="$1" default_val="${2:-}" val
  val="$(grep -E "^${key}=" "$INFRA_DIR/.env" 2>/dev/null | tail -n 1 | cut -d= -f2- | tr -d '\r' || true)"
  val="${val%\"}"; val="${val#\"}"; val="${val%\'}"; val="${val#\'}"
  printf '%s' "${val:-$default_val}"
}
ensure_env S3_ACCESS_KEY_ID "$(read_infra_env RUSTFS_ACCESS_KEY)"
ensure_env S3_SECRET_ACCESS_KEY "$(read_infra_env RUSTFS_SECRET_KEY)"
# Shared Redis: production keeps DB 0 (legacy `hgoj:*` Pub/Sub namespace) and must never drift.
set_env REDIS_URL "redis://infra-redis:6379/0"
set_env S3_ENDPOINT "http://infra-rustfs:9000"
set_env S3_BUCKET "$(read_env_var S3_BUCKET hgoj-prod-assets)"
chmod 600 .env

# Create a pre-deploy PostgreSQL snapshot before API startup runs any SQL migrations.
if docker inspect -f '{{.State.Running}}' "$PG_CONTAINER" 2>/dev/null | grep -q '^true$'; then
  mkdir -p backup
  BACKUP_FILE="backup/hgoj-pre-${IMAGE_TAG}-$(date +%Y%m%d-%H%M%S).sql.gz"
  echo "==> Backing up PostgreSQL to ${DEPLOY_DIR}/${BACKUP_FILE}..."
  docker exec "$PG_CONTAINER" pg_dump -U "$POSTGRES_USER" "$POSTGRES_DB" | gzip > "$BACKUP_FILE"
  # Retain the 10 most recent automatic pre-deploy backups.
  ls -1t backup/hgoj-pre-*.sql.gz 2>/dev/null | tail -n +11 | xargs -r rm -f
fi

echo "==> Pinning HGOJ_IMAGE_TAG: ${PREV_TAG:-<unset>} -> ${IMAGE_TAG}"
if grep -q '^HGOJ_IMAGE_TAG=' .env; then
  sed -i "s|^HGOJ_IMAGE_TAG=.*|HGOJ_IMAGE_TAG=${IMAGE_TAG}|" .env
else
  printf '\nHGOJ_IMAGE_TAG=%s\n' "$IMAGE_TAG" >> .env
fi
chmod 600 .env

mkdir -p mail

echo "==> Starting hgoj production stack (tag=$IMAGE_TAG, port=$API_PORT)..."
docker compose -p hgoj -f docker-compose.prod.yml --env-file .env up -d --remove-orphans

echo "==> Waiting for http://127.0.0.1:${API_PORT}/api/v1/health ..."
for i in $(seq 1 40); do
  if curl -sf "http://127.0.0.1:${API_PORT}/api/v1/health" | grep -q '"status":"ok"'; then
    echo "    hgoj production API is healthy!"
    break
  fi
  if [ "$i" -eq 40 ]; then
    echo "ERROR: hgoj production API failed to become healthy (tag=$IMAGE_TAG, prev=${PREV_TAG:-unknown})." >&2
    docker compose -p hgoj -f docker-compose.prod.yml --env-file .env ps || true
    docker logs --tail 80 hgoj-api-1 || true
    exit 1
  fi
  sleep 2
done

echo "==> Waiting for hgoj-judge-1 to become healthy ..."
for i in $(seq 1 20); do
  JUDGE_HEALTH="$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' hgoj-judge-1 2>/dev/null || echo missing)"
  if [ "$JUDGE_HEALTH" = "healthy" ]; then
    echo "    hgoj-judge-1 is healthy!"
    break
  fi
  if [ "$i" -eq 20 ]; then
    echo "ERROR: hgoj-judge-1 did not become healthy (status=$JUDGE_HEALTH)." >&2
    docker compose -p hgoj -f docker-compose.prod.yml --env-file .env ps || true
    docker logs --tail 60 hgoj-judge-1 || true
    exit 1
  fi
  sleep 2
done

# Only prune dangling (<none>) layers so previous version-tagged images remain cached for quick rollback.
docker image prune -f >/dev/null 2>&1 || true

docker compose -p hgoj -f docker-compose.prod.yml --env-file .env ps
