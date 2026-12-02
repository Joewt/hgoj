# HGOJ v3.9.2 需求文档（PRD）— 邮箱验证流程重构、未验证限制、管理员改邮与邮箱找回密码

> **版本**：`v3.9.2`（PATCH / 功能迭代，向下兼容，无需迁移旧用户邮箱数据）
> **状态**：已发布（2026-12-02）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`v3.3.0 PRD`](../v3.3.0/PRD.md) · [`v3.6.0 PRD`](../v3.6.0/PRD.md) · [`v3.7.0 PRD`](../v3.7.0/PRD.md) · [`v3.9.0 PRD`](../v3.9.0/PRD.md) · [`v3.9.1 CHANGELOG`](../../CHANGELOG.md)

---

## 1. 背景与痛点

当前 HGOJ（`v3.9.1` 基线）沿用 `v3.3.0` 设计的**注册期强制邮箱验证**方案，在实际高校教学与公开站使用中暴露出以下体验与功能缺口：

1. **注册门槛偏高、流失率上升**：新用户注册时必须在注册页等待邮件验证码，遇到校园网延迟或邮件进垃圾箱时直接卡死注册流程，无法先进入站点浏览题库与体验界面。
2. **缺少登录后补验入口与正向激励**：`v3.9.0` 个人中心「基本资料 / 账号安全」仅只读展示邮箱与「已验证 / 未验证」标签，未验证用户登录后无处自主验证邮箱。
3. **管理员无法修正用户错误邮箱**：学生注册时拼错邮箱地址后，管理员在后台用户管理中只能改角色、启停账号或重置密码，无法协助修改邮箱。
4. **注册免验后的防刷缺口**：`v3.3.0`、`v3.6.0` 与 `v3.7.0` 原本依赖「注册期验证邮箱」作为防垃圾号、防刷屏与防算力滥用的第一道门槛；取消注册期验证码后，必须对未验证邮箱账号施加明确的功能限制，避免虚假账号滥用社区互动或判题资源。
5. **缺少自助找回密码闭环**：`v3.3.0` 已在后端邮件子模块（`mail/mod.rs`、`mail/otp.rs`、`POST /api/v1/auth/email-code`）预留了多用途 `EmailPurpose` 与 Redis OTP 能力，但自助找回密码接口与前端页面尚未落地，用户忘密只能找管理员手动生成临时密码。

---

## 2. 版本目标与成功指标

**v3.9.2** 将邮箱验证从**注册前拦截**调整为**「先注册登录、后在个人中心验证（+1 积分激励）+ 未验证功能受限」**，同时补齐**管理员修改用户邮箱**与**基于已验证邮箱的自助找回密码**闭环。

**成功指标（Definition of Success）**

| 指标 | 目标 |
| --- | --- |
| 零阻力注册 | 注册页取消邮箱验证码步骤，用户完成基础信息与站点人机验证即可注册登录，新账号默认 `email_verified = false` |
| 个人中心验证 + 激励 | 已登录未验证用户可在 `/profile/security` 发送 6 位验证码并完成验证；验证成功后幂等发放 `+1` 积分（每账号仅限一次，不可重复刷分） |
| 管理员改邮 | 管理员可在 `/admin/users` 修改任意用户邮箱（含格式与唯一性校验），并清晰控制修改后的邮箱验证状态 |
| 未验证邮箱限制 | 未验证普通用户无法执行找回密码及受限站内写操作，前后端双端拦截并引导前往个人中心验证；`Teacher` / `Admin` 与批量比赛账号不受阻断 |
| 自助找回密码 | 登录页提供「忘记密码？」入口，**仅限已验证邮箱**通过邮箱验证码重置密码，重置后立即注销所有旧会话 |
| 不处理旧数据 | 不对历史存量用户的 `email_verified` 字段做任何回填或重置迁移 |
| 工程门禁 | `cargo test --workspace`、`./scripts/export-openapi.sh`、`pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 全量通过 |

---

## 3. 目标用户与核心场景

| 角色 | 典型场景 |
| --- | --- |
| **新注册学生 / 访客** | 填写用户名、邮箱、昵称、密码并通过人机验证后直接注册登录；进入站点可浏览题库与题面，顶部/个人中心看到「邮箱未验证」提示，前往 `/profile/security` 发送验证码完成验证，立即解锁全部功能并获得 `+1` 积分 |
| **忘记密码的已验证用户** | 在登录页点击「忘记密码？」，输入已验证邮箱并通过人机验证获取 6 位验证码，设置新密码后使用新密码重新登录 |
| **忘记密码的未验证用户** | 尝试通过未验证邮箱找回密码时，系统明确拒绝并提示「该邮箱尚未验证，无法自助找回密码，请联系管理员重置」 |
| **系统管理员（Admin）** | 在后台「用户管理」查看用户邮箱及验证状态标签，协助输错邮箱的学生修改邮箱，并可按需选择修改后重置为未验证（默认）或直接标记为已验证 |

---

## 4. 功能需求清单（FR）

### 4.1 注册流程调整（FR-01）

1. **取消注册邮箱验证码**：
   - `POST /api/v1/auth/register` 不再接收也不再校验 `email_code`，不再要求用户先在注册页发送邮箱验证码。
   - 前端 `RegisterView.vue` 移除邮箱验证码输入框、发送按钮、60 秒倒计时及相关提示文案。
2. **恢复统一注册人机验证**：
   - 无论站点设置如何，注册提交阶段统一执行站点当前 `captcha_provider`（`none` / `image` / `turnstile`，`action="register"`）人机验证，防止自动化脚本批量注册。
3. **默认未验证状态**：
   - 通过自助注册创建的用户，数据库固定写入 `email_verified = false`、`email_verified_at = NULL`。

### 4.2 个人中心邮箱验证与 +1 积分奖励（FR-02）

1. **入口与引导**：
   - 个人中心「账号安全」（`/profile/security`）的「绑定邮箱」区块中，当当前用户 `email_verified == false` 时展示邮箱验证操作区（当前邮箱、人机验证控件、6 位验证码输入框、「发送验证码」60s 倒计时按钮、「验证邮箱」确认按钮，以及「验证成功可获 +1 积分」说明）。
   - 个人中心「基本资料」（`/profile/settings`）与「概览」（`/profile/overview`）在用户邮箱未验证时展示轻量提示条与「去验证」快捷跳转至 `/profile/security`。
2. **发送验证码安全与防刷**：
   - 复用现有 `POST /api/v1/auth/email-code`（新增 `purpose = "verify_email"`），强制校验登录态、CSRF、人机验证（`action="email_code"`）与三层频控（IP 3 次/分与 20 次/日、邮箱 60s 冷却、邮箱 5 次/日）。
   - 服务端直接以当前登录用户的数据库 `user.email` 作为发信目标，防止越权代发；若用户邮箱已验证，返回 `409 email_already_verified`。
3. **确认验证与幂等发分**：
   - 新增 `POST /api/v1/auth/verify-email`，校验并原子消费 `verify_email` 场景 6 位 OTP（10 分钟有效、最多试错 5 次）。
   - 在同一数据库事务内：将 `users.email_verified` 置为 `true`、`email_verified_at = now()`；若站点积分系统开启（`PointsConfig.enabled == true`），通过 `v3.6.0` 账本原语发放 **+1 可用积分与 +1 累计成长值**（新增账本原因 `email_verified`）。
   - **防刷幂等红线**：积分账本 `idempotency_key` 按用户维度设为 `email_verify:{user_id}`，确保每个账号终生仅可领取一次邮箱验证积分（即使后续管理员修改邮箱导致重新验证，也不会重复发分）。

### 4.3 管理员修改用户邮箱（FR-03）

1. **接口扩展**：
   - 扩展 `PATCH /api/v1/admin/users/{id}`（仅 `Admin` 可调用，需 CSRF），新增可选字段 `email` 与 `email_verified`。
   - 修改 `email` 时：去除首尾空白、校验邮箱格式（合法域名且长度 ≤ 128）、校验跨用户大小写不敏感唯一性（冲突返回 `409 email_already_registered`）。
   - **验证状态联动**：
     - 当修改了 `email` 且未显式传入 `email_verified` 时，默认将 `email_verified` 重置为 `false`、`email_verified_at = NULL`（新邮箱需由用户重新验证）；
     - 若管理员显式传入 `email_verified: true`，则同步置为已验证并写入 `email_verified_at = now()`；
     - 同步清理旧邮箱可能残留的待验证 OTP 缓存。
2. **管理端界面（`AdminUsersView.vue`）**：
   - 用户列表「邮箱」列同步展示「已验证 / 未验证」状态标签。
   - 操作列新增「修改邮箱」按钮，弹窗支持输入新邮箱及可选勾选「同时标记为已验证」（默认关闭）。

### 4.4 未验证邮箱的功能限制（FR-04）

> **历史设计依据回溯**：
> - `v3.3.0 PRD §1`：未验证邮箱存在虚假账号污染榜单与提交记录风险，且无法安全落地密码重置与通知。
> - `v3.6.0 PRD §4.2 / DESIGN §2`：积分与社区能力门槛（发评、题解、悬赏）原设计明确说明「依赖 `site.email_verification_required` 在注册期把关，不在业务层重复叠加」。
> - `v3.7.0 PRD §1`：评论区 UGC 需防范未验证小号水军刷屏与广告引流。
>
> 由于 `v3.9.2` 取消了注册期强制验证，上述历史约定需平滑迁移为**登录后的运行时权限限制**。

1. **硬性安全限制（始终生效，不受开关影响）**：
   - **自助找回密码**：未验证邮箱**永远禁止**使用邮箱找回密码（见 FR-05）。
2. **站内业务操作限制（面向 `User` 角色且 `email_verified == false`）**：
   - 受现有站点配置 `site.email_verification_required` 控制（后台「站点设置」文案同步升级为「**限制未验证邮箱用户操作**」，保留开关以兼容纯内网离线教学与 CI 演示环境）：

| 操作类别 | 具体能力 / 接口 | 未验证普通用户 | 说明 |
| --- | --- | :---: | --- |
| **比赛核心链路（全量豁免）** | 加入私有比赛（`POST /api/v1/contests/{id}/join`）、赛内提交代码（`POST /api/v1/submissions` 含 `contest_id`）、赛中在线自测（`POST /api/v1/runs` 含有效 `contest_id`） | **允许** | 保障内网比赛及批量生成的未验证比赛账号无障碍参赛，私有赛由比赛密码把关 |
| **平时公开题评测与自测** | 公开题库提交（`POST /api/v1/submissions` 无 `contest_id`）、非比赛在线自测（`POST /api/v1/runs` 无 `contest_id`） | **禁止** | 防止批量未验证账号滥用沙箱判题算力、污染公开提交记录与全站刷题榜单 |
| **社区评论互动** | 发表/编辑评论、点赞、举报（`POST/PATCH /api/v1/comments*`、`like`、`report`） | **禁止** | 承接 `v3.6.0` / `v3.7.0` 社区防刷前置条件；同步体现在 `PointsCapabilities` 与 `CommentListResponse.can_comment` |
| **公开个人资料** | 修改昵称、学校、个性签名（`PATCH /api/v1/users/me`） | **禁止** | 防止未验证垃圾号在公开主页投放广告或引流信息 |
| **题单与收藏** | 创建/编辑/删除个人题单、增删题单题目、收藏/取消收藏题目 | **禁止** | 防止未验证小号制造垃圾数据 |
| **基础白名单操作** | 浏览全站公开内容（首页、题库、题面、比赛、榜单、状态、排行榜、他人主页）、登录/登出、修改当前密码、访问个人中心、**发送验证邮箱验证码与完成邮箱验证** | **允许** | 保障新用户无障碍体验站点并顺利完成邮箱验证 |

3. **角色与批量账号策略**：
   - `Teacher` 与 `Admin` 角色豁免上述业务操作限制。
   - **批量生成比赛账号（`admin_batch_generate_users`）**：由于批量账号通常使用占位邮箱（如 `team_001@contest.hgoj.local`），改为默认写入 `email_verified = false`（更贴合真实状态，且避免假邮箱被用于触发找回密码发信）；依托上表「比赛核心链路全量豁免」，批量账号在任意开关状态下均可完整参赛（登录、进私有赛、赛内提交、赛中自测、赛榜/Rating/积分结算均不受影响）。
   - `hgoj-admin` CLI 与初始引导管理员继续保持 `email_verified = true`。
4. **内网 + 比赛场景专项兼容性说明**：
   - **核心竞赛与评测零依赖**：登录（支持用户名）、题库、判题、赛榜、封榜/解榜、打星/DQ、CSV 导出、Rating、竞赛积分结算与 SIM 查重全部基于 `user_id`/`username`，不依赖邮箱真实性或验证状态。
   - **未注册/占位邮箱与外网头像**：后端仅对邮箱做 SHA-256 哈希生成 `avatar_url`，未注册邮箱会自动回落至本地 `Identicon`；纯内网无外网环境建议在「站点设置」将头像来源 `avatar_provider` 设为 `none`（避免浏览器请求外部头像超时），并将人机验证 `captcha_provider` 设为 `none` 或 `image`（不依赖外网 Turnstile）。
   - **内网平时刷题兼容**：若纯内网部署不仅用于比赛、还需允许未验证学生平时自由刷公开题，只需在「站点设置」保持 `email_verification_required = false` 即可放行所有站内练习操作。
5. **统一错误码与前端体验**：
   - 后端统一返回 `403 Forbidden`，稳定错误码 `email_verification_required`（提示「请先在个人中心验证邮箱后再执行此操作」）。
   - 前端在受限区域（如公开题提交/自测按钮区、评论输入框、资料编辑页）及全局拦截提示中提供明确的「前往验证邮箱」引导链接（跳转 `/profile/security`）。

### 4.5 邮箱找回密码（FR-05）

1. **复用既有后端口子**：
   - 扩展 `EmailPurpose` 新增 `ResetPassword`（`reset_password`），复用现有 `POST /api/v1/auth/email-code`、`EmailOtpStore`（独立命名空间 `hgoj:email_otp:reset_password:{email}`）、`EmailRouter`、`email_send_logs` 脱敏审计及三层防刷频控。
   - `mail/templates.rs` 新增中英文双语「重置密码验证码」邮件模板，明确提示「如非本人操作请忽略，切勿泄露验证码」。
2. **仅限已验证邮箱校验**：
   - 调用 `POST /api/v1/auth/email-code`（`purpose = "reset_password"`）时，强制前置会话 CSRF + 站点人机验证（`action="email_code"`）+ IP 限流。
   - 校验目标邮箱对应用户：
     - 账号不存在或已禁用：返回 `400 password_reset_unavailable`；
     - 账号存在但 `email_verified == false`：返回 `400 email_not_verified`（明确告知未验证邮箱不可找回密码，需联系管理员重置）。
3. **重置密码确认接口**：
   - 新增 `POST /api/v1/auth/password-reset`（无需登录态，需会话 CSRF + IP 频控），接收 `{ email, code, new_password }`。
   - 再次校验目标用户存在、`is_active == true`、`email_verified == true`、新密码满足强度规范（`validate_password_strength`）。
   - 校验并原子消费 `reset_password` 场景 OTP（错误 5 次立即作废）。
   - 更新 Argon2id 密码哈希、将 `must_change_password` 置为 `false`，并调用 `delete_all_user_sessions` **强制注销该用户在所有设备上的旧会话**。
4. **前端页面与入口**：
   - 登录页（`LoginView.vue`）新增「忘记密码？」链接，跳转至新路由 `/forgot-password`（`ForgotPasswordView.vue`）。
   - 找回密码页支持输入注册邮箱 → 完成人机验证 → 点击发送验证码（60s 倒计时）→ 输入 6 位验证码与新密码（含二次确认）→ 提交重置并自动跳转登录页。

### 4.6 存量数据策略（FR-06）

- **不处理旧数据、旧用户邮箱**：本次迁移不修改 `users` 表中任何已有记录的 `email` 或 `email_verified` 字段，保持现有生产与演示数据库用户状态原样不变。

---

## 5. 非功能需求与安全约束（NFR）

1. **RBAC 与 CSRF 红线**：所有新增与修改的 `POST / PATCH` 接口均严格执行 `verify_csrf`；管理员改邮严格执行 `require_admin`。
2. **防刷与防爆破**：
   - 验证码继续采用 `OsRng` 6 位数字 + 加盐 SHA-256 + `subtle` 常数时间比对，10 分钟 TTL，5 次错误立即失效。
   - 找回密码确认接口增加按 IP 与邮箱的独立频控（5 次/分钟），防止撞库或爆破。
   - 邮箱验证 +1 积分通过数据库唯一键 `idempotency_key = 'email_verify:{user_id}'` 与行锁事务保证绝对幂等。
3. **数据库迁移红线**：严禁修改 `0001`–`0011`；新增 `0012_email_verify_points.sql` 保持幂等（`ADD VALUE IF NOT EXISTS`）。
4. **OpenAPI 单一事实源**：所有新增/修改的接口与 Schema 必须同步 `utoipa` 注解并在 `openapi.rs` 注册，执行 `./scripts/export-openapi.sh` 更新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。
5. **亮/暗双主题与 i18n 红线**：
   - 前端新增页面与弹窗严格使用 `frontend/src/styles/tokens.css` 令牌，提交前通过 `pnpm style:check`。
   - 全部新增文案与错误码同步写入 `zh-CN` / `en-US`，字面 `@` 必须转义为 `{'@'}`，提交前通过 `pnpm i18n:check` 与 `pnpm typecheck`。

---

## 6. 验收标准（Definition of Done）

- [x] **注册流程**：注册页无邮箱验证码区域；`POST /api/v1/auth/register` 走站点人机验证并创建 `email_verified = false` 的用户；无需邮箱验证码即可注册登录。
- [x] **个人中心验证 + 1 积分**：未验证用户在 `/profile/security` 发送验证码并验证成功，状态变为「已验证」，`point_ledger` 新增一条 `reason = 'email_verified'`、`+1` 余额与 `+1` 成长值记录；管理员改邮后再次验证不再重复发放积分。
- [x] **管理员修改邮箱**：管理员在 `/admin/users` 可查看每名用户的验证状态标签并修改其邮箱；重复邮箱返回 `409`；默认改邮后置为未验证，勾选「标记为已验证」时置为已验证。
- [x] **未验证邮箱限制**：开启 `site.email_verification_required` 后，未验证普通用户执行受限写操作返回 `403 email_verification_required`，验证邮箱后立即恢复；`Teacher` / `Admin` 与批量比赛账号不受阻断；未验证邮箱在任意开关下均无法找回密码。
- [x] **邮箱找回密码**：登录页可进入 `/forgot-password`；已验证邮箱可通过验证码重置密码并注销旧会话，新密码可正常登录；未验证邮箱返回明确错误且不发信。
- [x] **旧数据与工程门禁**：迁移 `0012` 不改动任何旧用户记录；`cargo test --workspace`、`pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build`、`bash scripts/full-compose-test.sh` 全量通过。

---

## 7. 评审确认记录

1. **未验证邮箱与内网比赛兼容性（已确认）**：保留公开题库提交/自测、评论、改资料与题单收藏限制（受 `site.email_verification_required` 控制），同时对**比赛核心链路全量豁免**（加入私有比赛、赛内提交、赛中自测均放行），批量生成比赛账号默认 `email_verified = false`，既不影响内网比赛，又避免占位邮箱被用于找回密码发信。
2. **找回密码对未验证邮箱的错误提示（已确认）**：按当前设计执行，在前置人机验证与 IP 频控保护下对未验证邮箱明确返回 `email_not_verified`。
