#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
COMPOSE_PROJECT_NAME="${COMPOSE_PROJECT_NAME:-hgoj-demo}"
export COMPOSE_PROJECT_NAME
export HGOJ_PORT="${HGOJ_PORT:-8080}"
export INIT_ADMIN_USERNAME="${INIT_ADMIN_USERNAME:-admin}"
export INIT_ADMIN_EMAIL="${INIT_ADMIN_EMAIL:-admin@hgoj.local}"
export INIT_ADMIN_PASSWORD="${INIT_ADMIN_PASSWORD:-AdminPassword123}"

COMPOSE_FILES=(
  -f "$ROOT_DIR/deploy/docker-compose.yml"
  -f "$ROOT_DIR/deploy/docker-compose.demo.yml"
)

echo "==> Building and starting HGOJ v2 Docker Compose demo stack (port $HGOJ_PORT)..."
docker compose "${COMPOSE_FILES[@]}" up -d --build

BASE_URL="http://127.0.0.1:${HGOJ_PORT}"
echo "==> Waiting for $BASE_URL/api/v1/health ..."
for i in $(seq 1 60); do
  if curl -sf "$BASE_URL/api/v1/health" | grep -q '"status":"ok"'; then
    echo "    Gateway & API are healthy!"
    break
  fi
  if [ "$i" -eq 60 ]; then
    echo "ERROR: Timed out waiting for HGOJ demo stack to become healthy."
    docker compose "${COMPOSE_FILES[@]}" ps
    docker compose "${COMPOSE_FILES[@]}" logs --tail=50 api web judge
    exit 1
  fi
  sleep 1
done

# Seed showcase demo data only when problem list is empty (idempotent)
if [ "${SKIP_SEED:-0}" != "1" ]; then
  PROB_TOTAL=$(curl -sf "$BASE_URL/api/v1/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["total"])')
  if [ "$PROB_TOTAL" = "0" ]; then
    echo "==> Seeding initial demo problems, testdata, announcement & contest..."
    # Temporarily disable captcha for automated seed, then restore to true for demo UI
    docker compose "${COMPOSE_FILES[@]}" exec -T postgres \
      psql -U hgoj -d hgoj -c "INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb) ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;" >/dev/null

    COOKIE_JAR="$(mktemp)"
    TMP_ZIP="$(mktemp -u).zip"
    trap 'rm -f "$COOKIE_JAR" "$TMP_ZIP"' EXIT

    CSRF=$(curl -sf -c "$COOKIE_JAR" "$BASE_URL/api/v1/auth/me" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')
    CSRF=$(curl -sf -b "$COOKIE_JAR" -c "$COOKIE_JAR" -X POST \
      -H "Content-Type: application/json" \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -d "{\"identifier\":\"$INIT_ADMIN_USERNAME\",\"password\":\"$INIT_ADMIN_PASSWORD\"}" \
      "$BASE_URL/api/v1/auth/login" | python3 -c 'import sys,json; print(json.load(sys.stdin)["csrf_token"])')

    # Problem 1: A + B Problem
    P1=$(curl -sf -b "$COOKIE_JAR" -X POST \
      -H "Content-Type: application/json" \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -d '{
        "title": "A + B Problem",
        "statement_md": "给定两个整数 $a$ 和 $b$（$-10^9 \\le a, b \\le 10^9$），请计算并输出 $a + b$。",
        "input_md": "一行两个以空格分隔的整数 $a, b$。",
        "output_md": "一行一个整数，表示 $a + b$ 的值。",
        "sample_input": "1 2\n",
        "sample_output": "3\n",
        "hint_md": "可使用 C / C++ / Java / Python / Go 任意语言提交，支持在线自定义输入自测。",
        "source": "HGOJ Demo",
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
    zf.writestr('03.in', '-1000000000 1000000000\n')
    zf.writestr('03.out', '0\n')
PY
    curl -sf -b "$COOKIE_JAR" -X POST \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -F "file=@$TMP_ZIP" \
      "$BASE_URL/api/v1/admin/problems/$P1/testdata" >/dev/null

    # Problem 2: Subtask Sum
    P2=$(curl -sf -b "$COOKIE_JAR" -X POST \
      -H "Content-Type: application/json" \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -d '{
        "title": "区间求和（Subtask 捆绑计分示例）",
        "statement_md": "给定 $n$ 个整数 $a_1, a_2, \\dots, a_n$，输出它们的总和 $\\sum_{i=1}^{n} a_i$。\n\n本题采用 Subtask 捆绑测试点命名（`sub1.*`, `sub2.*`）。",
        "input_md": "第一行整数 $n$，第二行 $n$ 个整数。",
        "output_md": "一行一个 64 位整数表示总和。",
        "sample_input": "3\n10 20 30\n",
        "sample_output": "60\n",
        "source": "HGOJ Demo",
        "time_limit_ms": 1000,
        "memory_limit_kb": 65536,
        "is_special_judge": false,
        "is_visible": true
      }' \
      "$BASE_URL/api/v1/admin/problems" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')

    python3 - "$TMP_ZIP" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as zf:
    zf.writestr('sub1.01.in', '3\n10 20 30\n')
    zf.writestr('sub1.01.out', '60\n')
    zf.writestr('sub1.02.in', '5\n1 2 3 4 5\n')
    zf.writestr('sub1.02.out', '15\n')
    zf.writestr('sub2.01.in', '2\n10000000000 20000000000\n')
    zf.writestr('sub2.01.out', '30000000000\n')
PY
    curl -sf -b "$COOKIE_JAR" -X POST \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -F "file=@$TMP_ZIP" \
      "$BASE_URL/api/v1/admin/problems/$P2/testdata" >/dev/null

    # Demo Announcement
    curl -sf -b "$COOKIE_JAR" -X POST \
      -H "Content-Type: application/json" \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -d '{"title":"欢迎体验 HGOJ v2 (Rust + PostgreSQL 18 + Vue 3)","content_md":"本实例由 Docker Compose 一键拉起，内置：\n- 原生 Linux 沙箱判题引擎（ptrace + seccomp-bpf + 编译/运行双阶段 Landlock）\n- 支持 C / C++ / Java / Python / Go、Subtask 捆绑计分与 testlib.h\n- 在线自测、FPS XML 导入导出、考试模式与 SIM 代码查重","is_pinned":true}' \
      "$BASE_URL/api/v1/admin/announcements" >/dev/null

    # Demo Active Contest
    START_ISO=$(python3 -c 'import datetime; print((datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M:%SZ"))')
    END_ISO=$(python3 -c 'import datetime; print((datetime.datetime.now(datetime.timezone.utc)+datetime.timedelta(days=7)).strftime("%Y-%m-%dT%H:%M:%SZ"))')
    C1=$(curl -sf -b "$COOKIE_JAR" -X POST \
      -H "Content-Type: application/json" \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -d "{\"title\":\"HGOJ v2 新生热身演示赛\",\"description_md\":\"本场演示赛长期开放，欢迎体验实时 ACM 榜单、榜单 CSV 导出与赛内查重。\",\"start_at\":\"$START_ISO\",\"end_at\":\"$END_ISO\",\"scoring_rule\":\"acm\"}" \
      "$BASE_URL/api/v1/admin/contests" | python3 -c 'import sys,json; print(json.load(sys.stdin)["id"])')
    curl -sf -b "$COOKIE_JAR" -X PUT \
      -H "Content-Type: application/json" \
      -H "X-CSRF-Token: $CSRF" \
      -H "Origin: $BASE_URL" \
      -d "{\"problems\":[{\"problem_id\":$P1,\"label\":\"A\",\"ordinal\":1},{\"problem_id\":$P2,\"label\":\"B\",\"ordinal\":2}]}" \
      "$BASE_URL/api/v1/admin/contests/$C1/problems" >/dev/null

    # Restore captcha_enabled=true (or keep false if DEMO_CAPTCHA=false)
    if [ "${DEMO_CAPTCHA:-true}" = "true" ]; then
      docker compose "${COMPOSE_FILES[@]}" exec -T postgres \
        psql -U hgoj -d hgoj -c "UPDATE settings SET value = 'true'::jsonb WHERE key = 'site.captcha_enabled';" >/dev/null
    fi
    echo "    Seeded 2 problems, 1 announcement, and 1 live contest!"
  fi
fi

echo ""
echo "=================================================================="
echo "  HGOJ v2 Demo Stack is UP!"
echo "  Web UI:       http://localhost:${HGOJ_PORT}"
echo "  OpenAPI Docs: http://localhost:${HGOJ_PORT}/api/docs"
echo "  Admin Login:  ${INIT_ADMIN_USERNAME} / ${INIT_ADMIN_PASSWORD}"
echo "  Stop & Clean: ./scripts/demo-down.sh"
echo "=================================================================="
