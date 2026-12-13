#!/usr/bin/env bash
# Shared infrastructure helper for /opt/hgoj-infra (PostgreSQL + Redis + RustFS used by prod & demo).
#
# Usage (on joe-dev-tx-shanghai):
#   bash /opt/hgoj-infra/infra-remote.sh up                         # create network, start & wait healthy
#   bash /opt/hgoj-infra/infra-remote.sh check                      # exit non-zero unless all 3 are healthy
#   bash /opt/hgoj-infra/infra-remote.sh ensure-db <role> <db>      # password read from stdin; idempotent
#   bash /opt/hgoj-infra/infra-remote.sh ensure-bucket <bucket>     # idempotent S3 bucket creation
#   bash /opt/hgoj-infra/infra-remote.sh backup [label]             # pg_dumpall + Redis RDB into ./backup
set -euo pipefail

INFRA_DIR="${INFRA_DIR:-/opt/hgoj-infra}"
PROJECT=hgoj-infra
COMPOSE_FILE=docker-compose.infra.yml
PG_CONTAINER=hgoj-infra-postgres-1
REDIS_CONTAINER=hgoj-infra-redis-1
RUSTFS_CONTAINER=hgoj-infra-rustfs-1

cd "$INFRA_DIR"
if [ ! -f .env ]; then
  echo "ERROR: ${INFRA_DIR}/.env not found (see deploy/.env.infra.example)." >&2
  exit 1
fi

read_env_var() {
  local key="$1" default_val="${2:-}" val
  val="$(grep -E "^${key}=" .env | tail -n 1 | cut -d= -f2- | tr -d '\r' || true)"
  val="${val%\"}"; val="${val#\"}"; val="${val%\'}"; val="${val#\'}"
  printf '%s' "${val:-$default_val}"
}

PG_SUPERUSER="$(read_env_var POSTGRES_SUPERUSER hgoj)"
PG_SUPERUSER_DB="$(read_env_var POSTGRES_SUPERUSER_DB hgoj)"

compose() { docker compose -p "$PROJECT" -f "$COMPOSE_FILE" --env-file .env "$@"; }

health_of() {
  docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$1" 2>/dev/null || echo missing
}

wait_healthy() {
  local c
  for c in "$PG_CONTAINER" "$REDIS_CONTAINER" "$RUSTFS_CONTAINER"; do
    for i in $(seq 1 60); do
      [ "$(health_of "$c")" = "healthy" ] && { echo "    $c healthy"; break; }
      if [ "$i" -eq 60 ]; then
        echo "ERROR: $c not healthy (status=$(health_of "$c"))" >&2
        docker logs --tail 40 "$c" >&2 || true
        return 1
      fi
      sleep 2
    done
  done
}

psql_super() { docker exec -i "$PG_CONTAINER" psql -v ON_ERROR_STOP=1 -U "$PG_SUPERUSER" -d "$PG_SUPERUSER_DB" "$@"; }

cmd_up() {
  echo "==> Starting shared infra (${PROJECT})..."
  compose up -d --remove-orphans
  wait_healthy
}

cmd_check() {
  local c bad=0
  for c in "$PG_CONTAINER" "$REDIS_CONTAINER" "$RUSTFS_CONTAINER"; do
    local s; s="$(health_of "$c")"
    echo "    $c: $s"
    [ "$s" = "healthy" ] || bad=1
  done
  docker network inspect hgoj-infra >/dev/null 2>&1 || { echo "    network hgoj-infra: missing"; bad=1; }
  return "$bad"
}

cmd_ensure_db() {
  local role="${1:?role required}" db="${2:?db required}" password
  read -r password || true
  [ -n "$password" ] || { echo "ERROR: password must be provided on stdin" >&2; exit 1; }
  [[ "$role" =~ ^[a-z_][a-z0-9_]*$ && "$db" =~ ^[a-z_][a-z0-9_]*$ ]] || { echo "ERROR: invalid role/db name" >&2; exit 1; }
  local conn_limit="${DB_CONNECTION_LIMIT:-25}"
  echo "==> Ensuring PostgreSQL role '${role}' and database '${db}' (connection limit ${conn_limit})..."
  psql_super -v role="$role" -v pw="$password" -v lim="$conn_limit" <<'SQL'
SELECT format('CREATE ROLE %I LOGIN', :'role')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = :'role') \gexec
SELECT format('ALTER ROLE %I WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE CONNECTION LIMIT %s PASSWORD %L',
              :'role', :'lim', :'pw') \gexec
SQL
  psql_super -v role="$role" -v db="$db" <<'SQL'
SELECT format('CREATE DATABASE %I OWNER %I', :'db', :'role')
WHERE NOT EXISTS (SELECT 1 FROM pg_database WHERE datname = :'db') \gexec
SELECT format('REVOKE ALL ON DATABASE %I FROM PUBLIC', :'db') \gexec
SELECT format('GRANT ALL ON DATABASE %I TO %I', :'db', :'role') \gexec
SQL
  # Tenants must not be able to connect to each other's databases.
  psql_super -v sdb="$PG_SUPERUSER_DB" <<'SQL'
SELECT format('REVOKE CONNECT ON DATABASE %I FROM PUBLIC', :'sdb') \gexec
SQL
  docker exec -i "$PG_CONTAINER" psql -v ON_ERROR_STOP=1 -U "$PG_SUPERUSER" -d "$db" -v role="$role" <<'SQL'
SELECT format('ALTER SCHEMA public OWNER TO %I', :'role') \gexec
SQL
}

cmd_ensure_bucket() {
  local bucket="${1:?bucket required}"
  RUSTFS_HOST="$(read_env_var RUSTFS_BIND 127.0.0.1:19000)" \
  S3_REGION="$(read_env_var S3_REGION us-east-1)" \
  AK="$(read_env_var RUSTFS_ACCESS_KEY)" SK="$(read_env_var RUSTFS_SECRET_KEY)" BUCKET="$bucket" \
  python3 - <<'PY'
import datetime, hashlib, hmac, os, sys, urllib.error, urllib.request

host, region, bucket = os.environ["RUSTFS_HOST"], os.environ["S3_REGION"], os.environ["BUCKET"]
ak, sk = os.environ["AK"], os.environ["SK"]
if not ak or not sk:
    sys.exit("ERROR: RUSTFS_ACCESS_KEY / RUSTFS_SECRET_KEY missing in infra .env")

def sign(key, msg):
    return hmac.new(key, msg.encode(), hashlib.sha256).digest()

now = datetime.datetime.now(datetime.timezone.utc)
amz_date, date_stamp = now.strftime("%Y%m%dT%H%M%SZ"), now.strftime("%Y%m%d")
payload_hash = hashlib.sha256(b"").hexdigest()
uri = f"/{bucket}"
headers = f"host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
signed = "host;x-amz-content-sha256;x-amz-date"
creq = f"PUT\n{uri}\n\n{headers}\n{signed}\n{payload_hash}"
scope = f"{date_stamp}/{region}/s3/aws4_request"
sts = f"AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n" + hashlib.sha256(creq.encode()).hexdigest()
k = sign(sign(sign(sign(("AWS4" + sk).encode(), date_stamp), region), "s3"), "aws4_request")
sig = hmac.new(k, sts.encode(), hashlib.sha256).hexdigest()
req = urllib.request.Request(f"http://{host}{uri}", method="PUT", headers={
    "Host": host, "x-amz-date": amz_date, "x-amz-content-sha256": payload_hash,
    "Authorization": f"AWS4-HMAC-SHA256 Credential={ak}/{scope}, SignedHeaders={signed}, Signature={sig}",
})
try:
    with urllib.request.urlopen(req, timeout=15) as resp:
        print(f"    RustFS bucket '{bucket}' created (status={resp.status})")
except urllib.error.HTTPError as err:
    body = err.read().decode("utf-8", errors="replace")
    if err.code == 409 or "BucketAlreadyOwnedByYou" in body or "BucketAlreadyExists" in body:
        print(f"    RustFS bucket '{bucket}' already exists")
    else:
        sys.exit(f"ERROR: failed to create RustFS bucket '{bucket}': {err.code} {body}")
PY
}

cmd_backup() {
  local label="${1:-manual}" ts
  ts="$(date +%Y%m%d-%H%M%S)"
  mkdir -p backup
  echo "==> pg_dumpall -> backup/pg-all-${label}-${ts}.sql.gz"
  docker exec "$PG_CONTAINER" pg_dumpall -U "$PG_SUPERUSER" | gzip > "backup/pg-all-${label}-${ts}.sql.gz"
  echo "==> Redis SAVE -> backup/redis-${label}-${ts}.rdb"
  docker exec "$REDIS_CONTAINER" redis-cli SAVE >/dev/null
  docker cp "${REDIS_CONTAINER}:/data/dump.rdb" "backup/redis-${label}-${ts}.rdb"
  ls -1t backup/pg-all-*.sql.gz 2>/dev/null | tail -n +15 | xargs -r rm -f
  ls -1t backup/redis-*.rdb 2>/dev/null | tail -n +15 | xargs -r rm -f
}

case "${1:-}" in
  up) cmd_up ;;
  check) cmd_check ;;
  ensure-db) shift; cmd_ensure_db "$@" ;;
  ensure-bucket) shift; cmd_ensure_bucket "$@" ;;
  backup) shift; cmd_backup "$@" ;;
  *) sed -n '2,10p' "$0"; exit 2 ;;
esac
