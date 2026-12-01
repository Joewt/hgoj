# HGOJ v3.3.0 技术设计（DESIGN）— 邮箱验证与多通道可扩展邮件路由

> **需求文档**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`docs/v3-spec-api-rbac-ui.md`](../../v3-spec-api-rbac-ui.md) · [`v3.2.0 DESIGN`](../v3.2.0/DESIGN.md) · [`frontend/src/i18n/CONVENTIONS.md`](../../../frontend/src/i18n/CONVENTIONS.md)

---

## 1. 架构总览与设计原则

本设计围绕三个核心原则展开：

1. **协议无关的通道抽象**：业务层（`routes/auth.rs` 等）只依赖 `EmailRouter::send(&EmailMessage)`，完全不感知底层是阿里云邮件推送、Resend、Brevo、腾讯云 SES 还是本地日志。
2. **配置驱动的域名路由与链式降级**：同一套二进制可同时挂载多个发信通道，按收件人邮箱域名动态决定主通道与降级顺序（例如 `qq.com / 163.com / *.edu.cn` 走阿里云，`gmail.com / outlook.com` 走国际通道或阿里云，主通道异常自动切备）。
3. **零 SMTP 重依赖**：复用 `backend/Cargo.toml` 既有的 `reqwest 0.12`（`rustls-tls` + `json`）、`sha2 0.10`、`hex 0.4` 与 `redis 0.27`，仅新增轻量的 `hmac` crate 即可完成阿里云 HTTP API 签名，避免引入 `lettre` 及云主机封禁 SMTP 端口的问题。

```text
POST /api/v1/auth/email-code
  │  1. CSRF + 图形验证码 + 邮箱格式/重复性校验
  │  2. Redis 三层频控（60s 冷却 / 邮箱日限 / IP 限流）
  │  3. OsRng 生成 6 位 OTP，加盐 SHA-256 写入 Redis（TTL 10m, attempts=5）
  ▼
EmailRouter::send(msg)
  │  提取收件人域名 -> 精确匹配 > 最长通配后缀 > default_providers
  ├──► [主通道] AliyunDirectMailProvider (HTTPS SingleSendMail)
  │      └─ 成功 -> 写 email_send_logs(sent) 返回 SendReceipt
  │      └─ 可降级错误（超时/5xx/429）-> 写告警日志并切换下一通道
  │      └─ 不可重试错误（非法收件人等）-> 写 email_send_logs(failed) 立即返回
  ├──► [备选/扩展通道] ResendProvider / BrevoProvider / ...
  └──► [本地兜底] ConsoleProvider（未配置外部通道时打印 tracing::info!）
```

---

## 2. 后端通用 `mail` 子模块设计

在 `backend/crates/api/src/mail/` 下建立独立模块，并挂载到 `AppState`（`backend/crates/api/src/state.rs`）：

```text
backend/crates/api/src/mail/
├── mod.rs                 # EmailMessage / EmailPurpose / SendReceipt / MailError / EmailProvider Trait
├── config.rs              # 配置结构、JSON 加载、${ENV_VAR} 展开、默认 console 兜底
├── router.rs              # EmailRouter（域名匹配、链式 Fallback、状态查询 is_production_ready）
├── templates.rs           # 中英文验证码邮件主题、HTML 与纯文本模板渲染
└── providers/
    ├── mod.rs             # 按 kind 工厂化构建各 EmailProvider 实例
    ├── console.rs         # ConsoleProvider（开发/测试日志打印）
    └── aliyun_dm.rs       # AliyunDirectMailProvider（阿里云 SingleSendMail API 签名与调用）
```

### 2.1 核心数据结构与 Trait（`mail/mod.rs`）

```rust
use std::future::Future;
use std::pin::Pin;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EmailPurpose {
    Register,
    // 后续迭代扩展：ResetPassword, ChangeEmail
}

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub to: String,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
    pub purpose: EmailPurpose,
    pub tag: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SendReceipt {
    pub provider_id: String,
    pub provider_kind: &'static str,
    pub message_id: Option<String>, // 如阿里云 EnvId / RequestId
}

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// 网络超时、连接失败、上游 5xx、限流 429 或配额不足：允许路由器降级到下一通道
    #[error("transient mail error ({provider}): {message}")]
    Transient { provider: String, message: String },

    /// 收件人地址非法、参数错误、内容违规：不可重试，直接终止
    #[error("permanent mail error ({provider}): {message}")]
    Permanent { provider: String, message: String },

    /// 通道配置错误或未找到可用通道
    #[error("mail configuration error: {0}")]
    Config(String),
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait EmailProvider: Send + Sync {
    fn id(&self) -> &str;
    fn kind(&self) -> &'static str;
    fn send<'a>(&'a self, msg: &'a EmailMessage) -> BoxFuture<'a, Result<SendReceipt, MailError>>;
}
```

> 使用原生 `Pin<Box<dyn Future>>` 别名避免额外引入 `async-trait` 宏依赖，与现有 Workspace 极简依赖风格保持一致。

### 2.2 域名匹配与链式降级策略（`mail/router.rs`）

`EmailRouter` 在启动时根据配置完成全部 `EmailProvider` 实例化与路由表校验（若路由引用了不存在的 `provider_id`，服务启动阶段即报错 fail-fast，防止运行期才发现配置拼写错误）：

1. **域名提取**：取 `msg.to` 最后一个 `@` 之后的子串并转为 ASCII 小写（如 `Alice@VIP.QQ.COM` → `vip.qq.com`）。
2. **匹配优先级**：
   - **一级（精确匹配）**：规则中不带通配符的条目（如 `qq.com`），用 `HashMap<String, Vec<String>>` 实现 O(1) 查找。
   - **二级（通配后缀匹配）**：规则中形如 `*.edu.cn`、`*.qq.com` 的条目，要求域名以 `.suffix` 结尾；若同时命中多条后缀，按后缀长度降序取**最长匹配**。
   - **三级（默认通道）**：未命中任何规则时使用 `default_providers`。
3. **链式降级执行**：
   - 遍历候选 `provider_id` 列表，调用 `provider.send(msg)`：
     - 返回 `Ok(receipt)`：立即返回。
     - 返回 `Err(MailError::Transient { .. })`：记录 `tracing::warn!` 并继续尝试列表中的下一个通道。
     - 返回 `Err(MailError::Permanent { .. })`：立即中止并返回错误（不切备）。
   - 若所有候选通道均因 `Transient` 失败，返回最后一次错误。
4. **生产就绪标识**：暴露 `has_external_provider(&self) -> bool`（判断是否至少配置了一个非 `console` 通道），供管理端站点设置页提示管理员是否已完成外部发信配置。

### 2.3 配置格式与环境变量加载（`mail/config.rs`）

支持两种加载入口（按优先级）：
1. `MAIL_CONFIG_PATH`：指向本地/容器挂载的 JSON 配置文件（如 `/etc/hgoj/mail.json`）。
2. `MAIL_CONFIG_JSON`：直接通过环境变量传入 JSON 字符串（方便 Docker Compose / CI 注入）。
3. 均未设置时：自动回退为内置 `console` 单通道配置，保证本地开发与演示栈开箱即用。

**配置 Schema 示例**：

```json
{
  "default_providers": ["aliyun_primary"],
  "providers": [
    {
      "id": "aliyun_primary",
      "kind": "aliyun_dm",
      "endpoint": "https://dm.aliyuncs.com",
      "region": "cn-hangzhou",
      "access_key_id": "${ALIYUN_DM_ACCESS_KEY_ID}",
      "access_key_secret": "${ALIYUN_DM_ACCESS_KEY_SECRET}",
      "from_address": "noreply@mail.hgoj.ac",
      "from_alias": "HGOJ",
      "reply_to_address": false,
      "tag_name": "hgoj-auth"
    }
  ],
  "routes": [
    {
      "domains": ["qq.com", "*.qq.com", "163.com", "126.com", "yeah.net", "*.edu.cn"],
      "providers": ["aliyun_primary"]
    },
    {
      "domains": ["gmail.com", "outlook.com", "hotmail.com", "icloud.com"],
      "providers": ["aliyun_primary"]
    }
  ]
}
```

- **占位符展开**：解析配置前对字符串字段执行 `${VAR_NAME}` 替换；若引用的环境变量缺失且对应通道在配置中启用，启动时返回清晰的缺失变量报错。
- **未来扩展其他服务商示例**（无需改路由与业务代码，仅需在 `providers/` 新增对应文件并在 `providers/mod.rs` 注册 `kind`）：
  - `"kind": "resend"`：`api_key`、`from_address`（调用 `POST https://api.resend.com/emails`）
  - `"kind": "brevo"`：`api_key`、`from_address`、`from_alias`（调用 `POST https://api.brevo.com/v3/smtp/email`）
  - `"kind": "tencent_ses"`：`secret_id`、`secret_key`、`region`、`template_id`

### 2.4 阿里云邮件推送适配器详解（`mail/providers/aliyun_dm.rs`）

依据 [阿里云 `SingleSendMail` 官方接口文档](https://help.aliyun.com/zh/direct-mail/api-dm-2015-11-23-singlesendmail)（API 版本 `2015-11-23`）：

- **传输协议**：`POST` HTTPS 请求至配置的 `endpoint`（默认 `https://dm.aliyuncs.com`，表单编码 `application/x-www-form-urlencoded` 或 OpenAPI V3 签名请求），超时设置为 `10s`（复用全局 `reqwest::Client`）。
- **签名算法**：采用阿里云 OpenAPI **V3 签名（`ACS3-HMAC-SHA256`）**：
  - 公共请求头：`x-acs-action: SingleSendMail`、`x-acs-version: 2015-11-23`、`x-acs-date`（UTC ISO-8601 `YYYY-MM-DDTHH:MM:SSZ`）、`x-acs-signature-nonce`（UUID v4）、`x-acs-content-sha256`（请求体 SHA-256 小写十六进制）。
  - 构造规范请求（`CanonicalRequest`）→ 计算 `SHA256(CanonicalRequest)` → 拼接待签字符串 `ACS3-HMAC-SHA256\n<hashed>` → 使用 `HMAC-SHA256(AccessKeySecret, StringToSign)` 生成签名并写入 `Authorization` 头。
  - 依赖增量：Workspace 仅新增 `hmac = "0.12"`（`sha2 = "0.10"`、`hex = "0.4"`、`uuid = "1"`、`chrono = "0.4"`、`reqwest = "0.12"` 均已在 `backend/Cargo.toml` 中存在）。
- **核心业务参数**：
  - `AccountName`：`from_address`（必填，如 `noreply@mail.hgoj.ac`）
  - `AddressType`：`1`（必填，表示使用控制台配置的发信地址）
  - `ReplyToAddress`：`false` 或 `true`（必填，字符串 `"false"` / `"true"`）
  - `ToAddress`：`msg.to`（必填）
  - `Subject`：`msg.subject`（必填，≤ 256 字符）
  - `HtmlBody` / `TextBody`：均传入以提升不同邮件客户端兼容性
  - `FromAlias`：`from_alias`（可选，校验长度 < 15 字符）
  - `ClickTrace`：`"0"`（关闭点击追踪）
  - `TagName`：可选，优先取通道配置或 `msg.tag`
- **响应解析与错误分类**：
  - HTTP `200`：解析 JSON `{ "EnvId": "...", "RequestId": "..." }`，将 `EnvId`（若缺则回退 `RequestId`）作为 `SendReceipt.message_id`。
  - HTTP `4xx`：如 `InvalidReceiverName.Malformed`、`InvalidMailAddress.NotFound`、`InvalidFromAlias.Malformed` 归类为 `MailError::Permanent`；若为 `Throttling` / `InvalidQuota` / HTTP `429` 归类为 `MailError::Transient`（触发降级）。
  - HTTP `5xx` 或 `reqwest` 超时/连接错误：归类为 `MailError::Transient`（触发降级）。

---

## 3. 数据库迁移设计（`0006_email_verification.sql`）

严格遵守 `AGENTS.md` 迁移红线（不修改 `0001`–`0005`，全量幂等）：

```sql
-- HGOJ v3.3.0 migration: Email verification status & masked send audit logs

-- 1. users 表新增邮箱验证状态字段
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS email_verified BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN IF NOT EXISTS email_verified_at TIMESTAMPTZ;

-- 2. 存量用户一次性回填为已验证，保证平滑升级且不阻断老用户
UPDATE users
SET email_verified = true,
    email_verified_at = COALESCE(email_verified_at, created_at)
WHERE email_verified = false
  AND email_verified_at IS NULL;

-- 3. 站点默认开关（默认关闭，不破坏本地演示与现有 E2E）
INSERT INTO settings (key, value)
VALUES ('site.email_verification_required', 'false'::jsonb)
ON CONFLICT (key) DO NOTHING;

-- 4. 发信审计日志表（只存脱敏邮箱，严禁存储明文验证码）
CREATE TABLE IF NOT EXISTS email_send_logs (
    id              BIGSERIAL PRIMARY KEY,
    email_masked    TEXT NOT NULL,
    email_domain    TEXT NOT NULL,
    purpose         TEXT NOT NULL,
    provider_id     TEXT NOT NULL,
    provider_kind   TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('sent', 'failed')),
    provider_msg_id TEXT,
    error_message   TEXT,
    client_ip       INET,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS email_send_logs_created_at_idx
    ON email_send_logs (created_at DESC);

CREATE INDEX IF NOT EXISTS email_send_logs_status_provider_idx
    ON email_send_logs (status, provider_id, created_at DESC);
```

### 存量与特殊写入路径同步

- `hgoj_db::users::CreateUserInput` 新增 `pub email_verified: bool` 字段：
  - 普通自主注册（`routes/auth.rs::register`）：当开启强制验证时校验通过传 `true`，未开启时传 `false`。
  - 管理员批量生成比赛账号（`routes/extras.rs`）：传 `true`。
  - CLI `hgoj-admin` 与 `main.rs` 初始管理员引导：传 `true`。
- `UserRow` 与 `UserInfo` 新增 `email_verified: bool`，供前端个人中心或管理端展示验证状态。

---

## 4. Redis 验证码存储与三层防刷设计

复用 `AppState` 现有的 `RedisBus` 与 `RateLimiter`（`backend/crates/api/src/security.rs`）：

| 维度 | Redis Key 规范 | 值与策略 | TTL |
| --- | --- | --- | --- |
| **验证码主体** | `hgoj:email_otp:{purpose}:{email_lower}` | JSON `{ "code_hash": "<sha256_hex>", "salt": "<hex>", "attempts_left": 5 }` | `600s`（10 分钟） |
| **单邮箱冷却** | `hgoj:email_cd:{purpose}:{email_lower}` | `"1"`（`SET NX EX 60` 原子占位） | `60s` |
| **单邮箱日上限** | `hgoj:email_day:{email_lower}` | 现有 `RateLimiter::check(..., 5, 86400s)` | `24h` |
| **单 IP 频控** | `hgoj:email_ip_min:{ip}` / `hgoj:email_ip_day:{ip}` | 每分钟 3 次、每日 20 次 | `60s` / `24h` |

**校验与消费安全细节**：
- 使用 `rand::rngs::OsRng` 生成 `000000..=999999` 的 6 位零填充数字码与 16 字节随机 `salt`，以 `SHA-256(salt || ":" || code)` 存入 Redis。
- 校验时采用 `subtle::ConstantTimeEq` 比对哈希：
  - 命中：立即 `DEL` 删除该 Key（一次性消费，防止重放）。
  - 未命中：`attempts_left - 1`，若归零立即 `DEL` 并返回 `email_code_expired`；否则写回剩余 TTL 并返回 `email_code_invalid`。
- 若上游发信失败（所有通道均失败），自动释放 `hgoj:email_cd:*` 冷却 Key，避免用户因服务端短暂网络波动白等 60 秒。

---

## 5. 后端 REST API 契约与错误码设计

### 5.1 新增接口：`POST /api/v1/auth/email-code`

- **权限与安全**：需有效会话（`ensure_session` / `load_session_context`）+ `verify_csrf`；若 `site.captcha_enabled == true` 必须校验 `captcha_id` + `captcha_code`。
- **请求体（`SendEmailCodeRequest`）**：
  ```rust
  #[derive(Debug, Deserialize, ToSchema)]
  pub struct SendEmailCodeRequest {
      pub email: String,
      pub purpose: EmailPurpose,          // 首期支持 "register"
      pub captcha_id: Option<String>,
      pub captcha_code: Option<String>,
      pub locale: Option<String>,         // 可选 "zh-CN" | "en-US"，用于选择邮件模板语言
  }
  ```
- **响应体（`SendEmailCodeResponse`，HTTP `200`）**：
  ```rust
  #[derive(Debug, Serialize, ToSchema)]
  pub struct SendEmailCodeResponse {
      pub cooldown_seconds: u32,   // 60
      pub expires_in_seconds: u32, // 600
  }
  ```

### 5.2 扩展接口：`POST /api/v1/auth/register`

- `RegisterRequest` 新增可选字段：`pub email_code: Option<String>`。
- 逻辑变更：
  - 若 `site.email_verification_required == true`：强制校验 `req.email_code`，不通过返回 `400`（`email_code_invalid` / `email_code_expired`）；通过后创建用户并标记 `email_verified = true`。
  - 注意图形验证码复用冲突处理：当开启强制邮箱验证时，图形验证码已在「发送邮箱验证码」步骤校验过一次；提交注册表单时仅在**未开启邮箱验证**时才要求表单内再校验图形验证码，避免用户在注册页输入两次图形验证码的割裂体验。

### 5.3 站点设置与管理端日志接口

- `SiteSettings`（`GET /api/v1/site`、`GET /api/v1/auth/me`）新增：
  - `pub email_verification_required: bool`（持久化在 `settings` 表）
  - `pub mail_configured: bool`（由后端根据 `state.mailer.has_external_provider()` 动态注入，供管理后台提示，不暴露任何密钥或内部通道详情）
- `PATCH /api/v1/admin/settings`（仅 `Admin`）：新增可选字段 `pub email_verification_required: Option<bool>`。
- `GET /api/v1/admin/email-logs`（仅 `Admin`）：支持 `page`、`page_size`、`status`、`provider_id`、`purpose` 查询参数，返回脱敏后的分页发信审计列表。

### 5.4 新增稳定错误码（同步 `frontend/src/i18n/locales/*/errors.ts`）

| 错误码 (`ErrorBody.code`) | HTTP 状态码 | 含义 |
| --- | :---: | --- |
| `email_already_registered` | `409` | 该邮箱已被注册 |
| `email_code_invalid` | `400` | 邮箱验证码错误或缺失 |
| `email_code_expired` | `400` | 邮箱验证码已过期或错误次数过多，请重新获取 |
| `email_code_rate_limited` | `429` | 验证码发送过于频繁，请稍后再试 |
| `mail_send_failed` | `502` | 邮件发送服务暂时不可用，请稍后重试 |

---

## 6. 前端交互与国际化设计

### 6.1 注册页改造（`frontend/src/views/RegisterView.vue`）

- 从 `auth.site?.email_verification_required` 读取当前开关状态：
  - **关闭时**：完全保持现有注册表单（用户名、邮箱、昵称、学校、密码、图形验证码）。
  - **开启时**：
    1. 保留图形验证码输入框，并将其位置上移至「邮箱验证码」之前，提示「填写图形验证码后点击获取邮箱验证码」。
    2. 新增「邮箱验证码」行：6 位数字输入框 +「发送验证码」按钮；点击后调用 `POST /api/v1/auth/email-code`，成功后启动 60 秒倒计时（按钮禁用并显示 `60s 后重试`），若失败则自动刷新图形验证码。
    3. 提交注册时携带 `email_code`，不再重复校验已消耗的图形验证码。

### 6.2 管理端站点设置改造（`frontend/src/views/admin/AdminSettingsView.vue`）

- 新增「注册需验证邮箱」`<el-switch>`。
- 若 `site.mail_configured === false`，在开关下方展示 `<el-alert type="warning">`，提醒管理员当前后端仅启用本地 `console` 日志通道，开启前需配置阿里云邮件推送等外部发信通道。

### 6.3 国际化（i18n）与样式规范

- 同步更新 `frontend/src/i18n/locales/{zh-CN,en-US}/` 下的 `auth.ts`、`adminSettings.ts`、`errors.ts`。
- 任何包含字面 `@` 的示例文本必须写成 `{'@'}`，提交前强制通过 `pnpm i18n:check` 与 `pnpm typecheck`。
- 新增倒计时按钮、告警提示与验证状态标签严格使用 `theme.css` CSS 变量，确保暗黑模式观感一致。

---

## 7. Cloudflare DNS 与阿里云前置部署清单

上线 `hgoj.ac` 生产发信前的一次性云端配置：

1. **子域名隔离**：在阿里云邮件推送控制台新增发信子域名 `mail.hgoj.ac`（不占用根域名 `hgoj.ac`，以便根域名可继续免费使用 Cloudflare Email Routing 接收 `admin@hgoj.ac` 邮件）。
2. **Cloudflare DNS 解析**：将阿里云控制台生成的 4 类记录（所有权 TXT、SPF TXT、DKIM TXT、MX）逐条添加到 Cloudflare DNS，**全部设为灰云（DNS only）**；若后续接入使用 DKIM CNAME 的第三方服务商（如 Brevo），对应 CNAME 须关闭 CNAME Flattening。
3. **DMARC 建议**：添加 `_dmarc.mail.hgoj.ac` TXT 记录，初期建议 `v=DMARC1; p=none;`，验证投递正常后可收紧为 `p=quarantine`。
4. **发信地址与类型**：在阿里云创建发信地址 `noreply@mail.hgoj.ac`，发信类型选择**「触发邮件」**。
5. **RAM 最小权限**：创建专用 RAM 用户并仅授权 `dm:SingleSendMail`，通过环境变量 `ALIYUN_DM_ACCESS_KEY_ID` / `ALIYUN_DM_ACCESS_KEY_SECRET` 注入 `deploy/docker-compose.yml` 中的 `api` 服务。

---

## 8. 涉及文件清单

**新增**
- `backend/migrations/0006_email_verification.sql`
- `backend/crates/db/src/email_logs.rs`
- `backend/crates/api/src/mail/{mod,config,router,templates}.rs`
- `backend/crates/api/src/mail/providers/{mod,console,aliyun_dm}.rs`
- `deploy/mail.example.json`（脱敏示例配置，含阿里云主通道与未来多通道注释）

**修改（后端）**
- `backend/Cargo.toml`（Workspace 新增 `hmac = "0.12"`；发版时同步版本至 `3.3.0`）
- `backend/crates/api/Cargo.toml`（引用 `hmac`）
- `backend/crates/db/src/{lib,models,users,settings}.rs`
- `backend/crates/api/src/{main,state,openapi}.rs`
- `backend/crates/api/src/routes/{mod,auth,admin,extras}.rs`
- `backend/crates/api/src/bin/hgoj_admin.rs`
- `docs/openapi.json`、`frontend/src/api/schema.d.ts`（通过 `./scripts/export-openapi.sh` 自动生成）

**修改（前端与部署）**
- `frontend/src/views/RegisterView.vue`
- `frontend/src/views/admin/AdminSettingsView.vue`
- `frontend/src/i18n/locales/{zh-CN,en-US}/{auth,adminSettings,errors}.ts`
- `deploy/docker-compose.yml`（透传可选 `MAIL_CONFIG_PATH` / `MAIL_CONFIG_JSON` / `ALIYUN_DM_*` 环境变量）
- `frontend/package.json`（发版时同步版本至 `3.3.0`）

---

## 9. 测试与验收策略

| 层级 | 验证内容 |
| --- | --- |
| 后端单元测试 | `EmailRouter` 域名精确/通配/默认路由、可降级错误切备、不可重试错误短路；`AliyunDirectMailProvider` ACS3-HMAC-SHA256 签名向量校验；`${ENV_VAR}` 展开与缺失报错；OTP 哈希生成与常数时间校验 |
| 数据库迁移 | 启动 PostgreSQL 18 验证 `0006_email_verification.sql` 幂等执行，确认存量用户 `email_verified = true` |
| OpenAPI 契约 | 运行 `./scripts/export-openapi.sh`，确认 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 同步无手改 |
| 前端静态门禁 | `cd frontend && pnpm typecheck && pnpm i18n:check && pnpm build` |
| 端到端验收 | `email_verification_required = false` 下跑通 `bash scripts/full-compose-test.sh`；开启后用 `console` 通道完成发送验证码→防刷冷却→错误 5 次失效→正确验证码注册全流程；上线前用真实 `mail.hgoj.ac` 实测 QQ/163/Gmail 收信到达率 |
