# HGOJ v3.9.2 技术设计（DESIGN）— 邮箱验证流程重构、未验证限制、管理员改邮与邮箱找回密码

> **版本**：`v3.9.2`（已发布）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`v3.3.0 DESIGN`](../v3.3.0/DESIGN.md) · [`v3.6.0 DESIGN`](../v3.6.0/DESIGN.md) · [`v3.7.0 DESIGN`](../v3.7.0/DESIGN.md) · [`v3.9.0 DESIGN`](../v3.9.0/DESIGN.md)

---

## 1. 整体架构与业务流转

本版本充分复用既有 `v3.3.0` 邮件子系统（`EmailRouter` + `EmailOtpStore` + `email_send_logs`）、`v3.4.0` 互斥人机验证（`verify_human_verification`）、`v3.6.0` 双轨幂等积分账本（`apply_ledger_entry_tx`）以及 `v3.9.0` 个人中心（`/profile/security`），以最小侵入完成三大闭环：

```text
[1. 简化注册]
  POST /api/v1/auth/register
    └─ CSRF + 站点人机验证(action="register") + 用户名/邮箱唯一性校验
    └─ create_user(..., email_verified = false) -> 签发会话登录

[2. 个人中心验证邮箱 + 1 积分]
  POST /api/v1/auth/email-code { purpose: "verify_email", ... }
    └─ 登录态 + CSRF + 人机验证(action="email_code") + 三层频控
    └─ 使用数据库 user.email -> 生成 6 位 OTP (hgoj:email_otp:verify_email:{email}) -> 发信
  POST /api/v1/auth/verify-email { code }
    └─ 登录态 + CSRF -> 原子消费 OTP
    └─ DB 事务：UPDATE users SET email_verified=true, email_verified_at=now()
              + apply_ledger_entry_tx(reason=EmailVerified, +1/+1, idem="email_verify:{uid}")

[3. 自助找回密码（仅限已验证邮箱）]
  POST /api/v1/auth/email-code { email, purpose: "reset_password", ... }
    └─ 会话 CSRF + 人机验证(action="email_code") + 三层频控
    └─ 查用户：须存在、is_active=true、email_verified=true
    └─ 生成 6 位 OTP (hgoj:email_otp:reset_password:{email}) -> 发信
  POST /api/v1/auth/password-reset { email, code, new_password }
    └─ 会话 CSRF + IP/邮箱频控 -> 校验用户已验证 & 新密码强度 -> 原子消费 OTP
    └─ update_password(new_hash, must_change_password=false) + delete_all_user_sessions(uid)
```

---

## 2. 数据库迁移设计（`0012_email_verify_points.sql`）

严格遵守 `AGENTS.md` 迁移红线（不修改 `0001`–`0011`，全量幂等，**不改动任何存量用户邮箱数据**）：

```sql
-- HGOJ v3.9.2 migration: Add email_verified point ledger reason
-- Note: Intentionally does NOT backfill or modify existing users' email / email_verified rows.

ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'email_verified';
```

> **说明**：
> - `users.email_verified` 与 `users.email_verified_at` 已由 `0006_email_verification.sql` 创建；
> - `settings` 中的 `site.email_verification_required` 键已由 `0006_email_verification.sql` 写入，本版本继续复用该键名，语义升级为「是否对未验证邮箱的普通用户启用站内操作限制」（默认保持 `false`，兼容离线教室与 `full-compose-test.sh` 自动化验收，生产站开启即生效）；
> - `users.email` 列类型为 `citext` 且已有唯一约束，可直接支撑管理员改邮时的大小写不敏感唯一性校验。

---

## 3. 领域层与积分账本扩展（`hgoj-domain` & `hgoj-db`）

### 3.1 `hgoj-domain::points`

1. **`PointReason` 枚举新增变体**：
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
   #[sqlx(type_name = "point_reason", rename_all = "snake_case")]
   #[serde(rename_all = "snake_case")]
   pub enum PointReason {
       ProblemFirstAc,
       DailyFirstAc,
       ContestParticipation,
       ContestMedal,
       EmailVerified, // v3.9.2 新增
       HistoricalBackfill,
       AdminGrant,
       AdminSpend,
       AdminPenalty,
       PlagiarismClawback,
       ContestDqClawback,
   }
   ```
2. **邮箱验证奖励分值**：
   - 在 `PointsConfig` 中新增可选配置项 `email_verified_bonus: i32`（默认值 `1`，通过 `PartialPointsConfig` 向后兼容既有 `site.points_config` JSON，校验范围 `0..=1000`）。
   - 验证成功后通过既有 `apply_ledger_entry_tx` 写入：
     - `delta_balance = bonus`（默认 `1`）
     - `delta_lifetime = bonus`（默认 `1`）
     - `reason = PointReason::EmailVerified`
     - `ref_type = Some("user")`, `ref_id = Some(user.id)`
     - `idempotency_key = Some(&format!("email_verify:{}", user.id))`
   - 若 `PointsConfig.enabled == false` 或 `email_verified_bonus <= 0` 或该用户已领取过（`ON CONFLICT (idempotency_key) DO NOTHING`），则仍完成邮箱验证，`points_awarded` 返回 `0`。
3. **`PointsCapabilities` 联动**：
   - 保持 `evaluate_capabilities(cfg, lifetime_points, role)` 纯函数兼容或扩展 `email_verified_restricted: bool`（当 `site.email_verification_required && !user.email_verified && !user.role.is_teacher_or_admin()` 时，`can_comment` / `can_post_solution` / `can_create_bounty` 均为 `false`），使个人中心「成长权益」与评论区展示状态与后端拦截完全一致。

### 3.2 `hgoj-db::users`

新增/扩展以下数据库操作函数（`backend/crates/db/src/users.rs`）：

| 函数 | 职责 |
| --- | --- |
| `find_by_email(pool, email)` | 按 `email = $1::citext` 精确查找用户（供找回密码使用） |
| `exists_by_email_excluding_user(pool, email, exclude_user_id)` | 检查邮箱是否被其他用户占用（供管理员改邮使用） |
| `mark_email_verified_tx(tx, user_id)` | 事务内原子更新 `UPDATE users SET email_verified = true, email_verified_at = now() WHERE id = $1 AND email_verified = false RETURNING ...` |
| `update_user_admin(pool, id, role, is_active, email, email_verified)` | 扩展管理员更新用户：支持同时修改 `email` 与 `email_verified`（修改 `email` 且未显式指定 `email_verified` 时，默认置 `email_verified = false, email_verified_at = NULL`；显式 `email_verified = true` 时写 `email_verified_at = now()`；显式 `false` 时置 `NULL`） |

---

## 4. 邮件与 OTP 子模块升级（`backend/crates/api/src/mail/`）

### 4.1 `EmailPurpose` 枚举重构（`mail/mod.rs`）

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EmailPurpose {
    VerifyEmail,
    ResetPassword,
}

impl EmailPurpose {
    pub fn as_str(&self) -> &'static str {
        match self {
            EmailPurpose::VerifyEmail => "verify_email",
            EmailPurpose::ResetPassword => "reset_password",
        }
    }
}
```

> 由于注册取消邮箱验证码，`EmailPurpose::Register` 退场；Redis Key 前缀 `hgoj:email_otp:{purpose}:{email}` 与 `hgoj:email_cd:{purpose}:{email}` 天然隔离 `verify_email` 与 `reset_password` 两个场景，互不干扰。

### 4.2 `EmailOtpStore` 补充清理能力（`mail/otp.rs`）

- 新增 `pub async fn clear_otp(&self, purpose: EmailPurpose, email: &str)`，在管理员修改用户邮箱时顺带清理旧邮箱未过期的 `VerifyEmail` / `ResetPassword` OTP。

### 4.3 双语邮件模板分场景渲染（`mail/templates.rs`）

根据 `purpose` 分别渲染中/英文主题与正文：

| `purpose` | 中文主题 | 英文主题 | 正文要点 |
| --- | --- | --- | --- |
| `VerifyEmail` | `[{site}] 邮箱验证验证码：{code}` | `[{site}] Email Verification Code: {code}` | 提示在个人中心输入验证码完成邮箱验证，10 分钟内有效 |
| `ResetPassword` | `[{site}] 重置密码验证码：{code}` | `[{site}] Password Reset Code: {code}` | 提示正在进行找回密码操作，切勿泄露给他人，如非本人操作请忽略 |

---

## 5. 未验证邮箱权限守卫设计

### 5.1 统一守卫函数（`backend/crates/api/src/auth_extract.rs`）

新增轻量复用函数，避免在各路由中重复写判断逻辑：

```rust
/// Enforce verified-email restriction for regular users when `site.email_verification_required` is enabled.
/// Teachers and Admins are always exempted.
pub fn require_verified_email(user: &UserRow, site: &SiteSettings) -> Result<(), AppError> {
    if site.email_verification_required
        && !user.email_verified
        && !user.role.is_teacher_or_admin()
    {
        return Err(AppError::forbidden(
            "email_verification_required",
            "请先在个人中心验证邮箱后再执行此操作",
        ));
    }
    Ok(())
}
```

### 5.2 路由拦截清单与比赛链路豁免

以下路由在完成 `require_user` 与 `verify_csrf` 后、执行核心业务逻辑前加载站点设置并调用 `require_verified_email(user, &site)?`：

| 模块 | 路由 | 拦截条件与豁免说明 |
| --- | --- | --- |
| 提交 | `POST /api/v1/submissions` | **仅当 `req.contest_id.is_none()`（公开题提交）时拦截**；当 `req.contest_id.is_some()`（赛内提交）时**直接豁免**，保证未验证或批量比赛账号可正常交题 |
| 自测 | `POST /api/v1/runs` | `CreateCustomRunRequest` 新增可选字段 `pub contest_id: Option<i64>`：若未传 `contest_id` 则执行 `require_verified_email`；若传入 `contest_id`，校验比赛存在、用户有权访问（`user_has_contest_access`）且处于赛中（或具备比赛管理权）后**豁免**，保证比赛做题页自测不受阻断 |
| 评论 | `POST /api/v1/comments`、`PATCH /api/v1/comments/{id}`、`POST /api/v1/comments/{id}/like`、`POST /api/v1/comments/{id}/report` | 禁止未验证普通用户发表/编辑/点赞/举报评论（允许软删自己历史评论） |
| 评论读取元数据 | `GET /api/v1/comments` | `CommentListResponse` 联动 `can_comment` 判定（未验证受限时为 `false`），方便前端展示「验证邮箱后即可评论」提示 |
| 个人资料 | `PATCH /api/v1/users/me` | 禁止未验证普通用户修改公开昵称、学校与个性签名 |
| 题单与收藏 | `POST /api/v1/problems/{id}/favorite`、`DELETE /api/v1/problems/{id}/favorite`、`POST /api/v1/problem-lists`、`PATCH/DELETE /api/v1/problem-lists/{id}`、`POST/PUT/DELETE /api/v1/problem-lists/{id}/items*` | 禁止未验证普通用户创建/修改个人题单与收藏 |

**显式白名单（绝不拦截）**：
- **比赛准入与参赛**：`POST /api/v1/contests/{id}/join`（私有比赛密码加入）、赛内 `POST /api/v1/submissions`、赛中 `POST /api/v1/runs`（带有效 `contest_id`）
- **认证与验证**：`POST /api/v1/auth/logout`、`PATCH /api/v1/auth/password`、`POST /api/v1/auth/email-code`（`verify_email`）、`POST /api/v1/auth/verify-email`
- **全部公开/登录只读 `GET` 接口**

### 5.3 批量比赛账号与内网部署联动

- `POST /api/v1/admin/users/batch-generate`（`routes/extras.rs`）：创建批量比赛账号时由原 `email_verified: true` 调整为 `email_verified: false`（因默认使用 `@contest.hgoj.local` 占位邮箱，并非真实可收信邮箱），防止占位邮箱被误用于触发找回密码发信；依托 §5.2 比赛链路全量豁免，批量账号完整参赛不受任何影响。
- **前端比赛做题页自测传参**：`ProblemDetailView.vue` 在处于比赛题目路由（`/contests/:contestId/problems/:label`）时，调用 `POST /api/v1/runs` 同步透传当前 `contest_id`，且在比赛上下文中不对未验证用户显示提交/自测限制拦截提示。
- **内网离线环境排查结论**：除邮箱验证与找回密码外，全库唯一会由 `email` 触发外部网络请求的是 `avatar_url`（Cravatar/Gravatar，失败自动回落本地 `Identicon`）；纯内网比赛环境建议将 `site.avatar_provider` 设为 `none`、`site.captcha_provider` 设为 `none` 或 `image`，其余所有核心竞赛与判题功能均完全独立于邮箱状态。

---

## 6. 后端 REST API 契约与错误码

### 6.1 修改：`POST /api/v1/auth/register`

- **请求体（`RegisterRequest`）**：移除 `email_code` 字段。
- **逻辑变更**：
  - 始终调用 `verify_human_verification(..., "register", ...)`（不再因 `site.email_verification_required` 跳过）。
  - 固定传 `email_verified: false` 给 `create_user`。
  - 响应体 `AuthMeResponse` 不变（其中 `user.email_verified` 为 `false`）。

### 6.2 升级：`POST /api/v1/auth/email-code`

- **请求体（`SendEmailCodeRequest`）**：
  ```rust
  #[derive(Debug, Deserialize, ToSchema)]
  pub struct SendEmailCodeRequest {
      /// `reset_password` 场景必填；`verify_email` 场景可省略（服务端强制取当前登录用户的数据库邮箱）
      pub email: Option<String>,
      pub purpose: EmailPurpose, // "verify_email" | "reset_password"
      pub captcha_id: Option<String>,
      pub captcha_code: Option<String>,
      pub turnstile_token: Option<String>,
      pub locale: Option<String>,
  }
  ```
- **分场景处理逻辑**：
  1. 公共前置校验：IP 限流（3 次/分、20 次/日）→ 会话 CSRF → `verify_human_verification(..., "email_code", ...)`。
  2. **`EmailPurpose::VerifyEmail`**：
     - 校验登录态 `require_user(&ctx, true)`；
     - 若 `user.email_verified == true`，返回 `409 email_already_verified`；
     - 若请求传了 `email` 且与 `user.email` 不一致（忽略大小写），返回 `400 validation_error`；
     - 确定发信目标 `target_email = user.email`。
  3. **`EmailPurpose::ResetPassword`**：
     - 校验 `req.email` 非空且格式合法（`extract_email_domain` + `len <= 128`）；
     - 查询 `find_by_email(&state.pool, email)`：
       - 不存在或 `!user.is_active` → 返回 `400 password_reset_unavailable`（"未找到该邮箱对应的可用账号"）；
       - `!user.email_verified` → 返回 `400 email_not_verified`（"该邮箱尚未验证，无法用于找回密码，请联系管理员重置"）；
     - 确定发信目标 `target_email = user.email`。
  4. 公共发信流程：邮箱 60s 冷却 → 邮箱日限 5 次 → `issue_code(purpose, target_email)` → `render_verification_email` → `mailer.send` → 写入脱敏 `email_send_logs` → 返回 `SendEmailCodeResponse { cooldown_seconds: 60, expires_in_seconds: 600 }`。

### 6.3 新增：`POST /api/v1/auth/verify-email`

- **权限**：需已登录（`require_user(&ctx, true)`）+ CSRF 校验。
- **请求体（`VerifyEmailRequest`）**：
  ```rust
  #[derive(Debug, Deserialize, ToSchema)]
  pub struct VerifyEmailRequest {
      pub code: String,
  }
  ```
- **响应体（`VerifyEmailResponse`，HTTP `200`）**：
  ```rust
  #[derive(Debug, Serialize, ToSchema)]
  pub struct VerifyEmailResponse {
      pub user: UserInfo,
      pub points_awarded: i32,
  }
  ```
- **执行流程**：
  1. 若 `user.email_verified == true`，返回 `409 email_already_verified`。
  2. 调用 `state.email_otp.verify_and_consume(EmailPurpose::VerifyEmail, &user.email, &req.code)`（失败返回 `400 email_code_invalid` 或 `400 email_code_expired`）。
  3. 开启数据库事务 `tx`：
     - 调用 `mark_email_verified_tx(&mut tx, user.id)`；若因并发已被其他请求验证，则提交空事务并返回当前用户信息与 `points_awarded: 0`。
     - 读取 `PointsConfig`，若 `cfg.enabled && cfg.email_verified_bonus > 0`，调用 `apply_ledger_entry_tx` 写入 `PointReason::EmailVerified`，`idempotency_key = format!("email_verify:{}", user.id)`，记录实际入账 `points_awarded`（若此前已领过则为 `0`）。
     - 提交事务并重新加载最新 `UserRow`（含最新 `points_balance` / `lifetime_points`），返回 `VerifyEmailResponse`。

### 6.4 新增：`POST /api/v1/auth/password-reset`

- **权限**：无需登录态；需有效会话 + `verify_csrf` + 独立频控（按 IP 每分钟 5 次 + 按邮箱每分钟 5 次）。
- **请求体（`ConfirmPasswordResetRequest`）**：
  ```rust
  #[derive(Debug, Deserialize, ToSchema)]
  pub struct ConfirmPasswordResetRequest {
      pub email: String,
      pub code: String,
      pub new_password: String,
  }
  ```
- **响应体（`ConfirmPasswordResetResponse`，HTTP `200`）**：
  ```rust
  #[derive(Debug, Serialize, ToSchema)]
  pub struct ConfirmPasswordResetResponse {
      pub ok: bool,
  }
  ```
- **执行流程**：
  1. 校验邮箱格式与 `validate_password_strength(&req.new_password)`（先于 OTP 消费执行，防止因密码太短白白消耗有效验证码）。
  2. 查询 `find_by_email(&state.pool, email)`：
     - 不存在或 `!user.is_active` → 返回 `400 password_reset_unavailable`；
     - `!user.email_verified` → 返回 `400 email_not_verified`。
  3. 调用 `state.email_otp.verify_and_consume(EmailPurpose::ResetPassword, &user.email, &req.code)`。
  4. `hash_password(&req.new_password)` → `update_password(&state.pool, user.id, &hash, false)` → `delete_all_user_sessions(&state.pool, user.id)`。
  5. 返回 `200 { ok: true }`。

### 6.5 扩展：`PATCH /api/v1/admin/users/{id}`

- **请求体（`AdminUpdateUserRequest`）**：
  ```rust
  #[derive(Debug, Deserialize, ToSchema)]
  pub struct AdminUpdateUserRequest {
      pub role: Option<UserRole>,
      pub is_active: Option<bool>,
      pub email: Option<String>,
      pub email_verified: Option<bool>,
  }
  ```
- **校验与副作用**：
  - 若 `req.email` 为 `Some(raw)`：
    - 去除首尾空白，校验 `extract_email_domain(trimmed).is_some()` 且 `trimmed.len() <= 128`；
    - 若与 `target.email`（忽略大小写）不同，调用 `exists_by_email_excluding_user(&state.pool, trimmed, id)`，已存在则返回 `409 email_already_registered`；
    - 计算最终 `next_verified`：`req.email_verified.unwrap_or(false)`；
    - 更新成功后调用 `state.email_otp.clear_otp(EmailPurpose::VerifyEmail, &target.email)` 与 `clear_otp(EmailPurpose::ResetPassword, &target.email)`。
  - 若 `req.email` 为 `None` 且 `req.email_verified` 为 `Some(v)`：仅更新验证状态与 `email_verified_at`。
  - 响应仍为 `AdminUserItem`（已包含 `email` 与 `email_verified` 字段）。

### 6.6 新增稳定错误码清单

同步写入 `frontend/src/i18n/locales/{zh-CN,en-US}/errors.ts`：

| 错误码 (`ErrorBody.code`) | HTTP 状态码 | 中文提示 | 英文提示 |
| --- | :---: | --- | --- |
| `email_already_verified` | `409` | 当前邮箱已完成验证，无需重复验证 | Your email address is already verified |
| `email_not_verified` | `400` | 该邮箱尚未验证，无法用于找回密码，请联系管理员重置 | This email is not verified and cannot be used to reset your password |
| `email_verification_required` | `403` | 请先在个人中心验证邮箱后再执行此操作 | Please verify your email in Profile Settings before performing this action |
| `password_reset_unavailable` | `400` | 未找到该邮箱对应的可用账号 | No eligible account was found for this email address |

---

## 7. 前端架构与交互设计

### 7.1 注册页简化（`frontend/src/views/RegisterView.vue`）

- 移除 `needEmailVerification`、`sendingCode`、`cooldown`、`cooldownTimer`、`form.email_code`、`handleSendEmailCode` 及对应模板块。
- 保留用户名、邮箱、昵称、学校、密码与底部统一的人机验证区（`image` / `turnstile` `action="register"`）。
- `stores/auth.ts` 的 `register()` 入参同步移除 `email_code`。

### 7.2 个人中心邮箱验证（`SecuritySection.vue` / `SettingsSection.vue` / `OverviewSection.vue`）

- **`SecuritySection.vue`（`/profile/security`）**：
  - 在「绑定邮箱」`<el-descriptions>` 展示邮箱与 `已验证 / 未验证` `<el-tag>`。
  - 当 `!auth.user.email_verified` 时，在下方展开验证卡片（使用 `surface-card` 与 `tokens.css` 变量）：
    - 说明文案：「验证邮箱后即可解除未验证账号限制，并获得 +1 积分奖励（每账号限领一次）」；
    - 按 `auth.captchaProvider` 渲染图形验证码或 `TurnstileWidget`（`action="email_code"`）；
    - 6 位验证码输入框 +「发送验证码」按钮（带 60s 本地倒计时，调用 `POST /api/v1/auth/email-code` with `purpose: 'verify_email'`）；
    - 「验证邮箱」提交按钮（调用 `POST /api/v1/auth/verify-email`），成功后用返回的 `data.user` 更新 `auth.user`（实时刷新导航栏积分与已验证徽标），并按 `data.points_awarded > 0` 弹出对应成功提示。
- **`SettingsSection.vue` 与 `OverviewSection.vue`**：
  - 当 `!auth.user.email_verified` 时，在页面顶部展示 `<el-alert type="warning">`，内嵌 `<router-link to="/profile/security">` 快捷跳转去验证。

### 7.3 找回密码页与登录页入口（`LoginView.vue` & `ForgotPasswordView.vue`）

- **路由（`frontend/src/router/index.ts`）**：在公开布局下新增：
  ```ts
  {
    path: 'forgot-password',
    name: 'forgot-password',
    meta: { titleKey: 'nav.forgotPassword' },
    component: () => import('@/views/ForgotPasswordView.vue'),
  }
  ```
- **`LoginView.vue`**：在密码输入框标签右侧或提交按钮下方新增 `<router-link to="/forgot-password">{{ t('auth.login.forgotPassword') }}</router-link>`。
- **`ForgotPasswordView.vue`**（新建）：
  - 与 `LoginView.vue` / `RegisterView.vue` 视觉完全一致（`.auth-wrap` + `.surface-card.auth-card`）。
  - 表单字段：
    1. 已验证邮箱输入框（带格式校验与提示「仅支持已完成验证的邮箱」）
    2. 人机验证区（`image` / `turnstile` `action="email_code"`，发送验证码前必须完成）
    3. 6 位邮箱验证码输入框 +「发送验证码」按钮（60s 倒计时，调用 `POST /api/v1/auth/email-code` with `purpose: 'reset_password'`）
    4. 新密码（≥ 8 位）与确认新密码
  - 提交调用 `POST /api/v1/auth/password-reset`，成功后提示「密码已重置，请使用新密码登录」并跳转 `/login`。
  - 底部提供「返回登录」链接。

### 7.4 管理员用户管理与站点设置（`AdminUsersView.vue` & `AdminSettingsView.vue`）

- **`AdminUsersView.vue`**：
  - 「邮箱」列在邮箱地址旁渲染 `<el-tag size="small" :type="row.email_verified ? 'success' : 'warning'">`。
  - 操作列宽度适配并新增「修改邮箱」按钮，打开编辑邮箱弹窗（`editEmailDialogVisible`）：
    - 展示目标用户名与当前邮箱；
    - 输入新邮箱；
    - 开关「标记为已验证」（默认 `false`，提示「关闭时用户需在个人中心重新验证新邮箱」）；
    - 提交调用 `PATCH /api/v1/admin/users/{id}`，成功后更新当前行（若为当前登录管理员本人则触发 `auth.fetchMe()`）。
- **`AdminSettingsView.vue`**：
  - 将原 `emailVerificationRequired` 开关标签更新为「限制未验证邮箱用户操作」，并补充说明文案：
    - 「注册不再强制邮箱验证码，新用户默认未验证。开启本开关后，未验证普通用户需在个人中心完成邮箱验证（+1 积分）方可进行提交、评论、修改资料等操作；找回密码始终仅限已验证邮箱。」

### 7.5 未验证受限场景的前端提示

- 在 `auth` Store 中新增派生计算属性 `isEmailRestricted = computed(() => Boolean(site.email_verification_required && user && !user.email_verified && user.role === 'user'))`。
- 在以下受限界面当 `auth.isEmailRestricted` 为 `true` 时，直接展示清晰提示与「前往验证邮箱」按钮，同时后端保持硬拦截兜底：
  - `CommentSection.vue`（评论输入框位置）
  - `SettingsSection.vue`（禁用保存按钮并提示先验证邮箱）
  - `ProblemDetailView.vue`（提交/自测按钮旁提示或拦截提示跳转）

### 7.6 国际化与样式门禁

- 同步更新 `frontend/src/i18n/locales/{zh-CN,en-US}/` 下：`nav.ts`、`auth.ts`、`profile.ts`、`adminUsers.ts`、`adminSettings.ts`、`points.ts`（新增 `email_verified` 账本原因文案）、`errors.ts`。
- 严格遵循 `frontend/src/styles/tokens.css`（零硬编码色值/字号/圆角，控制静态内联样式数量）及 `{'@'}` 转义规范。

---

## 8. 涉及文件清单

**新增**
- `backend/migrations/0012_email_verify_points.sql`
- `frontend/src/views/ForgotPasswordView.vue`

**修改（后端）**
- `backend/crates/domain/src/points.rs`（新增 `PointReason::EmailVerified`、`PointsConfig.email_verified_bonus`）
- `backend/crates/db/src/users.rs`（`find_by_email`、`exists_by_email_excluding_user`、`mark_email_verified_tx`、扩展 `update_user_admin`）
- `backend/crates/db/src/points.rs`（如 `PointsCapabilities` 联动邮箱验证限制）
- `backend/crates/api/src/mail/{mod,otp,templates}.rs`（`EmailPurpose::{VerifyEmail, ResetPassword}`、`clear_otp`、分场景双语模板）
- `backend/crates/api/src/auth_extract.rs`（新增 `require_verified_email`）
- `backend/crates/api/src/routes/auth.rs`（调整 `register` / `send_email_code`，新增 `verify_email` / `confirm_password_reset`）
- `backend/crates/api/src/routes/extras.rs`（扩展 `admin_update_user`、在 `update_my_profile` 接入 `require_verified_email`）
- `backend/crates/api/src/routes/{submissions,runs,comments,problem_lists,contests}.rs`（接入 `require_verified_email`）
- `backend/crates/api/src/routes/mod.rs` & `backend/crates/api/src/openapi.rs`（注册新路由与 Schema，发版时同步版本号 `3.9.2`）
- `backend/Cargo.toml`（发版时同步版本号 `3.9.2`）
- `docs/openapi.json`、`frontend/src/api/schema.d.ts`（通过 `./scripts/export-openapi.sh` 自动生成）

**修改（前端）**
- `frontend/src/router/index.ts`（新增 `/forgot-password` 路由）
- `frontend/src/stores/auth.ts`（更新 `register`、新增 `isEmailRestricted`）
- `frontend/src/views/RegisterView.vue`
- `frontend/src/views/LoginView.vue`
- `frontend/src/views/profile/sections/{SecuritySection,SettingsSection,OverviewSection}.vue`
- `frontend/src/views/admin/{AdminUsersView,AdminSettingsView}.vue`
- `frontend/src/components/CommentSection.vue`、`frontend/src/views/problem-detail/ProblemDetailView.vue`
- `frontend/src/i18n/locales/{zh-CN,en-US}/{nav,auth,profile,adminUsers,adminSettings,points,errors}.ts`
- `frontend/package.json`（发版时同步版本号 `3.9.2`）

---

## 9. 测试与验收策略

| 层级 | 验证重点 |
| --- | --- |
| **后端单元测试** | `PointReason::EmailVerified` 序列化与 `PointsConfig.email_verified_bonus` 默认值/校验；`EmailPurpose::{VerifyEmail, ResetPassword}` 模板中英文渲染与 OTP 命名空间隔离；`require_verified_email` 在开关开/关、已验证/未验证、`User`/`Teacher`/`Admin` 组合下的行为 |
| **数据库迁移与幂等测试** | `0012_email_verify_points.sql` 重复执行幂等；确认存量用户 `email_verified` 零变更；验证邮箱积分账本 `email_verify:{user_id}` 重复触发不重复加分 |
| **后端集成 / E2E 测试** | 1. 无邮箱验证码直接注册 → `email_verified = false`；<br>2. 开启限制开关后未验证用户提交/自测/评论/改资料/建题单/加私有赛返回 `403 email_verification_required`；<br>3. 个人中心发送验证码并验证 → `email_verified = true` 且 `points_balance` / `lifetime_points` 各 `+1`；<br>4. 管理员修改邮箱（重名 `409`、默认重置未验证、显式标记已验证）；重新验证不再重复给积分；<br>5. 找回密码：未验证邮箱报 `400 email_not_verified`；已验证邮箱收码重置成功、旧会话失效、新密码登录成功；<br>6. 回归跑通 `bash scripts/full-compose-test.sh` |
| **契约与前端静态门禁** | `./scripts/export-openapi.sh`、`cd frontend && pnpm style:check && pnpm i18n:check && pnpm typecheck && pnpm build` |
