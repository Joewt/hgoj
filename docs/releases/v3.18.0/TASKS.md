# HGOJ v3.18.0 实施清单（TASKS）

> **目标**：独立题解区与积分打赏 + 站内通知中心 + 题目多组样例 + 活跃会话管理 + 用户自助换绑邮箱 + 前端按需引入与拆包优化。
> **约定**：每完成一个阶段验证后勾选 `[x]` 并记录验证结果；跨会话续作时先读本文件与 [PRD](PRD.md) / [DESIGN](DESIGN.md)。

---

## 阶段 1：数据库迁移与领域模型（`0018` + `hgoj-domain`）

- [x] 新增 `backend/migrations/0018_community_and_ux.sql`：
  - `point_reason` 追加 `solution_tip_sent` / `solution_tip_received`
  - `problems` 追加 `solutions_locked`、`samples jsonb` 及存量单样例幂等回填
  - 新建 `solutions` / `solution_likes` / `solution_reports` / `solution_tips` 表与索引 + `site.solution_config` 种子
  - 新建 `notifications` 表（含 `actor_nickname` / `actor_avatar_url` 快照列）与多维索引 / 去重唯一索引
  - `sessions` 追加 `public_id`、`ip`、`user_agent`、`auth_method`、`client_type`、`device_label`、`last_seen_at` 及索引；`public_id` 先可空回填、再设默认与 `NOT NULL`，避免整表长时间锁
- [x] 扩展 `hgoj-domain`：
  - `domain/src/points.rs`：`PointReason` 追加 `SolutionTipSent` / `SolutionTipReceived` 及单测
  - `domain/src/types.rs`：新增 `ProblemSample`、`validate_problem_samples`（含单题样例总大小上限，建议 512 KB）、`normalize_problem_samples` 及单测
  - `domain/src/solutions.rs`：新增 `SolutionConfig`（含 `max_lines` / `max_links`）、`SolutionSort`、`SolutionEligibility` / `SolutionEligibilityReason`、`validate_solution_title`（4..=120）及单测
  - `domain/src/comments.rs`：抽取敏感词扫描为可复用的 `evaluate_solution_content`（或 `screen_sensitive_text`），题解正文按 `SolutionConfig` 校验长度/行数/外链，不沿用评论的 2000 字/40 行/2 链接限制
  - `domain/src/notifications.rs`：新增通知类型常量、`sanitize_link_path` 及单测
  - `domain/src/sessions.rs`：新增 `SessionMeta`、`parse_device_label` 及单测
  - `domain/src/lib.rs`：注册并 re-export 新模块
- [x] **阶段验证**：`cd backend && cargo check --workspace && cargo test -p hgoj-domain`（55 passed，0 warnings）

---

## 阶段 2：数据访问层与核心事务（`hgoj-db`）

- [x] **多组样例（`db/src/models.rs`、`db/src/problems.rs`）**：
  - `ProblemRow` 新增 `samples` 与 `solutions_locked: bool`；`samples` 使用 `#[sqlx(json)] pub samples: Vec<ProblemSample>`（或 `#[schema(value_type = Vec<ProblemSample>)]`），同时满足 `FromRow` 与 `ToSchema`
  - `create_problem` / `update_problem` 实现 `samples` 与 `sample_input`/`sample_output` 自动双写同步；同步更新 `get_problem_by_id_for_viewer` / `create_problem` / `update_problem` 的 SELECT/RETURNING 列清单及所有 `ProblemRow` 字面量测试构造
- [x] **活跃会话（`db/src/models.rs`、`db/src/sessions.rs`）**：
  - `SessionRow` 扩展元信息字段；`create_session` / `rotate_session_for_user` 支持传入 `SessionMeta`；同步更新 `create_session` / `find_valid_session` / `rotate_session_for_user` 的 SELECT/RETURNING 列清单与 `auth_extract.rs` 的 `sample_session()` 测试构造
  - 新增 `list_user_sessions`、`delete_session_by_public_id(pool, public_id, user_id, current_session_id)`、`delete_other_user_sessions`、`touch_session_activity`；删除必须限定 `user_id` 且禁止删除当前会话
- [x] **换绑邮箱（`db/src/users.rs`）**：
  - 新增 `change_user_email_tx`（事务内更新邮箱为已验证、防重复冲突、复用 `email_verify:{user_id}` 首次验证积分幂等键）
- [x] **站内通知（`db/src/notifications.rs`）**：
  - 新增 `create_notification`（支持 `dedupe_key` `ON CONFLICT DO NOTHING`）、`count_unread`、`list_notifications`、`mark_read`、`mark_all_read`、`delete_notification`、`prune_old_notifications`
  - `grant_contest_points` 返回逐用户发放明细（或提供可查询的发放结果），供 `points_changed` 通知使用；同一用户参与奖与奖牌合并为一条通知
- [x] **独立题解与打赏（`db/src/solutions.rs`）**：
  - 抽取公共 `is_problem_in_active_contest`
  - 实现题解 CRUD、语言筛选与 4 种排序、点赞（禁止自赞）、举报自动折叠、Admin 审核/精华/置顶/锁题解/配置读写
  - 实现 `tip_solution` 单事务双边记账（按 `user_id` 升序加行锁、日上限与单题解上限校验、`(tipper_id, idempotency_key)` 唯一防重并在回查时带 `tipper_id` 校验金额/题解、同步更新 `solutions.tip_count / tip_points_total`；`tip_count` 为打赏人次，人数用 `COUNT(DISTINCT tipper_id)`）
- [x] 补充 `backend/crates/db/tests/db_integration.rs` 集成测试（多样例回填与双写、会话列表与下线及归属校验、通知去重与清理、题解审核与打赏并发/余额/限额校验、跨用户/跨金额幂等键、比赛结束边界、打赏人数去重）
- [x] **阶段验证**：`cd backend && cargo test -p hgoj-db --lib` + 全工作区编译单测通过（PG18 `db_integration` 随阶段 3/8 统一在容器环境执行）

---

## 阶段 3：后端接口、安全联动与审计（`hgoj-api`）

- [x] **多组样例 API 与 FPS**：
  - `routes/admin.rs`：`CreateProblemRequest` / `UpdateProblemRequest` 支持 `samples`
  - `routes/fps.rs`：导入导出改为支持多组 `<sample_input>` / `<sample_output>`
- [x] **活跃会话与换绑邮箱 API**：
  - `mail/mod.rs` & `mail/templates.rs`：`EmailPurpose::ChangeEmail` + 换绑验证码模板 + 旧邮箱安全提醒模板
  - `auth_extract.rs`：`load_session_context` 5 分钟节流异步更新 `last_seen_at`
  - `routes/{auth,passkeys,device_auth}.rs`：所有登录/注册/授权入口统一记录 `SessionMeta`
  - `routes/auth.rs`：新增 `GET /api/v1/auth/sessions`（`public_id` 在响应 DTO 序列化为 `String`）、`DELETE /api/v1/auth/sessions/{public_id}`（按 `public_id + user_id` 删除、禁止当前会话）、`POST /api/v1/auth/sessions/revoke-others`、`POST /api/v1/auth/change-email`（成功返回 `{ user, csrf_token, points_awarded }`），扩展 `POST /api/v1/auth/email-code` 支持 `change_email`
- [x] **站内通知 API 与全站事件挂载**：
  - 新增 `routes/notifications.rs`（`unread-count` / `list` / `read` / `read-all` / `delete`）
  - 挂载首批通知触发源：评论回复（`routes/comments.rs`，以 `reply_to_user_id` 为准）、题解打赏/精华/审核（`routes/solutions.rs`）、积分变动/追回（`routes/points.rs`，竞赛发放需 `grant_contest_points` 返回逐用户明细）、安全事件（`routes/auth.rs`）
  - `main.rs`：新增每日通知保留清理任务（`NOTIFICATION_RETENTION_DAYS`，默认 90）
- [x] **独立题解与打赏 API**：
  - 新增 `routes/solutions.rs`（用户端 + 管理端端点），严格防隐藏题与进行中比赛题泄题、复用敏感词扫描与 Redis 限流、所有写接口强制 CSRF；新增公开 `GET /api/v1/solutions/config` 暴露打赏档位配置，错误码统一使用 snake_case
- [x] **路由、审计注册与 OpenAPI**：
  - `routes/mod.rs` 注册全部新路由
  - `audit/registry.rs` 补齐管理端新动作（`solution_moderate`、`solution_config_update`、`problem_solutions_lock_update`）；账号安全事件（`auth_email_change`、`auth_session_revoke*`）通过 handler 内 `AuthAuditSpec` / `record_auth_*` 记录，不加入 registry
  - `openapi.rs` 注册全部 path 与 schema，版本号保持待发版同步
  - 补充 `backend/crates/api/tests/api_integration.rs` 集成测试（题解防泄题/打赏/审核、通知闭环、会话管理与归属校验、换绑邮箱及新 CSRF、多样例 CRUD & FPS、打赏档位配置过滤）
- [x] 运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] **阶段验证**：`cd backend && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --lib` 全部通过（PG18/Redis7 集成随阶段 8 统一执行）

---

## 阶段 4：前端 — 多组样例、安全设置（会话 + 换绑邮箱）与通知中心

- [x] **多组样例 UI**：
  - `views/problem-detail/ProblemStatementPanel.vue` & `ProblemDetailView.vue`：逐组展示样例与说明，支持单组复制与一键填入自测；对 `samples` 总大小设置展示上限/懒加载，避免单题最大 2.5 MB 一次性渲染
  - `views/admin/AdminProblemsView.vue`：动态增删与排序多组样例
  - `views/workbench/WorkbenchView.vue`：读取 `problem.samples` 支持多组样例本地运行对比
- [x] **活跃会话与换绑邮箱 UI**：
  - 新增 `views/profile/sections/ActiveSessionsCard.vue` 与 `ChangeEmailDialog.vue`，集成至 `SecuritySection.vue`
- [x] **站内通知中心 UI**：
  - 新增 `stores/notifications.ts`（登录态未读数 + 60s 可见轮询 + 聚焦刷新）
  - 新增 `components/notifications/NotificationBell.vue` 并嵌入 `layouts/PublicLayout.vue`
  - 新增 `views/profile/sections/NotificationsSection.vue`，注册路由 `/profile/notifications` 与 `profile/menu.ts`

---

## 阶段 5：前端 — 独立题解区、积分打赏与管理端治理

- [x] **题解前台组件**：
  - 新增 `components/solutions/ProblemSolutionsPanel.vue`、`SolutionEditorDialog.vue`、`SolutionDetailDrawer.vue`、`SolutionTipDialog.vue`（快捷档位按公开配置 `tip_min_amount` / `tip_max_single` 过滤）
  - `ProblemStatementPanel.vue` & `ProblemDetailView.vue`：非比赛态扩展为「题目描述 | 题解 | 讨论」3 Tab，支持 `?tab=solutions` 与 `#solution-{id}` 深链
  - 新增 `views/profile/sections/SolutionsSection.vue`，注册路由 `/profile/solutions` 与 `profile/menu.ts`
- [x] **管理端题解治理**：
  - 新增 `views/admin/AdminSolutionsView.vue`，注册 `/admin/solutions` 与 `AdminLayout.vue`「用户社区」菜单
- [x] **积分流水兼容**：
  - 补充 `solution_tip_sent` / `solution_tip_received` 在积分流水、个人中心与后台积分页的文案与标签映射
- [x] **国际化（双语完整）**：
  - 新增 `src/i18n/locales/{zh-CN,en-US}/solutions.ts` 与 `notifications.ts` 并注册
  - 补全 `profile` / `problemDetail` / `admin` / `points` / `errors` 等命名空间中英文键
  - 阶段验证：`pnpm typecheck`、`pnpm i18n:check`、`pnpm style:check`、`pnpm build` 全部 0 错误通过（优化前主入口 `index.js` 为 `1,436.93 kB / gzip 467.04 kB`）

---

## 阶段 6：前端按需引入与拆包优化

- [x] 查询并安装最新稳定版 `unplugin-vue-components`（`32.1.0`）与 `unplugin-auto-import`（`21.1.0`）
- [x] 更新 `frontend/vite.config.ts`：配置 `ElementPlusResolver` 按需引入与 rolldown `codeSplitting` 拆包策略（`build.rolldownOptions.output.codeSplitting.groups`；Vite 8.4 + Rolldown 1.3 已废弃 `rollupOptions` 与 `advancedChunks`）
- [x] 验证 `dts: false` 下 `vue-tsc` 仍能识别显式导入的 `ElMessage`/`ElMessageBox` 等（0 类型错误）
- [x] 精简 `frontend/src/main.ts`：移除全量 `app.use(ElementPlus)`、`element-plus/dist/index.css` 与 `katex/dist/katex.min.css`（移入 `MarkdownView.vue`），保留 `base.css`、`dark/css-vars.css`、`ElLoading` 及命令式弹窗/loading 样式
- [x] 核验 `pnpm build` 与 `CF_BUILD=1 pnpm cf:build` 产物大小：主入口 `index.js` 从 `1,436.93 kB (gzip 467.04 kB)` 降至 `90.45 kB (gzip 26.90 kB)`，主入口 `index.css` 从 `423.54 kB (gzip 63.77 kB)` 降至 `28.37 kB (gzip 6.29 kB)`，`markdown` / `codemirror` 均按需懒加载

---

## 阶段 7：前端测试与全量门禁

- [x] 在 `frontend/tests/` 补充单元测试（`tests/v318-features.test.ts` 与 `tests/router.test.ts`：多组样例展示与填充、通知 Store、题解打赏校验及档位过滤、活跃会话与换绑邮箱、路由 RBAC 守卫）
- [x] 运行前端全量门禁全部通过：
  - `cd frontend && pnpm style:check`（0 error, 0 warning, 35/60 inline styles）
  - `cd frontend && pnpm i18n:check`（2383 静态键 / 2913 语言包键，双语编译无误）
  - `cd frontend && pnpm test`（19 文件 / 138 用例全绿）
  - `cd frontend && pnpm typecheck`（0 error）
  - `cd frontend && pnpm build` & `CF_BUILD=1 pnpm cf:build`
  - `cd frontend && pnpm audit --prod --audit-level moderate`（No known vulnerabilities found）

---

## 阶段 8：版本号同步、文档收尾与全链路验收

- [x] 同步 5 处版本号至 `3.18.0`：`backend/Cargo.toml`、`backend/crates/api/src/openapi.rs`、`frontend/package.json`、`desktop/Cargo.toml`、`desktop/hgoj-tauri/tauri.conf.json`（`bash scripts/local-ci.sh static` 通过）
- [x] 重新运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json`（`3.18.0`）与 `frontend/src/api/schema.d.ts`（Linux CI OpenAPI 漂移校验通过）
- [x] 更新 `deploy/.env.prod.example`（补充 `NOTIFICATION_RETENTION_DAYS=90`），并在 `deploy/docker-compose.yml`、`docker-compose.prod.yml`、`docker-compose.demo.yml`、`docker-compose.demo-prod.yml` 中显式透传该变量
- [x] 归档 `CHANGELOG.md` 至 `[3.18.0] - 2026-12-12`，编写 `docs/releases/v3.18.0/RELEASE_NOTES.md`，更新 `docs/releases/README.md` 与 `AGENTS.md`
- [x] 安全审计：`cd backend && cargo audit`（零漏洞）、`cd frontend && pnpm audit --prod --audit-level moderate`（零漏洞）
- [x] 全链路回归：`bash scripts/local-ci.sh static backend integration frontend`（含 5 处版本一致、Linux 沙箱回归、OpenAPI 漂移校验、PG18 + Redis7 `db_integration` 8/8 + `api_integration` 8/8、前端全量门禁与拆包构建）及 `desktop/` 工作区 `cargo check` 全部通过（注：本地网络访问 `auth.docker.io` 拉取 `docker/dockerfile:1.7` 超时，Compose 镜像构建交由 CI 流水线）
