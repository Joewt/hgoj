# HGOJ Desktop 原型（两套方案对比）

> 状态：**技术验证用原型**，不属于已发布版本。正式立项需按 [AGENTS.md](../AGENTS.md) 第 5 节补
> `docs/releases/vX.Y.Z/{PRD,DESIGN,TASKS}.md`，本文只是选型依据。

目标很明确：**判题永远在远端**，桌面端只是"更好用的 Web 界面 + 桌面集成"。
基于这个前提做了两套可运行原型，同一份 API 客户端，两种壳。

| 方案 | 目录 | 一句话 |
|---|---|---|
| A · Tauri 2 壳 | `hgoj-tauri/` | 复用现有 Vue 前端，进程内起回环服务器托管页面并反代 `/api`，登录态由 Rust 持有 |
| B · GPUI 原生 | `hgoj-gpui/` | 完全不碰 WebView，界面用 GPUI 手写，直接调 API |
| 共享层 | `hgoj-client/` | reqwest 客户端：Cookie 会话 + CSRF + SSE 判题订阅 |

## 实测截图

GPUI 原生（已登录 + 提交后判题通过）：

![GPUI 原生原型](docs/gpui-workspace.png)

Tauri 壳（真实 Vue 题库页，登录态由 Rust 侧维持）：

![Tauri 题库页](docs/tauri-problems.png)

首页：

![Tauri 首页](docs/tauri-home.png)

## 为什么需要"回环反代"这一层

Web 端的安全模型是"同源 + HttpOnly Cookie + SameSite=Lax + CSRF 头 + Origin 校验"
（见 [auth_extract.rs](../backend/crates/api/src/auth_extract.rs)），后端也没有 CORS 中间件。
这带来三个硬约束：

1. Tauri/WebView 的源是 `http://127.0.0.1:<port>`（或 `tauri://localhost`），
   浏览器**不会**把站点的 `hgoj_sid` 带过去，跨源 `fetch` 直接被拒；
2. 后端 `verify_csrf` 会把 `Origin` 和 `Host` 相比，带 Origin 的跨源请求一律 403；
3. 会话 Cookie 带 `Secure` 时，http 源根本存不下。

所以 `hgoj-tauri/src/proxy.rs` 做三件事：

- **页面与 API 同源**：axum 监听 `127.0.0.1:0`，静态产物与 `/api/*` 同一个源，前端一行不用改；
- **Cookie 由 Rust 持有**：`Set-Cookie` 不回流 WebView，请求时由代理注入，刷新页面仍是同一会话；
- **剥离 Origin/Referer**：原生请求本就不带 Origin，靠 `X-CSRF-Token` 通过 CSRF 校验。

这也是原生方案（GPUI）能直接登录的原因：它自己就是"不带 Origin 的原生 HTTP 客户端"。

## 怎么跑

前置：本地演示栈起在 18080（`./scripts/demo-up.sh` 的 web 端口），前端产物已构建（`cd frontend && pnpm build`）。

```bash
# 共享依赖缓存放在仓库内，避免写 ~/.cargo
export CARGO_HOME=$PWD/desktop/.cargo-home

# A. Tauri 壳
cd desktop
HGOJ_UPSTREAM=http://127.0.0.1:18080 \
HGOJ_DIST=$PWD/../frontend/dist \
cargo run -p hgoj-tauri

# B. GPUI 原生
HGOJ_BASE=http://127.0.0.1:18080 \
cargo run -p hgoj-gpui
```

可选环境变量：

| 变量 | 作用 |
|---|---|
| `HGOJ_UPSTREAM` / `HGOJ_BASE` | 目标站点（默认 `http://127.0.0.1:18080`） |
| `HGOJ_DIST` | Tauri 托管的静态目录（默认 `../frontend/dist`） |
| `HGOJ_START_PATH` | Tauri 首屏路径，如 `/problems` |
| `HGOJ_DEMO_LOGIN` | `user:pass`，启动时先由 Rust 侧登录一次，用于演示/截图 |
| `HGOJ_AUTO_SUBMIT` | GPUI：加载题目后自动提交一次，用于演示判题链路 |

端到端冒烟（不依赖图形界面）：

```bash
HGOJ_BASE=http://127.0.0.1:18080 cargo run -p hgoj-client --example smoke
```

> 演示站点的图形验证码已被临时关闭（`site.captcha_enabled=false`、`site.captcha_provider=none`），
> 因为两套原型都没有实现验证码。恢复方式：
> `docker exec -i hgoj-demo-postgres-1 psql -U hgoj -d hgoj -c "update settings set value='true' where key='site.captcha_enabled'"`。

构建耗时（本机 10 核）：两套 release 全量 2m10s（含依赖）。

## 实测结论

已经跑通的完整链路（两套原型一致）：

- 登录（用户名/密码，会话 Cookie 由客户端持有）、登出；
- 题库列表（含通过率、本人 AC 状态点）、题目详情（题干/样例/时限/内存/测试点）；
- 代码编辑 → 提交 → `/api/v1/submissions/{id}/events` SSE 实时进度 → 判题结果（AC / 各测试点耗时）；
- Tauri 壳还能直接使用 Web 端全部页面：题库筛选、题单、比赛、讨论、排名、提交记录、个人中心。

实测提交 #31：GPUI 原生提交 → 服务端判题 → 右下角显示"通过 / 3 个测试点"，与 Web 端结果一致。

## 两套方案的真实成本对比

| 维度 | Tauri 2 壳 | GPUI 原生 |
|---|---|---|
| 复用现有 Vue 页面 | 100%（含 Element Plus、CodeMirror、KaTeX、i18n） | 0%，全部重写 |
| 首屏/页面覆盖 | 一次到位（所有页面立即可用） | 原型只做了 登录/题库/详情/提交，其余要逐页实现 |
| 安装包（release 可执行体） | **14 MB**（含 axum 反代 + reqwest；前端产物另计 ~1.5 MB gz） | **10 MB**（纯 Rust，不依赖 WebView） |
| 构建前置 | 需要前端产物 + Rust | 只需 Rust（macOS 需 `runtime_shaders`，见下） |
| 文本输入/IME | 用 WebView，天然支持中文输入法、复制粘贴、输入法候选 | **要自己实现**：GPUI 不自带输入框，原型里中文只能粘贴，IME 候选窗未接 |
| 富文本（Markdown/KaTeX/代码高亮） | 现成（markdown-it + KaTeX + CodeMirror） | 要自己实现或接第三方（`gpui-component` 是一套社区 UI 套件，但它绑定自己的 gpui fork） |
| 无障碍/系统集成 | WebView 的既有能力 + Tauri 插件 | AX 生成要做（GPUI 有 Accessibility 支持，但要逐组件标注） |
| 与站点版本同步 | 前端升级即生效（若是远程加载）；打包则需要重新发版 | 后端加字段/改页面时，客户端要跟着改 |
| 团队成本 | 前端技能直接复用 | 需要 Rust + 自绘 UI 能力 |
| 体积/内存 | WebView 常驻（macOS WKWebView 共享进程） | 纯 GPU 绘制，内存更低、帧率更稳 |

### 关键坑（都踩了一遍）

1. **GPUI 在只有 Command Line Tools 的 macOS 上编译失败**：build.rs 要 `xcrun metal` 编译 shader。
   开启 `gpui = { features = ["runtime_shaders"] }` 可绕过（改为运行时编译），本机即以此跑通。
2. **GPUI 没有现成输入控件**：Zed 的 `ui` crate 未随 gpui 发布，多行编辑器/光标/IME 得自己写
   （见 `hgoj-gpui/src/editor.rs`，原型只覆盖 ASCII 输入与方向键）。
3. **Passkey/WebAuthn 在桌面 WebView 里不可靠**：RP ID 与 `127.0.0.1` 不匹配，桌面端实际只能走密码登录，
   或改成"系统浏览器授权 + 回环回调"的设备授权流程。
4. **图形验证码**：原生客户端无法渲染登录验证码，需要站点关闭验证码或提供 `device` 授权通道。
5. **Cookie 的 `Secure` 标记**：本地 http 源存不下，所以必须由 Rust 持有会话（方案 A 已这样实现）。

## 建议

- **主线选 Tauri 2**：桌面端本质是"Web 的桌面版"，Tauri 能 100% 复用现有前端与 i18n/主题体系，
  增量只在"桌面集成"（托盘、通知、开机自启、深链、自动更新、本地草稿）。
- **GPUI 只在有明确差异化需求时投入**：例如要做一个"重型本地 IDE 体验"（多标签编辑器、全局搜索、
  离线题库、极低内存占用），且愿意承担逐页重写 + IME/无障碍成本。当前原型证明了可行性，也暴露了成本。
- **下一步（按 Web 端最小改动排序）**：
  1. Tauri 打包与自动更新（`tauri-action` + 自建更新源），托盘/通知插件；
  2. 后端补 `/api/v1/auth/device/*` 设备授权（Passkey/验证码在桌面端的统一解）；
  3. 离线题库包 `/api/v1/problems/{id}/bundle`（题干 + 样例 + 图片清单 + 版本号）；
  4. 再考虑让 GPUI 版本只做"比赛监考 / 判题通知"这类窄场景小工具。

## DAP 调试桥（v3.16 前置验证）

`hgoj-debug/` 是最小可用的调试适配器桥：分帧、请求/响应配对、事件队列，零平台分支。
同一套代码已验证两种适配器：

```bash
# macOS：系统自带 lldb-dap
cargo run -p hgoj-debug --example cpp_probe

# Windows 路线等价验证：gdb 的 DAP（容器模拟）
HGOJ_ADAPTER=docker HGOJ_ADAPTER_ARGS="exec -i hgoj-gdb-probe gdb --interpreter=dap" HGOJ_PROGRAM=/tmp/hgoj_probe/a.out HGOJ_SOURCE=/tmp/hgoj_probe/main.cpp HGOJ_WORKDIR=/tmp/hgoj_probe HGOJ_LINES="18,11" cargo run -p hgoj-debug --example cpp_probe
```

两种适配器均完成「初始化 → 断点 → 停止 → 栈帧 → 变量 → 求值 → 单步 → 继续 → 退出」。
协议差异与完整输出见 [docs/releases/v3.16.0/DAP-PROBE.md](../docs/releases/v3.16.0/DAP-PROBE.md)。

## 目录

```text
desktop/
├── Cargo.toml            # 独立 workspace（与 backend/ 分离）
├── hgoj-client/          # 共享 API 客户端（Cookie+CSRF+SSE），examples/smoke.rs 为冒烟用例
├── hgoj-tauri/           # 方案 A：Tauri 2 壳 + 回环反代（proxy.rs）
│   ├── tauri.conf.json
│   └── src/{main.rs,proxy.rs}
└── hgoj-gpui/            # 方案 B：GPUI 原生客户端
    └── src/{main.rs,editor.rs}
```
