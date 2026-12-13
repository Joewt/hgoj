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
if ! grep -q '^RUSTFS_ACCESS_KEY=.\+' .env; then
  sed -i '/^RUSTFS_ACCESS_KEY=/d' .env
  printf 'RUSTFS_ACCESS_KEY=hgojdemo%s\n' "$(rand_hex 6)" >> .env
fi
if ! grep -q '^RUSTFS_SECRET_KEY=.\+' .env; then
  sed -i '/^RUSTFS_SECRET_KEY=/d' .env
  printf 'RUSTFS_SECRET_KEY=%s\n' "$(rand_hex 24)" >> .env
fi

ensure_env STORAGE_BACKEND "s3"
ensure_env S3_PROVIDER "generic"
ensure_env S3_ENDPOINT "http://rustfs:9000"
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

# Create RustFS service/volume with Compose labels first, then ensure UID/GID 10001:10001 owns /data.
docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env create rustfs
docker run --rm --user root -v hgoj-demo_rustfs_data:/data \
  "ghcr.io/$GHCR_OWNER/hgoj-mirror/redis:7-alpine" \
  sh -c 'chown -R 10001:10001 /data'

echo "==> Starting RustFS S3 service and ensuring bucket exists..."
docker compose -p hgoj-demo -f docker-compose.demo-prod.yml --env-file .env up -d rustfs

RUSTFS_BIND_ADDR="$(grep '^RUSTFS_BIND=' .env | tail -n1 | cut -d= -f2- || true)"
RUSTFS_BIND_ADDR="${RUSTFS_BIND_ADDR:-127.0.0.1:19000}"
for i in $(seq 1 30); do
  if curl -sf "http://${RUSTFS_BIND_ADDR}/health" >/dev/null 2>&1 || curl -sS -o /dev/null "http://${RUSTFS_BIND_ADDR}/" 2>/dev/null; then
    echo "    RustFS is reachable at http://${RUSTFS_BIND_ADDR}"
    break
  fi
  if [ "$i" -eq 30 ]; then
    echo "ERROR: RustFS failed to start." >&2
    docker logs --tail 60 hgoj-demo-rustfs-1 || true
    exit 1
  fi
  sleep 2
done

RUSTFS_HOST="$RUSTFS_BIND_ADDR" python3 - <<'PY'
import datetime, hashlib, hmac, os, sys, urllib.error, urllib.request

def load_dotenv(path):
    data = {}
    with open(path, "r", encoding="utf-8") as fh:
        for raw in fh:
            line = raw.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, val = line.split("=", 1)
            key = key.strip()
            if key.startswith("export "):
                key = key[7:].strip()
            val = val.strip()
            if len(val) >= 2 and val[0] == val[-1] and val[0] in ("'", '"'):
                val = val[1:-1]
            data[key] = val
    return data

env = load_dotenv("/opt/hgoj-demo/.env")
host = os.environ["RUSTFS_HOST"]
bucket = (env.get("S3_BUCKET") or "hgoj-demo-assets").strip()
region = (env.get("S3_REGION") or "us-east-1").strip() or "us-east-1"
access_key = (env.get("S3_ACCESS_KEY_ID") or env.get("RUSTFS_ACCESS_KEY") or "").strip()
secret_key = (env.get("S3_SECRET_ACCESS_KEY") or env.get("RUSTFS_SECRET_KEY") or "").strip()
if not access_key or not secret_key:
    print("ERROR: missing RustFS S3 credentials in /opt/hgoj-demo/.env", file=sys.stderr)
    sys.exit(1)

def sign(key, msg):
    return hmac.new(key, msg.encode("utf-8"), hashlib.sha256).digest()

def signing_key(secret, date_stamp, region_name, service_name):
    k_date = sign(("AWS4" + secret).encode("utf-8"), date_stamp)
    k_region = sign(k_date, region_name)
    k_service = sign(k_region, service_name)
    return sign(k_service, "aws4_request")

now = datetime.datetime.now(datetime.timezone.utc)
amz_date = now.strftime("%Y%m%dT%H%M%SZ")
date_stamp = now.strftime("%Y%m%d")
payload_hash = hashlib.sha256(b"").hexdigest()
canonical_uri = f"/{bucket}"
canonical_headers = f"host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
signed_headers = "host;x-amz-content-sha256;x-amz-date"
canonical_request = f"PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
credential_scope = f"{date_stamp}/{region}/s3/aws4_request"
string_to_sign = (
    f"AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n"
    + hashlib.sha256(canonical_request.encode("utf-8")).hexdigest()
)
signature = hmac.new(
    signing_key(secret_key, date_stamp, region, "s3"),
    string_to_sign.encode("utf-8"),
    hashlib.sha256,
).hexdigest()
auth_header = (
    f"AWS4-HMAC-SHA256 Credential={access_key}/{credential_scope}, "
    f"SignedHeaders={signed_headers}, Signature={signature}"
)

req = urllib.request.Request(
    f"http://{host}{canonical_uri}",
    method="PUT",
    headers={
        "Host": host,
        "x-amz-date": amz_date,
        "x-amz-content-sha256": payload_hash,
        "Authorization": auth_header,
    },
)
try:
    with urllib.request.urlopen(req, timeout=15) as resp:
        print(f"    RustFS bucket '{bucket}' created (status={resp.status})")
except urllib.error.HTTPError as err:
    body = err.read().decode("utf-8", errors="replace")
    if err.code == 409 or "BucketAlreadyOwnedByYou" in body or "BucketAlreadyExists" in body:
        print(f"    RustFS bucket '{bucket}' already exists")
    else:
        print(f"ERROR: failed to create RustFS bucket '{bucket}': {err.code} {body}", file=sys.stderr)
        sys.exit(1)
PY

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

    docker exec -i hgoj-demo-postgres-1 psql -U hgoj_demo -d hgoj_demo <<'SQL'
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

    docker exec -i hgoj-demo-postgres-1 psql -U hgoj_demo -d hgoj_demo <<'SQL'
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
