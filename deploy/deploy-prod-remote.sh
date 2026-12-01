#!/usr/bin/env bash
# Executed on joe-dev-tx-shanghai by .github/workflows/deploy-prod.yml
# Stdin receives GHCR_TOKEN (for pulling private images via ghcr.nju.edu.cn).
# Usage: bash /opt/hgoj/deploy-prod-remote.sh <ghcr_user> <version_tag>
set -euo pipefail

GHCR_USER="${1:?ghcr_user required}"
IMAGE_TAG="${2:?version_tag required (e.g. v3.2.1)}"
DEPLOY_DIR="${DEPLOY_DIR:-/opt/hgoj}"
GHCR_MIRROR="${GHCR_MIRROR:-ghcr.nju.edu.cn}"
GHCR_OWNER="${GHCR_OWNER:-joewt}"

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

API_PORT="$(read_env_var API_PORT 8080)"
POSTGRES_USER="$(read_env_var POSTGRES_USER hgoj)"
POSTGRES_DB="$(read_env_var POSTGRES_DB hgoj)"
PREV_TAG="$(read_env_var HGOJ_IMAGE_TAG "")"

if [ -n "${GHCR_TOKEN:-}" ]; then
  printf '%s' "$GHCR_TOKEN" | docker login "$GHCR_MIRROR" -u "$GHCR_USER" --password-stdin
  trap 'docker logout "$GHCR_MIRROR" >/dev/null 2>&1 || true' EXIT
fi

pull_and_tag() {
  local src="$1" dst="$2"
  echo "==> Pulling $src"
  docker pull "$src"
  docker tag "$src" "$dst"
}

ensure_base_image() {
  local src="$1" dst="$2"
  if docker image inspect "$dst" >/dev/null 2>&1; then
    echo "==> Base image already present locally: $dst (skipping pull)"
  else
    pull_and_tag "$src" "$dst"
  fi
}

pull_and_tag "$GHCR_MIRROR/$GHCR_OWNER/hgoj-api:$IMAGE_TAG" "ghcr.io/$GHCR_OWNER/hgoj-api:$IMAGE_TAG"
pull_and_tag "$GHCR_MIRROR/$GHCR_OWNER/hgoj-judge:$IMAGE_TAG" "ghcr.io/$GHCR_OWNER/hgoj-judge:$IMAGE_TAG"
ensure_base_image "$GHCR_MIRROR/$GHCR_OWNER/hgoj-mirror/postgres:18-alpine" "ghcr.io/$GHCR_OWNER/hgoj-mirror/postgres:18-alpine"
ensure_base_image "$GHCR_MIRROR/$GHCR_OWNER/hgoj-mirror/redis:7-alpine" "ghcr.io/$GHCR_OWNER/hgoj-mirror/redis:7-alpine"

# Create a pre-deploy PostgreSQL snapshot before API startup runs any SQL migrations.
if docker inspect -f '{{.State.Running}}' hgoj-postgres-1 2>/dev/null | grep -q '^true$'; then
  mkdir -p backup
  BACKUP_FILE="backup/hgoj-pre-${IMAGE_TAG}-$(date +%Y%m%d-%H%M%S).sql.gz"
  echo "==> Backing up PostgreSQL to ${DEPLOY_DIR}/${BACKUP_FILE}..."
  docker exec hgoj-postgres-1 pg_dump -U "$POSTGRES_USER" "$POSTGRES_DB" | gzip > "$BACKUP_FILE"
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
