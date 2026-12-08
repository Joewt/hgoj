# HGOJ v3.15.0 技术设计文档（DESIGN）：Tauri 2 桌面客户端与设备授权

> 对应需求：[PRD](PRD.md) ｜ 实施步骤：[TASKS](TASKS.md) ｜ 安装排障：[INSTALL.md](INSTALL.md) ｜ 原型实测：[desktop/README.md](../../../desktop/README.md)
> 结论先行：桌面端 = **现有 Vue 前端产物 + 进程内回环代理（本地 HttpOnly Cookie 鉴权）+ Tauri 外壳能力 + 后端最小设备授权闭环（`0016` 迁移 + 3 个接口）**；判题协议零改动，业务页面零重写。

---

## 0. 前置验证与原型

本设计基于已跑通的原型与代码库实测，结论见 [desktop/README.md](../../../desktop/README.md)：

| 原型 | 路径 | 状态 |
| --- | --- | --- |
| Tauri 2 壳（本版本采用） | [desktop/hgoj-tauri](../../../desktop/hgoj-tauri/src/main.rs) | 可运行，真实 Vue 全站页面可登录、可提交 |
| 共享 API 客户端 | [desktop/hgoj-client](../../../desktop/hgoj-client/src/lib.rs) | Cookie 会话 + CSRF + SSE，冒烟用例通过 |
| GPUI 全自绘（技术储备） | [desktop/hgoj-gpui](../../../desktop/hgoj-gpui/src/main.rs) | 可运行，作为 v3.17+ 窄场景备选 |

实机截图：[GPUI 原生](../../../desktop/docs/gpui-workspace.png)、[Tauri 题库页](../../../desktop/docs/tauri-problems.png)。

---

## 1. 总体架构

### 1.1 约束分析

Web 端的安全模型是 **同源 + HttpOnly Cookie(`SameSite=Lax`) + `X-CSRF-Token` + Origin 校验**，后端没有 CORS 中间件，且生产环境启用了域名绑定的 **Passkey（WebAuthn RP ID）** 与 **Cloudflare Turnstile（`TURNSTILE_ALLOWED_HOSTNAMES`）**：

1. Tauri 的页面源是 `http://127.0.0.1:<port>`，对站点而言是跨站，浏览器不会附带 `hgoj_sid`；
2. `verify_csrf` 在 `Origin` 存在时要求与 `Host` 同源，跨源写请求一律 403；
3. 生产会话 Cookie 带 `Secure`，`http://127.0.0.1` 无法存储；
4. Turnstile 与 WebAuthn 均校验正式域名，在 `127.0.0.1` WebView 中必然失败；
5. 现有前端有 3 处 `EventSource`（SSE）与 3 处 `window.open('/api/v1/...')` 导出下载，浏览器原生 API **无法附带自定义请求头**，因此本地代理鉴权必须采用 **本地代理 `HttpOnly` Cookie** 而非自定义 Header。

### 1.2 进程内架构

```text
┌──────────────────────────── HGOJ Desktop (单进程) ────────────────────────────┐
│                                                                               │
│  ┌──────────────┐  1. 首屏 /__desktop_auth?t=<一次性令牌>  ┌──────────────────┐ │
│  │  WebView     │ ────────────────────────────────────► │ axum 回环服务器   │ │
│  │ (系统 WebView)│ ◄── Set-Cookie: hgoj_desktop_auth ─── │  /      → 静态   │ │
│  │              │      + 302 / + frontend/dist          │  /api/* → 反代   │ │
│  │ 现有 Vue 应用 │ ── fetch / EventSource / download ──► │                  │ │
│  └──────┬───────┘    (天然自动携带本地代理 Cookie)         └────────┬─────────┘ │
│         │ on_navigation / on_new_window 拦截外链与下载             │ 剥离本地Cookie│
│         │ initialization_script 仅注入桌面标记                     │ 注入 hgoj_sid │
│         ▼                                                         ▼            │
│  ┌──────────────────────┐   系统浏览器打开 /device-auth    ┌──────────────────┐ │
│  │ 桌面能力（Rust）       │ ◄────────────────────────────► │ 站点 API (hgoj)  │ │
│  │ 托盘/通知/深链/设备授权 │                                │ 会话/设备授权/SSE│ │
│  └──────────────────────┘                                └──────────────────┘ │
└───────────────────────────────────────────────────────────────────────────────┘
```

要点：

- 页面与 API **同源**，现有 `openapi-fetch` 客户端、`uploadMultipart`、`EventSource` 与 `window.open` 导出路径**一行不用改**；
- `Set-Cookie`（上游 `hgoj_sid`）由代理吸收，不回传 WebView，上游会话只存在于 Rust 进程；
- 本地代理鉴权使用独立的 `hgoj_desktop_auth` Cookie（`HttpOnly; SameSite=Strict; Path=/`），转发上游前由代理彻底剥离，永不外泄；
- 转发前**剥离** `Origin`/`Referer`/`Host`/`Accept-Encoding`/`Cookie`，再仅注入上游 `hgoj_sid`，`X-CSRF-Token` 原样透传；
- 响应体流式回传，3 条 SSE 均走同一路径。

### 1.3 请求与登录生命周期

1. **启动**：绑定 `127.0.0.1:0` → 得到随机端口 → 生成 32B 一次性引导令牌 `bootstrap_token` 与 32B 本地代理密钥 `proxy_cookie_secret` → 起 axum。
2. **建窗**：`WebviewUrl::External(http://127.0.0.1:<port>/__desktop_auth?t=<bootstrap_token>&next=/)`，注入轻量标记 `window.__HGOJ_DESKTOP__ = { version: "3.15.0" }`（不含任何密钥）。
3. **建立本地鉴权**：axum 校验 `bootstrap_token` 后**立即消费作废**，响应 `302 /` + `Set-Cookie: hgoj_desktop_auth=<proxy_cookie_secret>; HttpOnly; SameSite=Strict; Path=/`。此后 WebView 内所有 `fetch`、`EventSource`、`window.open('/api/...')` 均自动携带该 Cookie。
4. **设备授权登录（推荐主路径）**：
   - 用户在桌面端登录页点击「使用系统浏览器登录」→ 页面调 Tauri 命令 `start_device_login`（或经本地代理发 `POST /api/v1/auth/device/start`）；
   - Rust 调系统浏览器打开 `<upstream>/device-auth?code=<user_code>`，前端展示确认码与倒计时；
   - 用户在系统浏览器正常登录（完整支持 Passkey / Turnstile / 图形验证码）并点击「确认授权」→ `POST /api/v1/auth/device/approve`；
   - 代理/客户端按 `interval` 轮询 `POST /api/v1/auth/device/token` → 审批通过后服务端返回 `200` + `Set-Cookie: hgoj_sid=<新会话>` + `{ user, csrf_token }` → 代理吸收 `hgoj_sid` → 前端刷新 auth store 并跳转目标页。
5. **判题通知**：代理监听 `POST /api/v1/submissions` 2xx 响应 `{"id":N}` → 后台订阅 `/api/v1/submissions/N/events` → `finished` 后再拉 `GET /api/v1/submissions/N` 拿到 `problem_title` 与 `is_masked` → 弹系统通知。

### 1.4 关键决策（ADR）

| 编号 | 决策 | 备选 | 理由 |
| --- | --- | --- | --- |
| ADR-1 | 进程内回环代理，不给后端加 CORS | 放开 CORS + SameSite=None | 不扩大 Web 安全面，不削弱原有 CSRF 防护 |
| ADR-2 | 上游会话由 Rust 持有，不回传 WebView | 让 WebView 存上游 Cookie | `Secure` 与跨源限制；避免 XSS 直接读取上游凭证 |
| ADR-3 | 本地代理鉴权用「一次性引导 URL + `HttpOnly; SameSite=Strict` 本地 Cookie」 | 每个 `/api/*` 校验 `X-HGOJ-Desktop` 自定义头 | `EventSource`（3 处 SSE）与 `window.open` 下载（3 处导出）无法附带自定义 Header；本地 `HttpOnly` Cookie 同时做到前端零改请求层 + 对页面脚本不可读 |
| ADR-4 | 设备授权前移到 v3.15.0 | 延后到 v3.17.0 | 生产站开启 Turnstile / Passkey 时 `127.0.0.1` 必败，前移可一步到位消除生产阻塞 |
| ADR-5 | 前端产物打进安装包，独立 R2 / Releases 托管分发 | 放到站点 Cloudflare Worker 静态目录 | Worker 静态文件有 25 MB 上限，无法承载 v3.15/v3.16 大包；独立分发域可两版复用 |
| ADR-6 | 外链用 `on_navigation` + `on_new_window` 拦截，拖拽关闭 Tauri 原生拦截 | 前端逐处改造 | 零侵入覆盖所有外链、导出下载和 HTML5 拖拽上传 |
| ADR-7 | 设置/引导页用独立本地 HTML，设备授权确认页用站点路由 `/device-auth` | 全放外壳或全放站点 | 设置/引导属于外壳；`/device-auth` 必须跑在站点正式域名上由系统浏览器打开 |

---

## 2. 工程结构

```text
backend/
├── migrations/
│   └── 0016_device_auth.sql      # 新增：device_auth_requests 表与过期索引
└── crates/
    ├── db/src/device_auth.rs     # 新增：创建/查询/审批/单次消费/清理过期
    └── api/src/routes/device_auth.rs # 新增：start / approve / token 三接口 + utoipa

frontend/
└── src/
    ├── utils/desktop.ts          # 新增：isDesktop() 与类型辅助
    ├── views/DeviceAuthView.vue  # 新增：/device-auth 系统浏览器确认页
    ├── views/LoginView.vue       # 最小配合：桌面态主推浏览器登录、隐藏 Passkey/Turnstile
    └── views/profile/sections/PasskeyManager.vue # 最小配合：桌面态禁用新增绑定按钮

desktop/
├── Cargo.toml                    # workspace：hgoj-client、hgoj-tauri（hgoj-gpui 移出默认成员）
├── hgoj-client/                  # 共享 API 客户端（reqwest + Cookie jar + CSRF + SSE）
├── hgoj-tauri/
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json           # 窗口/打包/更新/CSP
│   ├── capabilities/default.json
│   ├── icons/                    # RGBA PNG + ICNS/ICO
│   ├── assets/                   # 外壳页面：settings.html、onboarding.html
│   ├── dist/                     # 构建时由 prepare-desktop.sh 复制前端产物
│   └── src/
│       ├── main.rs               # 生命周期编排
│       ├── proxy.rs              # 回环反代
│       ├── server.rs             # axum 装配、/__desktop_auth、静态服务、错误页
│       ├── auth.rs               # 一次性引导令牌、本地代理 Cookie、Origin 校验
│       ├── desktop.rs            # 托盘、通知、下载、单实例、自启、窗口状态
│       ├── deep_link.rs          # hgoj:// 解析与导航
│       ├── settings.rs           # 配置读写（JSON）
│       └── commands.rs           # 供外壳页面/登录页调用的 Tauri 命令
└── scripts/
    ├── prepare-desktop.sh        # 5 处版本断言 + 前端构建 + 复制
    └── smoke-desktop.sh          # API 层冒烟
```

---

## 3. 启动、配置与进程模型

### 3.1 启动时序

```text
main()
 ├─ 读配置（settings.json）；缺失则进入 onboarding 模式
 ├─ 绑定 127.0.0.1:0（失败重试 3 次）
 ├─ 生成一次性 bootstrap_token（32B）与 proxy_cookie_secret（32B）
 ├─ 装配 axum：/__desktop_auth / 静态 / SPA fallback / /api 反代 / /healthz
 ├─ 建主窗口（External URL 指向 /__desktop_auth?t=...，关闭原生 drag_drop 拦截，注入桌面标记）
 ├─ 注册托盘、深链、单实例、窗口状态、自启、下载接管
 └─ 启动后台任务：更新检查、比赛提醒调度、站点版本探测（/api/openapi.json）
```

### 3.2 配置（settings.json）

存放位置：macOS `~/Library/Application Support/ac.hgoj.desktop/settings.json`；Windows `%APPDATA%\ac.hgoj.desktop\settings.json`；Linux `~/.config/ac.hgoj.desktop/settings.json`。

```json
{
  "schema": 1,
  "upstream": "https://hgoj.ac",
  "notifications": { "judge": true, "contest": true },
  "close_action": "tray",
  "autostart": false,
  "updater": { "enabled": true, "channel": "stable", "endpoint": null },
  "download_dir": null,
  "zoom": 1.0,
  "window": { "width": 1280, "height": 860, "x": null, "y": null, "maximized": false }
}
```

写入策略：内存态 + 变更即写（原子替换临时文件）；损坏时回退默认值并备份 `settings.json.bak`。切换 `upstream` 时清空上游 Cookie jar 并重新加载主窗口。

### 3.3 单实例与深链

`tauri-plugin-single-instance` 的 callback 接收 `argv`/`cwd`，交给 `deep_link::handle_args`；未运行时由系统通过 URL scheme 拉起。导航通过 `webview.eval("location.assign(...)")` 完成（冷启动待首屏完成 `/__desktop_auth` 重定向且页面就绪后再执行）。

---

## 4. 认证、设备授权与会话安全

### 4.1 数据库迁移（`0016_device_auth.sql`）

```sql
CREATE TABLE IF NOT EXISTS device_auth_requests (
    id              BIGSERIAL PRIMARY KEY,
    device_code_hash CHAR(64) NOT NULL UNIQUE,   -- SHA-256 hex of opaque device_code
    user_code       VARCHAR(16) NOT NULL UNIQUE, -- 8 位大写无歧义码，如 ABCD-EFGH
    status          VARCHAR(16) NOT NULL DEFAULT 'pending', -- pending | approved | consumed | expired
    user_id         BIGINT REFERENCES users(id) ON DELETE CASCADE,
    client_name     VARCHAR(128) NOT NULL DEFAULT 'HGOJ Desktop',
    ip_address      VARCHAR(64) NOT NULL DEFAULT '',
    expires_at      TIMESTAMPTZ NOT NULL,
    approved_at     TIMESTAMPTZ,
    consumed_at     TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_device_auth_expires_at
    ON device_auth_requests (expires_at)
    WHERE status IN ('pending', 'approved');
```

- 仅存 `device_code_hash`，数据库泄露也无法伪造轮询凭证；
- `user_code` 字符集剔除易混淆字符（`0/O/1/I/L`），格式 `XXXX-XXXX`，有效期 **10 分钟**；
- 过期记录可在 `start` / 后台定期惰性清理。

### 4.2 后端设备授权 API 契约（新增 3 个接口，注册至 `openapi.rs`）

| 方法与路径 | 鉴权 | 请求体 | 响应 | 限流与安全约束 |
| --- | --- | --- | --- | --- |
| `POST /api/v1/auth/device/start` | 公开（免登录、免 CSRF） | `{"client_name":"HGOJ Desktop (macOS)"}` | `{"device_code":"...","user_code":"ABCD-EFGH","verification_path":"/device-auth?code=ABCD-EFGH","expires_in":600,"interval":3}` | 按 IP 限流（如 10 次/分钟）；`client_name` 截断并清洗 |
| `POST /api/v1/auth/device/approve` | `require_user` + `verify_csrf` | `{"user_code":"ABCD-EFGH"}` | `{"status":"approved","client_name":"..."}` | 仅允许 `pending` 且未过期记录转 `approved`；写入当前 `user_id`；禁用/未改初密账号按既有规则拦截 |
| `POST /api/v1/auth/device/token` | 公开（凭 `device_code`） | `{"device_code":"..."}` | `pending` → `202 {"status":"authorization_pending"}`；`expired` → `410 device_code_expired`；`approved` → `200` + `Set-Cookie: hgoj_sid=...` + `{"status":"approved","user":...,"csrf_token":"..."}` | 原子 `UPDATE ... WHERE status='approved' RETURNING ...` 置为 `consumed`，**严格单次消费**；按 `device_code_hash` 限制最小轮询间隔（< 2 s 返回 `429 slow_down`）；换取成功后由服务端 `rotate_session_for_user` 签发独立新会话（不共享浏览器旧会话） |

> **安全边界**：`approve` 不允许 `GET` 触发，必须由登录用户在 `/device-auth` 页面核对 `user_code` 与 `client_name` 后手动点击确认按钮提交 `POST`（带 `X-CSRF-Token`），杜绝跨站钓鱼或无感授权。

### 4.3 登录方式矩阵

| 方式 | 桌面端 | 说明 |
| --- | --- | --- |
| 系统浏览器设备授权（账密 / Turnstile / Passkey） | ✅（推荐主路径） | 完整运行在正式域名浏览器，零兼容问题 |
| 应用内账密登录（站点 `captcha_provider = none \| image`） | ✅ | 内网/无 Turnstile 站点可直接登录 |
| 应用内 Turnstile | ❌（自动引导浏览器授权） | Turnstile 绑定正式域名与 `TURNSTILE_ALLOWED_HOSTNAMES`，`127.0.0.1` 必然失败 |
| 应用内 Passkey 登录/绑定 | ❌（登录走浏览器授权；个人中心禁用绑定） | WebAuthn RP ID 与 `127.0.0.1` 不匹配 |

### 4.4 上游 Cookie 与 CSRF 语义

- 单站点单 jar：`Mutex<HashMap<String, String>>`（只存上游 Cookie，如 `hgoj_sid`）；
- 吸收所有 `Set-Cookie`，识别 `Max-Age=0` / 空值 / 过期时间 → 删除；
- 切换 upstream、登出、应用退出时清空；
- `X-CSRF-Token` 由前端 Pinia 持有并随写请求发送，代理原样透传；设备授权成功后响应中的 `csrf_token` 同步刷新前端 `authStore`。

### 4.5 本地代理鉴权（替代自定义 Header 方案）

1. 启动时生成两个 32B 随机串：`bootstrap_token`（一次性，有效期 60 s 且用后即删）与 `proxy_cookie_secret`（进程生命周期内有效）。
2. 主窗口首屏加载 `http://127.0.0.1:<port>/__desktop_auth?t=<bootstrap_token>&next=<path>`：
   - 常量时间校验 `t == bootstrap_token`；通过后立即销毁 `bootstrap_token`，返回 `302 Location: <next>`（仅允许站内相对路径，防开放重定向）+ `Set-Cookie: hgoj_desktop_auth=<proxy_cookie_secret>; HttpOnly; SameSite=Strict; Path=/`。
3. 对 `/api/*` 与 `/healthz` 的每次请求校验：
   - 请求 `Cookie` 中必须包含 `hgoj_desktop_auth == proxy_cookie_secret`（常量时间比较）；
   - 若存在 `Origin` 头，必须等于 `http://127.0.0.1:<port>`；
   - 若存在 `Sec-Fetch-Site` 头，必须为 `same-origin` 或 `none`；
   - 任一不满足 → `403 {"error":{"code":"desktop_auth_invalid","message":"..."}}` 并记 warn 日志。
4. 优势：
   - **前端请求层零改动**：`fetch`、3 处 `EventSource`（SSE）、3 处 `window.open('/api/v1/...')` 导出下载全部自动带 Cookie；
   - **更强抗 XSS**：`hgoj_desktop_auth` 带 `HttpOnly`，连页面脚本都读不到，且对其它本机进程完全隔离；
   - **不外泄**：代理在转发上游前先丢弃全部客户端 `Cookie` 头，再仅注入上游 jar 的 `hgoj_sid`。

### 4.6 凭证落盘

不落盘任何上游会话或密码。若未来需要"记住我"，必须改为系统钥匙串并单独立项。

---

## 5. 代理实现

### 5.1 路由表

| 路径 | 处理 | 鉴权 |
| --- | --- | --- |
| `/__desktop_auth` | 校验一次性 `bootstrap_token`，下发 `hgoj_desktop_auth` Cookie 并 302 | 一次性引导令牌 |
| `/`、`/assets/*`、`/favicon.*`、`/*.webmanifest` | 静态（`dist/`） | 无（公开前端静态产物） |
| `/api/*` | 反代到 `upstream` | 本地代理 Cookie + Origin/Sec-Fetch-Site |
| `/healthz` | 返回本地状态 `{"ok":true,"upstream":...}` | 本地代理 Cookie |
| 其它任意路径 | SPA fallback → `index.html` | 无 |

### 5.2 请求头与响应头处理

- **请求头丢弃**：`host`、`origin`、`referer`、`cookie`（丢弃本地代理 Cookie 后仅注入上游 jar）、`accept-encoding`、`content-length`、`transfer-encoding`、hop-by-hop 头；
- **请求头透传**：`x-csrf-token`、`content-type`、`accept`、`accept-language` 等业务头；
- **响应头处理**：丢弃上游 `set-cookie`（吸收进 jar）、hop-by-hop 头、`content-length`（流式）；透传 `content-type`、`cache-control`、`content-disposition`、`etag`；3xx 不跟随，原样返回。

### 5.3 流式、SSE、上传与下载

- 响应体统一 `Body::from_stream(resp.bytes_stream())`，覆盖所有 3 条 SSE（提交进度、自测运行、判题机监控）；
- 请求体上限 **64 MB**（与后端 `MAX_UPLOAD_BYTES` 对齐）；连接超时 10 s，上传/下载无总超时；
- `window.open('/api/v1/...')` 触发的 3 处导出下载（榜单 CSV、测试数据 zip、FPS）：通过 Tauri WebView `on_new_window` 识别同源 `/api/v1/...` 下载 URL 并交由下载器落盘（带本地代理 Cookie 或直接用 Rust 上游 jar 拉流写入下载目录），下载完成发事件提示并支持「在文件夹中显示」。

### 5.4 错误码与静态缓存

- 错误码：`desktop_auth_invalid`（403）、`origin_rejected`（403）、`upstream_unreachable`（502）、`upstream_timeout`（504，首字节 30 s）、`body_too_large`（413）、`bad_upstream`（500）；统一返回 `{"error":{"code":"...","message":"..."}}`。
- 静态缓存：`/index.html` 与 SPA fallback 为 `no-cache`；`/assets/*` 为 `public, max-age=31536000, immutable`；其它静态文件 `max-age=3600`。

---

## 6. 桌面集成

### 6.1 托盘

菜单：打开 HGOJ / 通知开关（判题、比赛） / 检查更新 / 关于 / 退出。macOS 使用模板图标（`iconAsTemplate`）；Windows 使用 32×32 彩色图标。

### 6.2 判题通知与比赛提醒

```text
proxy 转发 POST /api/v1/submissions
  ├─ 响应 2xx 且 body 形如 {"id":N,"status":...}
  ├─ 若判题通知开启：后台 spawn 订阅 /api/v1/submissions/N/events（最大存活 10 分钟）
  ├─ 收到 finished → 去重（容量 256 环形）
  ├─ 补拉 GET /api/v1/submissions/N 获取 problem_id / problem_title / is_masked
  └─ 若 is_masked == true：通知"提交 #N 评测完成 · 成绩待公布"
     否则：通知"提交 #N <结果>" / "题目 #X <标题> · <time>ms / <mem>KB"
```

- **比赛提醒**：应用启动与每 15 分钟拉取 `GET /api/v1/contests?page=1&page_size=50`（沿用现有无 `status` 参数的公开接口），本地筛选 `start_at > now` 且在未来 24 小时内的比赛，按 `contest_id + stage(10m|start)` 幂等调度系统通知；
- 节流：1 分钟内最多 5 条；点击通知回调聚焦主窗口并导航至 `/submissions/N` 或 `/contests/id`。

### 6.3 深链

| URI | 路由 | 校验 |
| --- | --- | --- |
| `hgoj://problem/{id}` | `/problems/{id}` | `id` 正整数 |
| `hgoj://contest/{id}` | `/contests/{id}` | `id` 正整数 |
| `hgoj://submission/{id}` | `/submissions/{id}` | `id` 正整数 |
| `hgoj://discussion/{channel}` | `/discussions?channel={channel}` | `channel` 合法 slug（`^[a-z0-9-]+$`） |
| `hgoj://discussion/{channel}/{commentId}` | `/discussions?channel={channel}#comment-{commentId}` | `channel` 合法 slug + `commentId` 正整数 |

未知路径或非法参数回落 `/`。

### 6.4 外链、下载、拖拽与窗口

- **外链拦截**：`on_navigation` 检查目标 URL，非 `http://127.0.0.1:<port>` 且协议为 `http`/`https`/`mailto` 一律交系统浏览器打开并返回 `false`；
- **新窗口与下载**：`on_new_window` 拦截 `window.open`——同源 `/api/v1/...` 走桌面下载流，外链走系统浏览器，同源站内页面在当前窗口导航（单窗口策略）；
- **拖拽上传**：构建主窗口时显式调用 `.disable_drag_drop_handler()`，确保 WebView 内 HTML5 拖拽事件正常抵达 Element Plus 上传组件；
- **单实例 / 窗口状态 / 自启**：`tauri-plugin-single-instance`、`tauri-plugin-window-state`、`tauri-plugin-autostart`（macOS 用 `--minimized` 进托盘）。

### 6.5 事件与命令契约

| 名称 | 方向 | 载荷 | 用途 |
| --- | --- | --- | --- |
| `navigate` | Rust → 页面（eval） | 路径字符串 | 深链、通知点击 |
| `open_external_url` | 页面 → Rust | `url`（严格校验 `http/https` 且限定当前 `upstream`） | 桌面端唤起系统浏览器完成设备授权 / 绑定 Passkey / Turnstile 表单 |
| `get_settings` / `set_settings` | 设置页 → Rust | 配置对象 | 读写配置 |
| `check_health` | 引导页 → Rust | `upstream` | 检查 `/api/v1/health` 与 `/api/openapi.json` 版本 |
| `check_update` | 设置页 → Rust | — | 触发更新检查 |
| `open_download_item` | 页面/通知 → Rust | 文件路径（限下载目录内） | 在文件夹中显示已下载文件 |
| `copy_diagnostics` / `open_logs_dir` | 设置页 → Rust | — | 导出脱敏诊断 JSON / 打开日志目录 |

---

## 7. 前端最小配合

### 7.1 注入标记

初始化脚本仅注入只读运行态信息（**不含任何密钥或令牌**）：

```js
window.__HGOJ_DESKTOP__ = { version: "3.15.0" };
```

### 7.2 改动范围

| 文件 | 改动 | Web 端无标记时 |
| --- | --- | --- |
| `frontend/src/utils/desktop.ts`（新增） | `isDesktop()`、`openExternalInDesktop()` | `isDesktop()` 返回 `false` |
| `frontend/src/env.d.ts` | 声明 `window.__HGOJ_DESKTOP__` 类型 | 无影响 |
| `frontend/src/views/DeviceAuthView.vue`（新增） | `/device-auth` 确认页（展示 `user_code`、客户端名、确认授权按钮，未登录自动跳 `/login?redirect=...`） | 正常作为 Web 页面访问 |
| `frontend/src/router/index.ts` | 注册 `/device-auth` 路由 | 新增标准认证路由 |
| `frontend/src/views/LoginView.vue` | 桌面态展示「使用系统浏览器登录」主按钮及设备授权轮询态；隐藏 Passkey 按钮；当站点启用 Turnstile 时隐藏内嵌 Turnstile 并引导浏览器登录 | 行为完全不变 |
| `frontend/src/views/profile/sections/PasskeyManager.vue` | 桌面态禁用「添加通行密钥」按钮并提示在系统浏览器中绑定（保留列表/重命名/删除） | 行为完全不变 |
| `frontend/src/views/{RegisterView,ForgotPasswordView}.vue`、`SecuritySection.vue` | 仅当 `isDesktop() && isTurnstile` 时，提示点击「在系统浏览器中打开」完成人机验证 | 行为完全不变 |

### 7.3 i18n 与测试

- 在 `frontend/src/i18n/locales/{zh-CN,en-US}/auth.ts` 与 `profile.ts` 同步新增设备授权确认页与桌面态提示文案，遵循 `pnpm i18n:check` 与 `pnpm style:check`；
- 新增 `frontend/tests/desktop-mode.test.ts` 与 `frontend/tests/device-auth.test.ts`，覆盖桌面态/Web 态分支与设备授权流程。

---

## 8. 打包、签名、分发与版本门禁

### 8.1 产物与托管

| 平台 | 产物 | 说明 |
| --- | --- | --- |
| macOS | `.dmg`（universal: arm64 + x64） | Developer ID 签名 + 公证 + staple |
| Windows | `.exe`（NSIS） | 代码签名（SHA-256 + 时间戳） |
| Linux | `.AppImage` / `.deb` | 依赖 WebKitGTK 4.1 |

- **分发存储**：统一发布至独立对象存储/分发域（如 Cloudflare R2 `https://downloads.hgoj.ac/desktop/` 并同步 GitHub Releases），不放在站点 Worker 静态目录，为 v3.16.0 大包铺路。
- **自动更新清单**：`https://downloads.hgoj.ac/desktop/stable/latest.json`（及 `beta/latest.json`），公钥内置客户端，私钥仅存 CI secret。

### 8.2 CI 与 5 处版本一致性门禁

`desktop/scripts/prepare-desktop.sh` 断言以下 **5 处**版本完全一致（与 `deploy-prod.yml` 和 `docs/releases/README.md` §4 对齐），否则退出码 1：

1. `backend/Cargo.toml` → `[workspace.package].version`
2. `backend/crates/api/src/openapi.rs` → `#[openapi(info(version = "..."))]`
3. `frontend/package.json` → `version`
4. `desktop/Cargo.toml` → `[workspace.package].version`
5. `desktop/hgoj-tauri/tauri.conf.json` → `version`

---

## 9. 安全与威胁模型

| 威胁 | 场景 | 缓解 |
| --- | --- | --- |
| 本机进程盗用会话 | 其它程序请求 `127.0.0.1:<port>/api/*` | 一次性引导 URL（用后即废）+ `HttpOnly; SameSite=Strict` 本地代理 Cookie + Origin/Sec-Fetch-Site 校验 |
| 设备授权钓鱼 | 攻击者发诱导链接让用户批准攻击者的 `user_code` | `/device-auth` 醒目核对确认码与设备名；必须已登录且通过 CSRF 校验的手动 `POST` 审批；10 分钟过期；单次消费 |
| 代理 SSRF | 构造 `..` 或绝对 URL 路径 | 仅拼接 `/api/*`；严格规范化并拒绝路径穿越；上游 host 固定 |
| 供应链 | 更新包被替换 | updater 签名校验 + HTTPS 清单 + SHA256SUMS |
| 凭证落盘/泄露 | 日志/配置/诊断包泄露 | 不落盘 Cookie；日志与诊断包脱敏（含 `device_code`/`hgoj_sid`/`hgoj_desktop_auth`） |
| 站点 XSS | 恶意题干脚本 | 沿用 Web 端 DOMPurify 与 CSP；本地代理 Cookie 为 `HttpOnly` 不可被脚本读取 |
| 外链钓鱼 | 站内注入恶意协议链接 | 外链仅允许 `http/https/mailto` 且全部走系统浏览器 |

### 安全评审清单

- [ ] 无本地代理 Cookie 访问 `/api/*` 必须返回 403（curl 验证）
- [ ] `bootstrap_token` 第二次使用必须失效（403）
- [ ] `hgoj_desktop_auth` 绝不转发给上游站点（代理集成测试断言）
- [ ] 设备授权 `approve` 缺 CSRF 必 403；`token` 重复消费必失败
- [ ] CSP 非 `null`，且无 `unsafe-eval`
- [ ] 诊断包与日志不含 Cookie / CSRF / `device_code` / 源码
- [ ] 更新签名校验开启且公钥正确

---

## 10. 测试策略与性能预算

| 层 | 范围 | 工具 | 门禁 |
| --- | --- | --- | --- |
| 后端单元/集成 | `device_auth` DB 与 API（创建/审批/单次消费/过期/CSRF/限流） | `cargo test -p hgoj-db -p hgoj-api` | CI |
| 桌面单元/集成（Rust） | Cookie 解析、本地鉴权、引导令牌一次性消费、深链、代理 SSE/上传/下载 | `cargo test -p hgoj-tauri` | CI |
| 前端单元 | `isDesktop()`、登录页桌面态、PasskeyManager 桌面态、`/device-auth` | `pnpm test` | CI |
| 端到端与三平台矩阵 | 设备授权登录、账密登录、上传下载、3 条 SSE、托盘、通知、深链、更新 | `smoke-desktop.sh` + 手工矩阵 | 发版前 |

- 性能预算：冷启动 ≤ 1.5 s；本地首屏 ≤ 300 ms；代理开销 ≤ 5 ms (P95)；空闲内存 ≤ 250 MB；安装包 ≤ 20 MB。

---

## 11. 演进路线（与 v3.16.0 统一）

1. **v3.16.0 桌面工作台**：独立工作台窗口 + 6 语言（5 套工具链包，C/C++ 三平台统一 GCC 14）+ LSP + DAP 断点调试 + 内置终端（全量内置安装包，macOS 按 arm64/x64 独立打包）。
2. **v3.17.0 离线题库与工作台增强**：`/api/v1/problems/{id}/bundle` 本地离线缓存（永不下发隐藏测试点）+ 条件断点/多线程视图；可选 GPUI 窄场景小工具（比赛倒计时/判题悬浮窗）。

---

## 12. 评审记录

| 日期 | 结论 |
| --- | --- |
| 2026-12-07 | 原型验证完成（Tauri 壳 + GPUI 对照），确定以 Tauri 2 为主线 |
| 2026-12-07 | 需求/架构交叉审阅修订：① 设备授权前移至 v3.15.0（解决 Turnstile/Passkey 阻塞）；② 本地鉴权改为一次性引导 URL + `HttpOnly` 本地代理 Cookie（兼容 SSE 与 `window.open` 下载）；③ 移除评论回复通知；④ 对齐深链/比赛接口/5 处版本号与独立分发存储 |
