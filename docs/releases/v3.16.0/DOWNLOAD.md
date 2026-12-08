# HGOJ Desktop v3.16.0 下载、架构选择与校验指引

> **v3.16.0（桌面工作台）** 采用 **全量内置工具链 + macOS 分架构独立打包 + 外壳与工具链解耦更新** 方案：安装包内已完整内置 HGOJ 全部 6 种判题语言（C / C++ / Python / Java / Go / Rust）对应的 5 套工具链包（C/C++ 三平台统一 GCC 14），开箱即用；后续日常版本升级仅下载约 15–25 MB 纯外壳增量包，工具链通过 `toolchains.json` 按语言包独立更新。

---

## 1. 安装包选择矩阵（4 个独立架构目标）

| 平台与架构 | 产物文件名模式 | 体积预算（压缩） | 如何确认本机架构 |
| --- | --- | --- | --- |
| **macOS Apple Silicon（M1–M4）** | `HGOJ-Desktop_*_aarch64.dmg` | ≤ 1.1 GB | 终端运行 `uname -m` 返回 `arm64`（或「关于本机」显示 Apple M 系列芯片） |
| **macOS Intel** | `HGOJ-Desktop_*_x64.dmg` | ≤ 1.1 GB | 终端运行 `uname -m` 返回 `x86_64` |
| **Windows 10 / 11 (x64)** | `HGOJ-Desktop_*_x64-setup.exe` | ≤ 1.1 GB | 设置 → 系统 → 系统信息 →「64 位操作系统，基于 x64 的处理器」 |
| **Linux (x64)** | `HGOJ-Desktop_*_amd64.AppImage` / `.deb` | ≤ 1.1 GB | 终端运行 `uname -m` 返回 `x86_64` |

> [!IMPORTANT]
> **为什么 macOS 拆分为 `aarch64` 与 `x64` 两个独立安装包？**
> 全量工具链（GCC 14 / JDK 21 / Go / Rust / Python）体积较大，若打成 Universal 双架构合并包会使体积翻倍至 ~2.2 GB；拆分后每个用户只需下载自己芯片对应的单架构包，下载体积减半。

---

## 2. macOS 前置说明（Xcode Command Line Tools）

- macOS 安装包已内置 GCC 14（支持 `#include <bits/stdc++.h>`，与远端 Debian 判题机 GCC 14.2 对齐），但受 Apple SDK 许可约束，不随安装包分发 `MacOSX.sdk`、系统链接器 `ld` 与 `lldb-dap`。
- 首次进入 C/C++/Rust 工作台时，若未检测到系统 CLT，应用会在「工具链」弹窗中提示并支持一键触发安装；也可手动在终端执行：

```bash
xcode-select --install
```

---

## 3. 机房 / 内网离线部署（`HGOJ_TOOLCHAIN_DIR`）

- 校园机房或离线环境可将预置的 5 套工具链目录挂载到共享盘或本机固定路径，并通过环境变量指定优先查找目录（优先级：`HGOJ_TOOLCHAIN_DIR` > 用户数据目录可写更新包 > 安装包内置副本）：

```bash
# macOS / Linux
export HGOJ_TOOLCHAIN_DIR=/opt/hgoj/toolchains

# Windows (PowerShell)
$env:HGOJ_TOOLCHAIN_DIR = "D:\hgoj\toolchains"
```

- 也可在 **设置 → 工作台与本地运行偏好 → 工具链解耦更新清单地址** 中指向内网镜像的 `toolchains-<arch>.json`（支持 `http://`、`https://` 或 `file://` 本地镜像路径）。

---

## 4. SHA-256 校验和验证

每次正式发版均在 GitHub Release 与下载站附带对应架构的 `SHA256SUMS-<target>.txt` 与 `toolchains-<arch>.json`：

```bash
# macOS / Linux
shasum -a 256 -c SHA256SUMS-aarch64-apple-darwin.txt

# Windows (PowerShell)
Get-FileHash .\HGOJ-Desktop_*_x64-setup.exe -Algorithm SHA256
```

---

## 5. 开源许可与源码声明（GPLv3 等）

HGOJ Desktop 内置的工具链包含遵循 GNU GPLv3 及相关开源许可协议的上游组件，均在应用内 **「工作台 → 工具链」** 与 **「设置 → 工作台与本地运行偏好」** 面板提供源码获取入口：

| 工具链包 | 覆盖语言 | 上游许可协议 | 对应版本源码获取地址 |
| --- | --- | --- | --- |
| `gcc`（GCC 14 + clangd / clang-format + GDB） | C / C++ | `GPL-3.0-or-later WITH GCC-exception-3.1` / `Apache-2.0 WITH LLVM-exception` | https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/ · https://ftp.gnu.org/gnu/gdb/ |
| `python`（CPython 3.13 + pylsp + ruff + debugpy） | Python | `PSF-2.0` / `MIT` | https://www.python.org/downloads/source/ |
| `java`（Eclipse Temurin JDK 21 + jdtls + java-debug） | Java | `GPL-2.0-only WITH Classpath-exception-2.0` / `EPL-2.0` | https://adoptium.net/ |
| `go`（Go 1.24 + gopls + Delve） | Go | `BSD-3-Clause` / `MIT` | https://go.dev/dl/ |
| `rust`（rustc 1.85 + rust-analyzer + rustfmt） | Rust | `MIT OR Apache-2.0` | https://www.rust-lang.org/ |
