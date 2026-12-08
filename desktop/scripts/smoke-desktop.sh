#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${HGOJ_UPSTREAM:-http://127.0.0.1:18080}"
BASE_URL="${BASE_URL%/}"

echo "==> [1/4] Checking health endpoint: $BASE_URL/api/v1/health"
health_json="$(curl -fsS --max-time 5 "$BASE_URL/api/v1/health")"
echo "  $health_json"
echo "$health_json" | grep -q '"status":"ok"'

echo "==> [2/4] Checking OpenAPI site version: $BASE_URL/api/openapi.json"
site_ver="$(curl -fsS --max-time 5 "$BASE_URL/api/openapi.json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["info"]["version"])')"
echo "  site version: $site_ver"

echo "==> [3/4] Smoke-testing device authorization start + pending poll"
start_json="$(curl -fsS --max-time 5 -X POST "$BASE_URL/api/v1/auth/device/start" \
  -H 'Content-Type: application/json' \
  -d '{"client_name":"HGOJ Desktop Smoke"}')"
device_code="$(printf '%s' "$start_json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["device_code"])')"
user_code="$(printf '%s' "$start_json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["user_code"])')"
echo "  issued user_code=$user_code"

poll_code="$(curl -sS --max-time 5 -o /tmp/hgoj_device_poll.json -w '%{http_code}' \
  -X POST "$BASE_URL/api/v1/auth/device/token" \
  -H 'Content-Type: application/json' \
  -d "{\"device_code\":\"$device_code\"}")"
if [ "$poll_code" != "202" ]; then
  echo "ERROR: expected HTTP 202 for pending device poll, got $poll_code" >&2
  cat /tmp/hgoj_device_poll.json >&2
  exit 1
fi
echo "  pending poll returned HTTP 202 as expected"

echo "==> [4/4] Running hgoj-client smoke example (if credentials/demo server available)"
if [ "${SKIP_CLIENT_SMOKE:-0}" != "1" ]; then
  ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
  CARGO_HOME="${CARGO_HOME:-$ROOT_DIR/desktop/.cargo-home}" \
    HGOJ_BASE="$BASE_URL" \
    cargo run --manifest-path "$ROOT_DIR/desktop/Cargo.toml" -p hgoj-client --example smoke
fi

echo "==> Desktop smoke checks completed."
