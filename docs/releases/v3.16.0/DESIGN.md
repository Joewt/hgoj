# HGOJ v3.16.0 技术设计文档（DESIGN）：桌面工作台、内置工具链与调试

> 对应需求：[PRD](PRD.md) ｜ 实施步骤：[TASKS](TASKS.md) ｜ [DAP 实测](DAP-PROBE.md) ｜ 前置版本：[v3.15.0 DESIGN](../v3.15.0/DESIGN.md)
> 一句话：在 v3.15.0 的 Tauri 回环代理与本地 `HttpOnly` Cookie 鉴权之上，新增三条本地 WS 通道（PTY / LSP / DAP），并把 **5 套工具链包（覆盖 6 种判题语言，C/C++ 三平台统一 GCC 14）** 随分架构安装包分发，且实现外壳更新与工具链解耦。

---

## 0. 前提与已定决策

v3.15.0 已解决同源代理、设备授权、本地代理 Cookie 鉴权与桌面集成，本版本**只做加法，不改后端契约**：

| 决策 | 内容 |
| --- | --- |
| D1 | 工作台是独立窗口（第二个 `WebviewWindow`），与主窗口共享同一回环代理、本地代理 Cookie 与上游会话；支持公开题与比赛题双入口 |
| D2 | 断点调试必须覆盖全部 6 种判题语言（C / C++ / Python / Java / Go / Rust） |
| D3 | 全量内置安装包（选项 B），**macOS 按 `aarch64` / `x64` 独立打包**（非 universal，单包压缩 ≤ 1.1 GB），且后续小版本更新支持外壳与工具链解耦 |
| D4 | **C/C++ 编译器三平台统一为 GCC 14**（原生支持 `<bits/stdc++.h>` 与 `libstdc++`）；macOS 复用系统 Xcode CLT 提供 SDK、`ld` 与 `lldb-dap` |
| D5 | 内置终端（PTY + xterm.js） |
| D6 | 比赛期间允许本地运行/调试，严格遵守防隐藏题与比赛语言白名单 |

---

## 1. 架构总览

### 1.1 组件关系

```text
┌──────────────────────── HGOJ Desktop（单进程）──────────────────────────────┐
│                                                                             │
│  主窗口（http://127.0.0.1:P/）         工作台窗口（同一 origin）              │
│   └ 题面/比赛/提交/榜单                └ /workbench/problem/:id             │
│         │                                /workbench/contest/:cid/:label     │
│         │  BroadcastChannel 同步主题/语言/提交刷新     │                     │
│         └──────────────┬──────────────────────────────┘                     │
│                        │ HTTP /api/*         │ WS /desktop/ws/{pty,lsp,dap} │
│                        ▼                     ▼                              │
│              ┌──────────────────────────────────────────┐                   │
│              │ axum 回环服务器（127.0.0.1:随机端口）      │                   │
│              │  校验 hgoj_desktop_auth Cookie + Origin   │                   │
│              │  /api/*        → 反代（上游 hgoj_sid）    │                   │
│              │  /desktop/ws/* → 本地子进程通道            │                   │
│              └───────────────┬──────────────────────────┘                   │
│                              │ spawn / stdio / pty                          │
│              ┌───────────────▼──────────────────────────┐                   │
│              │ 5 套工具链包（覆盖 6 种判题语言）           │                   │
│              │  gcc-14 + clangd (+ gdb 或系统 lldb-dap)  │                   │
│              │  python + pylsp + ruff + debugpy         │                   │
│              │  jdk-21 + jdtls + java-debug             │                   │
│              │  go + gopls + dlv                        │                   │
│              │  rustc + cargo + rust-analyzer + rust-src│                   │
│              └──────────────────────────────────────────┘                   │
└─────────────────────────────────────────────────────────────────────────────┘
```

### 1.2 为什么用 WebSocket 而不是 Tauri IPC

| 需求 | Tauri IPC（invoke/emit） | 本地 WebSocket |
| --- | --- | --- |
| PTY 高频二进制流 | 需 base64，开销大 | 原生二进制帧 |
| LSP/DAP 双向长连接 | 事件机制要自己配对请求 id | 天然双向、天然多路 |
| 背压 | 无标准背压 | TCP 背压 |
| 鉴权复用 | 另一套 | 直接复用 v3.15.0 `hgoj_desktop_auth` Cookie + Origin |

### 1.3 WS 握手与鉴权

- 路径：`/desktop/ws/pty`、`/desktop/ws/lsp`、`/desktop/ws/dap`；
- **升级握手鉴权**：HTTP Upgrade 阶段复用 v3.15.0 的本地鉴权中间件——校验 `Cookie: hgoj_desktop_auth`（常量时间比较）+ `Origin == http://127.0.0.1:<port>`，不通过直接返回 `403` 拒绝升级；
- **首帧会话初始化**：连接建立后前端发送 JSON 控制帧：
  ```json
  {"type":"init","session":"lsp-cpp","workspace":"p-1-a-plus-b"}
  ```
  校验 `session` 白名单与合法工作区目录后回 `{"type":"ready"}`，非法则以 `1008` 关闭；
- 同一工作区同一语言只允许一个活跃 LSP 会话。

---

## 2. 进程模型与防跑炸本机保护

### 2.1 生命周期

| 进程 | 启动时机 | 结束时机 |
| --- | --- | --- |
| 编译器（`gcc`/`g++`/`javac`/`go`/`rustc`） | 点编译/运行/调试 | 进程退出或 30 s 超时强杀 |
| 被运行的程序 | 点运行/调试 | 退出、超时、超内存/进程数、用户停止 |
| LSP（`clangd`/`pylsp`/`gopls`/`rust-analyzer`/`jdtls`） | 切换到该语言且 LSP 开启 | 切换语言、空闲 10 分钟、窗口关闭 |
| DAP 适配器（`gdb`/`lldb-dap`/`debugpy`/`dlv`/`jdtls`） | 开始调试 | 会话结束、窗口关闭 |
| 终端 shell | 打开终端页签 | 关闭标签、窗口关闭、应用退出 |

### 2.2 进程组回收与资源硬限

- **Unix（macOS / Linux）**：
  - `process_group(0)` 建立独立进程组，停止/超时时 `kill(-pgid, SIGTERM)`，2 s 后 `SIGKILL`；
  - 对被运行程序施加 `RLIMIT_NPROC`（按语言设定，如 C/C++/Rust 为 16、JVM/Go 放宽）防止 fork 炸弹；
  - 后台 100 ms 采样进程组 RSS 总和，超出内存上限（默认 512 MB，可配 128 MB–2 GB）立即强杀并标注 `MLE (Local Limit)`。
- **Windows**：
  - 使用 Job Object（`CreateJobObject` + `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` + `JOB_OBJECT_LIMIT_JOB_MEMORY` + `JOB_OBJECT_LIMIT_ACTIVE_PROCESS`），一次收口进程树回收、防内存打爆与防 fork 炸弹。
- **孤儿清理**：记录 `<app_data>/sessions.json`（pid、pgid、类型、启动时间），应用启动时扫描并清理上次异常退出的残留进程。

### 2.3 运行限制与编码统一

| 项 | 值 |
| --- | --- |
| 运行超时 | 默认 5 s（1–30 s 可配） |
| 内存上限 | 默认 512 MB（128 MB–2 GB 可配） |
| 输出上限 | stdout / stderr 各 256 KB，超出截断并标记 |
| 临时目录 | `<app_data>/tmp/run-<uuid>/`，退出即删 |
| 编译器超时 | 30 s |
| 并发 | 同一工作区同时只允许 1 个运行/调试 |
| 编码统一 | 全平台强制 UTF-8：Windows 编译追加 `-finput-charset=UTF-8`、Python 注入 `PYTHONUTF8=1`、Java `-encoding UTF-8`、PowerShell 默认 UTF-8 |

---

## 3. 工具链打包（三平台统一 GCC 14 + macOS 分架构）

### 3.1 目录布局（5 套工具链包覆盖 6 种判题语言）

```text
resources/toolchains/
├── manifest.json                  # 各包版本、架构、关键文件 sha256、入口路径
├── gcc/                           # C + C++（统一 GCC 14）
│   ├── bin/{gcc,g++,clangd,clang-format[,gdb]}
│   ├── lib/ & libexec/ & include/ # 可重定位 libstdc++ / gmp / mpfr / mpc / isl
│   └── share/lldb-libstdcxx.py    # macOS lldb-dap 调试 libstdc++ 容器摘要脚本
├── python/
│   ├── bin/{python3,ruff}         # CPython 3.13 + ruff（格式化）
│   └── lib/{pylsp,debugpy}/
├── java/
│   ├── jdk-21/
│   ├── jdtls/
│   └── java-debug/
├── go/
│   ├── go/bin/go
│   └── bin/{gopls,dlv}
└── rust/
    ├── bin/{rustc,cargo,rustfmt,rust-analyzer}
    └── lib/rustlib/{target,src}/
```

运行时查找顺序：`HGOJ_TOOLCHAIN_DIR`（机房离线目录）→ `<app_data>/toolchains/<pack>/<version>/`（独立更新目录）→ 安装包内只读 `resources/toolchains/`。

### 3.2 版本与编译参数对齐（以 `language.rs` 和判题镜像为准）

| 判题语言 | 判题机版本 | 桌面内置版本 | 桌面默认编译标准（对齐 `language.rs`） |
| --- | --- | --- | --- |
| C (`LANG_C`) | gcc 14.2.0 | **GCC 14.2.x** | `gcc -std=c11 -Wall -lm -DONLINE_JUDGE`（调试加 `-g -O0`） |
| C++ (`LANG_CPP`) | g++ 14.2.0 | **G++ 14.2.x**（含 `<bits/stdc++.h>` + `libstdc++`） | `g++ -std=c++17 -Wall -DONLINE_JUDGE`（调试加 `-g -O0`） |
| Python (`LANG_PYTHON`) | Python 3.13.5 | CPython 3.13.x + `pylsp` + `ruff` + `debugpy` | `python3 -I` |
| Java (`LANG_JAVA`) | OpenJDK 21.0.x | Temurin 21.0.x + `jdtls` + `java-debug` | `javac -encoding UTF-8 Main.java` / `java -DONLINE_JUDGE=true Main` |
| Go (`LANG_GO`) | go 1.24.4 | go 1.24.x + `gopls` + `dlv` | `go build` |
| Rust (`LANG_RUST`) | rustc 1.85.1 | rustc 1.85.x + `rust-std` + `rust-src` + `rust-analyzer` | `rustc --edition 2021`（调试加 `-g`） |

### 3.3 各平台 C/C++ 工具链策略（关键修订）

| 平台 | C/C++ 编译器与标准库 | 调试器 | 系统依赖与说明 |
| --- | --- | --- | --- |
| **macOS (`aarch64` / `x64` 独立包)** | 可重定位 **GCC 14**（`gcc-14`/`g++-14` + `libstdc++` + `<bits/stdc++.h>`）+ 独立 `clangd`/`clang-format` | 复用系统 CLT 自带 **`lldb-dap`** | **不打包 Apple `MacOSX.sdk`**（遵守 Xcode SLA）；编译时通过 `xcrun --show-sdk-path` 传 `--sysroot`；未装 CLT 时工作台一键引导 `xcode-select --install` |
| **Windows (`x64`)** | **MinGW-w64 (GCC 14 + `libstdc++` + `<bits/stdc++.h>`)** + `clangd`/`clang-format` | 内置 **`gdb --interpreter=dap`** | 零外部依赖；不内置 MSVC（许可原因） |
| **Linux (`x64`)** | 可重定位 **GCC 14**（`gcc`/`g++` + `libstdc++`）+ `clangd`/`clang-format` | 内置 **`gdb --interpreter=dap`** | 基于 Ubuntu 22.04 glibc 基线构建，零外部依赖 |

> **GPLv3 许可合规**：GCC 遵循 GPLv3（运行库带 GCC Runtime Library Exception，不传染用户编译出的代码或 HGOJ 本身）。桌面端「关于 → 开源许可」与下载页需明确列出 GCC / GDB 版本并提供对应上游源码包获取链接。

### 3.4 单架构体积预算（不含跨架构重复打包）

| 包 | 内容 | 估算（未压缩） |
| --- | --- | --- |
| `gcc` | 可重定位 GCC 14 + `libstdc++` + `clangd` + `clang-format`（Win/Linux 含 `gdb`） | 260–340 MB |
| `python` | CPython 3.13 + `pylsp` + `ruff` + `debugpy` | 75 MB |
| `java` | Temurin JDK 21（裁剪 `jmods`/demo）+ `jdtls` + `java-debug` | 250 MB |
| `go` | go 1.24 + `gopls` + `dlv` | 180 MB |
| `rust` | rustc + std + cargo + rustfmt + rust-analyzer + rust-src | 340 MB |
| **单架构合计** | | **≈ 1.1–1.2 GB**（压缩后 **0.65–0.90 GB**，留足 ≤ 1.1 GB 余量） |

> 注：相比原方案的“macOS universal + 内置全套 LLVM（420 MB）”，拆分为 `aarch64.dmg` / `x64.dmg` 并复用系统 CLT 的 SDK 与 `lldb-dap` 后，macOS 单包体积下降过半且完全合规。

### 3.5 签名、公证与外壳/工具链解耦更新

- **macOS**：`aarch64` 与 `x64` 分别构建；脚本遍历包内所有 Mach-O（可执行文件与 `*.dylib`）执行 hardened runtime 签名（含正确 entitlements）→ 签名 `.app` → 打包 `.dmg` → `notarytool submit --wait` → `stapler staple`；CI 超时放宽至 45 分钟。
- **Windows**：逐个 `.exe`/`.dll` 签名（SHA-256 + 时间戳），NSIS 安装包再签一次。
- **Linux**：发布 `AppImage` / `.deb` 与 `SHA256SUMS`。
- **分发托管**：全部托管于独立对象存储（如 Cloudflare R2 `https://downloads.hgoj.ac/desktop/` + GitHub Releases），与 v3.15.0 同源，不走 Cloudflare Worker 静态目录。
- **双轨解耦更新**：
  1. **首次安装 / 大版本全量包**：下载完整安装包（≤ 1.1 GB，含 5 套工具链，支持机房离线安装）；
  2. **外壳轻量更新（PATCH / 前端更新）**：Tauri updater 仅更新约 **20 MB** 的主程序壳，首次安装时或在更新前将/保留工具链定位在独立目录（或 macOS/Win 升级钩子保留既有 `toolchains/`），避免修一个前端 bug 重下 1 GB；
  3. **单语言工具链更新**：通过 `toolchains.json` 按语言包下载 → sha256 校验 → 原子切换至 `<app_data>/toolchains/<pack>/<version>/`，不破坏安装包代码签名。

---

## 4. LSP 桥

### 4.1 传输层

- Rust 侧 spawn 语言服务器，接管 stdin/stdout；
- Rust 负责 LSP `Content-Length` 分帧，每条 JSON 作为一条 WS 文本帧发给前端，直接对接 `@codemirror/lsp-client` Transport。

### 4.2 语言服务器配置

| 语言 | 命令 | 关键参数与辅助生成 |
| --- | --- | --- |
| C / C++ | `gcc/bin/clangd` | `--background-index`、`--clang-tidy=false`、`--header-insertion=never`、**`--query-driver=<bundled_gcc_dir>/bin/*`**；工作区自动生成 `compile_commands.json`（C 用 `-std=c11 -DONLINE_JUDGE`，C++ 用 `-std=c++17 -DONLINE_JUDGE`，macOS 附带 `--sysroot=<CLT_SDK>`） |
| Python | `python/bin/pylsp` | 格式化独立调用 `python/bin/ruff format -`（与 PRD FR-4 一致） |
| Java | `java/jdtls` | `-data <workspace>/.hgoj/jdtls-data`、`-configuration`；首次索引展示进度条 |
| Go | `go/bin/gopls` | 默认；工作区缺 `go.mod` 时自动生成最小 `go.mod` |
| Rust | `rust/bin/rust-analyzer` | `--no-log-buffering`；工作区 `.hgoj/` 自动生成最小 **`rust-project.json`**（显式指向内置 `rust-src` sysroot、当前 `main.rs` 与 `edition: "2021"`），避免单文件模式丢失标准库补全 |

### 4.3 生命周期

切换语言关闭旧服务器（SIGTERM → 5 s 后 SIGKILL）；空闲 10 分钟自动关闭；崩溃自动重启一次，再失败禁用并提示。

---

## 5. DAP 桥

### 5.1 适配器矩阵（覆盖 6 语言）

客户端实现见 `desktop/hgoj-debug/`（已实测 `lldb-dap 21.0.0` 与 `gdb 16.3`，见 [DAP-PROBE.md](DAP-PROBE.md)）：

| 语言 | 适配器 | 传输 | 编译/运行要求 |
| --- | --- | --- | --- |
| C / C++（Windows & Linux） | `gdb --interpreter=dap` | stdio | `gcc/g++ -g -O0` |
| C / C++（macOS） | 系统 CLT `lldb-dap` | stdio | `gcc-14/g++-14 -g -O0` + 加载 `lldb-libstdcxx.py` |
| Rust（Windows & Linux） | `gdb --interpreter=dap` | stdio | `rustc --edition 2021 -g` |
| Rust（macOS） | 系统 CLT `lldb-dap` | stdio | `rustc --edition 2021 -g` |
| Python | `debugpy` | stdio | `python -m debugpy.adapter` |
| Go | `dlv dap` | stdio / socket | `dlv dap --listen=127.0.0.1:0` |
| Java | `jdtls` + `java-debug` | socket | jdtls 加载 `java-debug` 插件，失败可降级为“运行不调试” |

### 5.2 实测协议差异与 M0 补充验证

已落地到 `hgoj-debug` 的 4 项协议差异：
1. `lldb-dap` 的 `initialized` 在 `launch` 后才发，客户端做 2 s 宽容等待；
2. `gdb` 的 `launch` 响应等首次停止才回，`launch`/`configurationDone` 非阻塞发送后直接等 `stopped`；
3. 断点初始 `verified=false` 属常态，需监听 `breakpoint` 事件更新；
4. `lldb-dap` 返回寄存器 scope，变量面板需过滤。

**M0 必须补做两项实机验证（各 0.5 人日）**：
1. **macOS `g++-14` + `lldb-dap` + `clangd --query-driver` 联调**：验证 `<bits/stdc++.h>` 补全、`-g -O0` 命中断点、`std::string`/`std::vector` 展开可读性；
2. **Windows 真机 `MinGW-w64 gcc-14` + `gdb --interpreter=dap`**：验证盘符路径（`C:\...`）、`\r\n`、UTF-8 中文输出与 `.gdbinit` 隔离（传 `-nx` 参数）。

---

## 6. 终端

- Rust 侧：`portable-pty` 0.9（Unix `openpty` / Windows `ConPTY`），自动把内置工具链 `bin/` 注入子进程 `PATH` 前部，Windows 启动默认切换 UTF-8；
- 前端：`@xterm/xterm` + `@xterm/addon-fit` + `@xterm/addon-web-links`；多标签每标签一条 WS；
- 安全：粘贴含 `\r`/控制字符二次确认；关闭窗口回收整个进程组/Job Object。

---

## 7. 工作台前端

### 7.1 双入口路由与窗口协作

- 新路由（`meta.desktopOnly = true`，Web 端守卫重定向回对应题面页）：
  - `/workbench/problem/:problemId` → `GET /api/v1/problems/{id}`
  - `/workbench/contest/:contestId/:label` → `GET /api/v1/contests/{cid}/problems/{label}`（严守防隐藏题红线）
- Tauri 命令 `open_workbench({ kind: 'problem', problemId } | { kind: 'contest', contestId, label })`：
  - 按 `workbench-p-{id}` / `workbench-c-{cid}-{label}` 去重窗口；
  - 新窗口共享同一回环端口、本地代理 Cookie 与上游会话；
  - 主窗口登出或切换 `upstream` 时，Rust 侧广播/关闭全部工作台窗口；
  - 同源 `BroadcastChannel('hgoj-desktop')` 同步主题切换、语言切换与提交成功刷新。

### 7.2 组件树与状态

```text
WorkbenchView
├── ContestBanner           # 仅比赛模式显示"本地结果不代表最终评测结果"
├── WorkbenchToolbar        # 运行/编译/调试/提交/主文件标识/布局/语言（比赛按白名单过滤）
├── SplitPane (horizontal)
│   ├── ProblemPanel        # MarkdownView + 样例一键填入 + 远端提交结果（支持 is_masked）
│   └── EditorArea
│       ├── FileTabs        # 多文件标签 + 主提交文件角标
│       └── CodeMirrorEditor（lsp + 诊断 + 断点槽）
└── BottomPanel (tabs)
    ├── TestPanel           # 用例、stdin、stdout/stderr、耗时/内存、逐行 diff
    ├── TerminalPanel       # xterm 多标签
    ├── DebugPanel          # 变量树/调用栈/监视/断点列表/控制台
    └── ProblemsPanel       # LSP 诊断 + 编译错误跳转
```

- i18n：新增命名空间 `workbench`（`zh-CN` / `en-US` 同步，约 70 键），遵循 `pnpm i18n:check` 与 `pnpm style:check`。

---

## 8. 工作区与文件

- 目录：`<app_data>/workspaces/p-{problemId}-{slug}/` 或 `c-{contestId}-{label}/`，内部 `.hgoj/` 存放 `meta.json`、`compile_commands.json`、`rust-project.json` 等元数据；
- 自动保存 500 ms 防抖（原子写）；`notify` 监听外部修改；删除进系统回收站；
- 所有文件操作规范化路径后强制校验前缀位于 `<app_data>/workspaces/` 内，严防路径穿越。

---

## 9. 打包、分发与测试

### 9.1 产物矩阵

| 平台 | 产物 | 估算体积（压缩后） |
| --- | --- | --- |
| macOS Apple Silicon | `HGOJ_3.16.0_aarch64.dmg` | 0.7–0.9 GB |
| macOS Intel | `HGOJ_3.16.0_x64.dmg` | 0.7–0.9 GB |
| Windows x64 | `HGOJ_3.16.0_x64-setup.exe` | 0.75–0.95 GB |
| Linux x64 | `HGOJ_3.16.0_amd64.AppImage` / `.deb` | 0.75–0.95 GB |
| 后续外壳 PATCH 包 | `*_shell_update.*` | ≤ 25 MB |

### 9.2 测试与版本门禁

- 复用 v3.15.0 的 **5 处版本一致性断言**；
- 新增 CI 断言：工具链 `manifest.json` 的语言版本、编译标准与 `backend/crates/domain/src/language.rs` 一致；
- Rust 单元/集成测试覆盖：LSP/DAP 分帧、WS 本地 Cookie 鉴权、工作区路径校验、超时+内存/进程组回收、manifest 校验；
- 前端 Vitest 覆盖：工作台状态机、比赛题路由与语言白名单过滤、主提交文件 `#include` 预警、旧草稿迁移；
- E2E 自动脚本覆盖全部 6 种语言编译/运行/调试。

---

## 10. 演进路线（与 v3.15.0 统一）

- **v3.17.0**：离线题库（`/api/v1/problems/{id}/bundle`，隐藏测试点永不下发）+ 工作台调试增强（条件断点、多线程视图、自定义编译参数模板）；
- **v3.18.0**：远程工作区（SSH/容器）——与"判题远端"解耦；可选 LSP inlay hints / 代码片段库。

---

## 11. 评审记录

| 日期 | 结论 |
| --- | --- |
| 2026-12-07 | 明确独立窗口、断点、全量内置、终端、比赛放行 |
| 2026-12-07 | 需求/架构交叉审阅修订：① C/C++ 三平台统一 GCC 14（原生支持 `<bits/stdc++.h>`，对齐判题机 C11/C++17 标准），macOS 复用系统 CLT 的 SDK 与 `lldb-dap`；② 坚持全量内置但 macOS 拆分为 `aarch64` / `x64` 独立包且外壳与工具链更新解耦；③ 补齐比赛隐藏题双入口工作台、多文件/单文件提交边界、内存/进程数防跑炸保护、Windows UTF-8、Rust 调试验收与 `rust-project.json`、`ruff format` 统一及快捷键冲突修复 |
