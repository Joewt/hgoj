#!/usr/bin/env bash
set -euo pipefail

# Full-scale live verification against a running Docker Compose stack (via Nginx front-door).
# Usage:
#   API_URL=http://127.0.0.1:18080 COMPOSE_PROJECT_NAME=hgoj-demo bash scripts/full-compose-test.sh

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE_URL="${API_URL:-http://127.0.0.1:${HGOJ_PORT:-8080}}"
export API_URL="$BASE_URL"
export COMPOSE_PROJECT_NAME="${COMPOSE_PROJECT_NAME:-hgoj-demo}"
COMPOSE_FILES=(
  -f "$ROOT_DIR/deploy/docker-compose.yml"
  -f "$ROOT_DIR/deploy/docker-compose.demo.yml"
)

RUN_TAG="$(date +%s)"
ADMIN_JAR="$(mktemp)"
USER_C_JAR="$(mktemp)"
USER_D_JAR="$(mktemp)"
USER_E_JAR="$(mktemp)"
TMP_ZIP="$(mktemp -u).zip"
TMP_SPJ="$(mktemp -u).cc"
TMP_TPJ="$(mktemp -u)_tpj.cc"

restore_captcha() {
  docker compose "${COMPOSE_FILES[@]}" exec -T postgres \
    psql -U hgoj -d hgoj -c "UPDATE settings SET value = 'true'::jsonb WHERE key = 'site.captcha_enabled';" >/dev/null 2>&1 || true
}
trap 'restore_captcha; rm -f "$ADMIN_JAR" "$USER_C_JAR" "$USER_D_JAR" "$USER_E_JAR" "$TMP_ZIP" "$TMP_SPJ" "$TMP_TPJ"' EXIT

echo "=================================================================="
echo "  Suite A: Nginx Front-Door, Vue 3 SPA Assets & OpenAPI Docs"
echo "=================================================================="
HTML=$(curl -sf -D - "$BASE_URL/")
echo "$HTML" | grep -qi "X-Content-Type-Options: nosniff"
echo "$HTML" | grep -q '<div id="app">'
ASSET_PATH=$(echo "$HTML" | grep -oE '/assets/[^"]+\.js' | head -n1)
test -n "$ASSET_PATH"
ASSET_CODE=$(curl -s -o /dev/null -w "%{http_code}" "$BASE_URL$ASSET_PATH")
echo "   SPA index.html OK, main JS bundle ($ASSET_PATH) -> HTTP $ASSET_CODE"
test "$ASSET_CODE" = "200"

curl -sf "$BASE_URL/api/openapi.json" | grep -q '"openapi":"3.1'
DOCS_CODE=$(curl -s -o /dev/null -w "%{http_code}" "$BASE_URL/api/docs")
echo "   OpenAPI JSON OK, Scalar /api/docs -> HTTP $DOCS_CODE"
test "$DOCS_CODE" = "200"

echo "   Verifying browser Origin check through Nginx (\$http_host preservation)..."
AN_CSRF=$(curl -sf -c "$ADMIN_JAR" "$BASE_URL/api/v1/auth/me" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
BAD_ORIGIN_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $AN_CSRF" \
  -H "Origin: https://evil.example.com" \
  -d '{"identifier":"admin","password":"AdminPassword123"}' \
  "$BASE_URL/api/v1/auth/login")
echo "   Cross-origin POST rejected with HTTP $BAD_ORIGIN_CODE (expected 403)"
test "$BAD_ORIGIN_CODE" = "403"

# Disable captcha temporarily for automated curl tests (restored automatically on EXIT)
docker compose "${COMPOSE_FILES[@]}" exec -T postgres \
  psql -U hgoj -d hgoj -c "INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb) ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;" >/dev/null

if [ "${SKIP_SUITE_B:-0}" != "1" ]; then
  echo ""
  echo "=================================================================="
  echo "  Suite B: Full 15-Step E2E Smoke (v1.0 + v1.1 + v1.2 via Nginx)"
  echo "=================================================================="
  API_URL="$BASE_URL" bash "$ROOT_DIR/scripts/e2e-smoke.sh"
fi

# Login as admin with explicit same-origin header (verifies Nginx $http_host matches Origin!)
CSRF=$(curl -sf -c "$ADMIN_JAR" "$BASE_URL/api/v1/auth/me" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
CSRF=$(curl -sf -b "$ADMIN_JAR" -c "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"identifier":"admin","password":"AdminPassword123"}' \
  "$BASE_URL/api/v1/auth/login" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')

# Enable C (language id=0) via Admin Languages API
curl -sf -b "$ADMIN_JAR" -X PATCH \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"enabled":true}' \
  "$BASE_URL/api/v1/admin/languages/0" | grep -q '"enabled":true'

register_tester() {
  local jar="$1"
  local uname="$2"
  local csrf
  csrf=$(curl -sf -c "$jar" "$BASE_URL/api/v1/auth/me" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
  curl -sf -b "$jar" -c "$jar" -X POST \
    -H "Content-Type: application/json" \
    -H "X-CSRF-Token: $csrf" \
    -H "Origin: $BASE_URL" \
    -d "{\"username\":\"$uname\",\"email\":\"$uname@hgoj.local\",\"nickname\":\"$uname\",\"password\":\"TesterPass123\"}" \
    "$BASE_URL/api/v1/auth/register" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])'
}

CSRF_C=$(register_tester "$USER_C_JAR" "testerc_${RUN_TAG}")
CSRF_D=$(register_tester "$USER_D_JAR" "testerd_${RUN_TAG}")
CSRF_E=$(register_tester "$USER_E_JAR" "testere_${RUN_TAG}")

# Create dedicated test problem for Suites C, D, F
PROB_ID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{
    "title": "Full Compose Suite A+B",
    "statement_md": "Sum a and b.",
    "sample_input": "1 2\n",
    "sample_output": "3\n",
    "time_limit_ms": 1000,
    "memory_limit_kb": 65536,
    "is_special_judge": false,
    "is_visible": true
  }' \
  "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')

python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('01.in', '1 2\n')
    zf.writestr('01.out', '3\n')
    zf.writestr('02.in', '100 250\n')
    zf.writestr('02.out', '350\n')
PY
curl -sf -b "$ADMIN_JAR" -X POST \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -F "file=@$TMP_ZIP" \
  "$BASE_URL/api/v1/admin/problems/$PROB_ID/testdata" >/dev/null

submit_case() {
  local jar="$1"
  local csrf="$2"
  local pid="$3"
  local lang_id="$4"
  local expected="$5"
  local label="$6"
  local src="$7"
  local payload resp sid
  payload=$(python3 -c 'import sys,json; print(json.dumps({"problem_id": int(sys.argv[1]), "language_id": int(sys.argv[2]), "source": sys.argv[3]}))' "$pid" "$lang_id" "$src")
  resp=$(curl -sS -w "\n%{http_code}" -b "$jar" -X POST \
    -H "Content-Type: application/json" \
    -H "X-CSRF-Token: $csrf" \
    -H "Origin: $BASE_URL" \
    -d "$payload" \
    "$BASE_URL/api/v1/submissions")
  local code body
  code=$(echo "$resp" | tail -n1)
  body=$(echo "$resp" | sed '$d')
  if [ "$code" != "201" ]; then
    echo "ERROR: [$label] submit failed HTTP $code: $body"
    return 1
  fi
  sid=$(echo "$body" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
  for _ in $(seq 1 120); do
    local detail st res
    detail=$(curl -sf -b "$jar" "$BASE_URL/api/v1/submissions/$sid")
    st=$(echo "$detail" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
    res=$(echo "$detail" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("result") or "")')
    if [ "$st" = "finished" ] || [ "$st" = "failed" ]; then
      echo "   [$label] Submission #$sid -> $res (expected $expected)"
      if [ "$res" != "$expected" ]; then
        echo "   DETAIL: $detail"
        return 1
      fi
      LAST_DETAIL="$detail"
      LAST_SID="$sid"
      return 0
    fi
    sleep 0.25
  done
  echo "ERROR: [$label] Submission #$sid timed out!"
  return 1
}

echo ""
echo "=================================================================="
echo "  Suite C: Multi-Language Real Judging (C / C++ / Java / Python / Go)"
echo "=================================================================="
submit_case "$USER_C_JAR" "$CSRF_C" "$PROB_ID" 0 "accepted" "C (gcc)" '#include <stdio.h>
int main(){ long long a,b; scanf("%lld %lld",&a,&b); printf("%lld\n",a+b); return 0; }'

submit_case "$USER_C_JAR" "$CSRF_C" "$PROB_ID" 1 "accepted" "C++17 (g++)" '#include <iostream>
int main(){ long long a,b; std::cin>>a>>b; std::cout<<(a+b)<<"\n"; }'

submit_case "$USER_C_JAR" "$CSRF_C" "$PROB_ID" 3 "accepted" "Java (OpenJDK)" 'import java.util.*;
public class Main {
  public static void main(String[] args) {
    Scanner sc = new Scanner(System.in);
    System.out.println(sc.nextLong() + sc.nextLong());
  }
}'

submit_case "$USER_C_JAR" "$CSRF_C" "$PROB_ID" 6 "accepted" "Python 3" 'a, b = map(int, input().split())
print(a + b)
'

submit_case "$USER_C_JAR" "$CSRF_C" "$PROB_ID" 17 "accepted" "Go" 'package main
import "fmt"
func main() {
  var a, b int64
  fmt.Scan(&a, &b)
  fmt.Println(a + b)
}
'

echo ""
echo "=================================================================="
echo "  Suite D: All Verdicts & Sandbox Hardening (Live Judge Container)"
echo "=================================================================="
PE_PID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"title":"PE Check","time_limit_ms":1000,"memory_limit_kb":65536,"is_visible":true}' \
  "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('01.in', '\n')
    zf.writestr('01.out', '1 2\n')
PY
curl -sf -b "$ADMIN_JAR" -X POST -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  -F "file=@$TMP_ZIP" "$BASE_URL/api/v1/admin/problems/$PE_PID/testdata" >/dev/null

submit_case "$USER_D_JAR" "$CSRF_D" "$PE_PID" 1 "presentation_error" "PE" '#include <iostream>
int main(){ std::cout<<"1   2\n"; }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "time_limit_exceeded" "TLE" 'int main(){ volatile unsigned long long x=0; while(1) x++; }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "memory_limit_exceeded" "MLE" '#include <vector>
#include <iostream>
int main(){ std::vector<char> v(120*1024*1024, 1); std::cout<<(int)v[0]<<"\n"; }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "output_limit_exceeded" "OLE" '#include <cstdio>
int main(){ for(int i=0;i<200000;i++) puts("0123456789"); }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "runtime_error" "RE (SIGSEGV)" 'int main(){ int *p=nullptr; *p=1; return 0; }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "runtime_error" "Security: fork() bomb blocked" '#include <unistd.h>
int main(){ while(1) fork(); }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "runtime_error" "Security: socket() blocked" '#include <sys/socket.h>
int main(){ int fd = socket(AF_INET, SOCK_STREAM, 0); return fd < 0 ? 1 : 0; }'

submit_case "$USER_D_JAR" "$CSRF_D" "$PROB_ID" 1 "compile_error" "Security: compile-time Landlock #include </etc/passwd>" '#include </etc/passwd>
int main(){ return 0; }'
echo "$LAST_DETAIL" | python3 -c 'import sys,json; out=(json.load(sys.stdin).get("compile_output") or ""); assert "root:x:0:0" not in out, f"LEAKED /etc/passwd: {out}"'
echo "   Confirmed compile output did NOT leak /etc/passwd!"

LL_PID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"title":"Landlock Runtime Check","time_limit_ms":1000,"memory_limit_kb":65536,"is_visible":true}' \
  "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('01.in', '\n')
    zf.writestr('01.out', 'BLOCKED\n')
PY
curl -sf -b "$ADMIN_JAR" -X POST -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  -F "file=@$TMP_ZIP" "$BASE_URL/api/v1/admin/problems/$LL_PID/testdata" >/dev/null
submit_case "$USER_D_JAR" "$CSRF_D" "$LL_PID" 1 "accepted" "Security: runtime Landlock blocks /etc/passwd" '#include <fstream>
#include <iostream>
int main(){ std::ifstream f("/etc/passwd"); std::cout<<(f.is_open()?"LEAKED\n":"BLOCKED\n"); }'

echo ""
echo "=================================================================="
echo "  Suite E: Special Judge (HUSTOJ spj.cc & Codeforces testlib tpj.cc)"
echo "=================================================================="
SPJ_PID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"title":"SPJ Tolerance Check","time_limit_ms":1000,"memory_limit_kb":65536,"is_special_judge":true,"is_visible":true}' \
  "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('01.in', '1\n')
    zf.writestr('01.out', '3.14159265\n')
PY
curl -sf -b "$ADMIN_JAR" -X POST -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  -F "file=@$TMP_ZIP" "$BASE_URL/api/v1/admin/problems/$SPJ_PID/testdata" >/dev/null

cat > "$TMP_SPJ" <<'CPP'
#include <cmath>
#include <fstream>
int main(int argc, char** argv) {
    if (argc < 4) return 1;
    std::ifstream fexp(argv[2]), fusr(argv[3]);
    double a = 0, b = 0;
    if (!(fexp >> a) || !(fusr >> b)) return 1;
    return std::fabs(a - b) <= 1e-4 ? 0 : 1;
}
CPP
SPJ_UP=$(curl -sf -b "$ADMIN_JAR" -X POST -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  -F "file=@$TMP_SPJ;filename=spj.cc" "$BASE_URL/api/v1/admin/problems/$SPJ_PID/spj")
echo "   HUSTOJ SPJ upload: $SPJ_UP"
echo "$SPJ_UP" | grep -q '"compiled":true'

submit_case "$USER_E_JAR" "$CSRF_E" "$SPJ_PID" 1 "accepted" "HUSTOJ SPJ AC" '#include <iostream>
int main(){ std::cout<<"3.14160\n"; }'
submit_case "$USER_E_JAR" "$CSRF_E" "$SPJ_PID" 1 "wrong_answer" "HUSTOJ SPJ WA" '#include <iostream>
int main(){ std::cout<<"3.20\n"; }'

TPJ_PID=$(curl -sf -b "$ADMIN_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -H "Origin: $BASE_URL" \
  -d '{"title":"Testlib TPJ Check","time_limit_ms":1000,"memory_limit_kb":65536,"is_special_judge":true,"is_visible":true}' \
  "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('01.in', '10\n')
    zf.writestr('01.out', '10\n')
PY
curl -sf -b "$ADMIN_JAR" -X POST -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  -F "file=@$TMP_ZIP" "$BASE_URL/api/v1/admin/problems/$TPJ_PID/testdata" >/dev/null

cat > "$TMP_TPJ" <<'CPP'
#include <cstdio>
#include <fstream>
int main(int argc, char** argv) {
    if (argc < 4) return 3;
    std::ifstream fu(argv[2]), fa(argv[3]);
    int u = 0, a = 0;
    if (!(fu >> u) || !(fa >> a)) return 1;
    if (u == a) return 0;
    if (u == a / 2) { std::fprintf(stderr, "points 0.6 partial\n"); return 7; }
    return 1;
}
CPP
TPJ_UP=$(curl -sf -b "$ADMIN_JAR" -X POST -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  -F "file=@$TMP_TPJ;filename=tpj.cc" "$BASE_URL/api/v1/admin/problems/$TPJ_PID/spj")
echo "   Testlib TPJ upload: $TPJ_UP"
echo "$TPJ_UP" | grep -q '"compiled":true'
submit_case "$USER_E_JAR" "$CSRF_E" "$TPJ_PID" 1 "accepted" "Testlib TPJ AC (exit 0)" '#include <iostream>
int main(){ std::cout<<"10\n"; }'
submit_case "$USER_E_JAR" "$CSRF_E" "$TPJ_PID" 1 "wrong_answer" "Testlib TPJ Partial (exit 7)" '#include <iostream>
int main(){ std::cout<<"5\n"; }'

echo ""
echo "=================================================================="
echo "  Suite F: Live SSE Streaming through Nginx (/events)"
echo "=================================================================="
SSE_SID=$(curl -sf -b "$USER_E_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF_E" \
  -H "Origin: $BASE_URL" \
  -d "{\"problem_id\":$PROB_ID,\"language_id\":1,\"source\":\"#include <iostream>\\nint main(){long long a,b;std::cin>>a>>b;std::cout<<(a+b)<<std::endl;}\"}" \
  "$BASE_URL/api/v1/submissions" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
SSE_OUT=$(curl -sf -N --max-time 15 -b "$USER_E_JAR" "$BASE_URL/api/v1/submissions/$SSE_SID/events")
echo "$SSE_OUT" | grep -q '"status":"finished"'
echo "$SSE_OUT" | grep -q '"result":"accepted"'
echo "   SSE streaming verified through Nginx for #$SSE_SID (non-buffered, finished + accepted)!"

echo ""
echo "=================================================================="
echo "  Suite G: Passkey (WebAuthn) Guardrails & Admin API"
echo "=================================================================="
PK_SETTINGS=$(curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/settings")
echo "$PK_SETTINGS" | grep -q '"passkey_configured"'
echo "$PK_SETTINGS" | grep -q '"passkey_active"'
PK_MY=$(curl -sf -b "$USER_E_JAR" "$BASE_URL/api/v1/auth/passkeys")
echo "$PK_MY" | grep -q '"max_count":10'

# Non-admin must be rejected from admin passkey endpoints
PK_FORBID=$(curl -s -o /dev/null -w '%{http_code}' -b "$USER_E_JAR" "$BASE_URL/api/v1/admin/users/1/passkeys")
[ "$PK_FORBID" = "403" ]

# Admin can inspect and clear passkeys for a user
PK_ADMIN_LIST=$(curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/users/1/passkeys")
echo "$PK_ADMIN_LIST" | grep -q '"items":'
PK_ADMIN_CLEAR=$(curl -sf -b "$ADMIN_JAR" -X DELETE \
  -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
  "$BASE_URL/api/v1/admin/users/1/passkeys")
echo "$PK_ADMIN_CLEAR" | grep -q '"deleted":'

if echo "$PK_SETTINGS" | grep -q '"passkey_configured":false'; then
  PK_UNCFG_CODE=$(curl -s -o /tmp/pk_uncfg.json -w '%{http_code}' -b "$ADMIN_JAR" -X PATCH \
    -H "Content-Type: application/json" -H "X-CSRF-Token: $CSRF" -H "Origin: $BASE_URL" \
    -d '{"passkey_enabled":true}' "$BASE_URL/api/v1/admin/settings")
  [ "$PK_UNCFG_CODE" = "400" ]
  grep -q 'passkey_not_configured' /tmp/pk_uncfg.json
  echo "   Passkey unconfigured guard verified (400 passkey_not_configured)!"
else
  # Unverified regular user must be blocked with 403 email_not_verified_for_passkey
  PK_UNVER_CODE=$(curl -s -o /tmp/pk_unver.json -w '%{http_code}' -b "$USER_E_JAR" -X POST \
    -H "Content-Type: application/json" -H "X-CSRF-Token: $CSRF_E" -H "Origin: $BASE_URL" \
    -d '{"password":"WrongPassword123","email_code":"000000"}' \
    "$BASE_URL/api/v1/auth/passkeys/bind-ticket")
  [ "$PK_UNVER_CODE" = "403" ]
  grep -q 'email_not_verified_for_passkey' /tmp/pk_unver.json
  PK_LOGIN_START=$(curl -sf -b "$USER_E_JAR" -X POST \
    -H "X-CSRF-Token: $CSRF_E" -H "Origin: $BASE_URL" \
    "$BASE_URL/api/v1/auth/passkeys/login/start")
  echo "$PK_LOGIN_START" | grep -q '"challenge_id"'
  echo "   Passkey active guards (unverified 403 + discoverable login start) verified!"
fi

echo ""
echo "=================================================================="
echo "  Suite H: Admin Operations Overview & User 360 API (v3.13.0)"
echo "=================================================================="
OV_FORBID=$(curl -s -o /dev/null -w '%{http_code}' -b "$USER_E_JAR" "$BASE_URL/api/v1/admin/overview")
[ "$OV_FORBID" = "403" ]
UD_FORBID=$(curl -s -o /dev/null -w '%{http_code}' -b "$USER_E_JAR" "$BASE_URL/api/v1/admin/users/1")
[ "$UD_FORBID" = "403" ]
UL_FORBID=$(curl -s -o /dev/null -w '%{http_code}' -b "$USER_E_JAR" "$BASE_URL/api/v1/admin/users/1/problem-lists")
[ "$UL_FORBID" = "403" ]

curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/overview" | python3 -c '
import sys, json
d = json.load(sys.stdin)
assert len(d["level_distribution"]) == 7, d["level_distribution"]
assert len(d["trend"]) == 14, len(d["trend"])
assert d["users"]["total"] >= 1
assert "new_30d" in d["users"] and "muted" in d["users"]
assert "total_lifetime" in d["points"]
assert d["judging"]["today_submissions"] == d["trend"][-1]["submissions"]
'

curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/users?active=true&sort=lifetime&order=desc&page_size=20" | python3 -c '
import sys, json
d = json.load(sys.stdin)
assert d["total"] >= 1 and len(d["items"]) >= 1
u = d["items"][0]
for k in ("points_balance", "lifetime_points", "growth_level", "solved_count", "submission_count", "problem_list_count", "is_muted"):
    assert k in u, k
'

curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/users/1" | python3 -c '
import sys, json
u = json.load(sys.stdin)
for k in ("max_rating", "accepted_rate", "problem_stats", "language_stats", "problem_list_count"):
    assert k in u, k
'

curl -sf -b "$ADMIN_JAR" "$BASE_URL/api/v1/admin/users/1/problem-lists" | python3 -c '
import sys, json
d = json.load(sys.stdin)
assert "items" in d and "total" in d
'
echo "   Admin overview, enriched user list/detail/lists & 403 guards verified!"

echo ""
echo "=================================================================="
echo "  ✅ ALL FULL-SCALE DOCKER COMPOSE TESTS PASSED (Suites A - H)!"
echo "=================================================================="
