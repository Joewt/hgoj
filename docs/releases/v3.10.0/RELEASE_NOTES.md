# HGOJ v3.10.0 发布说明（Release Notes）

> **版本**：`v3.10.0` ｜ **发布日期**：2026-12-02 ｜ **类型**：MINOR 功能迭代（通行密钥 Passkey / WebAuthn 登录与多设备管理，向下兼容）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

`v3.10.0` 基于 W3C WebAuthn / FIDO2 标准（后端纯 RustCrypto `webauthn-rs 0.6.2` 零 OpenSSL 依赖、前端零运行时依赖 `@simplewebauthn/browser 14.0.0`），为 HGOJ 引入**通行密钥（Passkey）免密登录与多设备运维闭环**，完整保留既有账号密码登录与邮箱找回密码作为机房/临时赛场景兜底：

1. **多环境 RP ID 显式隔离与自动降级**：
   - 新增环境变量 `WEBAUTHN_RP_ID`、`WEBAUTHN_RP_ORIGINS` 与 `WEBAUTHN_RP_NAME`，生产站、演示站与本地开发严格隔离；启动期校验域名与 HTTPS 约束，未配置时自动静默关闭并隐藏前端入口。
   - 站点设置新增 `site.passkey_enabled`（默认 `true`），与环境变量就绪状态联合决定 `passkey_active`；前端叠加 `isSecureContext && browserSupportsWebAuthn()` 能力检测。
2. **登录页显式双通道、免验证码弹窗登录**：
   - 登录页清晰区分「账号密码登录」与「使用通行密钥登录」，不写死 `authenticatorAttachment`，点击即呼出系统/浏览器原生弹窗，自动适配 **macOS Apple 密码、1Password、Windows Hello、Google 密码管理器、手机扫码与 YubiKey**。
   - 通行密钥登录豁免图形验证码与 Cloudflare Turnstile，保留会话 CSRF、IP 限流、`is_active` 校验、`sign_count` / `last_used_at` / `last_login_at` 更新、Session 轮换与 `must_change_password` 跳转联动；用户取消弹窗静默结束不报红错。
3. **高安全绑定门槛与防误耗两步授权**：
   - **仅限已验证邮箱（`email_verified == true`）用户**可绑定通行密钥（无角色豁免，不受 `site.email_verification_required` 影响，未验证返回 `403 email_not_verified_for_passkey`）。
   - 绑定分两步：步骤 1 验证**当前密码 + `add_passkey` 邮箱验证码**（复用人机验证与三层频控），换取绑定当前 Session 的 **5 分钟可重试 `bind_ticket`**；步骤 2 拉起设备/密码管理器创建 Discoverable Passkey，弹窗误关可直接重试无需重发邮件，绑定落库后立即销毁票据。
   - 单用户上限 **10 个**通行密钥，注册携带 `excludeCredentials` 防重，跨账号同凭证冲突返回 `409 passkey_already_registered`。
4. **多密钥来源自动识别与个人安全管理（`/profile/security#passkeys`）**：
   - 内置常见 FIDO2 AAGUID 映射表，即使在 `attestation: "none"` 下仍从 `authenticatorData` / CBOR `attestationObject` 精准提取 AAGUID 识别来源（Apple iCloud 钥匙串、1Password、Google Password Manager、Windows Hello、Bitwarden、Dashlane、KeePassXC、YubiKey 等），同步展示云同步状态、绑定环境（OS · 浏览器）、创建时间与最近使用时间。
   - 支持自定义重命名（1–64 字符）与二次确认解绑；修改密码或找回密码仅注销在线会话，不自动删除已绑定通行密钥。
5. **管理后台运维闭环**：
   - **站点设置（`/admin/settings`）**：只读展示 `WEBAUTHN_RP_ID` / `WEBAUTHN_RP_ORIGINS` 就绪状态、提供全站 `passkey_enabled` 总开关（未配置环境变量时拦截 `400 passkey_not_configured`）、附带「上线后切勿更改 RP ID」提醒及「管理我的通行密钥」快捷直达链接。
   - **用户管理（`/admin/users`）**：列表新增通行密钥数量列，支持弹窗查看任意用户的全部通行密钥详情、单条删除与一键清空全部。

---

## 2. 升级与迁移说明

- **数据库迁移**：新增 [`backend/migrations/0013_passkeys.sql`](../../../backend/migrations/0013_passkeys.sql)（服务启动自动幂等执行）：
  - `users` 表新增 `webauthn_user_id UUID NOT NULL DEFAULT gen_random_uuid()` 并为存量用户自动生成唯一不透明句柄，**不修改任何存量邮箱数据**；
  - 新建 `user_passkeys` 表及 `(user_id, created_at DESC)` 索引、`credential_id` 全局唯一约束；
  - 幂等写入默认配置 `site.passkey_enabled = true`。
- **环境变量配置（按环境在 `.env` 中配置并重启 `hgoj-api`）**：
  - 生产示例：`WEBAUTHN_RP_ID=hgoj.ac`、`WEBAUTHN_RP_ORIGINS=https://hgoj.ac,https://www.hgoj.ac`、`WEBAUTHN_RP_NAME=HGOJ`
  - 演示示例：`WEBAUTHN_RP_ID=demo.hgoj.ac`、`WEBAUTHN_RP_ORIGINS=https://demo.hgoj.ac`、`WEBAUTHN_RP_NAME=HGOJ Demo`
  - 本地开发：`WEBAUTHN_RP_ID=localhost`、`WEBAUTHN_RP_ORIGINS=http://localhost:5173,http://localhost:8080`
  - **注意**：一旦正式环境有用户绑定通行密钥，请勿变更 `WEBAUTHN_RP_ID`，否则已绑定的凭证将全部无法验签。
- **API 契约变更**：
  - 新增认证与个人管理接口：`POST /api/v1/auth/passkeys/bind-ticket`、`POST /api/v1/auth/passkeys/register/{start,finish}`、`POST /api/v1/auth/passkeys/login/{start,finish}`、`GET /api/v1/auth/passkeys`、`PATCH/DELETE /api/v1/auth/passkeys/{id}`。
  - 新增管理端接口：`GET/DELETE /api/v1/admin/users/{id}/passkeys`、`DELETE /api/v1/admin/users/{id}/passkeys/{passkey_id}`。
  - 扩展接口：`EmailPurpose` 新增 `add_passkey`；`SiteSettings` 新增 `passkey_enabled` / `passkey_configured` / `passkey_active`；`/api/v1/admin/settings` 返回 `AdminSiteSettings`（附加 `passkey_rp_id` / `passkey_rp_origins`）并支持更新 `passkey_enabled`；`AdminUserItem` 新增 `passkey_count`。
- **新增稳定错误码**：`passkey_not_configured`（400）、`passkey_not_enabled`（400）、`email_not_verified_for_passkey`（403）、`passkey_bind_ticket_invalid`（400）、`passkey_challenge_expired`（400）、`passkey_limit_reached`（400）、`passkey_verification_failed`（401）、`passkey_already_registered`（409）。

---

## 3. 验证记录

- **后端质量门禁**：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全量通过（70/70 单元测试，含 `WebAuthnConfig`、`PasskeyStateStore` 单次消费与 Session 隔离、AAGUID CBOR/authData 提取与 UA 解析、`EmailPurpose::AddPasskey` 双语模板单测），且 `cargo tree -p hgoj-api -i openssl-sys` 确认为零 OpenSSL 依赖。
- **前端质量门禁**：`pnpm style:check`（0 error / 0 warning，静态内联样式 46/60）、`pnpm i18n:check`（1457 静态键全覆盖、双语编译无误）、`pnpm typecheck`、`pnpm build` 全量通过。
- **集成与真机验收**：已跑通全量验收流程（含 Suite G 权限/开关/邮箱门槛校验及本地真机绑定、弹窗取消重试、免密免验证码登录、来源识别、重命名、解绑与后台管理闭环）。
