#!/usr/bin/env bash
set -euo pipefail

# HGOJ Desktop v3.16.0: macOS 分架构逐 Mach-O 签名与公证脚本
# 需预先注入环境变量: APPLE_SIGNING_IDENTITY, APPLE_ID, APPLE_PASSWORD, APPLE_TEAM_ID

APP_PATH="${1:?Usage: $0 <path/to/HGOJ Desktop.app> <output.dmg>}"
DMG_PATH="${2:?Usage: $0 <path/to/HGOJ Desktop.app> <output.dmg>}"
IDENTITY="${APPLE_SIGNING_IDENTITY:?APPLE_SIGNING_IDENTITY is required}"

echo "==> Signing nested Mach-O binaries and dylibs inside $APP_PATH..."
find "$APP_PATH/Contents" -type f \( -name "*.dylib" -o -name "*.so" -o -perm +111 \) | while IFS= read -r bin; do
  if file "$bin" | grep -q "Mach-O"; then
    codesign --force --options runtime --timestamp --sign "$IDENTITY" "$bin"
  fi
done

echo "==> Signing outer .app bundle..."
codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP_PATH"
codesign --verify --deep --strict --verbose=2 "$APP_PATH"

echo "==> Creating DMG at $DMG_PATH..."
hdiutil create -volname "HGOJ Desktop" -srcfolder "$APP_PATH" -ov -format UDZO "$DMG_PATH"
codesign --force --timestamp --sign "$IDENTITY" "$DMG_PATH"

echo "==> Submitting for Apple notarization..."
xcrun notarytool submit "$DMG_PATH" \
  --apple-id "${APPLE_ID:?APPLE_ID is required}" \
  --password "${APPLE_PASSWORD:?APPLE_PASSWORD is required}" \
  --team-id "${APPLE_TEAM_ID:?APPLE_TEAM_ID is required}" \
  --wait

xcrun stapler staple "$DMG_PATH"
spctl --assess --type open --context context:primary-signature -vv "$DMG_PATH"
echo "==> macOS signing and notarization succeeded: $DMG_PATH"
