# HGOJ v3.10.0 需求文档（PRD）— 通行密钥（Passkey / WebAuthn）登录与多设备管理

> **版本**：`v3.10.0`（MINOR 功能迭代，向下兼容，无需迁移存量用户数据）
> **状态**：已发布（2026-12-02）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.9.2 PRD`](../v3.9.2/PRD.md) · [`v3.9.0 PRD`](../v3.9.0/PRD.md) · [`v3.4.0 PRD`](../v3.4.0/PRD.md) · [`v3.3.0 PRD`](../v3.3.0/PRD.md)

---

## 1. 背景与痛点

当前 HGOJ（`v3.9.2` 基线）仅支持「用户名/邮箱 + 密码（+ 图形验证码 / Cloudflare Turnstile）」方式登录。日常高频刷题与后台管理场景下存在以下体验与安全痛点：

1. **高频输入密码繁琐**：管理员、教师和常驻刷题学生在 Mac / iPhone / Windows / 密码管理器（1Password 等）上频繁登录时，需要反复输入密码并通过人机验证。
2. **账号安全可进一步升级**：引入基于 FIDO2 / WebAuthn 标准的通行密钥（Passkey）后，私钥由设备安全芯片或密码管理器保管且与域名强绑定，天然抗钓鱼、免输密码。
3. **教学与机房场景不可一刀切**：高校机房公用电脑、临时比赛账号等场景无法依赖个人钥匙串同步，Passkey 必须作为**可选体验优化项**，完整保留账密登录与 `v3.9.2` 邮箱找回密码作为兜底。

---

## 2. 版本目标与成功指标

**v3.10.0** 引入基于 WebAuthn / FIDO2 的 **Passkey（通行密钥）** 能力，支持**显式区分普通账密登录与通行密钥弹窗登录**、**严格基于已验证邮箱 + 二次邮箱验证码的绑定门槛**、**多设备来源可辨识管理**以及**后台站点开关与用户通行密钥运维管理**。

| 指标 | 目标 |
| --- | --- |
| 多环境 RP ID 显式隔离 | 通过环境变量显式配置 `WEBAUTHN_RP_ID`、`WEBAUTHN_RP_ORIGINS` 与 `WEBAUTHN_RP_NAME`，生产站、演示站与本地开发严格隔离；未配置或非 HTTPS 环境自动降级隐藏入口 |
| 显式双通道登录 | 登录页清晰区分「账号密码登录」与「通行密钥登录」；点击通行密钥登录呼出系统/浏览器弹窗，自动适配 macOS Apple 密码、1Password、Windows Hello、Google 密码管理器与硬件密钥 |
| 登录体验优化 | 通行密钥登录豁免图形验证码与 Cloudflare Turnstile，保留 IP 限流、CSRF、账号启停与强制改密联动 |
| 账号密码完整保留 | 账密注册、账密登录、修改密码与邮箱找回密码全部保留，Passkey 仅作为可选优化项 |
| 高安全绑定门槛 | **仅限已验证邮箱（`email_verified == true`）用户**可绑定；每次绑定前必须校验**当前密码 + 实时邮箱验证码**，换取 5 分钟可重试授权票据，防止弹窗取消误耗验证码 |
| 多密钥来源清晰可辨 | 自动识别并保存每枚密钥的认证器来源（Apple iCloud 钥匙串、1Password、Google 密码管理器、Windows Hello、Bitwarden、YubiKey 等）、云同步状态、绑定环境（OS/浏览器）、创建时间与最后使用时间，支持重命名与解绑 |
| 管理后台运维闭环 | 后台「站点设置」支持查看环境变量状态与启停站点 Passkey 开关；后台「用户管理」支持查看用户 Passkey 列表、单条删除与一键清空；管理员本人可在安全页或快捷入口绑定自己的 Passkey |
| 工程门禁 | `cargo test --workspace`、`./scripts/export-openapi.sh`、`pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 全量通过，纯 Rust 无 OpenSSL 依赖 |

---

## 3. 功能需求清单（FR）

### 3.1 环境变量与站点开关（FR-01）

1. **显式环境变量**：
   - `WEBAUTHN_RP_ID`：纯域名 Relying Party ID（如生产 `hgoj.ac`、演示 `demo.hgoj.ac`、本地 `localhost`），为空时自动禁用 Passkey。
   - `WEBAUTHN_RP_ORIGINS`：逗号分隔的允许前端来源白名单（如生产站点主域与 `www` 子域，或本地 Vite 端口）。
   - `WEBAUTHN_RP_NAME`：系统/1Password 弹窗中展示的站点名称（默认 `HGOJ`）。
2. **站点配置与降级**：
   - `settings` 表新增 `site.passkey_enabled`（默认 `true`）；`SiteSettings` 新增 `passkey_enabled`、`passkey_configured` 与 `passkey_active`（两者同时为 `true` 时对外生效）。
   - 前端叠加 `browserSupportsWebAuthn()` 检测，在纯内网 HTTP 或旧浏览器上自动隐藏入口。

### 3.2 登录页显式区分双通道登录（FR-02）

1. **双通道交互（`LoginView.vue`）**：
   - 保留现有「用户名/邮箱 + 密码 + 人机验证」表单完整不变。
   - `passkey_active == true` 且浏览器支持时，展示独立的「使用通行密钥登录」按钮，点击后调用标准 `navigator.credentials.get()` 发起 Discoverable Credentials 弹窗登录。
2. **Apple 密码 / 1Password 自动适配**：
   - 前端与后端不写死 `authenticatorAttachment`，由浏览器、操作系统及已安装的密码管理器扩展（1Password / Bitwarden / Apple 密码 / Windows Hello / 手机扫码 / YubiKey）自动接管弹窗。
3. **人机验证豁免与状态联动**：
   - Passkey 登录接口豁免图形验证码与 Cloudflare Turnstile，保留会话 CSRF 与 IP 限流。
   - 验签成功后校验 `user.is_active`、更新 `users.last_login_at` 与 `user_passkeys.last_used_at`、轮换 Session 与 CSRF Token；若 `must_change_password == true`，自动跳转 `/profile/security`。
   - 用户取消弹窗（`NotAllowedError`）静默结束 loading，不弹错误提示。

### 3.3 绑定通行密钥：已验证邮箱 + 二次邮箱验证码门槛（FR-03）

1. **硬性前置条件（无角色豁免）**：
   - 必须 `user.email_verified == true`（不受 `site.email_verification_required` 开关影响，不对 `Teacher` / `Admin` 豁免），未验证用户返回 `403 email_not_verified_for_passkey`。
2. **两步防误耗绑定流程**：
   - **步骤 1（获取绑定授权票据）**：用户输入**当前密码**并发送 `purpose = "add_passkey"` 邮箱验证码（复用 `POST /api/v1/auth/email-code`，走人机验证与三层频控）；服务端验证密码与原子消费 OTP 后，在 Redis 签发绑定当前 Session 的 **5 分钟有效 `bind_ticket`**。
   - **步骤 2（WebAuthn 注册落库）**：携带 `bind_ticket` 发起注册弹窗；若用户误点取消，5 分钟内可直接重试，无需等 60 秒重发邮件；绑定成功后立即销毁票据。
3. **上限与防重**：单用户最多绑定 **10 个**通行密钥，注册选项携带 `excludeCredentials` 防止同设备重复添加。

### 3.4 多通行密钥来源识别与管理（FR-04）

1. **自动来源元信息**：
   - 通过内置静态 AAGUID 映射表识别认证器来源（Apple iCloud 钥匙串、1Password、Google 密码管理器、Windows Hello、Bitwarden、Dashlane、KeePassXC、YubiKey 等）；
   - 记录 `backup_eligible` / `backup_state`（是否云同步）、`User-Agent` 解析出的 `device_os` / `device_browser`、`created_ip`、`created_at` 与 `last_used_at`；
   - 未填自定义名时自动生成默认备注名（如 `1Password (macOS)`）。
2. **个人管理（`/profile/security`）**：支持列表查看、重命名（1–64 字符）与删除解绑（二次确认弹窗，不强制再发邮件以方便应急踢除）。
3. **改密联动**：修改密码或找回密码后仅注销在线会话，不自动删除已绑定的 Passkey。

### 3.5 管理后台 Passkey 运维能力（FR-05）

> 受 WebAuthn 协议约束，私钥只能在持有者本地设备/密码管理器生成，后台无法替其他用户生成私钥。

1. **站点设置（`/admin/settings`）**：只读展示环境变量配置状态（`passkey_configured`、`RP ID`、`Origins`），提供全站 `site.passkey_enabled` 开关（未配置环境变量时拒绝开启）与「`WEBAUTHN_RP_ID` 上线后切勿更改」运维提醒。
2. **用户管理（`/admin/users`）**：展示每名用户的 Passkey 数量，支持打开弹窗查看该用户全部通行密钥（含来源、云同步、绑定环境与时间），支持管理员**删除单条**或**一键清空全部**。
3. **管理员本人绑定**：通过顶栏菜单/安全入口直达 `/profile/security#passkeys` 为管理员自身绑定多设备通行密钥。

---

## 4. 非功能需求与验收标准（DoD）

- **纯 Rust 零 OpenSSL**：后端采用 `webauthn-rs 0.6.x`（RustCrypto），不影响 `Dockerfile.backend`。
- **安全与契约红线**：全量 CSRF / RBAC 校验、Challenge 一次性消费与 `sign_count` 更新、OpenAPI 单一事实源（`./scripts/export-openapi.sh`）、亮/暗主题与双语 i18n 门禁全量通过。
- [x] 配置 `WEBAUTHN_RP_ID` / `WEBAUTHN_RP_ORIGINS` 后 `passkey_active == true`，未配置自动降级关闭。
- [x] 未验证邮箱拦截 `403`；已验证用户需密码 + `add_passkey` 邮箱验证码换取 5 分钟票据后绑定，取消弹窗可重试。
- [x] 登录页显式区分双通道，通行密钥登录豁免验证码/Turnstile，适配 macOS Apple 密码与 1Password。
- [x] 多密钥来源、云同步与使用时间准确展示，支持重命名、删除、防重与 10 个上限。
- [x] 后台支持站点开关、查看用户 Passkey 列表、单删与一键清空。
- [x] `cargo test --workspace`、`pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build`、`bash scripts/full-compose-test.sh` 全量通过。
