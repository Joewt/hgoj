# HGOJ v3.4.0 发布说明（Release Notes）

> **发布日期**：2026-12-01
> **版本类型**：MINOR（向下兼容的功能增强与安全加固）
> **配套文档**：[`PRD.md`](PRD.md) ｜ [`DESIGN.md`](DESIGN.md) ｜ [`TASKS.md`](TASKS.md)

---

## 1. 核心亮点

### 1.1 登录/注册可选人机验证：图形验证码与 Cloudflare Turnstile 互斥三选一
- 站点设置新增互斥枚举 `CaptchaProvider`（`none` / `image` / `turnstile`）：支持**都不启用**、**仅图形验证码**或**仅 Cloudflare Turnstile**，从数据模型、API 与前端交互三层避免重复验证。
- 后台「站点设置」页升级为三选一单选组；当后端尚未配置 Turnstile 环境变量时自动禁用 Turnstile 选项并给出配置告警，后端 API 同步拦截未配置切换请求（`400 turnstile_not_configured`），防止误操作锁死登录入口。

### 1.2 发送邮箱验证码强制前置人机验证
- `POST /api/v1/auth/email-code` 接入统一 `verify_human_verification` 校验：启用图形验证码或 Turnstile 时，均**必须先通过人机验证**才能发送邮箱验证码（先于邮箱存在性查询与发信执行，同时防邮箱枚举与刷发信额度）。
- 注册页在开启「注册需验证邮箱」且启用 Turnstile 时，未完成 Turnstile 验证前「发送验证码」按钮处于禁用与点击拦截态；每次发信请求完成（无论成功或失败）自动重置一次性 token。

### 1.3 Cloudflare Turnstile 服务端强校验与双主题/多语言适配
- 后端新增 `turnstile.rs` 模块，基于 `reqwest` 调用 Cloudflare Siteverify API（10 秒超时），严格执行 **Fail-Closed** 原则，校验 `success === true`、接口专属 `action`（`login` / `register` / `email_code`）与可选 `TURNSTILE_ALLOWED_HOSTNAMES` 主机名白名单；`TURNSTILE_SECRET_KEY` 仅存于环境变量且在 `Debug` 与日志中完全脱敏。
- 前端新增按需懒加载组件 `TurnstileWidget.vue`（仅在启用 Turnstile 时加载 Cloudflare 脚本），自动跟随 HGOJ 亮/暗双主题与中英文切换，并在提交失败、过期或切页时安全重置与清理。

### 1.4 生产部署冒烟测试兼容 Cloudflare WAF 托管质询
- `.github/workflows/deploy-prod.yml` 的端到端冒烟步骤新增 `check_page()`：访问生产页面路由 `/` 与 `/problems` 时，除 HTTP `200` 外，将 `403` 且包含响应头 `cf-mitigated: challenge` 识别为 Cloudflare WAF 托管质询生效的预期响应，避免开启全局 WAF 质询后发版冒烟误报失败。

---

## 2. 升级与迁移指南

### 2.1 数据库迁移（自动执行）
- 启动 `hgoj-api` 时将自动执行幂等迁移 `0007_human_verification.sql`：依据现有 `site.captcha_enabled` 值自动写入 `site.captcha_provider`（`false` -> `"none"`，否则 `"image"`）。
- 向下兼容：现有通过 SQL 临时切换 `site.captcha_enabled` 的自动化脚本（如 `scripts/full-compose-test.sh`、`scripts/demo-up.sh`、`scripts/seed-problem-bank.py`）无需改动即可继续工作。

### 2.2 启用 Cloudflare Turnstile 环境变量配置
在生产或演示环境的 `.env`（参考 `deploy/.env.prod.example`）中配置以下变量并重启 `api` 容器后，即可在管理后台「站点设置」中将人机验证切换为 **Cloudflare Turnstile**：

```env
TURNSTILE_SITE_KEY=你的_Site_Key
TURNSTILE_SECRET_KEY=你的_Secret_Key
# 强烈建议在生产环境配置浏览器访问的前端域名白名单（逗号分隔）
TURNSTILE_ALLOWED_HOSTNAMES=hgoj.ac,www.hgoj.ac
```

> **提示**：由于生产架构中 Cloudflare Worker `hgoj-web` 会将上游 `Host` 改写为 `api.hgoj.ac`，而 Turnstile Siteverify 返回的 `hostname` 为用户浏览器实际访问的前端域名，因此 `TURNSTILE_ALLOWED_HOSTNAMES` 必须填写前端域名（如 `hgoj.ac,www.hgoj.ac` 或 `demo.hgoj.ac`），不要填写 `api.hgoj.ac`，生产环境也不要包含 `localhost` / `127.0.0.1`。

---

## 3. Breaking Changes

- **无破坏性变更**：`SiteSettings` 保留 `captcha_enabled` 派生字段，`PATCH /api/v1/admin/settings` 继续兼容旧版仅传 `captcha_enabled` 的调用方式。

---

## 4. 验收记录

- `cargo test --workspace`：全部单元测试通过（含 `turnstile` 配置脱敏与本地 Mock Siteverify 全场景单测、`settings` 新旧配置兼容解析单测）。
- `cargo clippy`：本版本新增与修改文件零告警。
- `node frontend/scripts/check-i18n-keys.mjs`（`pnpm i18n:check`）：通过，中英文语言包键覆盖率与 `vue-i18n` 文案编译无误。
- `vue-tsc --noEmit && vite build`：前端类型检查与生产构建通过。
- OpenAPI 契约：`docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已自动重新生成并同步。
