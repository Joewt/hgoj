# HGOJ v3.14.0 实施清单（TASKS）

> 每完成一个阶段即时勾选 `[x]` 并备注；验证命令见根目录 `AGENTS.md`。

## Phase 0 文档与交互效果图（评审阶段）

- [x] `docs/releases/v3.14.0/PRD.md`：需求文档（全局讨论广场、首页热议、用户端 `/profile/comments` 评论管理、管理端 `/admin/comments` 与 `/admin/users/:id` 全生命周期治理）
- [x] `docs/releases/v3.14.0/DESIGN.md`：技术设计文档（Migration 0015、Domain/DB/API 契约、防泄题 SQL、双端组件拆分与效果图预览）
- [x] `docs/releases/v3.14.0/TASKS.md`：分阶段实施清单
- [x] `docs/releases/v3.14.0/demo/discussions-demo.html`：自包含交互效果图原型（含 5 套视图：讨论广场频道 / 全站最新动态 / 首页社区热议 / 个人中心我的评论 / 管理后台评论管理）
- [x] 6 张桌面 1440px 静态效果图：`discussions-light.png`、`discussions-dark.png`、`discussions-feed-light.png`、`home-discussions-light.png`、`profile-comments-light.png`、`admin-comments-light.png`
- [x] `docs/releases/README.md` 与 `CHANGELOG.md`：同步更新 `v3.14.0` 规划说明
- [x] 2026-12-05 评审修订：防泄题谓词（`is_public` / 封榜 / 根评论）、隐藏频道口径、批量处置复用与 `reply_count`、管理端详情接口、`/comments/me` summary+eligibility、Tab 顺序与深链、迁移约束与 NFR（详见 DESIGN §8）

## Phase 1 数据库迁移与领域层

- [x] `backend/migrations/0015_global_discussions.sql`：扩展 `comment_target_type` 追加 `'global'`（PG12+ 事务内可执行、不可回滚，迁移内不得写入 `global` 评论）、创建 `discussion_channels`（`name`/`name_en` 长度 CHECK、accent 白名单 CHECK）并写入 4 个内置双语频道、新增 `comments_published_root_created_idx`（全局最新）、`comments_published_root_scope_idx`（`target_type` 前缀）、`comments_published_root_hot_idx` 与 `comments_reply_to_user_created_idx`（`INCLUDE`）
- [x] `backend/crates/domain/src/comments.rs`：`CommentTargetType::Global`、`CommentFeedScope`、`CommentFeedSort`、`AdminCommentSort`（`MostReported` 按未处理举报）、`CommentEligibilityReason`、`validate_channel_slug`（首尾字母/数字）、`validate_channel_accent`、`validate_channel_name`、`build_comment_excerpt`（剧透返回空串）及单元测试（含 slug 边界、accent 白名单、摘要脱敏）
- [x] `backend/crates/domain/src/lib.rs`：导出新增类型与纯函数
- [x] `cd backend && cargo test -p hgoj-domain`（43 passed）

## Phase 2 后端数据层与 API / OpenAPI

- [x] `backend/crates/db/src/comments.rs`：
  - `inspect_comment_target` 与 `set_target_comments_locked` 支持 `CommentTargetType::Global`（仅 `Admin` 可管理；频道 PATCH 与 target-lock 共用校验）
  - `CommentAuthorView` 补齐 `avatar_url`（`site.avatar_provider` 每请求读取一次；同步改造所有评论查询选取 `u.email`，确保 email 不出现在任何响应字段）
  - 新增 `list_discussion_channels`（一次 GROUP BY 统计 `status = 'published' AND root_id IS NULL` 顶层主题数与今日新增，避免 N+1）、`create_discussion_channel`（事务内校验上限 20 与 slug 唯一）、`update_discussion_channel`
  - 新增 `list_public_comment_feed`（复用 `comment_visibility_predicate`：隐藏题 / 进行中比赛题 / 隐藏赛 / 非公开赛 / 密码赛 / 封榜未解榜 / 隐藏频道；剧透摘要置空；hot = 近 30 天；`page_size ≤ 20`）
  - 新增 `list_my_comments`（`target_accessible=false` 时服务端置空 `target_title`；`can_edit` 综合窗口/状态/开关/只读/禁言）、`get_my_comment_summary`（内联 `/comments/me`，回复数与 Tab 同谓词）、`list_received_replies`（`LEFT JOIN comments parent`，`reply_to_user_id = me OR parent.author_id = me`，根评论 `published`，同谓词过滤）
  - 新增 `get_admin_comment_summary`（`actionable_count` DISTINCT 去重、今日用 `date_trunc('day', now())`）、`get_admin_comment_detail`（全部举报含已处理 + 当前处理记录）、`admin_batch_moderate_comments`（复用/重构 `admin_batch_delete_comments` 事务；`approve` 对原状态 `!= published` 的二级回复 `reply_count +1` 且举报 dismissed，`delete` 仅对原状态 `== published` 的二级回复 `reply_count -1`；≤100 条）
  - 扩展 `admin_list_comments` 支持 `only_actionable`（默认 false）、`sort`（MostReported 按 open_report_count）、`page_size ≤ 100`，并返回 `target_title`、`target_slug`、`reply_to_nickname`、`parent_excerpt`、`edited_at`；列表以 `content_excerpt` 替换 `content_md`（全文仅详情接口返回，前端表格同步调整）
- [x] `backend/crates/db/src/comments.rs` 的 `CommentReportItem` 扩展 `handled_by` / `handled_at`（管理端详情需展示已处理举报的处置人与时间），并同步 OpenAPI/Schema
- [x] `backend/crates/api/src/routes/comments.rs`：
  - 公开接口：`GET /api/v1/discussion-channels`（对所有调用方含 Admin 仅返回 `is_visible = true`，可走 30–60s Redis 缓存；隐藏频道仅走管理端接口）、`GET /api/v1/comments/feed`（`page_size ≤ 20`、`q` 1–50）
  - 用户端接口：`GET /api/v1/comments/me`（内联 `summary` + `eligibility.reason`，读历史不受关闭/只读/禁言影响）、`GET /api/v1/comments/me/replies`（根评论 published，`page_size ≤ 50`）
  - 管理端接口：`GET /api/v1/admin/comments/summary`、`GET /api/v1/admin/comments/{id}`（详情抽屉数据源）、`POST /api/v1/admin/comments/batch-moderate`（≤100、删除必填原因、复用现有删除事务）、`GET / POST /api/v1/admin/discussion-channels`、`PATCH /api/v1/admin/discussion-channels/{id}`（全部 `require_admin` + 写操作 `verify_csrf`；复用 `not_found/conflict/validation_error/forbidden` 错误码）
- [x] `backend/crates/api/src/routes/extras.rs`：`HomeStatsResponse` 新增 `comments_enabled`（= `cfg.enabled`，readonly 仍为 true）与 `recent_discussions`（`tokio::try_join!` 并行取 5 条，复用 feed 谓词，可加 30–60s Redis 缓存）
- [x] `backend/crates/api/src/routes/mod.rs` 与 `backend/crates/api/src/openapi.rs`：注册全部新路由与 Schema
- [x] `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] `cd backend && cargo check --workspace && cargo clippy --workspace --all-targets -- -D warnings`

## Phase 3 前端公共端（讨论广场、首页热议与用户评论管理）

- [x] `frontend/src/api/client.ts` 与 `frontend/src/utils/commentTargets.ts`：新增 `CommentFeedItem`/`MyCommentsResponse`/`ReceivedReplyItem`/`DiscussionChannelItem`/`AdminCommentSummary`/`AdminCommentDetail` 类型别名与三目标解析工具（管理端目标列复用，杜绝 `problem ? P : C` 二元分支）
- [x] `frontend/src/layouts/PublicLayout.vue` 与 `frontend/src/router/index.ts`：导航新增「讨论」（`/discussions`）、用户菜单新增「我的评论」（`/profile/comments`）并注册路由（含 `meta.titleKey` 与登录守卫）
- [x] `frontend/src/components/comments/CommentSection.vue`：补齐作者 `UserAvatar`、暴露 `focusComposer()`、适配 `targetType = 'global'`
- [x] `frontend/src/views/discussions/DiscussionsView.vue` 与 `components/DiscussionFeedList.vue`：讨论广场双栏页面、4 频道切换、全站动态流、URL 同步与「我的评论」快捷入口
- [x] `frontend/src/views/problem-detail/ProblemDetailView.vue` 与 `frontend/src/views/ContestDetailView.vue`：`?tab=discussion` 读取 + `watch` + 回写；支持 `#comment-{id}` 锚点滚动高亮；题目页注意 `leftTab` 与移动端面板
- [x] `frontend/src/components/home/RecentDiscussions.vue`、`frontend/src/composables/useHomeDashboard.ts`、`frontend/src/views/HomeView.vue`：首页主栏「近 7 日提交趋势」下方新增「社区热议」卡片；`comments_enabled=false` 隐藏、空态引导；剧透占位；更新 `home-and-chrome.test.ts`
- [x] `frontend/src/views/profile/menu.ts` 与 `frontend/src/views/profile/sections/CommentsSection.vue`：个人中心「我的评论」完整页面（内联 summary + 可判定资格原因，「我发布的评论」筛选/展开/编辑/删除/删评原因/目标隐藏脱敏，「收到的回复」聚合与锚点直达）；`can_edit` 与后端一致

## Phase 4 前端管理端评论治理与双语 i18n

- [x] `frontend/src/views/admin/components/AdminCommentDetailDrawer.vue`：评论详情抽屉（通过 `GET /api/v1/admin/comments/{id}` 拉取完整 Markdown、父评论摘要、**全部举报含已处理**、当前处理记录与快捷操作）
- [x] `frontend/src/views/admin/components/AdminDiscussionChannelsTab.vue`：讨论频道管理面板（列表含隐藏频道、可见/锁评即时开关、新增/编辑弹窗；`name_en` 必填、slug/accent 校验、上限 20、`409` 冲突提示）
- [x] `frontend/src/views/admin/AdminCommentsView.vue`：顶部 KPI 概览条与**去重** Tab 徽章、「全部待办」聚合（`only_actionable=true`）、勾选批量通过/删除（≤100、删除必填原因、通过可选）、列表内直接编辑与置顶（评论关闭时编辑禁用）、列表改用 `content_excerpt`（全文走详情抽屉）、目标列统一走 `commentTargets`（三目标真实标题跳转）、Tab 顺序为「队列 / 全站 / 讨论频道 / 敏感词 / 风控」
- [x] `frontend/src/views/admin/components/AdminUserCommentsTab.vue` 与 `frontend/src/views/admin/AdminUserDetailView.vue`：用户 360 详情页新增第 6 Tab「评论」（复用 `admin/comments?author_id`、筛选、快捷禁言/解禁、批量清理、详情抽屉；列表使用 `content_excerpt`）
- [x] `frontend/src/i18n/locales/{zh-CN,en-US}/discussions.ts`：新增讨论广场双语语言包并注册至 `index.ts`
- [x] `frontend/src/i18n/locales/{zh-CN,en-US}/{nav,home,profile,comments,adminComments,adminUsers}.ts`：同步补齐双语文案（资格原因 `eligibility.reason`、目标脱敏、举报/审核状态、频道管理）；频道双语名来自数据库并在 `CONVENTIONS.md` 登记配置型内容例外
- [x] `cd frontend && pnpm style:check && pnpm i18n:check`

## Phase 5 测试覆盖与发版验收

- [x] 后端集成测试（`db_integration.rs` / `api_integration.rs`）：
  - 全局频道发评/楼中楼/点赞/举报/频控/敏感词/锁评流程
  - 防泄题负例矩阵：隐藏题、进行中比赛挂载题、隐藏赛、**非公开赛**、密码赛、已结束但 `freeze_after_end` 未解榜、隐藏频道、根评论已删除，均不出现在 `/api/v1/comments/feed`、`/api/v1/stats/home` 与 `/api/v1/comments/me/replies`；管理员公开端同样看不到隐藏频道；剧透摘要置空且 feed 不含 `content_md`
  - 用户端 `/api/v1/comments/me` 数据隔离（仅本人可见）、`target_accessible=false` 时 `target_title` 为空、`can_edit` 随开关/只读/禁言变化、删除原因展示与编辑/软删；`page_size` 上限生效
  - 管理端 `summary`（去重待办/今日口径）、`GET /api/v1/admin/comments/{id}`（含已处理举报）、`batch-moderate`（approve 对 `!= published` 回复 `reply_count +1`、delete 仅对 `== published` 回复 `-1` 且不重复扣减、举报状态、100 条上限、原因必填）、频道 CRUD（name_en/accent/上限/409）与 RBAC（教师返回 `403`）
- [x] 前端单元测试（`frontend/tests/`）：`commentTargets` 三目标工具、讨论广场筛选与 URL 同步、`?tab=discussion` 深链与锚点、首页 `RecentDiscussions` 与 `comments_enabled`、个人中心 summary/eligibility、管理端 Tab 顺序/目标列/批量与抽屉、导航 7 项与 i18n 键
- [x] 版本号同步：`backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs` → `3.14.0`，并重新运行 `./scripts/export-openapi.sh`
- [x] 发布文档：`docs/releases/v3.14.0/RELEASE_NOTES.md`（登记枚举不可回滚、`moderation_reason` 隐私边界、频道双语名 i18n 例外、批量处置事务一致性）、`CHANGELOG.md` 归档 `[3.14.0]`、`docs/releases/README.md` 与 `AGENTS.md` 更新基线版本与迁移清单（补 `0015`、新路由/视图路径）
- [x] 全量门禁：
  - `cd backend && cargo fmt --all -- --check`
  - `cd backend && cargo clippy --workspace --all-targets -- -D warnings`
  - `cd backend && cargo test --workspace --lib`
  - 后端 PG18 + Redis 集成测试（`db_integration` + `api_integration`）
  - `cd frontend && pnpm style:check && pnpm i18n:check && pnpm test && pnpm typecheck && pnpm build`

> **完成备注（2026-12-05）**：Phase 2–5 已全部完成。后端 `cargo fmt/clippy/test` 与 PG18+Redis7 `db_integration`（5 项）、`api_integration`（5 项）通过；新增防泄题负例、隐藏频道、批量 `reply_count`、RBAC 教师 403 覆盖。前端 `pnpm style:check`（0 error/0 warning）、`pnpm i18n:check`（1971 静态键）、`pnpm test`（110 项）、`pnpm typecheck`、`pnpm build` 全部通过；OpenAPI 与 `schema.d.ts` 已按 `3.14.0` 重新生成。
