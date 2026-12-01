# HGOJ v3.4.0 技术设计文档（DESIGN）— 可选人机验证策略（图形验证码 / Cloudflare Turnstile）

> **版本**：`v3.4.0`
> **对应需求**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)

---

## 1. 架构总览

本版本在认证层抽象出统一的人机验证决策与校验链路，数据流如下：

```mermaid
flowchart TD
    Admin["AdminSettingsView\n(none | image | turnstile 三选一)"] -->|PATCH /api/v1/admin/settings| SettingsAPI["extras.rs\n校验 turnstile_configured"]
    SettingsAPI -->|写 site.captcha_provider\n同步写 site.captcha_enabled| PG[(PostgreSQL settings)]

    Browser["LoginView / RegisterView"] -->|GET /api/v1/auth/me| AuthMe["SiteSettings\ncaptcha_provider + turnstile_site_key"]
    Browser -->|mode = image| ImgAPI["POST /api/v1/auth/captcha"]
    Browser -->|mode = turnstile| CFWidget["TurnstileWidget.vue\nchallenges.cloudflare.com/turnstile/v0/api.js"]
    Browser -->|POST login / register / email-code| AuthHandler["routes/auth.rs\nverify_human_verification()"]

    AuthHandler -->|image| ImgCheck["sessions::consume_captcha"]
    AuthHandler -->|turnstile| TSVerify["turnstile.rs\nPOST /turnstile/v0/siteverify"]
    TSVerify -->|success + action + hostname| AuthHandler
```

---

## 2. 数据库与配置模型

### 2.1 数据库迁移（`backend/migrations/0007_human_verification.sql`）

仅新增 `settings` 键 `site.captcha_provider`（JSON 字符串 `"none"` / `"image"` / `"turnstile"`），保持幂等与向下兼容：

```sql
-- HGOJ v3.4.0 migration: Mutually exclusive human verification provider (none | image | turnstile)

INSERT INTO settings (key, value)
SELECT
    'site.captcha_provider',
    CASE
        WHEN COALESCE((SELECT value::text FROM settings WHERE key = 'site.captcha_enabled'), 'true') = 'false'
            THEN '"none"'::jsonb
        ELSE '"image"'::jsonb
    END
ON CONFLICT (key) DO NOTHING;
```

### 2.2 领域枚举（`hgoj-domain`）

在 `backend/crates/domain/src/types.rs` 新增：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaptchaProvider {
    None,
    #[default]
    Image,
    Turnstile,
}
```

### 2.3 `SiteSettings` 与旧开关兼容规则（`hgoj-db`）

```rust
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SiteSettings {
    pub name: String,
    pub registration_enabled: bool,
    pub captcha_enabled: bool,
    #[serde(default)]
    pub captcha_provider: CaptchaProvider,
    #[serde(default)]
    pub turnstile_configured: bool,
    #[serde(default)]
    pub turnstile_site_key: Option<String>,
    pub email_verification_required: bool,
    #[serde(default)]
    pub mail_configured: bool,
}
```

**读取兼容语义（`resolve_captcha_provider`）**：
- `update_site_settings` 每次更新 `captcha_provider` 时，始终同步写入：
  - `site.captcha_provider = <provider>`
  - `site.captcha_enabled = (provider != CaptchaProvider::None)`
- 因此在正常 API 操作下，两键恒满足 `enabled == (provider != None)`。
- 读取时（`get_site_settings`）：
  1. 若 `site.captcha_enabled == Some(false)`（含既有 E2E/演示脚本直接执行 `UPDATE settings SET value = 'false'::jsonb WHERE key = 'site.captcha_enabled'` 的场景），解析结果为 `provider = None, captcha_enabled = false`。
  2. 若 `site.captcha_enabled == Some(true)` 且 `site.captcha_provider == Some(None)`（旧脚本直接执行 `UPDATE ... 'true'::jsonb` 恢复），回退解析为 `provider = Image, captcha_enabled = true`。
  3. 其余情况直接使用 `site.captcha_provider`（缺省时为 `Image`），并令 `captcha_enabled = (provider != None)`。

**写入校验语义（`PATCH /api/v1/admin/settings`）**：
- `UpdateSiteSettingsRequest` 新增 `pub captcha_provider: Option<CaptchaProvider>`，保留 `pub captcha_enabled: Option<bool>`。
- 若两者同时传入且 `(provider != None) != enabled`，返回 `422 validation_error`。
- 若仅传 `captcha_enabled: Some(false)`，等效设为 `CaptchaProvider::None`。
- 若仅传 `captcha_enabled: Some(true)`，当前为 `None` 时切换为 `Image`，否则保留原已选方式。
- 若最终目标 `provider == CaptchaProvider::Turnstile` 且 `!state.turnstile.is_configured()`，返回 `400 BadRequest`（`code: "turnstile_not_configured"`）。

---

## 3. Turnstile 服务端校验模块（`backend/crates/api/src/turnstile.rs`）

### 3.1 环境变量

| 环境变量 | 必填 | 默认值 | 说明 |
| --- | :---: | --- | --- |
| `TURNSTILE_SITE_KEY` | 启用时必填 | 空 | Cloudflare Turnstile 公开 Site Key |
| `TURNSTILE_SECRET_KEY` | 启用时必填 | 空（回退 `TURNSTILE_SECRET`） | Cloudflare Turnstile 私有 Secret Key，绝不入库/不出日志 |
| `TURNSTILE_ALLOWED_HOSTNAMES` | 生产强烈推荐 | 空（回退 `TURNSTILE_HOSTNAMES`） | 逗号分隔的前端允许域名，如 `hgoj.ac,www.hgoj.ac` |
| `TURNSTILE_VERIFY_URL` | 可选 | `https://challenges.cloudflare.com/turnstile/v0/siteverify` | Siteverify 端点，便于集成测试 Mock |

> **说明**：生产部署架构为 `Browser (hgoj.ac) -> CF Worker (hgoj-web) -> HK Caddy (api.hgoj.ac) -> Shanghai hgoj-api`，上游 `Host` 头已被 Worker 改写为 `api.hgoj.ac`，而 Cloudflare Siteverify 返回的 `hostname` 为浏览器实际访问的前端域名（`hgoj.ac` / `www.hgoj.ac` / `demo.hgoj.ac`），因此必须通过 `TURNSTILE_ALLOWED_HOSTNAMES` 显式配置前端白名单。

### 3.2 校验流程

1. 检查 `is_configured()`（`site_key` 与 `secret_key` 均非空），未配置则返回 `502 turnstile_not_configured`。
2. 对传入 `token` 做 `trim()`，为空或长度 `> 2048` 立即返回 `400 turnstile_invalid`。
3. 使用 10 秒超时的 `reqwest::Client` 发送 `POST application/x-www-form-urlencoded`：
   - `secret`: 私有密钥
   - `response`: 客户端 token
   - `remoteip`: 提取自 `client_ip(&headers)`（非空时携带）
4. 网络错误、超时、非 2xx 响应或 JSON 解析失败：记录脱敏 `warn!` 日志（严禁打印 secret/token），返回 `502 turnstile_unavailable`（Fail-Closed）。
5. 业务断言：
   - `resp.success == true`
   - `resp.action.as_deref() == Some(expected_action)`
   - 若 `allowed_hostnames` 非空，则 `resp.hostname` 必须大小写不敏感匹配白名单之一
   - 任一断言失败，记录 `error_codes` / `action` / `hostname` 告警并返回 `400 turnstile_invalid`。

### 3.3 Action 映射表

| 接口 | `expected_action` | 触发条件 |
| --- | --- | --- |
| `POST /api/v1/auth/login` | `login` | `site.captcha_provider == Turnstile` |
| `POST /api/v1/auth/email-code` | `email_code` | `site.captcha_provider == Turnstile` |
| `POST /api/v1/auth/register` | `register` | `site.captcha_provider == Turnstile && !site.email_verification_required` |

---

## 4. API 契约变更

1. **响应扩展**：`SiteSettings`（由 `GET /api/v1/site`、`GET /api/v1/auth/me`、`POST /api/v1/auth/login`、`POST /api/v1/auth/register`、`PATCH /api/v1/auth/password`、`GET/PATCH /api/v1/admin/settings` 返回）新增：
   - `captcha_provider: "none" | "image" | "turnstile"`
   - `turnstile_configured: boolean`
   - `turnstile_site_key: string | null`
2. **请求扩展**：
   - `LoginRequest`: 新增 `turnstile_token?: string | null`
   - `RegisterRequest`: 新增 `turnstile_token?: string | null`
   - `SendEmailCodeRequest`: 新增 `turnstile_token?: string | null`
   - `UpdateSiteSettingsRequest`: 新增 `captcha_provider?: "none" | "image" | "turnstile" | null`
3. **新增错误码**：
   - `turnstile_invalid`（HTTP 400）
   - `turnstile_unavailable`（HTTP 502）
   - `turnstile_not_configured`（HTTP 400 / 502）

所有变更通过 `backend/crates/api/src/openapi.rs` 注册并运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。

---

## 5. 前端组件与交互设计

### 5.1 `frontend/src/components/TurnstileWidget.vue`

- 模块级单例 `loadTurnstileScript()` 注入 `<script src="https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit" async defer>`；若加载失败，清理失败 Promise 以便用户点击重试。
- 挂载后调用 `window.turnstile.render(container, { sitekey, action, theme, language, callback, 'expired-callback', 'timeout-callback', 'error-callback' })`。
- 响应式监听 `themeStore.isDark`、`localeStore.locale`、`siteKey`、`action`，变化时安全 `remove()` 旧实例并重新渲染。
- `defineExpose({ reset })`：供父表单在提交失败或发送邮箱验证码完成后调用，清除已消费的一次性 token。

### 5.2 登录页（`LoginView.vue`）

- 依据 `auth.site.captcha_provider`：
  - `'image'`：展示图形验证码（原有逻辑）。
  - `'turnstile'`：展示 `<TurnstileWidget :site-key="..." action="login" v-model="form.turnstile_token" />`；未完成验证时提交弹出警告提示；请求失败后调用 `turnstileRef.value?.reset()`。
  - `'none'`：不展示任何验证控件。

### 5.3 注册页（`RegisterView.vue`）

- **当 `email_verification_required == true`**：
  - 在邮箱验证码行之前展示人机验证区域：
    - `'image'`：图形验证码 + `captchaBeforeEmailHint`。
    - `'turnstile'`：`<TurnstileWidget action="email_code" />` + `turnstileBeforeEmailHint`。
  - 「发送验证码」按钮：
    - 若开启 `'turnstile'` 且尚未拿到有效 `turnstile_token`，按钮呈禁用状态并在点击兜底拦截，确保必须先通过验证才能发送邮箱验证码；
    - 请求结束后（无论成功或失败）均重置 Turnstile / 刷新图形验证码。
- **当 `email_verification_required == false`**：
  - 在「注册并登录」按钮上方按 `captcha_provider` 展示图形验证码或 `<TurnstileWidget action="register" />`，失败后自动重置。

### 5.4 管理端站点设置（`AdminSettingsView.vue`）

- 展示「登录/注册人机验证方式」单选组（`none` / `image` / `turnstile`），配合功能说明。
- 当 `!turnstileConfigured` 时，禁用 `turnstile` 单选项（若当前数据库意外已处于 `turnstile` 则允许切回其他项）并展示 `<el-alert type="warning">` 说明需配置的环境变量。

---

## 6. 生产流水线兼容（`.github/workflows/deploy-prod.yml`）

在 `verify` Job 中将前端页面路由（`/` 与 `/problems`）的状态检查抽取为 `check_page()` 函数：
- HTTP `200` -> 通过；
- HTTP `403` 且响应头含 `cf-mitigated: challenge`（大小写不敏感）-> 识别为 Cloudflare WAF 托管质询保护生效，通过；
- 其他状态码 -> 失败并中止流水线。
