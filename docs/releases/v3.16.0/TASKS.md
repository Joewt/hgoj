# HGOJ v3.16.0 实施清单（TASKS）：桌面工作台

> 目标：独立工作台窗口（公开题 + 比赛题双入口）+ **6 种判题语言 / 5 套全量内置工具链包（C/C++ 三平台统一 GCC 14）** + LSP 补全 + DAP 断点调试 + 内置终端。
> 边界：**判题仍在远端**；相对 v3.15.0 **不改后端契约**；工作台路由仅桌面端开放；macOS 分 `aarch64` / `x64` 独立打包，外壳与工具链更新解耦。
> 图例：每项含「文件 / 验收 / 依赖 / 估时（人日）」。

---

## Phase 0 决策与可行性验证（约 4 人日）

- [x] **T0.1 形态决策与审阅拍板** — 独立窗口、6 语言断点调试、三平台统一 GCC 14、全量内置 + macOS 分架构独立包 + 外壳/工具链更新解耦、终端、比赛放行
- [x] **T0.2 调试链路基础可行性**（1.0）— 同一 DAP 客户端跑通 `lldb-dap 21.0.0`（macOS）与 `gdb 16.3`（容器，等价 Windows/Linux 路线）；产出 `desktop/hgoj-debug` 与 [DAP-PROBE.md](DAP-PROBE.md)
- [x] **T0.4 DAP 桥原型**（1.5）— `hgoj-debug`：分帧、请求配对、事件队列、非阻塞 launch、寄存器 scope 过滤
- [ ] **T0.2b macOS `g++-14` + `lldb-dap` + `clangd --query-driver` 联调验证**（0.5）
  - 内容：验证 `g++-14 -std=c++17 -g -O0`（含 `#include <bits/stdc++.h>`）在系统 `lldb-dap` 下断点/单步/`std::string`/`std::vector` 展示（含 `lldb-libstdcxx.py`），及 `clangd --query-driver` 补全
  - 验收：实测日志追加至 `DAP-PROBE.md`
- [ ] **T0.2c Windows 真机 `MinGW-w64 gcc-14` + `gdb --interpreter=dap` 复验**（0.5）
  - 内容：验证盘符路径、`\r\n`、中文 UTF-8 输出、`-nx` 屏蔽 `.gdbinit`、`cwd` 处理
  - 验收：实测日志追加至 `DAP-PROBE.md`
- [x] **T0.3 工具链选型与版本对齐清单**（0.5）
  - 内容：锁定 GCC 14 / CPython 3.13 + `ruff` / Temurin JDK 21 / Go 1.24 / Rust 1.85 具体版本、下载源、sha256 与 GPLv3 源码声明链接
  - 验收：`docs/releases/v3.16.0/toolchains.md` 落盘且与 `language.rs` 对齐（已完成）

---

## Phase 1 工具链打包、重定位与签名（约 13 人日，风险最高，先做）

- [x] **T1.1 可重定位工具链拉取与裁剪脚本**（3.5）`desktop/scripts/fetch-toolchains.sh`
  - 内容：按架构（`darwin-aarch64` / `darwin-x64` / `windows-x64` / `linux-x64`）下载、校验、裁剪 5 套包（GCC 14 + `clangd`/`clang-format`、Python + `ruff`、JDK 21 + `jdtls`、Go、Rust）；macOS 重定位 GCC 14 动态库 `rpath`（不打包 Apple SDK）
  - 验收：脚本与基线 `resources/toolchains/manifest.json`、`lldb-libstdcxx.py` 已落盘（全量二进制镜像拉取与体积实测待 CI 发布矩阵执行）
- [x] **T1.2 manifest、惰性校验与 macOS CLT 检测**（1.5）`toolchains/manifest.json`、`ToolchainManager`
  - 内容：关键可执行文件 sha256 惰性校验；损坏修复入口；macOS 启动/进 C/C++ 工作台检测 `xcrun --show-sdk-path` 与 `lldb-dap`，缺失时一键拉起 `xcode-select --install`
  - 验收：`desktop/hgoj-tauri/src/toolchains.rs` 单测覆盖正常校验与篡改检测，提供一键修复与云端降级标识
- [ ] **T1.3 macOS 分架构逐文件签名与公证**（3.0）`desktop/scripts/sign-macos.sh`（脚本与 CI 钩子已就绪，待配置 Apple Developer 签名凭证并执行 `spctl`/`notarytool` 实测）
  - 内容：分别对 `aarch64` 与 `x64` 遍历 Mach-O 签名 → app 签名 → dmg → `notarytool` → `stapler`
  - 验收：`spctl --assess` 与 `codesign --verify --deep --strict` 在双架构包均通过
- [ ] **T1.4 Windows 逐文件签名与安装器**（2.0）`desktop/scripts/sign-windows.ps1`（脚本与 CI 钩子已就绪，待配置代码签名证书并在 Windows 真机验证）
  - 验收：SmartScreen 无"未知发布者"；安装目录含全部 5 套工具链包
- [ ] **T1.5 Linux 打包与依赖检查**（1.0）AppImage / deb；`ldd` 检查不得依赖宿主缺失库
  - 验收：Ubuntu 22.04 干净容器中 6 语言均可编译运行
- [ ] **T1.6 CI 缓存与构建时间**（2.0）以 manifest 哈希缓存工具链，构建 ≤ 30 min/架构
  - 验收：二次构建命中缓存
- 阶段 DoD：4 个目标安装包产出，干净环境（macOS 装 CLT 后）6 语言验证全绿

---

## Phase 2 本地通道与进程管理（约 15.5 人日）

- [x] **T2.1 WS 骨架与本地代理 Cookie 鉴权**（2.0）`server.rs`、`ws.rs`
  - 内容：新增 `/desktop/ws/{pty,lsp,dap}`；Upgrade 阶段复用 v3.15.0 `hgoj_desktop_auth` Cookie + Origin 校验；首帧 `init` 会话白名单与工作区路径校验
  - 验收：`tests/proxy.rs` 验证无 Cookie 升级返回 403，合法请求按通道协议进入 `ready`
- [x] **T2.2 进程管理器与防跑炸本机保护**（3.5）`process.rs`
  - 内容：Unix 独立进程组 + RSS 轮询内存上限（默认 512 MB）；超时强杀、输出 256 KB 截断、`sessions.json` 启动孤儿清理
  - 验收：`process::tests::run_bounded_command_kills_infinite_loop_on_timeout` 通过
- [x] **T2.3 编译/运行引擎（对齐 `language.rs` 与 UTF-8）**（2.5）`runner.rs`
  - 内容：6 语言编译/运行模板（C11 / C++17 / Rust 2021 / `-DONLINE_JUDGE`；macOS 注入 `--sysroot`；Windows 强制 UTF-8）、临时目录、退出码/耗时/内存采集、stdin 注入、编译器错误结构化解析
  - 验收：`runner::tests::parses_gcc_and_windows_diagnostics` 通过（6 语言真机矩阵待 T6.3/T6.4 补跑）
- [x] **T2.4 PTY 通道**（3.0）`ws.rs`
  - 内容：`portable-pty` 0.9、自动前置内置工具链 `PATH`、UTF-8 环境变量、读循环、resize、退出事件
- [x] **T2.5 LSP 桥**（2.5）`ws.rs`、`workspace.rs`
  - 内容：`Content-Length` 分帧/解帧、双向转发、自动生成 `compile_commands.json`（C11/C++17）与 `.hgoj/rust-project.json`、`clang-format`/`ruff format`/`gofmt`/`rustfmt` 格式化调用
  - 验收：`ws::tests::content_length_frame_roundtrips_utf8_json` 通过
- [x] **T2.6 DAP 桥落地**（2.0）`ws.rs`、`hgoj-debug`
  - 内容：`hgoj-debug` 重新纳入 workspace 并接入 `/desktop/ws/dap`；编译 `-g -O0` 并按平台启动 `lldb-dap`/`gdb --interpreter=dap`/`debugpy`/`dlv dap`
- 阶段 DoD：三条 WS 通道端到端可用；进程零残留

---

## Phase 3 工作台前端（约 18.5 人日）

- [x] **T3.1 双入口路由与独立窗口**（2.0）
  - 内容：`/workbench/problem/:problemId` 与 `/workbench/contest/:contestId/:label`（`meta.desktopOnly`）；Tauri `open_workbench` 命令与窗口去重；主窗口登出/换服联动关闭；`BroadcastChannel('hgoj-desktop')` 同步主题/语言/提交刷新
- [x] **T3.2 布局与分屏**（2.0）三栏 + 底部面板 + 拖拽 + 尺寸与预设记忆 + 全屏（不与 `F11` 冲突）
- [x] **T3.3 文件树、标签与主提交文件边界**（2.5）新建/重命名/删除（回收站）、脏标记、500ms 自动保存、主提交文件角标与 `#include "..."` 提交前预警
- [x] **T3.4 编辑器增强**（2.5）`WorkbenchEditor.vue`：断点槽（点击/F9）、亮暗主题映射、调试当前行高亮、跳转定位与 `Mod-s` 保存
- [x] **T3.5 LSP 接入**（3.0）`/desktop/ws/lsp` 客户端、诊断推送至问题面板并支持点击跳转、格式化（`wb_format_code`）
- [x] **T3.6 测试面板**（2.0）样例一键填入、自定义 stdin/期望输出、本地编译运行、stdout/stderr/耗时/内存、逐行 diff、云端运行降级切换
- [x] **T3.7 终端面板**（2.0）`WorkbenchTerminal.vue`：多标签 PTY、Ctrl+C、清屏、含换行或控制字符粘贴二次确认与安全提示条
- [x] **T3.8 调试面板**（2.5）`WorkbenchDebugPanel.vue`：启动/继续/单步/停止控制、过滤寄存器后的变量展开树、调用栈、断点列表、监视/求值控制台与关闭前进程提示
- [x] **T3.9 i18n 与样式**（1.0）`workbench` 命名空间中英双语全量同步；严格遵守 `tokens.css` 令牌体系
- 验收：`style:check`（0 error）、`i18n:check`（2112 静态键）、`vue-tsc --noEmit`、`vitest run`（17 文件 / 123 用例）、`vite build` 全绿

---

## Phase 4 集成（约 6 人日）

- [x] **T4.1 公开题与比赛题提交及 SSE**（1.5）工作台内提交（比赛透传 `contest_id`）、SSE 进度、`is_masked` 遮罩提示、`BroadcastChannel` 联动主窗口
- [x] **T4.2 比赛模式横幅与语言白名单**（1.0）顶部常驻「本地结果不代表评测」提示；严格按比赛 `allowed_language_ids` 过滤可选语言，且通过 `/api/v1/contests/{id}/problems/{label}` 加载防隐藏题泄题
- [x] **T4.3 设置页扩展**（1.5）`settings.rs` 新增 `WorkbenchSettings`（默认语言、超时 1–30s、内存 64–4096 MB、LSP 开关、自定义终端 Shell、自定义 `toolchains.json` 清单地址），已接入 `assets/settings.html`、`commands.rs`、`ws.rs` 与 `WorkbenchView.vue`
- [x] **T4.4 旧草稿迁移**（0.5）`localStorage`（`hgoj_draft_{pid}_{langId}`）→ 工作区主文件，一次性导入并提示
- [x] **T4.5 主窗口入口与深链**（1.0）公开题/比赛题详情页工具栏加「打开工作台」按钮（仅桌面端显示）；支持 `hgoj://workbench/problem/{id}` 与 `hgoj://workbench/contest/{cid}/{label}`
- [x] **T4.6 工具链状态与 GPLv3 许可 UI**（0.5）工作台「工具链」对话框展示本地/判题机版本对比、macOS CLT 状态、一键修复与 GCC/GDB 开源源码声明

---

## Phase 5 打包与解耦分发（约 6.5 人日）

- [x] **T5.1 分架构全量安装包组装**（2.0）`tauri.conf.json` 已加入 `resources/toolchains` 与 `ws://127.0.0.1:*` CSP；`.github/workflows/desktop-release.yml` 已拆分 macOS `aarch64-apple-darwin` / `x86_64-apple-darwin` + Win `x64` + Linux `x64`（压缩体积实测待 CI 发布跑通）
- [x] **T5.2 外壳与工具链解耦更新**（2.5）`toolchains.rs` 已实现 `toolchains-<arch>.json` 远端/离线 `file://` 检查、按语言包下载 + SHA-256 严格校验 + 暂存解压完整性复验 + `current`/`backup` 原子切换（失败回滚）、`HGOJ_TOOLCHAIN_DIR` 离线目录与 `wb_check_toolchain_updates`/`wb_update_toolchain_pack` 命令，并接入工作台弹窗与设置页
- [x] **T5.3 发布工作流与独立对象存储**（1.5）4 架构矩阵 `.github/workflows/desktop-release.yml` 与签名/SHA256SUMS/manifest 快照流程已更新
- [x] **T5.4 下载页与校验和**（0.5）已产出 [DOWNLOAD.md](DOWNLOAD.md) 与 [RELEASE_NOTES.md](RELEASE_NOTES.md)（含 4 架构区分指引、体积预算、macOS CLT、`HGOJ_TOOLCHAIN_DIR`、`SHA256SUMS` 与 GPLv3 源码链接）
- 阶段 DoD：AC-12 / AC-13 通过

---

## Phase 6 测试与验收（约 6 人日）

- [x] **T6.1 Rust 单元/集成测试**（2.0）`hgoj-tauri` 18 项单测（含 `toolchains.json` SHA-256 原子切换与 `WorkbenchSettings` 校验）+ `tests/proxy.rs`（含 WS 403 鉴权）全绿
- [x] **T6.2 前端单测**（1.5）`frontend/tests/workbench.test.ts` 覆盖 `detectLocalIncludesClient`、`diffOutputs`、`desktopOnly` 路由守卫、旧草稿迁移、本地运行 diff、比赛隐藏题接口与 `allowed_language_ids` 过滤、`#include` 提交预警与登出关闭工作台
- [x] **T6.3 六语言 E2E 脚本**（1.5）已新增 `desktop/hgoj-tauri/tests/workbench_e2e.rs` 与 `desktop/scripts/e2e-workbench-langs.sh`（支持 `HGOJ_REQUIRE_ALL_LANGS=1`）；本机实测 `c / cpp / python / go / rust` 5 语言编译运行与 C++ 错误诊断全通过（宿主机未安装 JDK，已顺带修复 macOS `/usr/bin/java(c)` 占位桩误判）
- [ ] **T6.4 三平台手工矩阵**（1.0）AC-1…AC-14（含比赛隐藏题工作台）
- [ ] **T6.5 性能与体积实测**（0.5）记录到 `RELEASE_NOTES.md`
- [x] **T6.6 契约无变更校验**（0.5）已核对 `git status backend/ docs/openapi.json` 相对 v3.15.0 无新增接口或迁移变更

---

## 发版前必查

- [ ] **5 处版本号一致**：`backend/Cargo.toml` / `backend/crates/api/src/openapi.rs` / `frontend/package.json` / `desktop/Cargo.toml` / `desktop/hgoj-tauri/tauri.conf.json`
- [ ] 工具链版本清单与判题镜像、`language.rs` 编译标准对齐（CI 断言）
- [ ] 4 个架构单包压缩体积均 ≤ 1.1 GB；纯外壳更新包 ≤ 25 MB
- [ ] 公证/签名通过（`spctl` / `signtool verify`）
- [ ] 6 种语言在三平台干净环境（macOS 装 CLT 后）编译/运行/调试全绿
- [ ] GPLv3 开源许可与源码获取链接已写入关于页与下载页
- [ ] `CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md` 同步更新

---

## 回滚预案

| 场景 | 动作 |
| --- | --- |
| Windows 或 macOS 某语言调试不可用 | 发布该平台对应语言"运行不调试"降级版，其余语言不受影响 |
| 公证失败/超时 | 回退上一版安装包；分批重签重试 |
| 工具链包损坏率高 | 关闭工具链自动更新，回退安装包内置副本 |
| 1 GB 安装包下载转化低 | 在下载页并行开放"轻壳 + 在线按需拉取工具链"通道（复用既有 `toolchains.json` 下载器） |

---

## 工作量汇总

| 阶段 | 估时（人日） |
| --- | --- |
| P0 可行性与真机验证 | 4.0 |
| P1 工具链打包、重定位与签名 | 13.0 |
| P2 本地通道与进程管理 | 15.5 |
| P3 工作台前端 | 18.5 |
| P4 集成 | 6.0 |
| P5 分架构打包与解耦分发 | 6.5 |
| P6 测试验收 | 6.0 |
| **合计** | **69.5** |
