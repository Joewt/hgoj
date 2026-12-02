# HGOJ v3.10.0 技术设计（DESIGN）— 通行密钥（Passkey / WebAuthn）登录与多设备管理

> **版本**：`v3.10.0`（已发布，2026-12-02）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.9.2 DESIGN`](../v3.9.2/DESIGN.md) · [`v3.9.0 DESIGN`](../v3.9.0/DESIGN.md) · [`v3.3.0 DESIGN`](../v3.3.0/DESIGN.md)

---

## 1. 整体架构与核心流转

本版本在后端引入纯 RustCrypto 实现的 `webauthn-rs 0.6.x`（零 OpenSSL 依赖），前端引入零运行时依赖的 `@simplewebauthn/browser`，完全复用既有 `RedisBus`、`EmailRouter`、`EmailOtpStore`、`rotate_session_for_user` 与 `verify_csrf` 底座：

```text
[1. 绑定通行密钥（仅限已验证邮箱，防误耗两步授权）]
  Step A: POST /api/v1/auth/email-code { purpose: "add_passkey", captcha/turnstile }
    └─ 登录态 + CSRF + 人机验证 + 三层频控 + 硬校验 user.email_verified == true
    └─ 向数据库 user.email 发 6 位 OTP (hgoj:email_otp:add_passkey:{email})

  Step B: POST /api/v1/auth/passkeys/bind-ticket { password, email_code }
    └─ 登录态 + CSRF + 硬校验 user.email_verified == true + 校验当前密码 + 原子消费 OTP
    └─ Redis 写入一次性绑定票据 hgoj:passkey:ticket:{ticket_id} (TTL 300s, 绑定 session_id + user_id)

  Step C: POST /api/v1/auth/passkeys/register/start { bind_ticket }
    └─ 校验 bind_ticket 有效（不立即销毁，允许弹窗取消后 5 分钟内重试）+ 数量上限(<=10)
    └─ 查该用户已有 credential_id 作为 exclude_credentials
    └─ webauthn.start_passkey_registration(...) -> 存 PasskeyRegistration 状态至 Redis (TTL 300s)
    └─ 返回 { challenge_id, options }

  Step D: 浏览器 navigator.credentials.create(options) -> 用户在 Apple 密码 / 1Password 确认

  Step E: POST /api/v1/auth/passkeys/register/finish { bind_ticket, challenge_id, name?, credential }
    └─ 校验并消费 challenge_id + 校验 bind_ticket -> webauthn.finish_passkey_registration(...)
    └─ 解析 AAGUID 来源 + backup_eligible/backup_state + User-Agent (OS/Browser)
    └─ 写入 user_passkeys 表 + 销毁 bind_ticket -> 返回 PasskeyItem

[2. 通行密钥一键登录（Discoverable Credentials，豁免验证码/Turnstile）]
  Step A: POST /api/v1/auth/passkeys/login/start
    └─ IP 限流 + 会话 CSRF + 校验 passkey_active
    └─ webauthn.start_discoverable_authentication() -> 存 DiscoverableAuthentication 至 Redis (TTL 300s)
    └─ 返回 { challenge_id, options }

  Step B: 浏览器 navigator.credentials.get(options) -> 自动呼出 Apple 密码 / 1Password / Windows Hello

  Step C: POST /api/v1/auth/passkeys/login/finish { challenge_id, credential }
    └─ IP 限流 + 会话 CSRF + 原子消费 challenge_id
    └─ identify_discoverable_authentication(&cred) -> 提取 (user_unique_id, credential_id)
    └─ 查 user_passkeys + users -> finish_discoverable_authentication_v2(...)
    └─ 校验 user.is_active -> 更新 passkey_json (含 sign_count) 与 last_used_at + touch_last_login
    └─ rotate_session_for_user + build_session_cookie -> 返回 AuthMeResponse
```

---

## 2. 数据库迁移设计（`0013_passkeys.sql`）

严格遵守 `AGENTS.md` 迁移红线（禁止修改 `0001`–`0012`，全量幂等，不修改任何存量用户邮箱数据）：

```sql
-- HGOJ v3.10.0 migration: WebAuthn / Passkey credentials & site toggle

-- 1. Stable opaque WebAuthn user handle per user (never expose username/email as handle)
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS webauthn_user_id UUID;

UPDATE users
SET webauthn_user_id = gen_random_uuid()
WHERE webauthn_user_id IS NULL;

ALTER TABLE users
    ALTER COLUMN webauthn_user_id SET DEFAULT gen_random_uuid(),
    ALTER COLUMN webauthn_user_id SET NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS users_webauthn_user_id_uidx
    ON users (webauthn_user_id);

-- 2. User Passkeys table
CREATE TABLE IF NOT EXISTS user_passkeys (
    id              BIGSERIAL PRIMARY KEY,
    user_id         BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    credential_id   TEXT NOT NULL UNIQUE,
    passkey_json    JSONB NOT NULL,
    name            VARCHAR(64) NOT NULL,
    aaguid          VARCHAR(36),
    provider_name   VARCHAR(64) NOT NULL DEFAULT '',
    backup_eligible BOOLEAN NOT NULL DEFAULT false,
    backup_state    BOOLEAN NOT NULL DEFAULT false,
    transports      TEXT[] NOT NULL DEFAULT '{}',
    device_os       VARCHAR(32) NOT NULL DEFAULT '',
    device_browser  VARCHAR(32) NOT NULL DEFAULT '',
    created_ip      INET,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at    TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS user_passkeys_user_id_created_idx
    ON user_passkeys (user_id, created_at DESC);

-- 3. Default site toggle (only takes effect when WEBAUTHN_RP_ID & WEBAUTHN_RP_ORIGINS are configured)
INSERT INTO settings (key, value)
VALUES ('site.passkey_enabled', 'true'::jsonb)
ON CONFLICT (key) DO NOTHING;
```

**设计要点说明**：
- `users.webauthn_user_id`：PostgreSQL 18 原生内置 `gen_random_uuid()`，无需额外扩展；作为 WebAuthn `user.id`（`user_handle`），不随用户名或邮箱变更而变化。
- `credential_id`：存储 Base64URL 编码的凭证 ID，全局 `UNIQUE`，既防止同一凭证绑定到多个账号，又支撑 Discoverable Login 的 `O(1)` 索引查表。
- `passkey_json`：直接持久化 `webauthn_rs::prelude::Passkey` 的 JSON 序列化结果，验签更新 `sign_count` / `backup_state` 时零手工解析 CBOR/COSE 风险。
- `aaguid` / `provider_name` / `device_os` / `device_browser` / `backup_state`：完整保留来源信息，供个人中心与管理后台清晰展示。

---

## 3. 环境变量与运行时配置

### 3.1 环境变量定义

| 环境变量 | 是否必填 | 示例 | 说明 |
| --- | :---: | --- | --- |
| `WEBAUTHN_RP_ID` | 开启时必填 | 生产：`hgoj.ac`<br>演示：`demo.hgoj.ac`<br>本地：`localhost` | Relying Party ID（纯域名，不含协议与端口）。为空时自动禁用 Passkey |
| `WEBAUTHN_RP_ORIGINS` | 开启时必填 | 生产主域与 `www` 子域的 HTTPS 来源，逗号分隔；本地为 Vite 开发端口来源 | 允许的前端来源白名单；所有来源的 Host 必须与 `RP_ID` 同域或为其子域，非 `localhost` 必须为 HTTPS |
| `WEBAUTHN_RP_NAME` | 可选 | `HGOJ`（默认） | 系统弹窗展示的站点名称 |

### 3.2 `WebAuthnService` 模块（`backend/crates/api/src/passkey/`）

- `config.rs`：`WebAuthnConfig::from_env()` 解析环境变量并构造 `WebauthnBuilder::new(rp_id, primary_origin)` + `.append_allowed_origin(...)` + `.rp_name(...)`；配置格式非法时启动阶段 Fail-Fast，未配置时返回 `None`（静默关闭）。
- `store.rs`：`PasskeyStateStore`（参考 `EmailOtpStore` 实现，支持 Redis 主存储 + 本地无 Redis 内存回退）：
  - `hgoj:passkey:ticket:{ticket}`：TTL `300s`，存 `{ user_id, session_id }`（仅在最终绑定成功时消费，支持弹窗取消重试）；
  - `hgoj:passkey:reg:{challenge_id}`：TTL `300s`，存 `{ user_id, state: PasskeyRegistration }`（一次性原子消费）；
  - `hgoj:passkey:auth:{challenge_id}`：TTL `300s`，存 `{ state: DiscoverableAuthentication }`（一次性原子消费）。
- `metadata.rs`：
  - **AAGUID 静态映射表**：内置常见认证器 UUID 映射（Apple iCloud Keychain、1Password、Google Password Manager、Windows Hello 软件/硬件、Bitwarden、Dashlane、KeePassXC、YubiKey 5 系列等）；
  - **User-Agent 轻量解析**：提取 `device_os`（macOS / iOS / Windows / Android / Linux）与 `device_browser`（Safari / Chrome / Edge / Firefox / Arc 等），并拼装易读默认名称（如 `1Password · macOS` 或 `macOS · Chrome`）。

---

## 4. 邮件子模块与站点配置扩展

### 4.1 `EmailPurpose` 新增 `AddPasskey`

- `backend/crates/api/src/mail/mod.rs` 新增 `EmailPurpose::AddPasskey`（序列化为 `"add_passkey"`）。
- `backend/crates/api/src/mail/templates.rs` 补充中英文双语「添加通行密钥验证码」模板。
- `POST /api/v1/auth/email-code` 在 `purpose == AddPasskey` 时：
  1. 强制校验 `require_user(&ctx, true)` + CSRF + `verify_human_verification(..., "email_code", ...)` + 三层频控；
  2. 校验站点 `passkey_active == true`（否则返回 `400 passkey_not_enabled`）；
  3. **硬校验 `user.email_verified == true`**（不受 `site.email_verification_required` 开关影响，无角色豁免，否则返回 `403 email_not_verified_for_passkey`）；
  4. 强制以数据库 `user.email` 为目标发送 6 位 OTP 并写入 `email_send_logs`。

### 4.2 `SiteSettings` 与后台设置扩展

- `SiteSettings`（`hgoj-db/src/models.rs`）新增：`passkey_enabled: bool`、`passkey_configured: bool`、`passkey_active: bool`。
- 管理端设置接口额外返回只读配置状态：`passkey_rp_id: Option<String>`、`passkey_rp_origins: Vec<String>`。
- `PATCH /api/v1/admin/settings` 新增可选 `passkey_enabled: Option<bool>`：当尝试置为 `true` 但 `state.passkey.is_none()` 时返回 `400 passkey_not_configured`。

---

## 5. 后端 REST API 契约与 OpenAPI 适配

> **OpenAPI 适配红线**：`webauthn-rs` 的协议对象结构复杂且未实现 `utoipa::ToSchema`。所有对外 DTO 中统一将协议载荷字段声明为 `serde_json::Value`，Handler 内通过 `serde_json::from_value` 转为 `webauthn-rs` 强类型，维持 `./scripts/export-openapi.sh` 与 `schema.d.ts` 整洁可控。

### 5.1 公共 DTO

```rust
#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyItem {
    pub id: i64,
    pub name: String,
    pub provider_name: String,
    pub aaguid: Option<String>,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub transports: Vec<String>,
    pub device_os: String,
    pub device_browser: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}
```

### 5.2 接口清单

| 方法与路径 | 权限 / 安全校验 | 请求体 | 响应体 | 说明 |
| --- | --- | --- | --- | --- |
| `POST /api/v1/auth/passkeys/bind-ticket` | 登录 + CSRF + `email_verified` + 限流 | `{ password, email_code }` | `{ bind_ticket, expires_in_seconds }` | 校验当前密码并原子消费 `add_passkey` OTP，签发 5 分钟可重试绑定票据 |
| `POST /api/v1/auth/passkeys/register/start` | 登录 + CSRF + `email_verified` + `passkey_active` | `{ bind_ticket }` | `{ challenge_id, options: Value }` | 校验票据与数量上限（≤10），返回 WebAuthn 创建选项（含 `excludeCredentials`，不限制 `authenticatorAttachment`） |
| `POST /api/v1/auth/passkeys/register/finish` | 登录 + CSRF + `email_verified` + `passkey_active` | `{ bind_ticket, challenge_id, name?, credential: Value }` | `PasskeyItem` (`201`) | 验签、解析 AAGUID 与 UA 来源、落库并销毁 `bind_ticket` |
| `POST /api/v1/auth/passkeys/login/start` | 会话 CSRF + IP 限流 + `passkey_active`（豁免验证码） | 无 / `{}` | `{ challenge_id, options: Value }` | 生成 Discoverable Credentials 认证 Challenge |
| `POST /api/v1/auth/passkeys/login/finish` | 会话 CSRF + IP 限流 + `passkey_active`（豁免验证码） | `{ challenge_id, credential: Value }` | `AuthMeResponse` + `Set-Cookie` | 验签、查用户、校验 `is_active`、更新 `sign_count` / `last_used_at` / `last_login_at`、轮换 Session |
| `GET /api/v1/auth/passkeys` | 登录 | 无 | `{ items: [PasskeyItem], max_count: 10 }` | 获取当前用户全部通行密钥 |
| `PATCH /api/v1/auth/passkeys/{id}` | 登录 + CSRF（仅本人） | `{ name }` | `PasskeyItem` | 重命名通行密钥（1–64 字符） |
| `DELETE /api/v1/auth/passkeys/{id}` | 登录 + CSRF（仅本人） | 无 | `204 No Content` | 删除指定通行密钥 |
| `GET /api/v1/admin/users/{id}/passkeys` | Admin | 无 | `{ items: [PasskeyItem] }` | 管理员查看指定用户的全部通行密钥 |
| `DELETE /api/v1/admin/users/{id}/passkeys/{passkey_id}` | Admin + CSRF | 无 | `204 No Content` | 管理员删除指定用户的单条通行密钥 |
| `DELETE /api/v1/admin/users/{id}/passkeys` | Admin + CSRF | 无 | `{ deleted: u64 }` | 管理员一键清空指定用户的全部通行密钥 |

> 同时在 `AdminUserItem`（`GET /api/v1/admin/users`）中补充 `passkey_count: i64`。

### 5.3 新增稳定错误码清单

| 错误码 (`ErrorBody.code`) | HTTP 状态码 | 中文提示 | 英文提示 |
| --- | :---: | --- | --- |
| `passkey_not_configured` | `400` | 服务端尚未配置通行密钥域名（WEBAUTHN_RP_ID / WEBAUTHN_RP_ORIGINS） | Passkeys are not configured on the server (WEBAUTHN_RP_ID / WEBAUTHN_RP_ORIGINS) |
| `passkey_not_enabled` | `400` | 当前站点未启用通行密钥功能 | Passkey authentication is currently disabled on this site |
| `email_not_verified_for_passkey` | `403` | 请先完成邮箱验证后再添加通行密钥 | Please verify your email address before adding a passkey |
| `passkey_bind_ticket_invalid` | `400` | 绑定授权已过期或无效，请重新验证密码与邮箱验证码 | Binding authorization has expired or is invalid; please re-verify |
| `passkey_challenge_expired` | `400` | 通行密钥验证已超时或失效，请重试 | Passkey challenge has expired or is invalid; please try again |
| `passkey_limit_reached` | `400` | 每个账号最多绑定 10 个通行密钥，请先删除不再使用的密钥 | You can register at most 10 passkeys per account |
| `passkey_verification_failed` | `401` | 通行密钥校验失败，请重试或改用账号密码登录 | Passkey verification failed; please try again or sign in with password |
| `passkey_already_registered` | `409` | 该通行密钥已绑定，请勿重复添加 | This passkey is already registered |

---

## 6. 前端架构与交互设计

1. **依赖与工具（`frontend/src/utils/passkey.ts`）**：引入 `@simplewebauthn/browser`，封装 `isPasskeySupported()`、`isUserCancelledPasskeyError(err)`（静默处理 `NotAllowedError` / `AbortError`）与来源展示格式化。
2. **登录页（`LoginView.vue`）**：保留完整账密表单；当 `auth.site.passkey_active && isPasskeySupported()` 时，在下方显式展示分隔线与「使用通行密钥登录」按钮，点击拉起系统/1Password 弹窗，成功按 `must_change_password` 跳转。
3. **个人中心安全页（`SecuritySection.vue` + `PasskeyManager.vue`）**：
   - 未验证邮箱态：明确锁定并引导先验证邮箱；
   - 已绑定列表：展示备注名、来源标签（`1Password` / `Apple iCloud 钥匙串` / `Windows Hello` 等）、云同步角标、绑定环境（OS · 浏览器）、创建时间与最后使用时间，支持重命名与二次确认删除；
   - 两步绑定弹窗：步骤 1 校验当前密码 + `add_passkey` 邮箱验证码换取 5 分钟 `bind_ticket`；步骤 2 可选填备注名并拉起系统/1Password 弹窗（取消可重试）。
4. **管理后台**：
   - `AdminSettingsView.vue`：只读展示 `WEBAUTHN_RP_ID` / `WEBAUTHN_RP_ORIGINS` 就绪状态 + `site.passkey_enabled` 开关 + RP ID 不可变提醒；
   - `AdminUsersView.vue` + `UserPasskeysDialog.vue`：列表展示 `passkey_count`，弹窗查看某用户全部 Passkey 详情，支持单删与一键清空。
5. **部署编排**：更新 `deploy/.env.prod.example` 与 `deploy/docker-compose.{yml,prod.yml,demo-prod.yml}` 透传 `WEBAUTHN_RP_ID`、`WEBAUTHN_RP_ORIGINS`、`WEBAUTHN_RP_NAME`。

---

## 7. 涉及文件清单

**新增**
- `backend/migrations/0013_passkeys.sql`
- `backend/crates/db/src/passkeys.rs`
- `backend/crates/api/src/passkey/{mod,config,store,metadata}.rs`
- `backend/crates/api/src/routes/passkeys.rs`
- `frontend/src/utils/passkey.ts`
- `frontend/src/views/profile/sections/PasskeyManager.vue`
- `frontend/src/views/admin/components/UserPasskeysDialog.vue`

**修改**
- 后端：`backend/Cargo.toml`、`backend/crates/api/Cargo.toml`、`crates/db/src/{lib,models,settings,users}.rs`、`crates/api/src/mail/{mod,templates}.rs`、`crates/api/src/{main,state,openapi}.rs`、`crates/api/src/routes/{mod,auth,extras}.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts`
- 前端与部署：`frontend/package.json`、`src/stores/auth.ts`、`src/views/LoginView.vue`、`src/views/profile/sections/SecuritySection.vue`、`src/views/admin/{AdminSettingsView,AdminUsersView}.vue`、`src/i18n/locales/{zh-CN,en-US}/{auth,profile,adminSettings,adminUsers,errors}.ts`、`deploy/.env.prod.example`、`deploy/docker-compose.{yml,prod.yml,demo-prod.yml}`

---

## 8. 测试与验收策略

- **后端单测**：`WebAuthnConfig::from_env`、Redis/内存 `PasskeyStateStore` 单次消费与 Session 隔离、AAGUID 映射与 UA 解析、`EmailPurpose::AddPasskey` 模板、WebAuthn 注册与验签流程。
- **迁移幂等**：`0013_passkeys.sql` 重复执行幂等、存量用户补齐 `webauthn_user_id` 且零改动邮箱字段、`credential_id` 全局唯一与级联删除。
- **端到端与真机验证**：`full-compose-test.sh` 覆盖开关、未验证邮箱 403、错误密码/OTP 拦截、管理员接口鉴权；本地浏览器真机验证 Apple 密码与 1Password 绑定、取消重试、免验证码登录、重命名与清空。
- **工程门禁**：`./scripts/export-openapi.sh`、`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build`。
