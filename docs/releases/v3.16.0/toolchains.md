# HGOJ Desktop v3.16.0 内置工具链选型与版本对齐清单

> 对应需求：[PRD](PRD.md) ｜ [技术设计](DESIGN.md) ｜ [实施清单](TASKS.md)
> 唯一判题语言事实源：[backend/crates/domain/src/language.rs](../../../backend/crates/domain/src/language.rs)（6 种判题语言，打包为 5 套工具链包）。

---

## 1. 判题机基线与桌面内置版本对齐表

| 工具链包 | 覆盖语言 | 判题镜像版本（Debian trixie） | 桌面内置目标版本 | 默认编译/运行标准（对齐 `language.rs`） | LSP / 格式化 | DAP 调试适配器 |
| --- | --- | --- | --- | --- | --- | --- |
| `gcc` | C (`LANG_C`)、C++ (`LANG_CPP`) | `gcc/g++ 14.2.0` | **GCC 14.2.0**（三平台统一，原生支持 `<bits/stdc++.h>` 与 `libstdc++`） | C: `gcc -std=c11 -Wall -lm -DONLINE_JUDGE`<br>C++: `g++ -std=c++17 -Wall -DONLINE_JUDGE`（调试加 `-g -O0`） | `clangd`（`--query-driver` 对接内置 GCC 14）+ `clang-format` | Win/Linux: `gdb 16.3 --interpreter=dap`<br>macOS: 系统 CLT `lldb-dap` + `lldb-libstdcxx.py` |
| `python` | Python (`LANG_PYTHON`) | `Python 3.13.5` | **CPython 3.13.5**（standalone relocatable） | `python3 -I`（Windows 注入 `PYTHONUTF8=1`） | `pylsp` + `ruff format` | `debugpy` |
| `java` | Java (`LANG_JAVA`) | `OpenJDK 21.0.x` | **Eclipse Temurin JDK 21.0.x**（裁剪 `jmods`/demo） | `javac -encoding UTF-8 Main.java` / `java -DONLINE_JUDGE=true Main` | `jdtls` | `jdtls` + `java-debug`（socket） |
| `go` | Go (`LANG_GO`) | `go 1.24.4` | **Go 1.24.4** | `go build` | `gopls` + `gofmt` | `dlv dap` |
| `rust` | Rust (`LANG_RUST`) | `rustc 1.85.1` | **Rust 1.85.1**（`rustc` + `cargo` + `rust-std` + `rust-src` + `rustfmt`） | `rustc --edition 2021`（调试加 `-g`） | `rust-analyzer`（自动生成 `.hgoj/rust-project.json`）+ `rustfmt` | Win/Linux: `gdb --interpreter=dap`<br>macOS: 系统 CLT `lldb-dap` |

---

## 2. 平台分发架构与系统依赖

| 目标架构 | 产物 | 工具链下载源 | 系统依赖 |
| --- | --- | --- | --- |
| `darwin-aarch64` | `HGOJ_3.16.0_aarch64.dmg` | 可重定位 GCC 14（arm64）+ LLVM `clangd`/`clang-format` + `python-build-standalone` + Temurin 21 + Go 1.24 + Rust 1.85 | 复用系统 Xcode CLT（`MacOSX.sdk`、`ld`、`lldb-dap`），**不打包 Apple SDK** |
| `darwin-x86_64` | `HGOJ_3.16.0_x64.dmg` | 同上（x86_64 架构独立构建） | 同上 |
| `windows-x86_64` | `HGOJ_3.16.0_x64-setup.exe` | WinLibs MinGW-w64 GCC 14.2 + GDB 16.3 + LLVM `clangd` + `python-build-standalone` + Temurin 21 + Go 1.24 + Rust 1.85（gnu target） | WebView2 Runtime（Win11 自带），编译器零外部依赖 |
| `linux-x86_64` | `HGOJ_3.16.0_amd64.AppImage` / `.deb` | Ubuntu 22.04 glibc 基线 GCC 14.2 + GDB 16.3 + LLVM `clangd` + `python-build-standalone` + Temurin 21 + Go 1.24 + Rust 1.85 | WebKitGTK 4.1，编译器零外部依赖 |

---

## 3. 清单契约（`resources/toolchains/manifest.json`）

```json
{
  "schema": 1,
  "arch": "darwin-aarch64",
  "packs": {
    "gcc": {
      "version": "14.2.0",
      "judge_version": "14.2.0",
      "license": "GPL-3.0-or-later WITH GCC-exception-3.1",
      "source_url": "https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/",
      "entries": {
        "gcc": "gcc/bin/gcc",
        "g++": "gcc/bin/g++",
        "clangd": "gcc/bin/clangd",
        "clang-format": "gcc/bin/clang-format"
      },
      "checksums": {
        "gcc/bin/gcc": "<sha256>",
        "gcc/bin/g++": "<sha256>",
        "gcc/bin/clangd": "<sha256>"
      }
    }
  }
}
```

---

## 4. 开源许可与合规声明

- **GNU GCC / libstdc++**：GPLv3 with GCC Runtime Library Exception 3.1（源码获取：`https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/`）。
- **GNU GDB**：GPLv3（源码获取：`https://ftp.gnu.org/gnu/gdb/`）。
- **LLVM (`clangd` / `clang-format`)**：Apache-2.0 WITH LLVM-exception。
- **CPython**：PSF-2.0；**ruff**：MIT；**debugpy**：MIT。
- **Eclipse Temurin OpenJDK**：GPLv2 with Classpath Exception；**Eclipse JDT.LS**：EPL-2.0。
- **Go / gopls / Delve**：BSD-3-Clause / MIT。
- **Rust / rust-analyzer**：MIT OR Apache-2.0。
