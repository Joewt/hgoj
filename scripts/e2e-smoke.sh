#!/usr/bin/env bash
set -euo pipefail

# End-to-end API + PostgreSQL 18 + Linux Rust Judge smoke test
API_URL="${API_URL:-http://127.0.0.1:18080}"
COOKIE_JAR="$(mktemp)"
USER_JAR="$(mktemp)"
USER2_JAR="$(mktemp)"
TMP_ZIP="$(mktemp -u).zip"
TMP_FPS="$(mktemp -u).xml"
trap 'rm -f "$COOKIE_JAR" "$USER_JAR" "$USER2_JAR" "$TMP_ZIP" "$TMP_FPS"' EXIT

echo "1. Checking /api/v1/health..."
curl -sf "$API_URL/api/v1/health" | grep -q '"status":"ok"'

echo "2. Fetching anonymous session & CSRF token..."
ME_JSON=$(curl -sf -c "$COOKIE_JAR" "$API_URL/api/v1/auth/me")
CSRF=$(echo "$ME_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
test -n "$CSRF"

echo "3. Verifying CSRF rejection when X-CSRF-Token is missing..."
HTTP_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -d '{"identifier":"admin","password":"AdminPassword123"}' \
  "$API_URL/api/v1/auth/login")
test "$HTTP_CODE" = "403"

echo "4. Logging in as admin..."
LOGIN_JSON=$(curl -sf -b "$COOKIE_JAR" -c "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d '{"identifier":"admin","password":"AdminPassword123"}' \
  "$API_URL/api/v1/auth/login")
CSRF=$(echo "$LOGIN_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')

echo "5. Creating problem 'A + B Problem'..."
PROB_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d '{
    "title": "A + B Problem",
    "statement_md": "Given two integers $a$ and $b$, output $a + b$.",
    "sample_input": "1 2\n",
    "sample_output": "3\n",
    "time_limit_ms": 1000,
    "memory_limit_kb": 65536,
    "is_special_judge": false,
    "is_visible": true
  }' \
  "$API_URL/api/v1/admin/problems")
PID=$(echo "$PROB_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
echo "   Created problem #$PID"

echo "6. Uploading ZIP testdata..."
python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('01.in', '1 2\n')
    zf.writestr('01.out', '3\n')
    zf.writestr('02.in', '100 250\n')
    zf.writestr('02.out', '350\n')
PY

TD_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "X-CSRF-Token: $CSRF" \
  -F "file=@$TMP_ZIP" \
  "$API_URL/api/v1/admin/problems/$PID/testdata")
echo "   Testdata uploaded: $TD_JSON"
echo "$TD_JSON" | grep -q '"test_case_count":2'

submit_and_wait() {
  local lang_id="$1"
  local expected="$2"
  local src="$3"
  local payload
  payload=$(python3 -c 'import sys,json; print(json.dumps({"problem_id": int(sys.argv[1]), "language_id": int(sys.argv[2]), "source": sys.argv[3]}))' "$PID" "$lang_id" "$src")
  local sub_json
  sub_json=$(curl -sf -b "$COOKIE_JAR" -X POST \
    -H "Content-Type: application/json" \
    -H "X-CSRF-Token: $CSRF" \
    -d "$payload" \
    "$API_URL/api/v1/submissions")
  local sid
  sid=$(echo "$sub_json" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')

  for _ in $(seq 1 40); do
    local detail
    detail=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/submissions/$sid")
    local st res
    st=$(echo "$detail" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
    res=$(echo "$detail" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("result") or "")')
    if [ "$st" = "finished" ] || [ "$st" = "failed" ]; then
      echo "   Submission #$sid -> status=$st result=$res (expected=$expected)"
      test "$res" = "$expected"
      LAST_SID="$sid"
      return 0
    fi
    sleep 0.25
  done
  echo "ERROR: Submission #$sid timed out waiting for judge!"
  return 1
}

echo "7. Submitting C++ AC, WA, CE, and Python AC..."
submit_and_wait 1 "accepted" '#include <iostream>
int main(){ long long a,b; std::cin>>a>>b; std::cout<<(a+b)<<"\n"; }'
AC_SID="$LAST_SID"

submit_and_wait 1 "wrong_answer" '#include <iostream>
int main(){ long long a,b; std::cin>>a>>b; std::cout<<(a+b+1)<<"\n"; }'

submit_and_wait 1 "compile_error" 'int main( { broken'

submit_and_wait 6 "accepted" 'a, b = map(int, input().split())
print(a + b)
'

echo "8. Testing RBAC source code isolation (another user gets 403)..."
UME=$(curl -sf -c "$USER_JAR" "$API_URL/api/v1/auth/me")
UCSRF=$(echo "$UME" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
UREG=$(curl -sf -b "$USER_JAR" -c "$USER_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $UCSRF" \
  -d '{"username":"student1","email":"student1@hgoj.local","nickname":"Student 1","password":"StudentPassword123"}' \
  "$API_URL/api/v1/auth/register")
UCSRF=$(echo "$UREG" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
SRC_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$USER_JAR" "$API_URL/api/v1/submissions/$AC_SID/source")
echo "   Non-owner source fetch HTTP status: $SRC_CODE (expected 403)"
test "$SRC_CODE" = "403"

echo "9. Testing Admin Rejudge..."
REJ_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d "{\"scope\":\"submission\",\"id\":$AC_SID}" \
  "$API_URL/api/v1/admin/rejudge")
echo "$REJ_JSON" | grep -q '"requeued_count":1'

for _ in $(seq 1 40); do
  DETAIL=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/submissions/$AC_SID")
  ST=$(echo "$DETAIL" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
  RES=$(echo "$DETAIL" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("result") or "")')
  if [ "$ST" = "finished" ]; then
    echo "   Rejudged #$AC_SID -> $RES"
    test "$RES" = "accepted"
    break
  fi
  sleep 0.25
done

echo "10. Testing v1.1 Contest, Teacher RBAC, ACM Scoreboard, Announcements & Stats..."
# Promote student1 to teacher and verify strict Teacher RBAC boundaries
TEACHER_ID=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/admin/users?q=student1" | python3 -c 'import sys,json; print(json.load(sys.stdin)["items"][0]["id"])')
curl -sf -b "$COOKIE_JAR" -X PATCH \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d '{"role":"teacher"}' \
  "$API_URL/api/v1/admin/users/$TEACHER_ID" >/dev/null

# Teacher MUST get 403 when attempting to create a problem (Admin-only)
T_PROB_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$USER_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $UCSRF" \
  -d '{"title":"Nope","time_limit_ms":1000,"memory_limit_kb":65536}' \
  "$API_URL/api/v1/admin/problems")
echo "   Teacher create problem HTTP status: $T_PROB_CODE (expected 403)"
test "$T_PROB_CODE" = "403"

# Teacher CAN create own contest and assign problem A
START_ISO=$(python3 -c 'import datetime; print((datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M:%SZ"))')
END_ISO=$(python3 -c 'import datetime; print((datetime.datetime.now(datetime.timezone.utc)+datetime.timedelta(hours=2)).strftime("%Y-%m-%dT%H:%M:%SZ"))')
C_JSON=$(curl -sf -b "$USER_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $UCSRF" \
  -d "{\"title\":\"Weekly Contest 1\",\"start_at\":\"$START_ISO\",\"end_at\":\"$END_ISO\",\"scoring_rule\":\"acm\"}" \
  "$API_URL/api/v1/admin/contests")
CID=$(echo "$C_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')

curl -sf -b "$USER_JAR" -X PUT \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $UCSRF" \
  -d "{\"problems\":[{\"problem_id\":$PID,\"label\":\"A\",\"ordinal\":1}]}" \
  "$API_URL/api/v1/admin/contests/$CID/problems" >/dev/null

# Admin submits inside Teacher's contest; Teacher MUST be able to view Admin's contest submission source!
CSUB_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d "{\"problem_id\":$PID,\"contest_id\":$CID,\"language_id\":1,\"source\":\"#include <iostream>\nint main(){long long a,b;std::cin>>a>>b;std::cout<<(a+b)<<std::endl;}\"}" \
  "$API_URL/api/v1/submissions")
CSID=$(echo "$CSUB_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
for _ in $(seq 1 40); do
  ST=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/submissions/$CSID" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
  if [ "$ST" = "finished" ]; then break; fi
  sleep 0.25
done

# Teacher fetches Admin's contest submission source -> 200 OK
TSRC_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$USER_JAR" "$API_URL/api/v1/submissions/$CSID/source")
echo "   Teacher view own-contest submission source HTTP status: $TSRC_CODE (expected 200)"
test "$TSRC_CODE" = "200"

# Scoreboard reflects Admin solved 1 problem (first blood)
BOARD_JSON=$(curl -sf "$API_URL/api/v1/contests/$CID/scoreboard")
echo "$BOARD_JSON" | grep -q '"solved_count":1'
echo "$BOARD_JSON" | grep -q '"first_blood":true'

# Announcements & stats endpoints
curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d '{"title":"Welcome to HGOJ v3","content_md":"Rust judge is live!","is_pinned":true}' \
  "$API_URL/api/v1/admin/announcements" >/dev/null
curl -sf "$API_URL/api/v1/announcements" | grep -q "Welcome to HGOJ v3"
curl -sf "$API_URL/api/v1/stats/overview" | grep -q '"today_accepted":'
curl -sf "$API_URL/api/v1/stats/submissions?days=7" | grep -q '"accepted":'

echo "11. Testing v1.2 Online Custom Input Self-Test..."
RUN_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d '{"language_id":1,"source":"#include <iostream>\nint main(){long long a,b;std::cin>>a>>b;std::cout<<(a*b)<<\"\\n\";}","input_text":"6 7\n"}' \
  "$API_URL/api/v1/runs")
RUN_ID=$(echo "$RUN_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
for _ in $(seq 1 40); do
  RDET=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/runs/$RUN_ID")
  RST=$(echo "$RDET" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
  if [ "$RST" = "finished" ] || [ "$RST" = "failed" ]; then
    ROUT=$(echo "$RDET" | python3 -c 'import sys,json; print((json.load(sys.stdin).get("stdout_text") or "").strip())')
    echo "   Custom run #$RUN_ID -> status=$RST stdout='$ROUT' (expected '42')"
    test "$ROUT" = "42"
    break
  fi
  sleep 0.25
done

echo "12. Testing v1.2 HUSTOJ FPS XML Import & Export..."
cat > "$TMP_FPS" <<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<fps version="1.2">
  <item>
    <title><![CDATA[FPS Echo Test]]></title>
    <time_limit unit="ms"><![CDATA[1000]]></time_limit>
    <memory_limit unit="mb"><![CDATA[128]]></memory_limit>
    <description><![CDATA[Output the input integer.]]></description>
    <sample_input><![CDATA[123
]]></sample_input>
    <sample_output><![CDATA[123
]]></sample_output>
    <test_input><![CDATA[999
]]></test_input>
    <test_output><![CDATA[999
]]></test_output>
  </item>
</fps>
XML
FPS_RES=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "X-CSRF-Token: $CSRF" \
  -F "file=@$TMP_FPS" \
  "$API_URL/api/v1/admin/problems/import/fps")
echo "   FPS import response: $FPS_RES"
echo "$FPS_RES" | grep -q '"imported_count":1'
FPS_PID=$(echo "$FPS_RES" | python3 -c 'import sys,json; print(json.load(sys.stdin)["problems"][0]["id"])')
FPS_EXP=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/admin/problems/$FPS_PID/export/fps")
echo "$FPS_EXP" | grep -q "FPS Echo Test"
echo "$FPS_EXP" | grep -q "<test_input>"

echo "13. Testing v1.2 Exam Mode (Private Password, Allowed Languages, Hide Others, CSV Export)..."
EXAM_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d "{\"title\":\"Private Exam 1\",\"start_at\":\"$START_ISO\",\"end_at\":\"$END_ISO\",\"scoring_rule\":\"acm\",\"password\":\"ExamSecret99\",\"freeze_minutes\":30,\"hide_other_submissions\":true,\"allowed_language_ids\":[1]}" \
  "$API_URL/api/v1/admin/contests")
EXAM_ID=$(echo "$EXAM_JSON" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
curl -sf -b "$COOKIE_JAR" -X PUT \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d "{\"problems\":[{\"problem_id\":$PID,\"label\":\"A\",\"ordinal\":1}]}" \
  "$API_URL/api/v1/admin/contests/$EXAM_ID/problems" >/dev/null

# Register student2
U2ME=$(curl -sf -c "$USER2_JAR" "$API_URL/api/v1/auth/me")
U2CSRF=$(echo "$U2ME" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
U2REG=$(curl -sf -b "$USER2_JAR" -c "$USER2_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $U2CSRF" \
  -d '{"username":"student2","email":"student2@hgoj.local","nickname":"Student 2","password":"StudentPassword123"}' \
  "$API_URL/api/v1/auth/register")
U2CSRF=$(echo "$U2REG" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')

# Before join -> 403
LOCKED_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$USER2_JAR" "$API_URL/api/v1/contests/$EXAM_ID/problems")
echo "   Private contest before join HTTP: $LOCKED_CODE (expected 403)"
test "$LOCKED_CODE" = "403"

# Wrong password -> 403
BAD_PW_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$USER2_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $U2CSRF" \
  -d '{"password":"wrong"}' \
  "$API_URL/api/v1/contests/$EXAM_ID/join")
test "$BAD_PW_CODE" = "403"

# Correct password -> 200
curl -sf -b "$USER2_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $U2CSRF" \
  -d '{"password":"ExamSecret99"}' \
  "$API_URL/api/v1/contests/$EXAM_ID/join" >/dev/null

# Disallowed language (Python=6) -> 400
BAD_LANG_CODE=$(curl -s -o /dev/null -w "%{http_code}" -b "$USER2_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $U2CSRF" \
  -d "{\"problem_id\":$PID,\"contest_id\":$EXAM_ID,\"language_id\":6,\"source\":\"print(1)\"}" \
  "$API_URL/api/v1/submissions")
echo "   Disallowed language in exam HTTP: $BAD_LANG_CODE (expected 400)"
test "$BAD_LANG_CODE" = "400"

# Allowed language (C++=1) -> submits & gets AC (also triggers SIM vs admin's A+B!)
U2SUB=$(curl -sf -b "$USER2_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $U2CSRF" \
  -d "{\"problem_id\":$PID,\"contest_id\":$EXAM_ID,\"language_id\":1,\"source\":\"#include <iostream>\nint main(){ long long x,y; std::cin>>x>>y; std::cout<<(x+y)<<\\\"\\\\n\\\"; }\"}" \
  "$API_URL/api/v1/submissions")
U2SID=$(echo "$U2SUB" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
for _ in $(seq 1 40); do
  ST=$(curl -sf -b "$USER2_JAR" "$API_URL/api/v1/submissions/$U2SID" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
  if [ "$ST" = "finished" ]; then break; fi
  sleep 0.25
done

# Export Scoreboard CSV (UTF-8 BOM + contains student2)
CSV_OUT=$(curl -sf -b "$COOKIE_JAR" "$API_URL/api/v1/contests/$EXAM_ID/scoreboard/export")
echo "$CSV_OUT" | grep -q "student2"

echo "14. Testing v1.2 Batch User Generation..."
BATCH_JSON=$(curl -sf -b "$COOKIE_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF" \
  -d '{"prefix":"examteam","start":1,"count":3,"school":"CS2026"}' \
  "$API_URL/api/v1/admin/users/batch-generate")
echo "$BATCH_JSON" | grep -q '"created_count":3'

echo "15. Testing v1.2 Code Plagiarism Detection (SIM) & Teacher RBAC..."
# student2 submits a renamed-variable copy of Admin's AC solution inside Teacher's contest $CID
SIM_SUB=$(curl -sf -b "$USER2_JAR" -X POST \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $U2CSRF" \
  -d "{\"problem_id\":$PID,\"contest_id\":$CID,\"language_id\":1,\"source\":\"#include <iostream>\nint main(){long long x,y;std::cin>>x>>y;std::cout<<(x+y)<<std::endl;}\"}" \
  "$API_URL/api/v1/submissions")
SIM_SID=$(echo "$SIM_SUB" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
for _ in $(seq 1 40); do
  ST=$(curl -sf -b "$USER2_JAR" "$API_URL/api/v1/submissions/$SIM_SID" | python3 -c 'import sys,json; print(json.load(sys.stdin)["status"])')
  if [ "$ST" = "finished" ]; then break; fi
  sleep 0.25
done
# Small grace window for async post-AC SIM insert
sleep 0.5
SIM_JSON=$(curl -sf -b "$USER_JAR" "$API_URL/api/v1/admin/plagiarism?contest_id=$CID&min_similarity=75")
echo "   Teacher plagiarism matches for contest #$CID: $SIM_JSON"
echo "$SIM_JSON" | python3 -c 'import sys,json; rows=json.load(sys.stdin); assert len(rows)>=1 and rows[0]["similarity_pct"]>=80, f"expected SIM match >=80%, got {rows}"'

echo "✅ ALL E2E v1.2 API + POSTGRES + RUST JUDGE CHECKS PASSED!"
