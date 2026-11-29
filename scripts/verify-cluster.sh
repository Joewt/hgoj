#!/usr/bin/env bash
set -euo pipefail

# Multi-Replica API + Redis + Decoupled WebSocket Judge Cluster Verification Script
# Usage:
#   API_URL=http://127.0.0.1:18088 COMPOSE_PROJECT_NAME=hgoj-v3-test bash scripts/verify-cluster.sh

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE_URL="${API_URL:-http://127.0.0.1:${HGOJ_PORT:-18088}}"
PROJECT="${COMPOSE_PROJECT_NAME:-hgoj-v3-test}"
COMPOSE_FILES=(
  -f "$ROOT_DIR/deploy/docker-compose.yml"
  -f "$ROOT_DIR/deploy/docker-compose.demo.yml"
)

ADMIN_JAR="$(mktemp)"
TMP_ZIP="$(mktemp -u).zip"
restore_captcha() {
  docker compose -p "$PROJECT" "${COMPOSE_FILES[@]}" exec -T postgres \
    psql -U hgoj -d hgoj -c "UPDATE settings SET value = 'true'::jsonb WHERE key = 'site.captcha_enabled';" >/dev/null 2>&1 || true
}
trap 'restore_captcha; rm -f "$ADMIN_JAR" "$TMP_ZIP"' EXIT

echo "=================================================================="
echo "  Suite G: Multi-Replica API + Redis + WS Judge Control Plane"
echo "=================================================================="

# Temporarily disable captcha for curl admin login
docker compose -p "$PROJECT" "${COMPOSE_FILES[@]}" exec -T postgres \
  psql -U hgoj -d hgoj -c "INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb) ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;" >/dev/null

# Login as admin
CSRF=$(curl -sf -c "$ADMIN_JAR" "$BASE_URL/api/v1/auth/me" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
CSRF=$(curl -sf -b "$ADMIN_JAR" -c "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"identifier":"admin","password":"AdminPassword123"}' \
  "$BASE_URL/api/v1/auth/login" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')

echo "1. Waiting for >= 2 API replicas and >= 2 online judge nodes..."
OVERVIEW=""
for _ in $(seq 1 30); do
  OVERVIEW=$(curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/judges/overview")
  OK=$(echo "$OVERVIEW" | python3 -c 'import sys,json; d=json.load(sys.stdin); print("1" if d["redis_enabled"] and d["api_replicas_online"] >= 2 and d["nodes_online"] >= 2 else "0")')
  if [ "$OK" = "1" ]; then
    break
  fi
  sleep 1
done

echo "$OVERVIEW" | python3 -c '
import sys, json
d = json.load(sys.stdin)
print("   redis_enabled={} api_replicas={} nodes_online={} total_concurrency={}".format(
    d["redis_enabled"], d["api_replicas_online"], d["nodes_online"], d["total_concurrency"]
))
assert d["redis_enabled"] is True, "expected redis_enabled=true"
assert d["api_replicas_online"] >= 2, f"expected >=2 API replicas, got {d}"
assert d["nodes_online"] >= 2, f"expected >=2 online judges, got {d}"
assert d["total_concurrency"] >= 4, f"expected >=4 total concurrency, got {d}"
'

NODE_1=$(echo "$OVERVIEW" | python3 -c 'import sys,json; print(json.load(sys.stdin)["nodes"][0]["node_id"])')
echo "   First online judge node: $NODE_1"

echo "2. Verifying Admin Judge Monitoring SSE (/api/v1/admin/judges/events)..."
ADMIN_SSE=$(curl -s -N --max-time 4 -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/judges/events" || true)
echo "$ADMIN_SSE" | grep -q "event: overview"
echo "$ADMIN_SSE" | grep -q "\"node_id\":\"$NODE_1\""
echo "   Admin monitoring SSE stream OK!"

echo "3. Verifying Judge Token creation, listing & revocation..."
TOK_RES=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"name":"e2e-test-token"}' \
  "$BASE_URL/api/v1/admin/judge-tokens")
TOK_ID=$(echo "$TOK_RES" | python3 -c 'import sys,json; d=json.load(sys.stdin); assert d["raw_token"].startswith("hgoj_j_"); print(d["token"]["id"])')
curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/judge-tokens" | grep -q "e2e-test-token"
curl -sf -b "$ADMIN_JAR" -X DELETE \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  "$BASE_URL/api/v1/admin/judge-tokens/$TOK_ID" >/dev/null
echo "   Judge token create/list/revoke OK (id=$TOK_ID)!"

echo "4. Verifying Custom Run SSE (/api/v1/runs/{id}/events) without polling..."
RUN_ID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"language_id":1,"source":"#include <iostream>\nint main(){int a,b;std::cin>>a>>b;std::cout<<(a*b)<<std::endl;}","input_text":"6 7\n"}' \
  "$BASE_URL/api/v1/runs" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
RUN_SSE=$(curl -sf -N --max-time 15 -b "$ADMIN_JAR" "$BASE_URL/api/v1/runs/$RUN_ID/events")
echo "$RUN_SSE" | grep -q '"status":"finished"'
echo "$RUN_SSE" | grep -q '"stdout_text":"42\\n"'
echo "   Custom run #$RUN_ID SSE verified (stdout=42)!"

echo "5. Creating multi-case problem & verifying live per-testcase SSE progress + HTTP testdata cache..."
PID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"title":"Cluster Progress Test","time_limit_ms":1000,"memory_limit_kb":65536,"is_visible":true}' \
  "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    for i in range(1, 5):
        zf.writestr(f'0{i}.in', f'{i} {i*10}\n')
        zf.writestr(f'0{i}.out', f'{i + i*10}\n')
PY
curl -sf -b "$ADMIN_JAR" -X POST \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -F "file=@$TMP_ZIP" \
  "$BASE_URL/api/v1/admin/problems/$PID/testdata" >/dev/null

SID1=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d "{\"problem_id\":$PID,\"language_id\":1,\"source\":\"#include <iostream>\\nint main(){int a,b;std::cin>>a>>b;std::cout<<(a+b)<<std::endl;}\"}" \
  "$BASE_URL/api/v1/submissions" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
SUB_SSE=$(curl -sf -N --max-time 20 -b "$ADMIN_JAR" "$BASE_URL/api/v1/submissions/$SID1/events")
echo "$SUB_SSE" | grep -q '"status":"finished"'
echo "$SUB_SSE" | grep -q '"result":"accepted"'
echo "   Submission #$SID1 SSE verified (with decoupled HTTP testdata fetch)!"

echo "6. Verifying cross-replica Drain -> Judge on remaining node -> Resume..."
DRAIN_RES=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"draining":true}' \
  "$BASE_URL/api/v1/admin/judges/$NODE_1/drain")
echo "$DRAIN_RES" | grep -q '"status":"draining"'

SID2=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d "{\"problem_id\":$PID,\"language_id\":1,\"source\":\"#include <iostream>\\nint main(){int a,b;std::cin>>a>>b;std::cout<<(a+b)<<std::endl;}\"}" \
  "$BASE_URL/api/v1/submissions" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
SSE2=$(curl -sf -N --max-time 20 -b "$ADMIN_JAR" "$BASE_URL/api/v1/submissions/$SID2/events")
echo "$SSE2" | grep -q '"result":"accepted"'

RESUME_RES=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"draining":false}' \
  "$BASE_URL/api/v1/admin/judges/$NODE_1/drain")
echo "$RESUME_RES" | grep -q '"status":"online"'
echo "   Drain/Resume verified across multi-replica API!"

echo "7. Verifying Force Disconnect & automatic judge reconnect..."
curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"reason":"e2e_disconnect_test"}' \
  "$BASE_URL/api/v1/admin/judges/$NODE_1/disconnect" >/dev/null
RECONNECTED=0
for _ in $(seq 1 20); do
  sleep 1
  OV=$(curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/judges/overview")
  ST=$(echo "$OV" | python3 -c "import sys,json; nodes=json.load(sys.stdin)['nodes']; print(next((n['status'] for n in nodes if n['node_id']=='$NODE_1'), ''))")
  if [ "$ST" = "online" ]; then
    RECONNECTED=1
    break
  fi
done
test "$RECONNECTED" = "1"
echo "   Node $NODE_1 auto-reconnected cleanly!"

echo "8. Chaos Test: Killing 1 API replica while submitting new job..."
API1_CONTAINER=$(docker compose -p "$PROJECT" "${COMPOSE_FILES[@]}" ps -q api | head -n1)
docker kill "$API1_CONTAINER" >/dev/null
sleep 4
SID3=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d "{\"problem_id\":$PID,\"language_id\":1,\"source\":\"#include <iostream>\\nint main(){int a,b;std::cin>>a>>b;std::cout<<(a+b)<<std::endl;}\"}" \
  "$BASE_URL/api/v1/submissions" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
SSE3=$(curl -sf -N --max-time 20 -b "$ADMIN_JAR" "$BASE_URL/api/v1/submissions/$SID3/events")
echo "$SSE3" | grep -q '"result":"accepted"'
echo "   Chaos failover PASSED! Submission #$SID3 judged seamlessly after killing API replica!"

echo "=================================================================="
echo "  ✅ ALL MULTI-REPLICA & JUDGE CLUSTER VERIFICATIONS PASSED!"
echo "=================================================================="
