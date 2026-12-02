#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$ROOT_DIR/docs"

cargo run --manifest-path "$ROOT_DIR/backend/Cargo.toml" -p hgoj-api --bin hgoj-admin -- \
  export-openapi --output "$ROOT_DIR/docs/openapi.json"

# Prefer the locally installed binary: `pnpm exec` triggers an install-status check,
# which fails in environments whose node_modules was linked from a non-default store.
BIN="$ROOT_DIR/frontend/node_modules/.bin/openapi-typescript"
if [ -x "$BIN" ]; then
  (cd "$ROOT_DIR/frontend" && "$BIN" ../docs/openapi.json -o src/api/schema.d.ts)
  echo "Generated frontend/src/api/schema.d.ts"
elif [ -d "$ROOT_DIR/frontend/node_modules" ]; then
  (cd "$ROOT_DIR/frontend" && pnpm exec openapi-typescript ../docs/openapi.json -o src/api/schema.d.ts)
  echo "Generated frontend/src/api/schema.d.ts"
fi
