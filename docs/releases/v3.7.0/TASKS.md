# HGOJ v3.7.0 分阶段实施清单（TASKS）

> **版本**：`v3.7.0` ｜ **状态**：已发布（2026-12-01）
> **建议分支**：`feat/v3.7.0-comments-moderation`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 创建 `docs/releases/v3.7.0/PRD.md`、`DESIGN.md`、`TASKS.md`
- [x] 在 `docs/releases/README.md` 与 `CHANGELOG.md`（`[Unreleased]`）登记 `v3.7.0` 规划条目
- [x] 审阅确认评论挂载范围、默认风控/频控参数、抗绕过敏感词检测机制与赛中锁评防泄题策略

## 阶段 1：数据库迁移与领域层内容安全引擎
- [x] 新增 `backend/migrations/0010_comments_moderation.sql`：
  - 创建枚举 `comment_target_type`、`comment_status`、`comment_report_reason`、`comment_report_status`、`sensitive_word_action`
  - 扩展 `users.{comment_muted_until, comment_mute_reason}`、`problems.comments_locked`、`contests.comments_locked`
  - 创建 `comments`、`comment_likes`、`comment_reports`、`sensitive_words` 表与全部复合索引
  - 幂等写入 `settings` 键 `site.comment_config`
- [x] 新增 `backend/crates/domain/src/comments.rs` 并在 `lib.rs` 导出：
  - 定义所有评论/举报/敏感词枚举与 `CommentConfig`（合并解析与校验）
  - 实现抗绕过文本规范化（零宽/全角/拆字去噪 + 原文字节映射）、SHA-256 指纹计算、无 ReDoS 敏感词匹配（中文去噪子串 + ASCII 单词边界防代码误杀）、跳过代码块的启发式外链/联系方式检测与原位 `***` 打码
  - 编写完整单元测试（抗绕过变体、三级策略优先级、ASCII 单词边界、启发式引流与代码块豁免、配置校验）
- [x] 验证：`cd backend && cargo test -p hgoj-domain`（24/24 通过）

## 阶段 2：数据访问层评论/举报/敏感词/禁言原语
- [x] 更新 `backend/crates/db/src/models.rs` 与 `users.rs`（`UserRow` 补充 `comment_muted_until` / `comment_mute_reason`）
- [x] 新增 `backend/crates/db/src/comments.rs` 并在 `lib.rs` 导出：
  - `get_comment_config` / `update_comment_config`
  - 目标权限与锁评状态检查（公开题隐藏检查 + 进行中比赛防泄题检查；比赛权限与赛后解榜检查）
  - 评论创建（事务内写入 + 两层楼中楼压平 + `reply_count` 维护 + 指纹重复检查）、分页查询（含前 3 条子回复与作者已 AC 标识）、二级回复分页、编辑、软删除、点赞切换、置顶、目标锁评
  - 举报提交（唯一约束防重 + `report_count` 递增 + 达阈值自动折叠 `hidden_by_reports`）
  - 管理员全站检索、审核处分（联动 `v3.6.0` `admin_penalty` 扣分与用户禁言）、按用户/IP 批量删评、敏感词 CRUD/批量导入、禁言用户列表与解封
- [x] 验证：`cd backend && cargo check --workspace`

## 阶段 3：后端 REST API、Redis 多维频控与 OpenAPI 同步
- [x] 新增 `backend/crates/api/src/routes/comments.rs`：
  - 接入 `RateLimiter`（Redis 优先 + 本地回退：单用户冷却 / 10 分钟 / 自然日 + 同 IP 10 分钟 + 每日举报上限）
  - 全部公开与管理接口补充 `#[utoipa::path]`、`verify_csrf` 与精确 RBAC 校验
- [x] 更新 `backend/crates/api/src/routes/mod.rs` 与 `openapi.rs` 注册新路由、Schema 与版本号 `3.7.0`
- [x] 同步更新 `backend/Cargo.toml`、`frontend/package.json` 版本号至 `3.7.0`，导出 `docs/openapi.json` 并生成 `frontend/src/api/schema.d.ts`
- [x] 验证：`cd backend && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`（52/52 通过，0 告警）

## 阶段 4：前端通用评论组件与公开页集成
- [x] 增强 `frontend/src/components/MarkdownView.vue` 支持 `commentMode`（禁 `<img>` 等外部媒体、强制外链安全属性）
- [x] 更新 `frontend/src/api/client.ts` 导出新增评论类型别名
- [x] 新增 `frontend/src/components/comments/CommentSection.vue`（含发评/预览、剧透折叠、楼中楼展开、排序、点赞、编辑、软删、举报弹窗、置顶与锁评）
- [x] 集成到 `frontend/src/views/ProblemDetailView.vue`（左侧 `题面 / 讨论` Tab）与 `frontend/src/views/ContestDetailView.vue`（`赛后讨论` Tab）

## 阶段 5：前端管理员审核治理中心与双语国际化
- [x] 新增 `frontend/src/views/admin/AdminCommentsView.vue`（4 个 Tab：审核与举报队列、全站评论与批量清理、敏感词与禁言管理、风控策略配置）
- [x] 更新 `frontend/src/router/index.ts` 与 `frontend/src/layouts/AdminLayout.vue` 注册 `/admin/comments`（仅 Admin）
- [x] 新增并注册 `frontend/src/i18n/locales/{zh-CN,en-US}/{comments,adminComments}.ts`，同步更新 `admin`、`problemDetail`、`contestDetail`、`points`、`errors`

## 阶段 6：全量验证与发布归档
- [x] 后端验证：`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（52/52 通过）
- [x] 前端验证：`node scripts/check-i18n-keys.mjs`（1231 静态键 / 1477 语言包键编译无误）、`vue-tsc --noEmit`、`vite build` 全部通过
- [x] 编写 `docs/releases/v3.7.0/RELEASE_NOTES.md`，归档 `CHANGELOG.md`，更新 `docs/releases/README.md` 与 `AGENTS.md`
