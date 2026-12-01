# HGOJ v3.3.0 实施任务清单（TASKS）— 邮箱验证与多通道可扩展邮件路由

> **版本**：`v3.3.0` ｜ **需求**：[`PRD.md`](PRD.md) ｜ **设计**：[`DESIGN.md`](DESIGN.md)
> **开发分支**：`feat/v3.3.0-email-verification`
> **当前状态**：Stage 0–5 全部开发、单测、OpenAPI 同步、前端门禁、Compose E2E 验收与 `v3.3.0` 版本归档已完成（支持通用 SMTP 密码方式与多通道 JSON 路由），待合入 `master` 并推送 `v3.3.0` Tag 部署上线。

---

## Stage 0：需求与技术设计（先行）

- [x] **0.1 需求文档**：`docs/releases/v3.3.0/PRD.md`（背景、FR-01~06、NFR、安全防刷、验收标准、范围外与风险）
- [x] **0.2 技术设计**：`docs/releases/v3.3.0/DESIGN.md`（`EmailProvider` / `EmailRouter` 域名路由与降级、阿里云 `SingleSendMail` V3 签名、迁移 `0006`、Redis OTP 与频控、API 契约、前端改造与 Cloudflare DNS 清单）
- [x] **0.3 实施清单**：本文件 `docs/releases/v3.3.0/TASKS.md`
- [x] **0.4 规划登记**：在 `CHANGELOG.md` 的 `[Unreleased]` 与 `docs/releases/README.md` 版本总览表登记 `v3.3.0`（规划中）
- [x] **0.5 开发分支**：已创建并切换至 `feat/v3.3.0-email-verification`

---

## Stage 1：数据库迁移与数据层扩展

- [x] **1.1 新增迁移脚本**：创建 `backend/migrations/0006_email_verification.sql`（`users` 新增 `email_verified` / `email_verified_at` 并回填存量用户；`settings` 插入 `site.email_verification_required` 默认 `false`；新增 `email_send_logs` 脱敏审计表与索引）
- [x] **1.2 用户模型与创建路径**：更新 `backend/crates/db/src/models.rs` 与 `users.rs`（`UserRow` / `CreateUserInput` 支持 `email_verified` 与 `exists_by_email`）；`routes/extras.rs` 批量建号、`hgoj-admin` CLI 与初始管理员默认写入 `email_verified = true`
- [x] **1.3 站点设置与审计表查询**：更新 `backend/crates/db/src/settings.rs`（读写 `site.email_verification_required`）；新增 `backend/crates/db/src/email_logs.rs`（插入与分页筛选 `email_send_logs`）
- [x] **Stage 1 验证**：`cd backend && cargo check -p hgoj-db` 及 `0006_email_verification.sql` 迁移（PostgreSQL 18 Compose 实测）全部通过

---

## Stage 2：通用可扩展 `mail` 子模块与阿里云适配器

- [x] **2.1 依赖与核心抽象**：在 `backend/crates/api/Cargo.toml` 引用 workspace 既有的 `reqwest`（HMAC-SHA256 改用既有 `sha2` 按 RFC 2104 零新增依赖实现）；创建 `backend/crates/api/src/mail/mod.rs`（`EmailMessage`、`EmailPurpose`、`SendReceipt`、`MailError`、`EmailProvider` Trait）
- [x] **2.2 配置加载与模板渲染**：创建 `mail/config.rs`（支持 `MAIL_CONFIG_PATH` / `MAIL_CONFIG_JSON`、`${ENV_VAR}` 展开与默认 `console` 兜底）与 `mail/templates.rs`（中英文双语验证码主题/HTML/纯文本模板）；新增 `deploy/mail.example.json`
- [x] **2.3 域名路由器与降级引擎**：创建 `mail/router.rs`（精确域名 > 最长通配后缀 > 默认通道、可降级错误自动切备、不可重试错误短路、`has_external_provider()`）
- [x] **2.4 内置通道实现**：创建 `mail/providers/mod.rs`、`console.rs`、`smtp.rs`（基于 `lettre` + `rustls` 纯 Rust 异步通用 SMTP，支持隐式 TLS 465 / STARTTLS 587 / 明文及 `SMTP_*` 环境变量快捷配置）与 `aliyun_dm.rs`（阿里云 `SingleSendMail` 2015-11-23 HTTP POST + `ACS3-HMAC-SHA256` 签名 + 错误码分类）
- [x] **2.5 单元测试**：补齐路由器匹配/降级单测、配置展开与 `SMTP_*` 环境变量单测、`SmtpProvider` 真实 TCP SMTP 投递单测与阿里云 V3 签名单测
- [x] **Stage 2 验证**：`cd backend && cargo test -p hgoj-api mail` 全部单测通过（含通用 `SmtpProvider` 真实 TCP 投递与 MIME 构造测试）

---

## Stage 3：Redis 验证码、认证接口与管理端契约

- [x] **3.1 AppState 挂载**：在 `backend/crates/api/src/state.rs` 与 `main.rs` 初始化并注入 `Arc<EmailRouter>` 与 `Arc<EmailOtpStore>`
- [x] **3.2 Redis OTP 与三层频控**：在 `redis_bus.rs` 新增 KV/TTL 辅助方法，在 `mail/otp.rs` 实现 6 位 `OsRng` 随机码、加盐 SHA-256 哈希存储（10 分钟 TTL、5 次尝试上限、常数时间比对）、60s 冷却与内存降级兜底
- [x] **3.3 认证接口实现**：在 `backend/crates/api/src/routes/auth.rs` 新增 `POST /api/v1/auth/email-code`，升级 `POST /api/v1/auth/register`（支持 `email_code` 并在开启开关时强制校验），在 `domain/error.rs` 补齐 `BadGateway (502)` 与 5 个稳定错误码及 `email_send_logs` 记录
- [x] **3.4 管理端接口与 OpenAPI**：在 `routes/extras.rs` 扩展 `PATCH /api/v1/admin/settings`（`email_verification_required`）、为 `SiteSettings` 注入 `mail_configured`、新增 `GET /api/v1/admin/email-logs`；注册至 `routes/mod.rs` 与 `openapi.rs`，已同步 `docs/openapi.json` 并通过 `openapi-typescript` 重新生成 `frontend/src/api/schema.d.ts`（`deploy/docker-compose.yml` 已透传邮件环境变量）
- [x] **Stage 3 验证**：`cd backend && cargo check --workspace && cargo test --workspace`（24/24 通过），并通过 `hgoj-admin export-openapi` + `openapi-typescript` 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`；补强注册前置用户名/邮箱查重防误耗 OTP 与 `client_ip` 合法 `IpAddr` 校验

---

## Stage 4：前端交互与国际化改造

- [x] **4.1 注册页升级**：改造 `frontend/src/views/RegisterView.vue` 与 `stores/auth.ts`，根据 `site.email_verification_required` 动态展示邮箱验证码输入与 60 秒倒计时按钮，协调图形验证码校验顺序
- [x] **4.2 后台站点设置页升级**：改造 `frontend/src/views/admin/AdminSettingsView.vue`，新增「注册需验证邮箱」开关与 `mail_configured === false` 告警提示
- [x] **4.3 双语 i18n 补齐**：同步更新 `frontend/src/i18n/locales/{zh-CN,en-US}/{auth,adminSettings,errors}.ts`
- [x] **Stage 4 验证**：`cd frontend && npm run typecheck && npm run i18n:check && npm run build` 全部零报错通过

---

## Stage 5：联调验收、云端配置与发布归档

- [x] **5.1 端到端验证**：默认开关关闭下 `bash scripts/full-compose-test.sh`（Suites A–F）全绿；开启开关下实测 `console` 通道注册闭环（无码拒绝对话、已注册邮箱 409、60s 冷却 429、错误 5 次作废、重名不误耗 OTP、成功注册 `email_verified=true`、脱敏审计日志 RBAC 隔离与图形验证码联动）12/12 全绿
- [x] **5.2 生产通道联调**：Cloudflare `mail.hgoj.ac` 灰云 DNS 与发信 SMTP 密码已就绪；后端新增通用 `SmtpProvider`（支持 `SMTP_*` 环境变量零 JSON 配置与 `mail.json` 多通道编排）并补齐生产编排透传，上线后在后台验证实测收信
- [x] **5.3 版本号同步与发布**：按 `docs/releases/README.md` 第 4 节同步 `3.3.0` 版本号、重新导出 OpenAPI、更新 `CHANGELOG.md`、编写 `RELEASE_NOTES.md` 并更新 `docs/releases/README.md` 与 `AGENTS.md`

---

## 附：关键验证命令

```bash
# 后端编译与单测
cd backend && cargo check --workspace && cargo test --workspace

# 同步 OpenAPI 与前端契约类型
./scripts/export-openapi.sh

# 前端类型、i18n 覆盖率与生产构建
cd frontend && pnpm typecheck && pnpm i18n:check && pnpm build

# 全栈端到端验收（需 Compose 运行中）
bash scripts/full-compose-test.sh
```
