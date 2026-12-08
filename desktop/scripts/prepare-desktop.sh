#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
CHECK_ONLY=0
SKIP_BUILD=0

for arg in "$@"; do
  case "$arg" in
    --check-versions) CHECK_ONLY=1 ;;
    --skip-build) SKIP_BUILD=1 ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: $0 [--check-versions] [--skip-build]" >&2
      exit 2
      ;;
  esac
done

read_versions() {
  python3 - "$ROOT_DIR" <<'PY'
import json
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])

def match_one(path: pathlib.Path, pattern: str, label: str) -> str:
    text = path.read_text(encoding="utf-8")
    m = re.search(pattern, text, re.MULTILINE)
    if not m:
        raise SystemExit(f"ERROR: failed to parse version for {label} in {path}")
    return m.group(1)

backend_ver = match_one(
    root / "backend/Cargo.toml",
    r'^\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"',
    "backend/Cargo.toml",
)
openapi_ver = match_one(
    root / "backend/crates/api/src/openapi.rs",
    r'version\s*=\s*"([^"]+)"',
    "backend/crates/api/src/openapi.rs",
)
frontend_ver = json.loads((root / "frontend/package.json").read_text(encoding="utf-8"))["version"]
desktop_ver = match_one(
    root / "desktop/Cargo.toml",
    r'^\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"',
    "desktop/Cargo.toml",
)
tauri_ver = json.loads((root / "desktop/hgoj-tauri/tauri.conf.json").read_text(encoding="utf-8"))["version"]

versions = {
    "backend/Cargo.toml": backend_ver,
    "backend/crates/api/src/openapi.rs": openapi_ver,
    "frontend/package.json": frontend_ver,
    "desktop/Cargo.toml": desktop_ver,
    "desktop/hgoj-tauri/tauri.conf.json": tauri_ver,
}

for k, v in versions.items():
    print(f"  {k}: {v}")

unique = set(versions.values())
if len(unique) != 1:
    raise SystemExit("ERROR: version mismatch across the 5 release manifests!")
print(f"Version gate passed: {backend_ver}")
PY
}

echo "==> Checking 5-way version consistency..."
read_versions

if [ "$CHECK_ONLY" -eq 1 ]; then
  exit 0
fi

if [ "$SKIP_BUILD" -eq 0 ]; then
  echo "==> Building frontend production bundle..."
  (cd "$ROOT_DIR/frontend" && pnpm build)
fi

DIST_SRC="$ROOT_DIR/frontend/dist"
DIST_DST="$ROOT_DIR/desktop/hgoj-tauri/dist"

if [ ! -f "$DIST_SRC/index.html" ]; then
  echo "ERROR: $DIST_SRC/index.html not found. Run frontend build first." >&2
  exit 1
fi

echo "==> Syncing frontend/dist -> desktop/hgoj-tauri/dist..."
rm -rf "$DIST_DST"
mkdir -p "$DIST_DST"
if command -v rsync >/dev/null 2>&1; then
  rsync -a --delete "$DIST_SRC/" "$DIST_DST/"
else
  cp -R "$DIST_SRC/." "$DIST_DST/"
fi

test -f "$DIST_DST/index.html"
echo "==> Desktop frontend assets ready in $DIST_DST"
