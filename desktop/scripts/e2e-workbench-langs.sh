#!/usr/bin/env bash
# HGOJ Desktop v3.16.0 六语言工作台自动化 E2E 验收脚本
# 用法：
#   bash desktop/scripts/e2e-workbench-langs.sh
#   HGOJ_REQUIRE_ALL_LANGS=1 bash desktop/scripts/e2e-workbench-langs.sh

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DESKTOP_DIR="$ROOT_DIR/desktop"

echo "==> [1/3] Checking 6-language toolchain availability on host..."
for bin in gcc-14 g++-14 gcc g++ python3 javac java go rustc; do
  if command -v "$bin" >/dev/null 2>&1; then
    printf "  %-10s %s\n" "$bin" "$(command -v "$bin")"
  fi
done

echo "==> [2/3] Running Rust 6-language compile/run + diagnostic E2E test..."
if [ -d "$DESKTOP_DIR/.cargo-home" ]; then
  CARGO_HOME="$DESKTOP_DIR/.cargo-home" cargo test --manifest-path "$DESKTOP_DIR/Cargo.toml" --offline -p hgoj-tauri --test workbench_e2e -- --nocapture \
    || CARGO_HOME="$DESKTOP_DIR/.cargo-home" cargo test --manifest-path "$DESKTOP_DIR/Cargo.toml" -p hgoj-tauri --test workbench_e2e -- --nocapture
else
  cargo test --manifest-path "$DESKTOP_DIR/Cargo.toml" -p hgoj-tauri --test workbench_e2e -- --nocapture
fi

echo "==> [3/3] Checking GCC 14 <bits/stdc++.h> support (if g++-14 installed)..."
if command -v g++-14 >/dev/null 2>&1; then
  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "$TMP_DIR"' EXIT
  cat > "$TMP_DIR/bits_test.cpp" <<'EOF'
#include <bits/stdc++.h>
using namespace std;
int main() {
    vector<int> v = {3, 1, 2};
    sort(v.begin(), v.end());
    cout << v[0] << " " << v[1] << " " << v[2] << "\n";
}
EOF
  g++-14 -std=c++17 -O2 -DONLINE_JUDGE "$TMP_DIR/bits_test.cpp" -o "$TMP_DIR/bits_test"
  OUT="$("$TMP_DIR/bits_test")"
  if [ "$OUT" != "1 2 3" ]; then
    echo "ERROR: unexpected <bits/stdc++.h> output: $OUT" >&2
    exit 1
  fi
  echo "  g++-14 <bits/stdc++.h> check passed: $OUT"
else
  echo "  (g++-14 not installed on host; skipped <bits/stdc++.h> probe — install via 'brew install gcc@14' on macOS)"
fi

echo "==> Workbench 6-language E2E verification complete."
