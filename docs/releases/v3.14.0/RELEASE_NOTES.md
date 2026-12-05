# HGOJ v3.14.0 发布说明

> **版本**：`v3.14.0`（MINOR，向下兼容） ｜ **发布日期**：2026-12-05 ｜ **迁移**：`0015_global_discussions.sql`

## 1. 版本概览

`v3.14.0` 在 `v3.13.0` 管理后台与 `v3.7.0` 多态评论底座之上，补齐「全局讨论广场 + 首页热议 + 用户端评论管理 + 管理端全生命周期治理」闭环：新增 `global` 评论目标类型与双语讨论频道，提供全站公开动态流、个人「我的评论 / 收到的回复」页面，并把 `/admin/comments` 升级为 5 Tab 治理工作台、`/admin/users/:id` 增加第 6 个「评论」Tab。

## 2. 新增能力

### 2.1 讨论广场 `/discussions`

- 4 个内置双语频道（综合交流 / 算法求助 / 经验分享 / 站务反馈），支持色标、简介、主题数、今日新增、可见/锁评开关。
- 频道楼中楼直接复用 `CommentSection.vue`：Markdown/KaTeX、剧透折叠、两层回复、点赞、举报、编辑窗口、软删除、管理员锁评与置顶。
- 全站最新公开动态流：来源（全部/广场/题目/比赛）、排序（最新/近 30 天热门）、关键词（1–50 字符）、分页（≤20），卡片携带楼层锚点深链。
- 顶部导航新增「讨论」；首页主栏新增「社区热议」卡片（随 `GET /api/v1/stats/home` 一次返回，首屏仍 ≤2 请求）。
- `CommentAuthorView` 新增服务端计算的 `avatar_url`（Gravatar 兼容，邮箱不出服务端）。

### 2.2 用户端「我的评论」`/profile/comments`

- 顶部统计（我发布的评论 / 累计获赞 / 收到的回复 / 审核中）+ 可判定原因的资格状态（`ok/muted/points/email_unverified/readonly/disabled`）。
- 「我发布的评论」：来源/状态筛选、搜索、分页、全文展开、审核状态、管理员删评原因、窗口内编辑、软删除、原讨论锚点跳转；目标不可访问时服务端置空标题并标记 `target_accessible=false`。
- 「收到的回复」：跨站聚合（`reply_to_user_id=me OR parent.author_id=me`），要求根评论已发布，并复用统一防泄题谓词。

### 2.3 管理端治理

- `/admin/comments` 5 Tab：审核与举报队列 / 全站评论管理 / 讨论频道 / 敏感词与禁言 / 风控策略配置。
- 顶部 KPI（待审、未处理举报、自动折叠、今日、禁言人数、全局模式）与去重待办徽章；队列默认「全部待办」。
- 勾选批量通过/删除（≤100、删除必填原因、通过可选），事务内维护 `reply_count` 与举报状态；保留按 IP/用户清理水军。
- 评论详情抽屉（`GET /api/v1/admin/comments/{id}`）：完整 Markdown、父评论摘要、作者/IP、命中规则、**全部举报（含已处理）**、当前处理记录。
- 列表以 `content_excerpt` 返回摘要（完整正文仅详情接口）；目标列统一解析 `problem / contest / global` 并支持真实标题跳转。
- 新增讨论频道管理 Tab（含隐藏频道、即时开关、上限 20、slug/accent/name_en 校验、重复 `409`）。
- `/admin/users/:id` 新增第 6 个「评论」Tab（复用 `admin/comments?author_id=`，支持筛选、详情、恢复/删除、快捷禁言/解禁、清理近期评论）。

## 3. 防泄题与权限

- 公开动态流、首页热议、「收到的回复」统一使用 `comment_visibility_predicate`：隐藏题、进行中比赛挂载题、隐藏赛、非公开赛、密码赛、封榜未解榜、隐藏频道、根评论已删除均排除。
- 隐藏频道对所有角色（含管理员）不出现在公开端，仅管理端频道 Tab 与全站评论管理可见。
- 剧透评论在动态流/首页/回复摘要中始终置空正文，仅返回 `contains_spoiler` 占位信号。
- 公开读接口不返回邮箱/客户端 IP；`moderation_reason` 仅作者本人可见；管理端写接口全部 `require_admin` + `verify_csrf`，教师访问返回 `403`。

## 4. API 与数据结构变更

新增：
- `GET /api/v1/discussion-channels`、`GET /api/v1/comments/feed`、`GET /api/v1/comments/me`、`GET /api/v1/comments/me/replies`。
- `GET /api/v1/admin/comments/summary`、`GET /api/v1/admin/comments/{id}`、`POST /api/v1/admin/comments/batch-moderate`。
- `GET/POST /api/v1/admin/discussion-channels`、`PATCH /api/v1/admin/discussion-channels/{id}`。

扩展：
- `GET /api/v1/stats/home` 增加 `comments_enabled` 与 `recent_discussions`。
- `GET /api/v1/admin/comments` 增加 `only_actionable`、`sort`，返回 `target_title/target_slug/reply_to_nickname/parent_excerpt/edited_at/content_excerpt`。

**破坏性变更（仅管理端前端）**：`AdminCommentItem.content_md` 替换为 `content_excerpt`；完整正文改由 `GET /api/v1/admin/comments/{id}` 获取。

## 5. 数据库迁移

- `0015_global_discussions.sql`：`comment_target_type` 追加 `global`；新增 `discussion_channels`（含 accent/名称 CHECK）与 4 个种子频道；新增全局/来源两套动态流索引、热门索引与回复覆盖索引。
- **不可回滚**：PostgreSQL 枚举值无法安全删除，升级前需备份；回滚需恢复备份或重建枚举。
- 迁移不在同一事务内写入 `global` 评论，符合 PostgreSQL 12+ 的 `ALTER TYPE ... ADD VALUE` 限制。

## 6. 升级注意事项

1. 先备份数据库，再部署包含 `0015` 的新版本；旧版本二进制在 `global` 枚举存在时仍可运行（忽略未知类型）。
2. 重新生成前端 API 类型：`./scripts/export-openapi.sh`。
3. 频道名称/简介来自数据库，属于配置型内容，已在 `frontend/src/i18n/CONVENTIONS.md` 登记例外；新增语言时语言包回退中文频道名。
4. 首页与频道列表允许 30–60s 缓存；如站内评论策略要求实时性，可关闭缓存。

## 7. 验证

- 后端：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib`、PG18+Redis7 `db_integration`（5 项）与 `api_integration`（5 项）。
- 前端：`pnpm style:check`、`pnpm i18n:check`、`pnpm test`、`pnpm typecheck`、`pnpm build`。
- 重点覆盖：防泄题负例矩阵、`target_accessible` 标题脱敏、批量 `reply_count` 一致性、RBAC 教师 403、隐藏频道可见性、OpenAPI/schema 同步。

## 8. 已知风险与后续

- 枚举不可回滚；`moderation_reason` 为管理员自由文本，需在运营规范中禁止写入举报人身份等内部信息。
- 热门排序依赖近 30 天窗口与 `like_count` 索引，数据量极大时可能退化，后续可引入物化热度分。
- 「收到的回复」为按需分页，不是实时通知；通知中心列入后续版本候选。

## 9. 关联文档

- [PRD](PRD.md) · [技术设计](DESIGN.md) · [实施清单](TASKS.md) · [交互原型](demo/discussions-demo.html)
