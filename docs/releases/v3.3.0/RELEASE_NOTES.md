# HGOJ v3.3.0 发布说明 — 邮箱验证与多通道可扩展邮件路由

> **发布日期**：2026-12-01 ｜ **类型**：MINOR（向下兼容的认证增强与通用发信基础设施）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **数据库迁移**：`0006_email_verification.sql`（全量幂等，自动回填存量用户） ｜ **API 契约变更**：新增 `POST /api/v1/auth/email-code` 与 `GET /api/v1/admin/email-logs`，`RegisterRequest` / `SiteSettings` / `UserInfo` 向下兼容扩展

---

## 1. 版本摘要

`v3.3.0` 为 HGOJ 落地了完整的**注册邮箱验证闭环**与**通道无关的多服务商邮件路由架构**：支持通过通用 **SMTP**（纯 Rust `lettre` + `rustls`，支持隐式 TLS 465 / STARTTLS 587 / 明文）、**阿里云邮件推送 HTTP API**（`SingleSendMail` `ACS3-HMAC-SHA256`）以及本地开发兜底 `console` 日志通道发信，并支持按收件人域名精确/通配路由与链式故障降级。

---

## 2. 核心亮点

1. **通用可扩展 `mail` 子模块**：
   - 统一 `EmailProvider` Trait 与 `EmailRouter`：按收件人域名 **精确匹配 > 最长通配后缀 > 默认通道** 路由，遇到网络超时 / 4xx / 5xx 限流或配额耗尽等可降级错误自动切换备用通道，遇到非法收件人等永久错误立即短路。
   - **内置通用 `smtp` 通道**：基于 `lettre` + `rustls`（零 OpenSSL / C 工具链依赖），兼容阿里云邮件推送 SMTP（`smtpdm.aliyun.com:465`）、QQ/163/Gmail/Resend/Brevo/自建 Postfix 等任意标准 SMTP 服务；同时支持**零 JSON 环境变量快捷配置**（仅设 `SMTP_HOST` / `SMTP_PORT` / `SMTP_FROM_ADDRESS` / `SMTP_PASSWORD` 即可生效）。
   - **内置 `aliyun_dm` 与 `console` 通道**：支持阿里云 OpenAPI V3 签名直连；未配置任何外部通道时自动回退至 `console` 通道打印日志，保障本地开发与 CI 零外部依赖。
2. **安全验证码与三层防刷**：
   - `POST /api/v1/auth/email-code` 强制校验会话 CSRF、图形验证码（当开启时）、邮箱格式与重复性（已注册邮箱返回 `409 email_already_registered` 且不触发发信）。
   - 使用 `OsRng` 生成 6 位随机码，Redis 仅保存加盐 SHA-256 哈希（10 分钟 TTL、5 次试错作废、常数时间比对）；前置三层频控（单邮箱 60s 冷却 / 单邮箱每日 5 次 / 单 IP 每分钟 3 次 & 每日 20 次），上游发信失败自动释放冷却。
   - 注册接口在消费 OTP 前先校验用户名/邮箱冲突，避免用户因重名误耗有效验证码。
3. **平滑升级与动态开关**：
   - `0006_email_verification.sql` 自动将所有存量用户回填为 `email_verified = true`；管理员批量生成的比赛账号与 `hgoj-admin` 创建的管理员账号默认 `email_verified = true`。
   - 站点设置新增 `site.email_verification_required`（默认 `false`），管理员可在后台实时开启/关闭；后端同时注入 `mail_configured` 状态位，未配置外部发信通道时后台给出醒目提示。
4. **脱敏审计日志与全双语 UI**：
   - 新增 `email_send_logs` 审计表与 `GET /api/v1/admin/email-logs`（仅 Admin），仅记录脱敏邮箱（如 `al***@qq.com`）、通道与投递状态，严禁存储明文验证码。
   - 注册页根据开关动态切换邮箱验证码输入与 60 秒倒计时按钮（含图形验证码自动刷新协调）；同步补齐 `zh-CN` / `en-US` 双语及 5 个新错误码映射，通过 `pnpm i18n:check`。

---

## 3. 升级与部署指南

### 3.1 生产环境 SMTP 配置（推荐，零 JSON 文件）

在生产服务器 `/opt/hgoj/.env`（`chmod 600`）中追加以下变量：

```env
SMTP_HOST=smtpdm.aliyun.com
SMTP_PORT=465
SMTP_SECURITY=tls
SMTP_USERNAME=noreply@mail.hgoj.ac
SMTP_PASSWORD=<你的发信地址 SMTP 密码>
SMTP_FROM_ADDRESS=noreply@mail.hgoj.ac
SMTP_FROM_ALIAS=HGOJ
```

> 若未来需要按收件域名分流或多通道主备降级，可改用 `/opt/hgoj/mail/mail.json`（参考 `deploy/mail.example.json`）并在 `.env` 中设置 `MAIL_CONFIG_PATH=/etc/hgoj/mail/mail.json`。

### 3.2 数据库迁移与上线检查

1. 推送 `v3.3.0` Tag 触发 `.github/workflows/deploy-prod.yml`，新版 `hgoj-api` 启动时将自动执行 `0006_email_verification.sql`（升级前脚本会自动 `pg_dump` 备份）。
2. 新版上线后默认**关闭** `email_verification_required`，不影响存量与现有注册流程。
3. 登录后台 **站点设置**：确认黄色「未配置外部发信通道」提示已消失（即 `mail_configured = true`），开启「注册需验证邮箱」并实测 QQ / 163 / Gmail 收信即可。

---

## 4. 兼容性与 Breaking Changes

- **无 Breaking Change**：`email_verification_required` 默认关闭；`RegisterRequest.email_code` 为可选字段；存量用户自动回填 `email_verified = true`。
- **安全红线保持不变**：新增管理接口与设置修改严格受 `Admin` RBAC + CSRF 保护；明文验证码永不入库。

---

## 5. 验收记录

| 项目 | 结果 |
| --- | :---: |
| `cd backend && cargo check --workspace && cargo test --workspace`（29/29，含 `SmtpProvider` 真实 TCP 投递、`EmailRouter` 路由降级、`EmailOtpStore` 与阿里云 V3 签名） | ✅ 通过 |
| `hgoj-admin export-openapi` + `openapi-typescript`（`docs/openapi.json` 与 `schema.d.ts` 同步） | ✅ 通过 |
| `cd frontend && pnpm typecheck && pnpm i18n:check && pnpm build`（819 个静态键 + 双语编译检查） | ✅ 通过 |
| `bash scripts/full-compose-test.sh`（默认开关关闭，Suites A–F 全量端到端） | ✅ 通过 |
| 邮箱验证全流程端到端测试（开启开关下 `console` 通道 12 项场景：防刷冷却、5 次作废、重名保码、脱敏日志、RBAC 与图形验证码联动） | ✅ 通过 |
