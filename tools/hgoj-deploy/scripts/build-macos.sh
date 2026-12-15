#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="HGOJ Deploy"
BIN_NAME="hgoj-deploy"
BUNDLE_ID="ac.hgoj.deploy"
VERSION="$(grep '^version = ' "$ROOT/Cargo.toml" | head -n1 | sed -E 's/version = "(.*)"/\1/')"
DIST="$ROOT/dist/${APP_NAME}.app"

echo "==> Building ${APP_NAME} v${VERSION} (GPUI, release)"
(cd "$ROOT" && cargo build --release -p hgoj-deploy-app --bin "$BIN_NAME")

BIN_PATH="$ROOT/target/release/$BIN_NAME"
if [[ ! -x "$BIN_PATH" ]]; then
  echo "error: binary not found at $BIN_PATH" >&2
  exit 1
fi

echo "==> Assembling macOS .app bundle"
rm -rf "$DIST"
mkdir -p "$DIST/Contents/MacOS" "$DIST/Contents/Resources"
cp "$BIN_PATH" "$DIST/Contents/MacOS/$BIN_NAME"

if [[ -f "$ROOT/assets/icons/icon.icns" ]]; then
  cp "$ROOT/assets/icons/icon.icns" "$DIST/Contents/Resources/icon.icns"
fi

cat > "$DIST/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleExecutable</key>
  <string>${BIN_NAME}</string>
  <key>CFBundleIconFile</key>
  <string>icon.icns</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

echo "==> Ad-hoc signing"
codesign --force --deep --sign - "$DIST"
codesign --verify --deep --strict "$DIST"

echo "Built: $DIST"
