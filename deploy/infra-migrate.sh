#!/usr/bin/env bash
# One-shot lossless migration from the legacy per-stack PostgreSQL/Redis/RustFS containers
# (/opt/hgoj + /opt/hgoj-demo) to the shared /opt/hgoj-infra stack.
#
# Run ONCE on joe-dev-tx-shanghai after the shared files are in place:
#   mkdir -p /opt/hgoj-infra && cp deploy/{docker-compose.infra.yml,infra-remote.sh,infra-migrate.sh} /opt/hgoj-infra/
#   bash /opt/hgoj-infra/infra-migrate.sh
#
# What it does (old volumes are kept untouched for rollback):
#   1. stops API/judge writers, snapshots both databases (pg_dump/pg_dumpall) into infra backup dir
#   2. stops the legacy stacks and copies three volumes:
#        hgoj_pgdata              -> hgoj-infra_pgdata       (prod cluster, byte-for-byte)
#        hgoj_redisdata           -> hgoj-infra_redisdata    (prod AOF, Redis DB 0)
#        hgoj-demo_rustfs_data    -> hgoj-infra_rustfs_data  (demo bucket hgoj-demo-assets)
#   3. starts /opt/hgoj-infra (PostgreSQL 18 + Redis 7 + RustFS)
#   4. creates the demo role/database and restores the demo dump into the shared cluster
#   5. rewrites /opt/hgoj/.env and /opt/hgoj-demo/.env to point at infra-postgres/infra-redis/infra-rustfs
#   6. brings both app stacks back up on the external `hgoj-infra` network and waits for health
#
# Env switches:
#   KEEP_LOCAL_STORAGE=1   leave production STORAGE_BACKEND as-is (do not enable RustFS writes)
#   SKIP_START=1           do everything except starting the prod/demo app stacks
#
# Rollback: stop the app stacks, restore the *.env.before copies from the backup dir, fetch the old
#           compose with `git show <old-tag>:deploy/docker-compose.prod.yml`, and start it; the legacy
#           volumes were never modified.
set -euo pipefail

INFRA_DIR="${INFRA_DIR:-/opt/hgoj-infra}"
PROD_DIR="${PROD_DIR:-/opt/hgoj}"
DEMO_DIR="${DEMO_DIR:-/opt/hgoj-demo}"
PROJECT=hgoj-infra
PG_CONTAINER=hgoj-infra-postgres-1
STAMP="$(date +%Y%m%d-%H%M%S)"
BACKUP_DIR="$INFRA_DIR/backup/pre-migrate-$STAMP"
HELPER_IMAGE="${HELPER_IMAGE:-ghcr.io/joewt/hgoj-mirror/redis:7-alpine}"

log() { printf '\n==> %s\n' "$*"; }
die() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

read_env_file() {
  local file="$1" key="$2" default_val="${3:-}" val
  val="$(grep -E "^${key}=" "$file" 2>/dev/null | tail -n 1 | cut -d= -f2- | tr -d '\r' || true)"
  val="${val%\"}"; val="${val#\"}"; val="${val%\'}"; val="${val#\'}"
  printf '%s' "${val:-$default_val}"
}

set_env_file() {
  local file="$1" key="$2" val="$3"
  [ -n "$val" ] || return 0
  if grep -q "^${key}=" "$file"; then
    sed -i "s|^${key}=.*|${key}=${val}|" "$file"
  else
    printf '%s=%s\n' "$key" "$val" >> "$file"
  fi
}

rand_hex() {
  if command -v openssl >/dev/null 2>&1; then openssl rand -hex "$1"
  else python3 -c "import secrets;print(secrets.token_hex($1))"; fi
}

volume_exists() { docker volume inspect "$1" >/dev/null 2>&1; }
container_exists() { docker container inspect "$1" >/dev/null 2>&1; }

stop_containers() {
  local ids
  ids="$(docker ps -q --filter "label=com.docker.compose.project=$1" || true)"
  [ -z "$ids" ] || docker stop $ids >/dev/null
}

stop_named() {
  local names=() c
  for c in "$@"; do container_exists "$c" && names+=("$c"); done
  [ "${#names[@]}" -eq 0 ] || docker stop "${names[@]}" >/dev/null
}

copy_volume() {
  local src="$1" dst="$2"
  volume_exists "$src" || die "source volume $src not found"
  docker volume create "$dst" >/dev/null
  if [ -n "$(docker run --rm -v "$dst:/to" "$HELPER_IMAGE" sh -c 'ls -A /to 2>/dev/null' || true)" ]; then
    die "target volume $dst is not empty; remove it manually if this is an intentional re-run"
  fi
  echo "    volume $src -> $dst"
  docker run --rm -v "$src:/from:ro" -v "$dst:/to" "$HELPER_IMAGE" sh -c 'cp -a /from/. /to/'
}

wait_http() {
  local url="$1" name="$2" i
  for i in $(seq 1 60); do
    if curl -sf "$url" 2>/dev/null | grep -q '"status":"ok"'; then
      echo "    $name healthy"
      return 0
    fi
    sleep 2
  done
  echo "    WARN: $name did not report healthy in 120s" >&2
  return 1
}

# ---------------------------------------------------------------------------
# 0. Preflight
# ---------------------------------------------------------------------------
command -v docker >/dev/null || die "docker not found"
[ -f "$INFRA_DIR/docker-compose.infra.yml" ] || die "$INFRA_DIR/docker-compose.infra.yml missing"
[ -f "$INFRA_DIR/infra-remote.sh" ] || die "$INFRA_DIR/infra-remote.sh missing"
[ -f "$PROD_DIR/.env" ] || die "$PROD_DIR/.env missing"
[ -f "$DEMO_DIR/.env" ] || die "$DEMO_DIR/.env missing"
[ -f "$PROD_DIR/docker-compose.prod.yml" ] || die "$PROD_DIR/docker-compose.prod.yml missing"
[ -f "$DEMO_DIR/docker-compose.demo-prod.yml" ] || die "$DEMO_DIR/docker-compose.demo-prod.yml missing"

if container_exists "$PG_CONTAINER"; then
  echo "Shared infra already exists ($PG_CONTAINER); nothing to migrate."
  echo "Use: bash $INFRA_DIR/infra-remote.sh check"
  exit 0
fi

if grep -qE '^  (postgres|redis|rustfs):' "$PROD_DIR/docker-compose.prod.yml" \
  || grep -qE '^  (postgres|redis|rustfs):' "$DEMO_DIR/docker-compose.demo-prod.yml"; then
  die "an app compose file still bundles postgres/redis/rustfs; copy the new compose files first"
fi

volume_exists hgoj_pgdata || die "prod volume hgoj_pgdata not found (already migrated?)"
volume_exists hgoj-demo_rustfs_data || die "demo volume hgoj-demo_rustfs_data not found (already migrated?)"

# All three base images are already used by the legacy stacks; verify before stopping anything so
# we never leave the host without a database because ghcr.io is unreachable from Shanghai.
for img in ghcr.io/joewt/hgoj-mirror/postgres:18-alpine \
           ghcr.io/joewt/hgoj-mirror/redis:7-alpine \
           ghcr.io/joewt/hgoj-mirror/rustfs:latest; do
  docker image inspect "$img" >/dev/null 2>&1 \
    || die "base image $img missing locally; pull it first (deploy-prod-remote.sh does this via ghcr.hgoj.ac)"
done

PROD_PG_USER="$(read_env_file "$PROD_DIR/.env" POSTGRES_USER hgoj)"
PROD_PG_DB="$(read_env_file "$PROD_DIR/.env" POSTGRES_DB hgoj)"
PROD_PG_PASS="$(read_env_file "$PROD_DIR/.env" POSTGRES_PASSWORD)"
DEMO_PG_USER="$(read_env_file "$DEMO_DIR/.env" POSTGRES_USER hgoj_demo)"
DEMO_PG_DB="$(read_env_file "$DEMO_DIR/.env" POSTGRES_DB hgoj_demo)"
DEMO_PG_PASS="$(read_env_file "$DEMO_DIR/.env" POSTGRES_PASSWORD)"
[ -n "$PROD_PG_PASS" ] || die "POSTGRES_PASSWORD missing in $PROD_DIR/.env"
[ -n "$DEMO_PG_PASS" ] || die "POSTGRES_PASSWORD missing in $DEMO_DIR/.env"

# ---------------------------------------------------------------------------
# 1. Freeze writers, snapshot databases, stop legacy stacks
# ---------------------------------------------------------------------------
mkdir -p "$BACKUP_DIR"
cp -a "$PROD_DIR/.env" "$BACKUP_DIR/prod.env.before"
cp -a "$DEMO_DIR/.env" "$BACKUP_DIR/demo.env.before"

log "Stopping API/judge writers (prod + demo)"
stop_named hgoj-api-1 hgoj-judge-1 hgoj-demo-api-1 hgoj-demo-judge-1

log "Snapshotting databases into $BACKUP_DIR"
if container_exists hgoj-postgres-1; then
  docker start hgoj-postgres-1 >/dev/null 2>&1 || true
  docker exec hgoj-postgres-1 pg_dumpall -U "$PROD_PG_USER" | gzip > "$BACKUP_DIR/prod-pg-all.sql.gz"
  echo "    prod cluster -> prod-pg-all.sql.gz"
fi
if container_exists hgoj-demo-postgres-1; then
  docker start hgoj-demo-postgres-1 >/dev/null 2>&1 || true
  docker exec hgoj-demo-postgres-1 pg_dump -U "$DEMO_PG_USER" "$DEMO_PG_DB" | gzip > "$BACKUP_DIR/demo-db.sql.gz"
  echo "    demo db -> demo-db.sql.gz"
fi
# Flush the prod Redis AOF so the copied volume contains every acknowledged write.
if container_exists hgoj-redis-1; then
  docker exec hgoj-redis-1 redis-cli SAVE >/dev/null 2>&1 || true
fi

log "Stopping legacy prod/demo stacks (volumes are preserved)"
stop_containers hgoj
stop_containers hgoj-demo

# ---------------------------------------------------------------------------
# 2. Shared infra .env (derived from the legacy envs so credentials keep working)
# ---------------------------------------------------------------------------
INFRA_ENV="$INFRA_DIR/.env"
if [ ! -f "$INFRA_ENV" ]; then
  log "Generating $INFRA_ENV from the legacy prod/demo .env files"
  DEMO_AK="$(read_env_file "$DEMO_DIR/.env" RUSTFS_ACCESS_KEY)"
  DEMO_SK="$(read_env_file "$DEMO_DIR/.env" RUSTFS_SECRET_KEY)"
  [ -n "$DEMO_AK" ] || DEMO_AK="hgojroot$(rand_hex 4)"
  [ -n "$DEMO_SK" ] || DEMO_SK="$(rand_hex 24)"
  cat > "$INFRA_ENV" <<EOF
# Generated by infra-migrate.sh on $STAMP
POSTGRES_SUPERUSER=$PROD_PG_USER
POSTGRES_SUPERUSER_PASSWORD=$PROD_PG_PASS
POSTGRES_SUPERUSER_DB=$PROD_PG_DB
RUSTFS_ACCESS_KEY=$DEMO_AK
RUSTFS_SECRET_KEY=$DEMO_SK
S3_REGION=$(read_env_file "$DEMO_DIR/.env" S3_REGION us-east-1)
RUSTFS_BIND=127.0.0.1:19000
RUSTFS_CONSOLE_ENABLE=true
EOF
  chmod 600 "$INFRA_ENV"
else
  INFRA_PG_PASS="$(read_env_file "$INFRA_ENV" POSTGRES_SUPERUSER_PASSWORD)"
  if [ "$INFRA_PG_PASS" != "$PROD_PG_PASS" ]; then
    die "$INFRA_ENV POSTGRES_SUPERUSER_PASSWORD must equal $PROD_DIR POSTGRES_PASSWORD (cluster was migrated as-is)"
  fi
  INFRA_AK="$(read_env_file "$INFRA_ENV" RUSTFS_ACCESS_KEY)"
  INFRA_SK="$(read_env_file "$INFRA_ENV" RUSTFS_SECRET_KEY)"
  [ -n "$INFRA_AK" ] && [ -n "$INFRA_SK" ] || die "$INFRA_ENV is missing RUSTFS_ACCESS_KEY/RUSTFS_SECRET_KEY"
fi
INFRA_AK="$(read_env_file "$INFRA_ENV" RUSTFS_ACCESS_KEY)"
INFRA_SK="$(read_env_file "$INFRA_ENV" RUSTFS_SECRET_KEY)"
INFRA_REGION="$(read_env_file "$INFRA_ENV" S3_REGION us-east-1)"

# ---------------------------------------------------------------------------
# 3. Copy legacy volumes into the shared stack
# ---------------------------------------------------------------------------
log "Copying legacy volumes (old volumes stay intact)"
copy_volume hgoj_pgdata "hgoj-infra_pgdata"
if volume_exists hgoj_redisdata; then
  copy_volume hgoj_redisdata "hgoj-infra_redisdata"
else
  echo "    (no prod redis volume; starting with an empty Redis)"
fi
copy_volume hgoj-demo_rustfs_data "hgoj-infra_rustfs_data"

# ---------------------------------------------------------------------------
# 4. Start shared infra
# ---------------------------------------------------------------------------
log "Starting shared infrastructure"
bash "$INFRA_DIR/infra-remote.sh" up

# ---------------------------------------------------------------------------
# 5. Demo tenant: role/database + restore
# ---------------------------------------------------------------------------
log "Ensuring demo role/database in the shared cluster and restoring its dump"
printf '%s' "$DEMO_PG_PASS" | bash "$INFRA_DIR/infra-remote.sh" ensure-db "$DEMO_PG_USER" "$DEMO_PG_DB"
if [ -f "$BACKUP_DIR/demo-db.sql.gz" ]; then
  # Extensions are cluster-level code: create them *as the tenant* (citext/pg_trgm are trusted
  # extensions), otherwise the dump's COMMENT ON EXTENSION fails under SET ROLE.
  while IFS= read -r ext; do
    [ -n "$ext" ] || continue
    docker exec -i "$PG_CONTAINER" psql -v ON_ERROR_STOP=1 -U "$PROD_PG_USER" -d "$DEMO_PG_DB" \
      -c "SET ROLE $DEMO_PG_USER; CREATE EXTENSION IF NOT EXISTS \"$ext\" WITH SCHEMA public" >/dev/null
  done < <(gunzip -c "$BACKUP_DIR/demo-db.sql.gz" \
            | sed -n 's/^CREATE EXTENSION IF NOT EXISTS "\{0,1\}\([^" ]*\)"\{0,1\}.*/\1/p' | sort -u)
  { printf 'SET ROLE %s;\n' "$DEMO_PG_USER"; gunzip -c "$BACKUP_DIR/demo-db.sql.gz"; } \
    | docker exec -i "$PG_CONTAINER" psql -v ON_ERROR_STOP=1 -U "$PROD_PG_USER" -d "$DEMO_PG_DB" >/dev/null
  echo "    demo database restored (objects owned by $DEMO_PG_USER)"
fi
# Both buckets must exist in the one shared RustFS instance.
bash "$INFRA_DIR/infra-remote.sh" ensure-bucket "$(read_env_file "$PROD_DIR/.env" S3_BUCKET hgoj-prod-assets)"
bash "$INFRA_DIR/infra-remote.sh" ensure-bucket "$(read_env_file "$DEMO_DIR/.env" S3_BUCKET hgoj-demo-assets)"

# ---------------------------------------------------------------------------
# 6. App env: point both stacks at the shared services
# ---------------------------------------------------------------------------
log "Updating $PROD_DIR/.env"
set_env_file "$PROD_DIR/.env" S3_PROVIDER generic
set_env_file "$PROD_DIR/.env" S3_ENDPOINT "http://infra-rustfs:9000"
set_env_file "$PROD_DIR/.env" S3_BUCKET "$(read_env_file "$PROD_DIR/.env" S3_BUCKET hgoj-prod-assets)"
set_env_file "$PROD_DIR/.env" S3_REGION "$INFRA_REGION"
set_env_file "$PROD_DIR/.env" S3_PREFIX assets
set_env_file "$PROD_DIR/.env" S3_ADDRESSING_STYLE path
set_env_file "$PROD_DIR/.env" S3_DISABLE_BULK_DELETE true
set_env_file "$PROD_DIR/.env" S3_ACCESS_KEY_ID "$INFRA_AK"
set_env_file "$PROD_DIR/.env" S3_SECRET_ACCESS_KEY "$INFRA_SK"
set_env_file "$PROD_DIR/.env" REDIS_URL "redis://infra-redis:6379/0"
if [ -z "$(read_env_file "$PROD_DIR/.env" STORAGE_ENCRYPTION_KEY)" ]; then
  sed -i '/^STORAGE_ENCRYPTION_KEY=/d' "$PROD_DIR/.env"
  printf 'STORAGE_ENCRYPTION_KEY=%s\n' "$(rand_hex 32)" >> "$PROD_DIR/.env"
fi
if [ "${KEEP_LOCAL_STORAGE:-0}" != "1" ]; then
  set_env_file "$PROD_DIR/.env" STORAGE_BACKEND s3
  echo "    production writes now default to RustFS (existing local assets stay readable;"
  echo "    run Admin -> 存储 -> 迁移 to move them, or set KEEP_LOCAL_STORAGE=1 to skip)"
fi
chmod 600 "$PROD_DIR/.env"

log "Updating $DEMO_DIR/.env"
set_env_file "$DEMO_DIR/.env" STORAGE_BACKEND s3
set_env_file "$DEMO_DIR/.env" S3_PROVIDER generic
set_env_file "$DEMO_DIR/.env" S3_ENDPOINT "http://infra-rustfs:9000"
set_env_file "$DEMO_DIR/.env" S3_BUCKET "$(read_env_file "$DEMO_DIR/.env" S3_BUCKET hgoj-demo-assets)"
set_env_file "$DEMO_DIR/.env" S3_REGION "$INFRA_REGION"
set_env_file "$DEMO_DIR/.env" S3_ACCESS_KEY_ID "$INFRA_AK"
set_env_file "$DEMO_DIR/.env" S3_SECRET_ACCESS_KEY "$INFRA_SK"
set_env_file "$DEMO_DIR/.env" RUSTFS_ACCESS_KEY "$INFRA_AK"
set_env_file "$DEMO_DIR/.env" RUSTFS_SECRET_KEY "$INFRA_SK"
set_env_file "$DEMO_DIR/.env" REDIS_URL "redis://infra-redis:6379/1"
sed -i '/^RUSTFS_BIND=/d' "$DEMO_DIR/.env"
chmod 600 "$DEMO_DIR/.env"

# ---------------------------------------------------------------------------
# 7. Bring the app stacks back up
# ---------------------------------------------------------------------------
if [ "${SKIP_START:-0}" = "1" ]; then
  log "SKIP_START=1: app stacks left stopped"
  exit 0
fi

log "Starting production stack"
(cd "$PROD_DIR" && docker compose -p hgoj -f docker-compose.prod.yml --env-file .env up -d --remove-orphans)
log "Starting demo stack"
(cd "$DEMO_DIR" && docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env up -d --remove-orphans)

log "Waiting for health"
PROD_PORT="$(read_env_file "$PROD_DIR/.env" API_PORT 8080)"
DEMO_PORT="$(read_env_file "$DEMO_DIR/.env" API_BIND 127.0.0.1:8081)"
DEMO_PORT="${DEMO_PORT##*:}"
wait_http "http://127.0.0.1:${PROD_PORT}/api/v1/health" "production API" || true
wait_http "http://127.0.0.1:${DEMO_PORT}/api/v1/health" "demo API" || true

cat <<EOF

Migration finished. Backups and pre-migration env copies: $BACKUP_DIR
  - prod:  docker compose -p hgoj      -f docker-compose.prod.yml      --env-file .env ps
  - demo:  docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env ps
  - infra: cd $INFRA_DIR && bash infra-remote.sh check
Old volumes (keep for rollback): hgoj_pgdata, hgoj_redisdata, hgoj-demo_pgdata, hgoj-demo_rustfs_data
EOF
