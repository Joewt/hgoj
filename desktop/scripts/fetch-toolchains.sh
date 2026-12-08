#!/usr/bin/env bash
set -euo pipefail

# HGOJ Desktop v3.16.1: 分架构内置工具链准备、裁剪、macOS rpath 重定位与 manifest.json 生成脚本
# 默认模式（--mode default）：仅随安装包内置 C/C++ (gcc 14)，Python / Java / Go / Rust 标记为按需下载（on_demand）
# 全量模式（--mode full）：扫描并纳入全部 5 套工具链包（供机房离线分发包使用）
# 用法:
#   bash desktop/scripts/fetch-toolchains.sh --arch darwin-aarch64 --mode default --out desktop/hgoj-tauri/resources/toolchains
# 支持架构: darwin-aarch64 | darwin-x64 | win-x64 | linux-x64

ARCH=""
OUT_DIR=""
MODE="default"
VERIFY_ONLY=0

while [ $# -gt 0 ]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2 ;;
    --out) OUT_DIR="$2"; shift 2 ;;
    --mode) MODE="$2"; shift 2 ;;
    --verify-only) VERIFY_ONLY=1; shift ;;
    *) echo "Unknown arg: $1" >&2; exit 2 ;;
  esac
done

if [ -z "$ARCH" ]; then
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) ARCH="darwin-aarch64" ;;
    Darwin-x86_64) ARCH="darwin-x86_64" ;;
    Linux-x86_64) ARCH="linux-x86_64" ;;
    *) ARCH="windows-x86_64" ;;
  esac
fi

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/desktop/hgoj-tauri/resources/toolchains}"
mkdir -p "$OUT_DIR"

echo "==> Toolchain packaging target: arch=$ARCH mode=$MODE out=$OUT_DIR"

# 写入 macOS lldb-dap 调试 GCC libstdc++ 的常用 STL 摘要脚本（std::string / std::vector）
mkdir -p "$OUT_DIR/gcc/share"
cat > "$OUT_DIR/gcc/share/lldb-libstdcxx.py" <<'PY'
"""Minimal LLDB summary helpers for GNU libstdc++ containers compiled by g++-14."""
import lldb

def libstdcxx_string_summary(valobj, _internal_dict):
    try:
        ptr = valobj.GetChildMemberWithName('_M_dataplus').GetChildMemberWithName('_M_p')
        length = valobj.GetChildMemberWithName('_M_string_length').GetValueAsUnsigned(0)
        if not ptr or length > 4096:
            return f"<std::string len={length}>"
        error = lldb.SBError()
        data = valobj.GetProcess().ReadMemory(ptr.GetValueAsUnsigned(0), length, error)
        if error.Success():
            return repr(data.decode('utf-8', errors='replace'))
    except Exception:
        pass
    return "<std::string>"

def __lldb_init_module(debugger, _internal_dict):
    debugger.HandleCommand(
        'type summary add -x "^std::__cxx11::basic_string<char" -F lldb-libstdcxx.libstdcxx_string_summary'
    )
PY

if [ "$VERIFY_ONLY" -eq 1 ]; then
  python3 - "$OUT_DIR" <<'PY'
import hashlib, json, pathlib, sys
root = pathlib.Path(sys.argv[1])
manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
for pack, cfg in manifest.get("packs", {}).items():
    for rel, expected in cfg.get("checksums", {}).items():
        p = root / rel
        assert p.exists(), f"missing {rel}"
        actual = hashlib.sha256(p.read_bytes()).hexdigest()
        assert actual == expected, f"checksum mismatch for {rel}"
print("All toolchain checksums verified.")
PY
  exit 0
fi

# 裁剪通用说明：实际 CI 中各语言上游 tarball 下载完成后执行以下裁剪：
# - 删除 share/doc, share/man, share/info, jdk/jmods, jdk/demo, __pycache__
# - macOS 对 gcc/lib/*.dylib 执行 install_name_tool 重定位至 @loader_path/../lib（不打包 Apple SDK）
# - 最终扫描所有关键可执行文件生成 sha256 清单写入 manifest.json
python3 - "$OUT_DIR" "$ARCH" "$MODE" <<'PY'
import hashlib, json, pathlib, sys

root = pathlib.Path(sys.argv[1])
arch = sys.argv[2]
mode = sys.argv[3]

def sha256(p: pathlib.Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()

def scan_pack(pack: str, version: str, judge_version: str, install_mode: str, est_mb: int, lic: str, src: str, entries: dict[str, str]):
    existing_entries = {}
    checksums = {}
    should_scan = (mode == "full") or (install_mode == "bundled")
    if should_scan:
        for k, rel in entries.items():
            p = root / rel
            if p.is_file():
                existing_entries[k] = rel
                checksums[rel] = sha256(p)
    return {
        "version": version,
        "judge_version": judge_version,
        "install_mode": "bundled" if mode == "full" else install_mode,
        "estimated_size_mb": est_mb,
        "license": lic,
        "source_url": src,
        "entries": existing_entries,
        "checksums": checksums,
    }

ext = ".exe" if arch.startswith("win") else ""
manifest = {
    "schema": 1,
    "arch": arch,
    "bundle_mode": mode,
    "packs": {
        "gcc": scan_pack(
            "gcc", "14.2.0", "14.2.0", "bundled", 220,
            "GPL-3.0-or-later WITH GCC-exception-3.1",
            "https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/",
            {
                "gcc": f"gcc/bin/gcc{ext}",
                "g++": f"gcc/bin/g++{ext}",
                "clangd": f"gcc/bin/clangd{ext}",
                "clang-format": f"gcc/bin/clang-format{ext}",
                "gdb": f"gcc/bin/gdb{ext}",
            },
        ),
        "python": scan_pack(
            "python", "3.13.5", "3.13.5", "on_demand", 65,
            "PSF-2.0 / MIT",
            "https://www.python.org/downloads/source/",
            {
                "python3": f"python/bin/python3{ext}",
                "pylsp": f"python/bin/pylsp{ext}",
                "ruff": f"python/bin/ruff{ext}",
                "debugpy": f"python/bin/debugpy{ext}",
            },
        ),
        "java": scan_pack(
            "java", "21.0.6", "21.0.x", "on_demand", 165,
            "GPL-2.0-only WITH Classpath-exception-2.0 / EPL-2.0",
            "https://adoptium.net/",
            {
                "javac": f"java/jdk-21/bin/javac{ext}",
                "java": f"java/jdk-21/bin/java{ext}",
                "jdtls": "java/jdtls/bin/jdtls",
            },
        ),
        "go": scan_pack(
            "go", "1.24.4", "1.24.4", "on_demand", 95,
            "BSD-3-Clause / MIT",
            "https://go.dev/dl/",
            {
                "go": f"go/go/bin/go{ext}",
                "gofmt": f"go/go/bin/gofmt{ext}",
                "gopls": f"go/bin/gopls{ext}",
                "dlv": f"go/bin/dlv{ext}",
            },
        ),
        "rust": scan_pack(
            "rust", "1.85.1", "1.85.1", "on_demand", 240,
            "MIT OR Apache-2.0",
            "https://www.rust-lang.org/",
            {
                "rustc": f"rust/bin/rustc{ext}",
                "cargo": f"rust/bin/cargo{ext}",
                "rustfmt": f"rust/bin/rustfmt{ext}",
                "rust-analyzer": f"rust/bin/rust-analyzer{ext}",
            },
        ),
    },
}

out_file = root / "manifest.json"
out_file.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"Wrote {out_file}")
PY
