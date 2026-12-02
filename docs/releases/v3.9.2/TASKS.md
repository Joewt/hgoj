# HGOJ v3.9.2 分阶段实施清单（TASKS）

> **版本**：`v3.9.2` ｜ **状态**：已完成
> **建议分支**：`feat/v3.9.2-email-workflow`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 梳理既有 `v3.3.0` / `v3.6.0` / `v3.7.0` / `v3.9.0` 邮箱、积分、评论与个人中心设计基线
- [x] 编写 `docs/releases/v3.9.2/{PRD,DESIGN,TASKS}.md`，并在 `docs/releases/README.md` 与 `CHANGELOG.md` 登记规划条目
- [x] 评审确认：比赛核心链路（加入私有赛、赛内提交、赛中自测）全量豁免未验证邮箱拦截、批量比赛账号默认 `email_verified = false`、找回密码保持明确返回 `email_not_verified`

---

## 阶段 1：数据库迁移、领域模型与 DB 层
- [x] **1.1 新增迁移脚本**：创建 `backend/migrations/0012_email_verify_points.sql`（幂等追加 `point_reason` 枚举值 `'email_verified'`，不改动任何旧用户数据）
- [x] **1.2 积分领域模型扩展**：更新 `backend/crates/domain/src/points.rs`，新增 `PointReason::EmailVerified` 与 `PointsConfig.email_verified_bonus`（默认 `1`）并补充单元测试
- [x] **1.3 用户 DB 查询扩展**：更新 `backend/crates/db/src/users.rs`，新增 `find_by_email`、`exists_by_email_excluding_user`、`mark_email_verified_tx`，扩展 `update_user_admin` 支持 `email` 与 `email_verified`
- [x] **1.4 积分账本与能力联动**：检查 `backend/crates/db/src/points.rs`，确保 `apply_ledger_entry_tx` 支撑 `email_verify:{user_id}` 幂等加分

---

## 阶段 2：后端邮件、认证、权限守卫与管理接口
- [x] **2.1 邮件与 OTP 升级**：更新 `backend/crates/api/src/mail/{mod,otp,templates}.rs`，将 `EmailPurpose` 调整为 `VerifyEmail | ResetPassword`，补充 `clear_otp` 与分场景中英文邮件模板及单测
- [x] **2.2 未验证邮箱守卫与比赛豁免**：在 `backend/crates/api/src/auth_extract.rs` 新增 `require_verified_email` 并补充单测；接入 `routes/{submissions,runs,comments,extras,problem_lists}.rs`（`submissions` 豁免 `contest_id.is_some()`，`runs` 新增可选 `contest_id` 并对有效赛中自测豁免，`contests/join` 保持放行）
- [x] **2.3 认证与找回密码接口**：更新 `backend/crates/api/src/routes/auth.rs`：
  - `register`：移除 `email_code` 校验，始终执行站点人机验证，固定写入 `email_verified = false`
  - `send_email_code`：支持 `verify_email`（登录用户本人邮箱）与 `reset_password`（仅限已验证激活邮箱）
  - 新增 `POST /api/v1/auth/verify-email`（原子消费 OTP + 事务标记已验证 + 幂等发放 `+1` 积分）
  - 新增 `POST /api/v1/auth/password-reset`（校验已验证邮箱 + 消费 OTP + 更新密码 + 注销全部旧会话）
- [x] **2.4 管理员修改邮箱与批量账号**：更新 `backend/crates/api/src/routes/extras.rs` 中的 `admin_update_user`（支持修改 `email` 与可选 `email_verified`）及 `admin_batch_generate_users`（批量比赛账号默认写入 `email_verified = false`）
- [x] **2.5 路由与 OpenAPI 同步**：更新 `routes/mod.rs` 与 `openapi.rs`，运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] **2.6 后端验证**：`cd backend && cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`

---

## 阶段 3：前端页面改造与交互实现
- [x] **3.1 注册页简化**：清理 `frontend/src/views/RegisterView.vue` 与 `stores/auth.ts` 中的邮箱验证码逻辑，恢复注册提交统一走人机验证
- [x] **3.2 个人中心验证邮箱**：改造 `frontend/src/views/profile/sections/SecuritySection.vue`（发送验证码、60s 倒计时、人机验证、确认验证与 `+1` 积分反馈）；在 `SettingsSection.vue` / `OverviewSection.vue` 补充未验证提示条与快捷跳转
- [x] **3.3 找回密码页面**：新建 `frontend/src/views/ForgotPasswordView.vue`，在 `router/index.ts` 注册 `/forgot-password`，并在 `LoginView.vue` 增加「忘记密码？」入口
- [x] **3.4 管理端用户改邮与设置文案**：改造 `AdminUsersView.vue`（邮箱列展示验证标签 +「修改邮箱」弹窗）与 `AdminSettingsView.vue`（更新 `email_verification_required` 开关文案）
- [x] **3.5 未验证受限引导**：在 `stores/auth.ts` 新增 `isEmailRestricted`，在评论区、基本资料、提交/自测等受限入口补充引导提示与跳转链接

---

## 阶段 4：国际化、全量测试与发布收尾
- [x] **4.1 国际化补齐**：同步更新 `frontend/src/i18n/locales/{zh-CN,en-US}/{nav,auth,profile,adminUsers,adminSettings,points,errors}.ts`（注意 `@` 转义为 `{'@'}`）
- [x] **4.2 前端门禁验证**：`cd frontend && pnpm style:check && pnpm i18n:check && pnpm typecheck && pnpm build`
- [x] **4.3 端到端集成验收**：启动 Compose 环境跑通 `v3.9.2` 全场景端到端验收（注册免验、未验证限制与比赛全量豁免、批量账号 `email_verified=false`、个人中心验证 `+1` 积分与终生幂等、管理员改邮、已验证/未验证找回密码及旧会话注销）
- [x] **4.4 发版收尾**：按 `docs/releases/README.md §4` 同步版本号 `3.9.2`（`Cargo.toml` / `package.json` / `openapi.rs` / `docs/openapi.json`）、归档 `CHANGELOG.md`、编写 `RELEASE_NOTES.md`、更新 `docs/releases/README.md` 与 `AGENTS.md`
