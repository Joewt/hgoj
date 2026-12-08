#!/usr/bin/env bash
set -euo pipefail

# 从官方品牌矢量 logo（frontend/public/favicon.svg）生成三平台桌面客户端图标：
# - icons/icon.png (512x512), 128x128@2x.png (256x256), 128x128.png, 32x32.png
# - icons/icon.ico (Windows 多分辨率 16/24/32/48/64/128/256)
# - icons/icon.icns (macOS 完整 10 规格 Retina iconset，含 Apple HIG 安全留白)
# - icons/tray.png (Windows/Linux 托盘彩色图标 32x32)
# - icons/tray-template.png (macOS 菜单栏透明底单色模板图标 44x44 @2x)

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
SRC_SVG="$ROOT_DIR/frontend/public/favicon.svg"
ICON_DIR="$ROOT_DIR/desktop/hgoj-tauri/icons"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

if [ ! -f "$SRC_SVG" ]; then
  echo "missing source svg: $SRC_SVG" >&2
  exit 1
fi

command -v rsvg-convert >/dev/null || { echo "rsvg-convert is required (brew install librsvg)" >&2; exit 1; }
command -v python3 >/dev/null || { echo "python3 is required" >&2; exit 1; }

mkdir -p "$ICON_DIR"

# 1. 标准 PNG（Linux / Tauri 默认窗口图标 / 托盘彩色图标）
rsvg-convert -w 32  -h 32  "$SRC_SVG" -o "$ICON_DIR/32x32.png"
rsvg-convert -w 128 -h 128 "$SRC_SVG" -o "$ICON_DIR/128x128.png"
rsvg-convert -w 256 -h 256 "$SRC_SVG" -o "$ICON_DIR/128x128@2x.png"
rsvg-convert -w 512 -h 512 "$SRC_SVG" -o "$ICON_DIR/icon.png"
rsvg-convert -w 32  -h 32  "$SRC_SVG" -o "$ICON_DIR/tray.png"

# 2. macOS 菜单栏透明底单色模板图标（仅用 Alpha 通道自动适配明/暗菜单栏）
cat > "$TMP_DIR/tray-template.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512" fill="none">
  <defs>
    <mask id="hgoj-tray-cutout">
      <rect width="512" height="512" fill="#ffffff" />
      <path
        d="M148 248 L226 326 L422 130"
        stroke="#000000"
        stroke-width="102"
        stroke-linecap="butt"
        stroke-linejoin="miter"
        stroke-miterlimit="10"
      />
    </mask>
  </defs>
  <g mask="url(#hgoj-tray-cutout)">
    <rect x="86" y="74" width="76" height="364" rx="18" fill="#000000" />
    <rect x="294" y="74" width="76" height="364" rx="18" fill="#000000" />
  </g>
  <path
    d="M162 262 L226 326 L414 138"
    stroke="#000000"
    stroke-width="64"
    stroke-linecap="butt"
    stroke-linejoin="miter"
    stroke-miterlimit="10"
  />
</svg>
EOF
rsvg-convert -w 44 -h 44 "$TMP_DIR/tray-template.svg" -o "$ICON_DIR/tray-template.png"

# 3. Windows 多分辨率 ICO（嵌入 PNG 帧：16, 24, 32, 48, 64, 128, 256）
for sz in 16 24 32 48 64 128 256; do
  rsvg-convert -w "$sz" -h "$sz" "$SRC_SVG" -o "$TMP_DIR/ico_${sz}.png"
done

python3 - "$TMP_DIR" "$ICON_DIR/icon.ico" <<'PY'
import os, struct, sys

tmp_dir, out_ico = sys.argv[1], sys.argv[2]
sizes = [16, 24, 32, 48, 64, 128, 256]
frames = []
for sz in sizes:
    with open(os.path.join(tmp_dir, f"ico_{sz}.png"), "rb") as f:
        frames.append((sz, f.read()))

header = struct.pack("<HHH", 0, 1, len(frames))
offset = 6 + 16 * len(frames)
entries = []
for sz, data in frames:
    dim = 0 if sz >= 256 else sz
    entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset))
    offset += len(data)

with open(out_ico, "wb") as f:
    f.write(header)
    for e in entries:
        f.write(e)
    for _, data in frames:
        f.write(data)
PY

# 4. macOS 完整 .icns（按 Apple HIG 预留 ~9.8% 安全边距，视觉大小与系统应用一致）
cat > "$TMP_DIR/macos-padded.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" fill="none">
  <defs>
    <filter id="dock-shadow" x="-10%" y="-10%" width="120%" height="125%">
      <feDropShadow dx="0" dy="14" stdDeviation="18" flood-color="#0f172a" flood-opacity="0.28" />
    </filter>
    <linearGradient id="hgoj-bg" x1="0" y1="0" x2="512" y2="512" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#2563eb" />
      <stop offset="100%" stop-color="#1e40af" />
    </linearGradient>
    <linearGradient id="hgoj-ac" x1="150" y1="330" x2="405" y2="145" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#22c55e" />
      <stop offset="100%" stop-color="#4ade80" />
    </linearGradient>
    <mask id="hgoj-cutout">
      <rect width="512" height="512" fill="#ffffff" />
      <path
        d="M155 245 L228 318 L411 135"
        stroke="#000000"
        stroke-width="92"
        stroke-linecap="butt"
        stroke-linejoin="miter"
        stroke-miterlimit="10"
      />
    </mask>
  </defs>
  <g transform="translate(100, 100) scale(1.609375)" filter="url(#dock-shadow)">
    <rect width="512" height="512" rx="116" fill="url(#hgoj-bg)" />
    <g mask="url(#hgoj-cutout)">
      <rect x="114" y="106" width="66" height="300" rx="14" fill="#ffffff" />
      <rect x="296" y="106" width="66" height="300" rx="14" fill="#ffffff" />
    </g>
    <path
      d="M168 258 L228 318 L398 148"
      stroke="url(#hgoj-ac)"
      stroke-width="54"
      stroke-linecap="butt"
      stroke-linejoin="miter"
      stroke-miterlimit="10"
    />
  </g>
</svg>
EOF

ICONSET="$TMP_DIR/HGOJ.iconset"
mkdir -p "$ICONSET"
rsvg-convert -w 16   -h 16   "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_16x16.png"
rsvg-convert -w 32   -h 32   "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_16x16@2x.png"
rsvg-convert -w 32   -h 32   "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_32x32.png"
rsvg-convert -w 64   -h 64   "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_32x32@2x.png"
rsvg-convert -w 128  -h 128  "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_128x128.png"
rsvg-convert -w 256  -h 256  "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_128x128@2x.png"
rsvg-convert -w 256  -h 256  "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_256x256.png"
rsvg-convert -w 512  -h 512  "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_256x256@2x.png"
rsvg-convert -w 512  -h 512  "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_512x512.png"
rsvg-convert -w 1024 -h 1024 "$TMP_DIR/macos-padded.svg" -o "$ICONSET/icon_512x512@2x.png"

if command -v iconutil >/dev/null; then
  iconutil -c icns "$ICONSET" -o "$ICON_DIR/icon.icns"
else
  echo "warning: iconutil not available on this host; skipped icon.icns" >&2
fi

echo "Generated desktop icons in $ICON_DIR:"
ls -lh "$ICON_DIR"
