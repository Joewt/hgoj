# HGOJ v3.4.0 需求文档（PRD）— 可选人机验证策略（图形验证码 / Cloudflare Turnstile 互斥二选一）

> **版本**：`v3.4.0`（MINOR，向下兼容的认证防护增强与运维部署体验优化）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`v3.3.0 PRD`](../v3.3.0/PRD.md) · [`CHANGELOG`](../../CHANGELOG.md)

---

## 1. 背景与痛点

`v3.3.0` 已上线注册邮箱验证与多通道邮件路由，但在生产环境面对自动化脚本、撞库与恶意刷发验证码邮件时，仅靠自研图形验证码存在以下局限：

1. **交互摩擦与识别率矛盾**：传统图形验证码对真实学生有一定辨识成本，同时面对现代 OCR 与打码脚本防护能力有限。
2. **已有 Cloudflare 基础设施未充分利用**：生产与演示环境已全面接入 Cloudflare，支持引入 **Cloudflare Turnstile** 作为无感/低摩擦人机验证手段。
3. **验证方式缺少互斥建模**：部分自托管或纯内网教学环境（如封闭机房考试、本地开发）无法访问公网 `challenges.cloudflare.com`，仍需保留自研图形验证码或完全关闭人机验证；同时，若允许图形验证码与 Turnstile 同时开启会造成重复校验与体验割裂，需要从配置层面严格实现**「关闭 / 图形验证码 / Cloudflare Turnstile」三选一互斥**。
4. **生产冒烟测试适配 Cloudflare WAF 托管质询**：当生产站点开启 Cloudflare WAF 首次访问托管质询后，发版流水线（`.github/workflows/deploy-prod.yml`）中 `curl` 探测 `/` 与 `/problems` 会收到 `403 + cf-mitigated: challenge`，需要同步放行该预期响应。

---

## 2. 版本目标与成功指标

**v3.4.0** 的目标是在登录、注册与发送邮箱验证码链路中引入 **Cloudflare Turnstile**，并与原有图形验证码形成**互斥二选一（或都不启用）**的人机验证策略；同时将生产部署流水线的 WAF 质询冒烟兼容改动纳入本版本发布。

**成功指标（Definition of Success）**

| 指标 | 目标 |
| --- | --- |
| 策略互斥 | 站点设置支持 `none`（关闭）、`image`（图形验证码）、`turnstile`（Cloudflare Turnstile）三选一；无法同时启用两种人机验证 |
| 邮箱验证码前置拦截 | 开启任一种人机验证（`image` 或 `turnstile`）后，调用 `POST /api/v1/auth/email-code` **必须先通过对应人机验证**才能触发发信 |
| Turnstile 服务端强校验 | 后端通过 Cloudflare Siteverify API 校验 token，严格校验 `success === true`、对应场景 `action`（`login` / `register` / `email_code`）与可选 `hostname` 白名单；网络故障或异常响应一律 Fail-Closed 拒绝 |
| 防误锁保护 | 后端未配置 `TURNSTILE_SITE_KEY` + `TURNSTILE_SECRET_KEY` 时，禁止管理员保存切换为 `turnstile` 模式，防止管理员将自己锁死在登录页外 |
| 向下兼容 | 保留 `site.captcha_enabled` 派生/兼容同步语义，确保现有 `scripts/full-compose-test.sh`、`scripts/demo-up.sh`、`scripts/seed-problem-bank.py` 等自动化脚本零破坏 |
| 国际化与双主题 | 前端新增 Turnstile 组件自动跟随 HGOJ 亮/暗双主题与中英文语言切换；全部新增文案与错误码 100% 同步 `zh-CN` / `en-US`，`pnpm i18n:check` 与 `pnpm typecheck` 零报错 |

---

## 3. 目标用户与核心场景

| 角色 | 典型场景 |
| --- | --- |
| **普通用户 / 学生** | 访问登录页或注册页：若站点启用 Turnstile，页面自动渲染适配当前亮/暗主题与语言的 Turnstile 控件；注册且开启邮箱验证时，先通过 Turnstile（或图形验证码）才能点击发送邮箱验证码；提交失败后控件自动重置以获取新一次性 token |
| **系统管理员（Admin）** | 在后台「站点设置」的「登录/注册人机验证方式」三选一单选组中，按部署环境选择「关闭」「图形验证码」或「Cloudflare Turnstile」；未配置后端 Turnstile 密钥时看到明确告警且无法误切 |
| **运维 / 自动化脚本** | 生产与演示环境在 `.env` 中注入 `TURNSTILE_SITE_KEY`、`TURNSTILE_SECRET_KEY` 与 `TURNSTILE_ALLOWED_HOSTNAMES`；现有通过 `site.captcha_enabled` 临时关闭验证码的 E2E/种子脚本继续正常工作；生产发版流水线冒烟检查正确识别 Cloudflare WAF 托管质询响应 |

---

## 4. 功能需求清单（FR）

### 4.1 互斥人机验证策略与数据库迁移（FR-01）
1. 定义 `CaptchaProvider` 枚举：`none` | `image` | `turnstile`。
2. 数据库迁移 `0007_human_verification.sql` 在 `settings` 表幂等写入 `site.captcha_provider`（依据存量 `site.captcha_enabled` 推导初始值：`false` -> `"none"`，否则 `"image"`）。
3. `SiteSettings` 新增字段：
   - `captcha_provider: CaptchaProvider`（当前生效的人机验证方式）
   - `turnstile_configured: bool`（服务端运行时推导，表示 `TURNSTILE_SITE_KEY` 与 `TURNSTILE_SECRET_KEY` 均已非空配置）
   - `turnstile_site_key: Option<String>`（仅当 `turnstile_configured == true` 时下发给前端用于渲染控件；**严禁下发 `TURNSTILE_SECRET_KEY`**）
   - 保留 `captcha_enabled: bool`（与 `captcha_provider != none` 保持同步，兼容旧脚本与客户端）。
4. `PATCH /api/v1/admin/settings`：
   - 支持更新 `captcha_provider`，同时兼容仅传 `captcha_enabled` 的旧请求；若同时传入且语义矛盾则报 `422 validation_error`。
   - 若请求将 `captcha_provider` 设为 `turnstile` 但 `turnstile_configured == false`，返回 `400 BadRequest`（`code: "turnstile_not_configured"`）。

### 4.2 Cloudflare Turnstile 服务端 Siteverify 校验（FR-02）
1. 后端新增 `turnstile` 模块，通过环境变量加载：
   - `TURNSTILE_SITE_KEY`（公开站点密钥）
   - `TURNSTILE_SECRET_KEY`（服务端私有密钥，兼容回退读取 `TURNSTILE_SECRET`）
   - `TURNSTILE_ALLOWED_HOSTNAMES`（逗号分隔的允许前端主机名白名单，如 `hgoj.ac,www.hgoj.ac`，兼容回退读取 `TURNSTILE_HOSTNAMES`）
   - `TURNSTILE_VERIFY_URL`（可选，默认 `https://challenges.cloudflare.com/turnstile/v0/siteverify`，便于测试与自建代理）
2. 调用 Cloudflare Siteverify API（`POST application/x-www-form-urlencoded`，10 秒超时），携带 `secret`、`response`（长度校验 `1..=2048`）与 `remoteip`。
3. 严格校验响应：
   - `success == true`
   - `action == expected_action`（防止不同接口间跨动作重放 token）
   - 若配置了 `TURNSTILE_ALLOWED_HOSTNAMES`，校验 `hostname` 命中白名单（大小写不敏感）
4. Fail-Closed 原则：网络超时、非 2xx 状态、JSON 解析失败返回 `502 turnstile_unavailable`；校验不通过或缺失 token 返回 `400 turnstile_invalid`；配置缺失时返回 `502 turnstile_not_configured`。

### 4.3 认证接口人机验证闭环（FR-03）
1. `LoginRequest`、`RegisterRequest`、`SendEmailCodeRequest` 均新增可选字段 `turnstile_token: Option<String>`。
2. 统一认证人机校验规则：
   - `POST /api/v1/auth/login`：
     - `none`：跳过；
     - `image`：校验并消费图形验证码；
     - `turnstile`：校验 Turnstile token（`expected_action = "login"`）。
   - `POST /api/v1/auth/email-code`：
     - 无论后续邮箱是否已注册，**必须先执行人机验证**（防枚举与防刷信）：
     - `none`：跳过；
     - `image`：校验并消费图形验证码；
     - `turnstile`：校验 Turnstile token（`expected_action = "email_code"`）。
   - `POST /api/v1/auth/register`：
     - 当 `email_verification_required == true` 时，由于获取邮箱验证码环节已强制通过人机验证且邮箱验证码本身为一次性受限凭证，注册提交阶段不再重复要求二次人机验证（沿用 `v3.3.0` 体验）；
     - 当 `email_verification_required == false` 时，按 `captcha_provider` 强制校验图形验证码或 Turnstile token（`expected_action = "register"`）。

### 4.4 前端组件与页面改造（FR-04）
1. 新增通用 `<TurnstileWidget />` 组件（`frontend/src/components/TurnstileWidget.vue`）：
   - 按需懒加载 `https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit`（不启用 Turnstile 时零外链请求）。
   - 显式渲染、自动跟随 HGOJ 亮/暗主题与当前语言（`zh-cn` / `en`）、暴露 `reset()` 方法并在卸载时清理 widget，处理加载失败与 token 过期回调。
2. `LoginView.vue`：根据 `auth.site.captcha_provider` 动态渲染图形验证码、Turnstile（`action="login"`）或不渲染；提交前校验已获取 token，失败后自动重置 Turnstile 或刷新图形验证码。
3. `RegisterView.vue`：
   - 当 `email_verification_required == true`：在「邮箱验证码」上方按 `captcha_provider` 渲染图形验证码或 Turnstile（`action="email_code"`）；未通过验证时禁用/拦截发送邮箱验证码操作；发送请求完成后（无论成功或失败）重置 Turnstile 或刷新图形验证码。
   - 当 `email_verification_required == false`：在提交按钮上方按 `captcha_provider` 渲染图形验证码或 Turnstile（`action="register"`）；提交失败后重置。
4. `AdminSettingsView.vue`：
   - 将原图形验证码开关升级为三选一互斥单选组（关闭 / 图形验证码 / Cloudflare Turnstile）。
   - 当 `!turnstileConfigured` 时展示环境变量配置提示告警并禁用 Turnstile 选项，防止误操作锁死登录。

### 4.5 运维编排与生产部署流水线（FR-05）
1. 在 `deploy/docker-compose.yml`、`deploy/docker-compose.prod.yml`、`deploy/docker-compose.demo-prod.yml` 与 `deploy/.env.prod.example` 中透传并说明 `TURNSTILE_SITE_KEY`、`TURNSTILE_SECRET_KEY`、`TURNSTILE_ALLOWED_HOSTNAMES`。
2. 在 `.github/workflows/deploy-prod.yml` 中兼容 Cloudflare WAF 托管质询：冒烟检查访问 `/` 与 `/problems` 时，除 HTTP `200` 外，将 `403` 且响应头包含 `cf-mitigated: challenge` 识别为预期防护状态。

---

## 5. 非功能需求（NFR）与安全红线

1. **密钥不入库、不出站、不打日志**：`TURNSTILE_SECRET_KEY` 仅存于服务端环境变量，严禁写入数据库、严禁通过任何 API 响应下发、严禁写入日志。
2. **一次性令牌防重放**：Turnstile token 由 Cloudflare Siteverify 一次性消费，前端在每次请求结束（失败或发信完成）必须立即调用 `reset()`。
3. **CSRF 与限流保留**：现有会话、`X-CSRF-Token`、同源 `Origin` 校验及 Redis IP/邮箱限流全部保持不变，与人机验证叠加生效。
4. **国际化与双主题合规**：前端禁止硬编码面向用户的中英文文案，全部接入 `zh-CN` / `en-US` 语言包并通过 `pnpm i18n:check`；组件复用 `theme.css` 变量。
5. **OpenAPI 契约单一事实源**：所有新增枚举、响应与请求字段通过 `utoipa` 声明并由 `./scripts/export-openapi.sh` 自动同步至 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。

---

## 6. 验收标准

- [ ] `captcha_provider = none` 时：登录、注册、发送邮箱验证码均不展示也不校验图形验证码或 Turnstile。
- [ ] `captcha_provider = image` 时：登录、注册（未开邮箱验证）与发送邮箱验证码均必须通过图形验证码，行为与 `v3.3.0` 完全一致。
- [ ] `captcha_provider = turnstile` 时：
  - 未配置后端密钥无法在后台保存切换为 `turnstile`（返回 `400 turnstile_not_configured`）。
  - 配置密钥后，登录、注册（未开邮箱验证）与发送邮箱验证码均必须携带有效 Turnstile token 且匹配各自 `action`（`login` / `register` / `email_code`）与可选 `hostname` 白名单。
  - 发送邮箱验证码在未通过 Turnstile 前无法发送，后端直接拒绝（`400 turnstile_invalid`）。
- [ ] 兼容验证：直接通过 SQL 将 `site.captcha_enabled` 置为 `false` 时，系统自动等效为 `none`；恢复为 `true` 时自动恢复原已选验证方式。
- [ ] 后端 `cargo test --workspace`、`cargo clippy --workspace` 通过；前端 `pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 通过。
