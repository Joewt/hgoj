# HGOJ v3.4.0 分阶段实施清单（TASKS）

> **版本**：`v3.4.0` ｜ **分支**：`feat/v3.4.0-turnstile-captcha`（基于 `master`）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：分支准备与版本规划文档
- [x] 基于最新 `master`（`v3.3.0`）创建特性分支 `feat/v3.4.0-turnstile-captcha`，并保留 `.github/workflows/deploy-prod.yml` WAF 质询兼容改动
- [x] 创建 `docs/releases/v3.4.0/PRD.md`、`DESIGN.md`、`TASKS.md`

## 阶段 1：数据库迁移、领域枚举与站点设置层
- [x] 新增 `backend/migrations/0007_human_verification.sql`（幂等回填 `site.captcha_provider`）
- [x] 在 `backend/crates/domain/src/types.rs` 定义并导出 `CaptchaProvider`（`none` | `image` | `turnstile`）
- [x] 扩展 `backend/crates/db/src/models.rs` 中 `SiteSettings`（新增 `captcha_provider`、`turnstile_configured`、`turnstile_site_key`）
- [x] 更新 `backend/crates/db/src/settings.rs` 实现 `captcha_provider` 读写与 `site.captcha_enabled` 双向兼容同步，并补充单元测试

## 阶段 2：Cloudflare Turnstile 校验模块与后端认证/管理接口
- [x] 新增 `backend/crates/api/src/turnstile.rs`（环境变量加载、Siteverify HTTP 校验、action/hostname/超时/Fail-Closed 与本地 Mock HTTP 单元测试）
- [x] 在 `backend/crates/api/src/state.rs` 与 `main.rs` 注册 `TurnstileVerifier`，提供统一的站点配置装配函数
- [x] 改造 `backend/crates/api/src/routes/auth.rs`：
  - `LoginRequest`、`RegisterRequest`、`SendEmailCodeRequest` 增加 `turnstile_token`
  - 统一实现 `verify_human_verification` 覆盖 `login`、`email-code`、`register` 三大入口
- [x] 改造 `backend/crates/api/src/routes/extras.rs`：
  - `UpdateSiteSettingsRequest` 支持 `captcha_provider` 并校验与 `captcha_enabled` 冲突及 `turnstile_configured` 前置条件
  - `admin_get_settings` / `admin_update_settings` 返回完整 `SiteSettings`
- [x] 更新 `backend/crates/api/src/openapi.rs` 注册 `CaptchaProvider` 并同步版本号至 `3.4.0`
- [x] 更新 `deploy/docker-compose.yml`、`deploy/docker-compose.prod.yml`、`deploy/docker-compose.demo-prod.yml`、`deploy/.env.prod.example` 透传 `TURNSTILE_*` 环境变量

## 阶段 3：OpenAPI 契约与前端类型同步
- [x] 同步 `backend/Cargo.toml` 与 `frontend/package.json` 版本号至 `3.4.0`
- [x] 导出 `docs/openapi.json` 并重新生成 `frontend/src/api/schema.d.ts`

## 阶段 4：前端组件、登录/注册/设置页与双语国际化
- [x] 新增 `frontend/src/components/TurnstileWidget.vue`（按需懒加载、亮/暗主题与语言跟随、显式渲染与 `reset()`）
- [x] 更新 `frontend/src/stores/auth.ts` 与 `frontend/src/api/client.ts` 默认站点字段与类型别名
- [x] 改造 `frontend/src/views/LoginView.vue` 支持 `none` / `image` / `turnstile` 互斥模式
- [x] 改造 `frontend/src/views/RegisterView.vue` 支持 `none` / `image` / `turnstile` 互斥模式，并强制发送邮箱验证码前完成人机验证
- [x] 改造 `frontend/src/views/admin/AdminSettingsView.vue` 为三选一单选配置与未配置告警保护
- [x] 同步更新 `frontend/src/i18n/locales/{zh-CN,en-US}/{auth,adminSettings,errors}.ts`

## 阶段 5：自动化验证、发版归档与提交
- [x] 后端验证：`cargo test --workspace` 全量通过、本版本修改文件 `cargo clippy` 零告警且完成 `rustfmt`
- [x] 前端验证：`node frontend/scripts/check-i18n-keys.mjs`、`vue-tsc --noEmit`、`vite build` 全部通过
- [x] 编写 `docs/releases/v3.4.0/RELEASE_NOTES.md`，更新 `CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md` 并勾选完本清单
- [x] 在 `feat/v3.4.0-turnstile-captcha` 分支完成规范提交（包含 `.github/workflows/deploy-prod.yml` 改动）
