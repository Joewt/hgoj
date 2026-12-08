# HGOJ v3.16.0 发布说明：桌面客户端与桌面工作台

> **发布日期**：2026-12-08
> **版本类型**：MINOR（合并发布 `v3.15.0` Tauri 2 桌面客户端 + 系统浏览器设备授权与 `v3.16.0` 桌面工作台；含幂等迁移 `0016_device_auth.sql`）
> **核心定位**：提供原生 Tauri 2 桌面客户端（进程内回环代理、系统浏览器设备授权、托盘/通知/深链）及公开题与比赛题双入口的独立桌面工作台窗口（6 种判题语言本地编译/运行/格式化、LSP 诊断、DAP 断点调试与内置 PTY 终端）；判题仍在远端完成。

---

## 亮点特性

### 1. 公开题与比赛题双入口独立工作台窗口
- 在桌面端进入任意公开题或比赛题详情页，工具栏新增 **「打开工作台」** 按钮，也支持通过深链 `hgoj://workbench/problem/{id}` 与 `hgoj://workbench/contest/{cid}/{label}` 直接拉起独立工作台窗口（按题目/赛题唯一标识去重）。
- **防隐藏题泄题与比赛合规划线**：比赛模式工作台强制经 `/api/v1/contests/{id}/problems/{label}` 加载题面、顶部常驻「本地结果不代表评测」横幅、严格按比赛 `allowed_language_ids` 过滤可选语言、提交透传 `contest_id` 并尊重封榜/OI `is_masked` 遮罩；Web 浏览器访问 `/workbench/*` 自动重定向回普通题目页。
- **跨窗口同步**：主窗口切换亮/暗主题或语言后经 `BroadcastChannel('hgoj-desktop')` 即时同步至所有工作台窗口；工作台内提交后自动联动主窗口刷新判题状态；主窗口退出登录或切换服务器地址自动关闭全部工作台窗口。

### 2. 6 语言 / 5 套内置工具链与防跑炸本机保护
- 覆盖 HGOJ 全部 6 种判题语言（C / C++ / Python / Java / Go / Rust），编译标准严格对齐 `backend/crates/domain/src/language.rs`（C11 / C++17 / `-DONLINE_JUDGE` / Python `-I` / Java `Main.java` / Rust 2021），C/C++ 三平台统一采用 **GCC 14**（完整支持 `#include <bits/stdc++.h>`）。
- 本地运行强制走受控进程组 + 超时强杀（默认 5 秒，可调 1–30 秒）+ 内存上限保护（默认 512 MB，可调 64–4096 MB）+ 输出 256 KB 截断 + 启动孤儿进程表 `sessions.json` 清理。
- **本地/云端降级与多文件边界**：本地工具链缺失或校验异常时，支持一键修复或一键切换云端运行（`/api/v1/runs`）；支持多文件标签、自动保存、回收站删除、旧浏览器 `localStorage` 草稿一次性迁移，并在 C/C++ 源码包含本地相对 `#include "..."` 时于提交前弹窗提醒。

### 3. LSP 诊断、DAP 断点调试与内置终端
- **回环 WebSocket 通道**（`/desktop/ws/{pty,lsp,dap}`）统一在 Upgrade 前执行 `hgoj_desktop_auth` Cookie + Origin 校验，未授权请求直接返回 `403`。
- 编辑器内置断点槽（点击行号槽或 `F9`）、调试当前行高亮、LSP 诊断同步至「诊断问题」面板并支持点击跳转；调试面板支持启动/继续/单步/停止、过滤寄存器后的变量展开树、调用栈、监视求值控制台与进程未结束关闭前确认。
- 内置多标签 PTY 终端自动注入内置工具链 `PATH`，提供安全提示条、Ctrl+C 与多行/控制字符粘贴二次确认。

### 4. 分架构分发与外壳/工具链解耦更新
- macOS 拆分为独立 `aarch64` 与 `x64` 安装包（加上 Windows `x64` 与 Linux `x64` 共 4 个目标），避免 Universal 合并包体积翻倍。
- **外壳与工具链解耦**：支持独立检测与拉取 `toolchains-<arch>.json` 清单，按单个语言包下载、严格校验 SHA-256 并原子切换 `current` 目录（校验失败不破坏原工具链），并支持 `HGOJ_TOOLCHAIN_DIR` 离线机房目录。
- 设置窗口新增 **「工作台与本地运行偏好」**（默认语言、超时/内存上限、LSP 开关、自定义终端 Shell、自定义工具链更新清单地址与本地包管理）。

---

## 验收与兼容性记录

- **后端契约与迁移**：相对 `v3.14.0` 新增 `0016_device_auth.sql`（`device_auth_requests` 表，支持幂等自动迁移）与 3 个设备授权接口 `POST /api/v1/auth/device/{start,approve,token}`；工作台自身不新增后端接口或迁移。
- **前端与桌面端自动化验证**：
  - `style:check`（0 errors）、`i18n:check`（全量双语静态键通过）、`vue-tsc --noEmit`、`vitest run`、`vite build`（`WorkbenchView` 懒加载分包，对 Web 端零首屏负担）。
  - `desktop/`：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、Rust 单元测试 + `tests/proxy.rs`（含 WS 403 拦截）+ `tests/workbench_e2e.rs`（6 语言本地编译运行与诊断解析端到端测试）。
- **体积与真机公证实测（CI 正式发版时回填）**：
  - `macOS aarch64 DMG`：待 CI 发布矩阵回填（目标 ≤ 1.1 GB）
  - `macOS x64 DMG`：待 CI 发布矩阵回填（目标 ≤ 1.1 GB）
  - `Windows x64 NSIS`：待 CI 发布矩阵回填（目标 ≤ 1.1 GB）
  - `Linux x64 AppImage / deb`：待 CI 发布矩阵回填（目标 ≤ 1.1 GB）

更多安装、架构区分、macOS CLT 与 GPLv3 源码信息请参见 [DOWNLOAD.md](DOWNLOAD.md)。
