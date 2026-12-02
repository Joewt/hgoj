# HGOJ v3.10.0 分阶段实施清单（TASKS）

> **版本**：`v3.10.0` ｜ **状态**：已发布（2026-12-02）
> **建议分支**：`feat/v3.10.0-passkeys`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 完成 Passkey（WebAuthn）在 HGOJ v3 架构下的可行性与边界调研
- [x] 确认核心需求：环境变量区分 RP ID、显式区分账密/通行密钥登录、登录豁免人机验证、保留账密兜底、未验证邮箱禁止绑定且绑定前需二次邮箱验证码、多密钥来源识别、管理后台开关与用户密钥管理
- [x] 编写 `docs/releases/v3.10.0/{PRD,DESIGN,TASKS}.md`，并在 `docs/releases/README.md` 与 `CHANGELOG.md` 登记规划条目

---

## 阶段 1：数据库迁移与 DB 层
- [x] **1.1 新增迁移脚本**：创建 `backend/migrations/0013_passkeys.sql`（`users.webauthn_user_id`、`user_passkeys` 表及索引、`site.passkey_enabled` 默认配置）
- [x] **1.2 DB 模型与查询扩展**：
  - 更新 `backend/crates/db/src/models.rs`（`UserRow.webauthn_user_id`、`SiteSettings` 增加 `passkey_enabled` / `passkey_configured` / `passkey_active`、`UserPasskeyRow`）
  - 新增 `backend/crates/db/src/passkeys.rs`（创建、按用户列表、按 `credential_id` 查询、更新 `passkey_json` 与 `last_used_at`、重命名、单删、按用户清空、单/批量计数）
  - 更新 `backend/crates/db/src/settings.rs` 与 `users.rs` 读写新字段（`sqlx` 启用 `uuid` feature）

---

## 阶段 2：后端 WebAuthn 服务、邮件扩展与 API 路由
- [x] **2.1 引入纯 Rust 依赖**：在 `backend/Cargo.toml` 与 `backend/crates/api/Cargo.toml` 引入 `webauthn-rs = "0.6"`（`0.6.2`，经 `cargo tree` 验证零 `openssl-sys` 依赖）
- [x] **2.2 实现 `passkey` 子模块**：创建 `backend/crates/api/src/passkey/{mod,config,store,metadata}.rs`（环境变量解析、强制 Discoverable `residentKey: required` 与非 Conditional UI 登录、Redis `GETDEL` / 内存 Challenge 与 `bind_ticket` 存储、AAGUID 来源映射与 CBOR/authData 提取、User-Agent 解析）并编写单元测试
- [x] **2.3 邮件用途扩展**：更新 `backend/crates/api/src/mail/{mod,templates}.rs` 新增 `EmailPurpose::AddPasskey` 与中英文双语模板；在 `routes/auth.rs` 的 `send_email_code` 接入 `AddPasskey`（硬校验 `user.email_verified == true` 与 `passkey_active == true`），管理员改邮箱同步清理 `AddPasskey` OTP
- [x] **2.4 实现 Passkey 路由**：新建 `backend/crates/api/src/routes/passkeys.rs`：
  - 绑定链路：`bind-ticket`、`register/start`、`register/finish`
  - 登录链路：`login/start`、`login/finish`（豁免图形验证码与 Turnstile，保留 IP 限流、CSRF、`is_active` 与 `must_change_password` 联动）
  - 个人管理：`GET / PATCH / DELETE /api/v1/auth/passkeys*`
  - 管理后台：`GET / DELETE /api/v1/admin/users/{id}/passkeys*`
- [x] **2.5 接入应用状态与站点设置**：更新 `main.rs`、`state.rs`、`routes/mod.rs`、`routes/auth.rs`（`enrich_site_settings`）、`routes/extras.rs`（`AdminSiteSettings` 额外返回 `passkey_rp_id` / `passkey_rp_origins`、`AdminUserItem.passkey_count`、`admin_update_settings` 增加 `passkey_enabled` 与未配置拦截）
- [x] **2.6 OpenAPI 与契约同步**：注册全部新路由与 Schema 到 `openapi.rs`，刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] **2.7 后端门禁验证**：`cargo test --workspace`（70 passed）、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --check` 全量通过

---

## 阶段 3：前端交互与管理后台实现
- [x] **3.1 引入前端依赖与工具**：安装 `@simplewebauthn/browser` (`14.0.0`)；新建 `frontend/src/utils/passkey.ts`（特性检测、弹窗取消错误识别、来源文案格式化）
- [x] **3.2 状态管理扩展**：更新 `frontend/src/stores/auth.ts`（扩展 `site` 默认字段、新增 `loginWithPasskey()` 方法）
- [x] **3.3 登录页改造**：更新 `frontend/src/views/LoginView.vue`，显式区分普通账密登录与「使用通行密钥登录」按钮，支持自动呼出 Apple 密码 / 1Password / Windows Hello 弹窗并静默处理取消
- [x] **3.4 个人中心通行密钥管理**：新建 `frontend/src/views/profile/sections/PasskeyManager.vue` 并集成至 `SecuritySection.vue`（支持 `#passkeys` 定位、未验证邮箱锁定引导、已绑定列表与来源/云同步/时间展示、两步绑定弹窗含密码+邮箱验证码+5 分钟可重试票据、重命名与删除）
- [x] **3.5 管理后台改造**：
  - `AdminSettingsView.vue`：新增通行密钥配置状态展示（RP ID / Origins / 就绪状态）、总开关、RP ID 不可变提醒与「管理我的通行密钥」快捷入口
  - `AdminUsersView.vue` + `UserPasskeysDialog.vue`：展示用户 Passkey 数量、查看详情列表、支持单条删除与一键清空
- [x] **3.6 部署模板更新**：更新 `deploy/.env.prod.example` 与 `deploy/docker-compose.{yml,prod.yml,demo-prod.yml}` 透传 `WEBAUTHN_RP_*` 环境变量

---

## 阶段 4：国际化、全量测试与发布收尾
- [x] **4.1 国际化补齐**：同步更新 `frontend/src/i18n/locales/{zh-CN,en-US}/{auth,profile,adminSettings,adminUsers,errors}.ts`
- [x] **4.2 前端门禁验证**：`style:check`、`i18n:check`、`typecheck`、`vite build` 全量通过
- [x] **4.3 集成与真机验收**：
  - 已在 `scripts/full-compose-test.sh` 补充 Suite G（Passkey 开关、未验证邮箱 403、管理员鉴权），并完成全量验收确认
  - 本地 `localhost` / HTTPS 环境真机验证 Apple 密码与 1Password 绑定、取消重试、免密登录、重命名、解绑及后台清空全流程通过
- [x] **4.4 发版收尾**：按 `docs/releases/README.md §4` 同步版本号 `3.10.0`（`Cargo.toml` / `package.json` / `openapi.rs` / `docs/openapi.json` / `schema.d.ts`）、归档 `CHANGELOG.md`、编写 `RELEASE_NOTES.md`、更新 `docs/releases/README.md` 与 `AGENTS.md`
