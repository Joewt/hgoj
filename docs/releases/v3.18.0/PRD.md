# HGOJ v3.18.0 PRD：社区盘活与全站体验升级

> **版本**：`v3.18.0`（MINOR） ｜ **日期**：2026-12-10 ｜ **状态**：规划中（待确认）
> **关联文档**：[技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 背景与目标

截至 `v3.17.0`，HGOJ v3 已完成双轨积分与成长等级（`v3.6.0`）、评论与敏感词审核治理（`v3.7.0` / `v3.14.0`）、通行密钥与设备授权（`v3.10.0` / `v3.16.0`）以及通用日志审计（`v3.17.0`），但全站在**社区闭环**与**日常高频体验**上仍存在六处明显短板：

1. **题解无独立载体，可用积分无消费出口**：用户在题目讨论区混发长篇题解与求助帖，缺乏按语言筛选、精华推荐与防剧透隔离；同时 `users.points_balance`（可用积分）已有获取与追回机制，却尚无社区正向消费场景。
2. **站内互动与安全通知分散**：评论回复藏在「个人中心 → 我的评论」，积分变动、审核处置与账号安全事件无统一提醒入口。
3. **题目仅支持单组样例**：`problems` 仅存单组 `sample_input`/`sample_output`，多组样例只能手写进 Markdown，无法在页面或桌面工作台逐组复制与一键自测。
4. **缺少活跃会话与多设备管理**：用户无法查看当前登录的浏览器与桌面端会话，也无法一键下线异常或遗忘登录的设备。
5. **无法自助换绑邮箱**：邮箱仅支持首次验证或管理员代改，用户更换常用邮箱流程受阻。
6. **前端入口包体积偏大**：全量引入 Element Plus 与 KaTeX 样式导致首屏入口 JS 约 `1.34 MB`（gzip `~434 KB`），长期存在 `chunk > 500 kB` 告警。

本版将上述两批能力整合为 **`v3.18.0`** 一次交付，达成以下核心目标：

- **盘活社区**：上线独立「题解区」与「题解积分打赏」，让可用积分形成正向激励循环；上线「站内通知中心」串联互动、审核、积分与安全事件。
- **补全高频体验**：支持题目多组样例（含 Web、桌面工作台与 FPS 兼容）、个人中心活跃会话管理、安全可控的自助换绑邮箱。
- **优化性能**：完成前端 Element Plus 按需引入与 `codeSplitting` 拆包，显著压缩首屏入口体积。

---

## 2. 范围划分（In Scope / Out of Scope）

### 本版包含（In Scope）
1. **模块 A — 独立题解区与积分打赏**：公开题独立题解发布/编辑/删除、按语言筛选与排序、点赞/举报/精华/置顶、管理端审核治理、以及基于可用积分的题解打赏与防刷限额。
2. **模块 B — 站内通知中心**：统一可扩展 `notifications` 通知表、顶栏铃铛未读红点与快捷浮层、个人中心通知列表页（分类筛选/标为已读/全部已读/删除）、自动过期清理。
3. **模块 C — 题目多组样例**：支持单题最多 20 组结构化样例（输入、输出、可选说明）、100% 兼容存量 `sample_input`/`sample_output`、Web 一键填入自测、桌面工作台批量跑样例、FPS 多样例导入导出。
4. **模块 D — 活跃会话与登录设备管理**：记录会话元数据（客户端类型、登录方式、设备摘要、IP、最近活跃时间），提供本人活跃会话列表、单条下线与一键下线其他全部设备。
5. **模块 E — 用户自助换绑邮箱**：当前密码 + 新邮箱 OTP 双重验证换绑，防邮箱枚举/占用/积分套利，换绑后撤销其他会话并记录脱敏审计与安全提醒。
6. **模块 F — 前端按需引入与拆包优化**：Element Plus 按需引入、KaTeX 样式随 `MarkdownView` 懒加载、`vite.config.ts` 分包策略，主入口 JS 压降至 `≤ 350 kB`（gzip `≤ 120 kB`）。

### 本版明确不做（Out of Scope）
- **题面图床 / 图库（TODO，留待下一版）**：图片上传、存储托管（本地卷/对象存储）与图库管理。
- 积分商店（头衔/勋章/改名卡）与悬赏问答（本版积分消费聚焦「题解打赏」，为后续扩展保留 `point_reason` 与账本接口）。
- 班级 / 课程作业与赛中答疑（Clarifications），留待下一版本规划。
- 邮件/站内推送的 WebSocket/SSE 长连接推送（本版通知采用轻量未读计数拉取 + 定时/聚焦刷新，零反代长连接压力）。

---

## 3. 角色与权限矩阵

| 能力 | 访客 | 普通用户（User） | 教师（Teacher） | 管理员（Admin） |
| --- | :---: | :---: | :---: | :---: |
| 浏览公开题已发布题解（非进行中赛题） | 只读 | 只读 | 只读 | 只读 |
| 浏览隐藏题题解 / 审核中题解 | 404 | 404（仅本人可见自己的待审题解） | 404 | 全量可见 |
| 发表题解 | — | 需满足成长值门槛 +（配置时）已 AC 本题 + 邮箱已验 + 未禁言 | 豁免成长值与 AC 门槛 | 豁免成长值与 AC 门槛 |
| 编辑 / 删除题解 | — | 仅本人题解 | 仅本人题解 | 任意题解 |
| 点赞 / 举报 / 积分打赏题解 | — | 仅公开已发布题解（禁止自赞、自赏与自举报） | 同左 | 同左 |
| 设精华 / 置顶 / 审核 / 锁题解 | — | — | — | 仅 Admin |
| 站内通知中心（查看/已读/删除） | — | 仅本人通知 | 仅本人通知 | 仅本人通知 |
| 题目多组样例维护 | — | — | — | 仅 Admin（题库管理） |
| 活跃会话查看与下线 | — | 仅本人会话 | 仅本人会话 | 仅本人会话 |
| 自助换绑邮箱 | — | 仅本人（需当前密码 + 新邮箱验证码） | 仅本人 | 仅本人（另保留后台改他人邮箱） |

---

## 4. 功能需求明细（FR）

### FR-1 独立题解区（Problem Solutions）

1. **可见性与防泄题红线**：
   - 仅 `problems.is_visible = true` 的公开题允许访问与发表题解；隐藏题面对非 Admin 统一返回 `404`。
   - **赛中防泄题**：当某公开题正挂载在任意「进行中」比赛时（`start_at <= now() <= end_at`），普通用户访问该题题解列表/详情或发表题解均被拦截（返回明确提示 `problem_in_active_contest`，与评论锁评策略一致）。比赛详情内做题页不展示题解 Tab。
2. **发表准入与反水军风控**：
   - 复用 `PointsConfig.solution_min_lifetime_points`（默认 `50`）与 `evaluate_capabilities`；当站点开启邮箱验证要求且普通用户邮箱未验证时禁止发表；禁言用户（`comment_muted_until > now()`）禁止发表。
   - 站点可配置 `site.solution_config`：
     - `enabled`（默认 `true`）
     - `moderation_mode`（`auto` / `pre_moderate` / `readonly`，默认 `auto`）
     - `require_ac_to_post`（是否要求用户已 AC 本题，默认 `true`，Teacher/Admin 豁免）
     - `max_solutions_per_user_per_problem`（单用户单题最多发布有效题解数，默认 `3`）
     - `max_lines` / `max_links`（题解正文行数上限与外部链接数上限，默认 `0` 不限 / `20`）
     - `tip_enabled`（是否开启打赏，默认 `true`）
     - `tip_min_amount` / `tip_max_single`（单次打赏范围，默认 `1..=100`）
     - `tip_max_per_solution_per_user`（单人对单篇题解累计打赏上限，默认 `200`）
     - `tip_daily_cap_per_user`（单人每日全站打赏支出上限，默认 `500`）
   - 复用 `v3.7.0` 敏感词规则与扫描能力（`evaluate_comment_content` 的敏感词匹配部分）同时检测 `title` 与 `content_md`；**不得沿用评论的 `max_length` / `max_lines` / `max_links` 限制**，正文长度按题解配置校验，行数与链接数使用题解专用配置（`max_lines` 默认 `0` 不限、`max_links` 默认 `20`）；复用 Redis 频控（单用户每分钟最多 2 篇、每日上限）。
3. **题解内容与交互**：
   - 字段：标题（`4..=120` 字符）、关联语言（可选，取自系统启用语言或「通用/算法思路」）、复杂度/标签摘要（可选，如 `O(n log n)`）、Markdown 正文（`20..=30000` 字符，支持 KaTeX 与代码高亮）。
   - 列表筛选与排序：支持按「全部语言 / 指定语言」筛选、仅看精华，支持按「综合推荐（置顶 > 精华 > 点赞+打赏） / 最新 / 最多赞 / 最多打赏」排序，分页展示。
   - 交互操作：点赞（幂等开关）、举报（复用 `CommentReportReason`，多人举报达阈值自动折叠 `hidden_by_reports`）、作者编辑/软删除、Admin 设精华/置顶/审核/删除/锁单题题解。
   - 题目详情页左侧 Tab 扩展为「题目描述 | 题解 | 讨论」（支持 `?tab=solutions` 与 `#solution-{id}` 锚点直达）；个人中心新增「我的题解」（`/profile/solutions`）。
4. **管理端治理（`/admin/solutions`）**：
   - Admin 后台「用户社区」分组新增「题解管理」页：支持 KPI 概览（待审核/被举报/已发布/总打赏积分）、筛选（状态、题目搜索、作者、是否精华）、审核通过/拒绝删除、一键设精华/置顶、查看详情与举报记录、修改 `site.solution_config`。
   - 所有管理端写操作自动落入 `v3.17.0` `audit_logs` 并注册明确语义动作。

### FR-2 题解积分打赏（Point Tipping）

1. **双轨账本语义**：
   - 新增 `point_reason`：`solution_tip_sent` 与 `solution_tip_received`。
   - **打赏支出**：扣减打赏者 `points_balance`（`delta_balance = -amount`），**不扣减** `lifetime_points`（`delta_lifetime = 0`，消费绝不降级）。
   - **收到打赏**：增加作者 `points_balance`（`delta_balance = +amount`），**不增加** `lifetime_points`（`delta_lifetime = 0`，杜绝小号互赏刷成长等级）。
2. **风控与事务强一致**：
   - 禁止打赏自己的题解；禁止对非 `published` 题解或已禁用作者打赏；打赏者须未禁言且满足邮箱验证策略。
   - 强制校验：单次金额在 `[tip_min_amount, tip_max_single]` 内、对同题解累计不超 `tip_max_per_solution_per_user`、当日全站总打赏支出不超 `tip_daily_cap_per_user`、可用积分余额充足（不足返回 `insufficient_points`）。
   - 单一数据库事务内按 `user_id` 升序加行锁（防死锁）完成余额校验、账本双边记账、`solution_tips` 记录、以及 `solutions.tip_points_total` / `tip_count` 累加；支持客户端传入可选 `client_request_id` 防止网络重试重复扣款，幂等约束按打赏者维度 `(tipper_id, client_request_id)` 唯一，避免不同用户互相命中。
   - 题解详情页展示累计获赏积分、打赏人数（按 `COUNT(DISTINCT tipper_id)` 计算；`solutions.tip_count` 为打赏人次）与最近打赏列表（头像/昵称/金额/时间）；快捷档位（`5 / 10 / 20 / 50`）须按公开的 `tip_min_amount` / `tip_max_single` 过滤，避免配置后出现非法档位。

### FR-3 站内通知中心（Notification Center）

1. **统一通知模型**：
   - 每条通知含：`id`、`kind`（文本扩展类型）、`i18n_key` + `payload`（结构化多语言参数）、可选 `actor` 信息与快照（`actor_id` + 昵称/头像冗余存储，用户改名或注销后仍可展示）、可选站内 `link_path`（仅允许 `/` 开头相对路径）、`is_read`、`read_at`、`created_at`。
   - 支持可选 `dedupe_key` 防止同一触发源重复刷屏（如重复触发同一系统提醒只产生一条未读通知）。
2. **首批接入事件**：
   - `comment_reply`：有人回复我的评论或楼中楼回复我（以 `reply_to_user_id` 为准，不含本人回复本人；本期不解析正文 `@` 提及）。
   - `solution_tipped`：我的题解收到他人积分打赏（含打赏人、金额、题解链接）。
   - `solution_featured`：我的题解被管理员设为精华。
   - `content_moderated`：我的评论或题解被审核通过或被管理员删除（含原因摘要）。
   - `points_changed`：收到竞赛积分发放、管理员手动调账或查重/DQ 积分追回。
   - `security_alert`：账号密码被修改/重置、邮箱换绑成功、其他设备会话被批量下线。
3. **前端与保留策略**：
   - 顶栏登录用户旁增加通知铃铛图标 + 未读红点（超过 99 显示 `99+`）；点击弹出快捷通知面板（最近 8 条 + 全部已读 + 查看全部）。
   - 个人中心新增 `/profile/notifications` 通知中心页，支持按分类与「全部 / 仅未读」筛选、单条点击标已读并跳转、一键全部已读、单条删除。
   - 自动清理：每日后台任务按 `NOTIFICATION_RETENTION_DAYS`（默认 `90`，`0` 关闭，范围 `0..=3650`）清理过期通知。

### FR-4 题目多组样例（Multiple Problem Samples）

1. **数据结构与兼容**：
   - 每道题支持 `0..=20` 组有序样例，每组包含 `input`、`output` 与可选 `explanation`（样例说明，支持纯文本/简短 Markdown），单组输入/输出上限 `64 KB`，说明上限 `2000` 字符。
   - **100% 向后兼容**：保留 `sample_input` 与 `sample_output` 字段并与 `samples[0]` 自动双向同步；存量题目在迁移时自动回填为单组 `samples`。
2. **展示与使用体验**：
   - 题目详情页按「样例 1」「样例 2」… 分卡片展示；若只有 1 组且无说明则保持简洁布局；每组提供「复制输入」「复制输出」以及「填入自测输入」快捷按钮。
   - 后台题目新增/编辑表单支持可视化增删与上下排序多组样例。
   - 桌面工作台（`WorkbenchView.vue`）自动读取 `problem.samples` 全部样例，支持多组样例一键批量本地测试与结果对比。
   - FPS 导入/导出支持多组 `<sample_input>` / `<sample_output>` 成对读写。

### FR-5 活跃会话与登录设备管理（Active Sessions）

1. **会话元信息采集**：
   - 在密码登录、注册、通行密钥登录、桌面端设备授权换取会话时，记录会话的 `client_type`（`web` / `desktop`）、`auth_method`（`password` / `passkey` / `device_auth` / `register`）、`ip`、`user_agent`（截断 ≤ 512 字符）、服务端解析的友好 `device_label`（如 `Chrome · macOS`、`HGOJ Desktop · Windows`）及 `last_seen_at`。
   - 为每条会话分配独立 `public_id`（UUID），接口仅暴露 `public_id`，**绝不暴露或回传原始 `hgoj_sid`**。
   - `last_seen_at` 采用 5 分钟节流更新，避免高频读接口放大数据库写入。
2. **管理能力**：
   - 个人中心「安全设置」新增「登录设备与活跃会话」卡片：列表展示所有未过期会话，置顶标注「当前设备」。
   - 支持单条撤销其他会话，以及「一键下线其他全部设备」（返回下线数量，记入 `audit_logs` 并发送一条 `security_alert` 通知）；单条撤销必须按 `public_id + user_id` 原子校验归属，不得仅凭 `public_id` 删除。
   - 不允许通过单条撤销接口踢出当前会话（返回明确提示引导使用退出登录）。

### FR-6 用户自助换绑邮箱（Self-Service Email Change）

1. **安全流程**：
   - 个人中心「安全设置」邮箱区块提供「更换邮箱」操作（登录态下可用）。
   - 第一步：输入新邮箱，完成当前站点配置的人机验证后，调用 `POST /api/v1/auth/email-code`（`purpose: "change_email"`）向**新邮箱**发送 6 位一次性验证码；后端校验新邮箱格式合法、不等于当前邮箱、未被其他账号占用，并应用 Redis 三层防刷限流。
   - 第二步：提交 `POST /api/v1/auth/change-email`，同时携带 `current_password`、`new_email`、`code`；后端依次验证当前密码正确、原子消费新邮箱验证码、再次在事务内校验邮箱唯一性，然后更新 `users.email`、`email_verified = true`、`email_verified_at = now()`。
   - 接口返回更新后的 `user`、`csrf_token` 与 `points_awarded`（服务端已轮换当前会话）；前端据此刷新登录态并提示首验积分，避免后续写请求因 CSRF 失效返回 `403`。
   - **安全联动**：
     - 换绑成功后，自动**轮换当前会话并注销该用户其他全部活跃会话**（防止原设备残留权限）。
     - 若用户此前从未验证过邮箱，按 `email_verify:{user_id}` 幂等键发放首次验证奖励（与正常验证共用同一键，每人终身至多一次，绝不因换绑重复领分）。
     - 写入 `audit_logs`（`auth_email_change`，新旧邮箱均脱敏）、生成 `security_alert` 站内通知；若旧邮箱原先已验证且配置了外部邮件通道，异步向旧邮箱发送变更安全提醒邮件（best-effort）。

### FR-7 前端按需引入与拆包优化（Frontend Bundle Optimization）

1. **按需引入与样式拆分**：
   - 移除 `main.ts` 全量 `app.use(ElementPlus)` 与全量 `element-plus/dist/index.css`，改为自动按需引入（保留暗色变量文件与指令/消息函数样式）。
   - 将 `katex/dist/katex.min.css` 下沉至 `MarkdownView.vue` 按需加载。
2. **构建分包与兼容性**：
   - 在 `vite.config.ts` 中基于 Vite 8 / rolldown 配置稳定的 `codeSplitting` 拆分（Vite 8.4 + Rolldown 1.3 已废弃 `rollupOptions` 与 `advancedChunks`；使用 `build.rolldownOptions.output.codeSplitting.groups`，按 Vue 核心、Element Plus、CodeMirror、Markdown/KaTeX 分组）。
   - 保证 `pnpm build`、`CF_BUILD=1 pnpm cf:build`、`pnpm test`、`pnpm style:check`、`pnpm i18n:check` 全部通过，亮/暗主题与全站弹窗/图标/表格样式无回退。
   - **体积目标**：主入口 JS chunk 从 `~1,336 kB` 降至 `≤ 350 kB`（gzip `≤ 120 kB`）。

---

## 5. 非功能需求（NFR）

- **安全与红线**：
  - 严格遵守防隐藏题泄题红线与比赛期间题解封锁红线。
  - 所有写接口必须通过 `verify_csrf` 与严格角色/本人权限校验；所有新增后台写接口必须落入 `audit_logs` 并在动作注册表登记。
  - 通知 `link_path` 仅允许站内相对路径；会话列表绝不泄露 `hgoj_sid`；换绑邮箱日志与审计严格脱敏。
- **数据一致性与可靠性**：
  - 题解打赏双边记账、题解汇总更新与防刷限额检查必须在单事务内原子完成，行锁按 `user_id` 升序加锁避免死锁。
  - 通知写入与旧邮箱提醒邮件为 best-effort，失败仅记录告警日志，不影响主流程响应。
- **国际化与设计系统**：
  - 所有新增前端文案须同步提供 `zh-CN` 与 `en-US`，并通过 `pnpm i18n:check`；所有样式须遵守令牌规范并通过 `pnpm style:check`。
- **兼容性**：
  - 仅新增幂等迁移 `0018_community_and_ux.sql`，不修改任何已发布历史迁移；无破坏性 API 变更。

---

## 6. 验收标准

1. **题解区与打赏**：公开题可发表/筛选/点赞/举报/审核题解；隐藏题与进行中比赛题严格拦截；打赏原子扣减打赏者可用积分（不降级）并增加作者可用积分（不加成长值），自赏/超额/余额不足均被正确拦截；后台 `/admin/solutions` 审核/设精华留痕审计。
2. **站内通知**：评论回复、题解被打赏、设精华/删评、积分追回/调账、换绑邮箱与踢出会话均能生成对应通知；顶栏未读角标准确更新，标为已读/全部已读/删除正常，双语渲染无键名外露。
3. **多组样例**：存量题目自动回填为 1 组样例；新题可配置多组样例并带说明；题目详情页逐组展示并可一键填入自测；桌面工作台可运行全部多组样例；FPS 多样例导入导出无损。
4. **活跃会话**：多端登录后列表正确展示设备摘要、登录方式与当前标记；单条踢出与一键下线其他设备后对应 Cookie 立即失效且记录审计。
5. **换绑邮箱**：错误密码或错误验证码或已占用邮箱均拒绝；换绑成功后邮箱更新为已验证、其他会话失效、首验积分不重复发放、审计与安全通知齐全。
6. **前端拆包**：`pnpm build` 主入口 JS ≤ 350 kB（gzip ≤ 120 kB），`CF_BUILD=1 pnpm cf:build` 与全量 Vitest / style / i18n / typecheck 门禁通过。
7. **全链路回归**：后端 `cargo fmt / clippy / test --lib`、PG18 + Redis7 DB/API 集成测试、`export-openapi.sh` 契约一致、`cargo audit` / `pnpm audit` 与 `full-compose-test.sh` 全绿。
