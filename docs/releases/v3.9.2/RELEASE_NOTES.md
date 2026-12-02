# HGOJ v3.9.2 发布说明（Release Notes）

> **版本**：`v3.9.2` ｜ **发布日期**：2026-12-02 ｜ **类型**：PATCH / 功能迭代（邮箱验证流程重构、未验证功能限制与比赛豁免、管理员改邮与自助找回密码）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

`v3.9.2` 将邮箱验证由「注册前强阻塞」调整为「**先零阻力注册登录，后在个人中心验证（`+1` 积分激励）+ 未验证写操作受限**」，同时补齐**管理员修改用户邮箱**与**基于已验证邮箱的自助找回密码**闭环：

1. **零阻力注册流程**：
   - 注册页取消邮箱验证码输入框与发码等待步骤，提交阶段统一走站点人机验证（`none` / `image` / `turnstile`），自助注册新账号默认 `email_verified = false`。
2. **个人中心补验邮箱与 `+1` 终生幂等积分奖励**：
   - 未验证用户在 `/profile/security` 完成人机验证并收取 6 位验证码即可完成验证，验证成功自动解锁受限功能并入账默认 `+1` 可用积分与 `+1` 累计成长值（账本原因 `email_verified`，按 `email_verify:{user_id}` 保证每账号终生仅领一次，管理员后台积分规则支持调整分值）。
   - 个人中心「概览」与「基本资料」同步提供未验证提示条与一键跳转。
3. **未验证邮箱操作限制与比赛核心链路全量豁免**：
   - 站点设置开关 `site.email_verification_required` 语义升级为「限制未验证邮箱用户操作」（`Teacher` / `Admin` 豁免）：开启后拦截未验证普通用户的公开题提交、非比赛自测、评论互动、修改公开资料及题单收藏（统一返回 `403 email_verification_required`，前端对应入口提供清晰引导）。
   - **比赛核心链路全量豁免**：加入私有赛、赛内提交、`POST /api/v1/runs` 携带有效赛中 `contest_id` 的在线自测均直接放行；批量生成比赛账号改为默认 `email_verified = false`，既不影响内网比赛，又杜绝占位邮箱触发找回密码。
4. **管理员修改用户邮箱**：
   - 管理端「用户管理」邮箱列新增「已验证 / 未验证」标签，操作列新增「修改邮箱」弹窗（唯一性冲突返回 `409 email_already_registered`，默认重置为未验证并清理旧邮箱残留 OTP，可按需勾选直接标记已验证）。
5. **已验证邮箱自助找回密码**：
   - 登录页新增「忘记密码？」入口跳转 `/forgot-password`，仅允许已验证且启用账号通过 6 位邮箱验证码重置密码，重置成功后立即注销该用户在全部设备上的旧会话；未验证邮箱在任意站点开关下均返回 `400 email_not_verified`。

---

## 2. 升级与迁移说明

- **数据库迁移**：新增 [`backend/migrations/0012_email_verify_points.sql`](../../../backend/migrations/0012_email_verify_points.sql)（服务启动自动幂等执行）：
  - `ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'email_verified';`
  - **存量数据零修改**：不对已有用户的 `email` 与 `email_verified` 做任何回填或重置。
- **API 契约变更**：
  - 新增：`POST /api/v1/auth/verify-email`、`POST /api/v1/auth/password-reset`。
  - 变更：`POST /api/v1/auth/register` 移除 `email_code`；`POST /api/v1/auth/email-code` 的 `purpose` 调整为 `verify_email | reset_password`（`email` 在 `verify_email` 场景可省）；`PATCH /api/v1/admin/users/{id}` 新增可选 `email` / `email_verified`；`POST /api/v1/runs` 新增可选 `contest_id`；`PointsConfig` 新增 `email_verified_bonus`（默认 `1`，兼容旧 JSON）。
- **新增稳定错误码**：`email_already_verified`（409）、`email_not_verified`（400）、`email_verification_required`（403）、`password_reset_unavailable`（400）。

---

## 3. 验证记录

- **后端质量门禁**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全通过（60/60 单元测试，新增 `PointReason::EmailVerified` / `PointsConfig.email_verified_bonus`、`require_verified_email` 全组合、双语分场景邮件模板与 OTP 命名空间隔离/清理测试）。
- **前端质量门禁**：`pnpm style:check`（`0 errors, 0 warning(s), 47/60 static inline styles`）、`pnpm i18n:check`（`1381` 静态键全覆盖、`zh-CN`/`en-US` 编译无误）、`pnpm typecheck`、`pnpm build` 全通过。
- **Docker Compose 全场景端到端验收**：
  - 验证迁移 `0012` 幂等生效且存量用户未受影响；
  - 验证无 `email_code` 注册默认 `email_verified = false`、开启限制后 6 类公开写接口全返回 `403 email_verification_required` 且能力标志同步联动；
  - 验证批量比赛账号（`email_verified = false`）无障碍加入私有赛、赛内提交与赛中自测；
  - 验证个人中心发码验证成功入账 `+1` 积分与流水、解禁写操作，重复验证返回 `409 email_already_verified`；
  - 验证管理员改邮（冲突 `409`、默认重置未验证、改邮重验 0 积分终生幂等、显式标记已验证）；
  - 验证未验证邮箱找回密码被拒（`400 email_not_verified`）、已验证邮箱找回密码重置成功、旧会话失效且新密码可登录。
