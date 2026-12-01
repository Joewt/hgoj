# HGOJ v3.7.0 发布说明（Release Notes）

> **发布日期**：2026-12-01
> **版本类型**：MINOR（向下兼容的社区评论区与内容安全治理体系）
> **配套文档**：[`PRD.md`](PRD.md) · [`DESIGN.md`](DESIGN.md) · [`TASKS.md`](TASKS.md)

---

## 核心亮点

### 1. 多态两层楼中楼评论区（公开题 + 比赛赛后讨论）
- **双入口挂载**：
  - **公开题目详情页（`/problems/:id`）**：左侧面板新增 `题面 / 讨论` Tab 切换（赛内做题路径 `/contests/:cid/problems/:label` 不展示公开讨论入口，防泄题）。
  - **比赛详情页（`/contests/:id`）**：新增 `赛后讨论` Tab，赛前/赛中/封榜未解榜期间默认锁定，赛后解榜自动开放复盘。
  - 底层采用多态 `target_type + target_id` 模型，便于后续零迁移扩展公告评论、独立题解或讨论帖。
- **友好互动体验**：支持两层扁平楼中楼（`回复 @xxx`，默认展开 3 条并支持一键展开全部）、热门/最新/最早排序、Markdown + KaTeX 实时预览、**剧透/含代码折叠**、**已 AC 本题绿标**、成长等级徽章（`Lv.X`）、作者 15 分钟编辑窗口与软删除、管理角色置顶与锁评。

### 2. 六层反水军、反恶意与非法内容纵深防御
1. **准入门槛 + 零刷分利益**：直接复用 `v3.6.0` `comment_min_lifetime_points`（默认 `10` 成长值，教师/管理员豁免）；发评、回复与点赞**均不送积分**，杜绝互赞刷水军；新增用户限时/永久禁言机制。
2. **Redis 多维频控 + 指纹去重**：单用户冷却 `15s`、10 分钟上限 `5` 条、`UTC+8` 日限 `30` 条、每日举报上限 `10` 次、**同 IP 10 分钟上限 `15` 条**；规范化文本 SHA-256 指纹去重（同人 10 分钟重发或同目标 5 分钟出现 `>= 3` 条同文案刷屏自动拦截）；限制长度（`2–2000` 字）、最大 `40` 行与最多 `2` 个外部链接。
3. **抗绕过敏感词引擎 + 启发式引流检测（无 ReDoS）**：剔除零宽/控制字符、全角转半角；中文词剥离穿插符号匹配拆字绕过（如 `代*写`），纯 ASCII 词按单词边界匹配防代码标识符（如 `std::substr`）误杀；支持 **`block`（直接拦截，不泄露命中词）/ `review`（进入 `pending_review` 仅作者与管理员可见）/ `mask`（精准原位打码 `***`）** 三级策略；可选开启外链与疑似联系方式（手机号/微信/QQ 群，自动跳过代码块内测试样例数字）进人工预审。
4. **一键应急熔断**：支持热切换 `auto`（常态自动风控）、`pre_moderate`（护网/重保期全量先审后发）与 `readonly`（突发舆情全站只读冻结）。
5. **安全渲染与 OJ 防泄题**：评论专用 `MarkdownView`（`commentMode`）禁用 `<img>` 等外部媒体标签并为外链强制加注 `rel="noopener noreferrer nofollow" target="_blank"`；隐藏题对非 Admin 严格 `404`；公开题若挂载于进行中的比赛自动临时锁评。
6. **社区举报自动折叠**：累计 `>= 3` 名不同且达成长值门槛的用户举报同一评论时，自动转为 `hidden_by_reports` 折叠隐藏等待复核。

### 3. 管理员审核治理中心（`/admin/comments`，仅 Admin）
- **审核与举报队列**：集中处置 `pending_review`、有未处理举报与自动折叠评论，一键通过/恢复、驳回举报，或删除违规评论并**联动限时/永久禁言与扣除积分/成长值（复用 `v3.6.0` `admin_penalty`）**。
- **全站评论检索与水军清理**：按状态、目标、关键词、客户端 IP 检索全站评论，支持按 IP 或按用户一键批量清理近期水军刷屏评论。
- **敏感词库与禁言管理**：支持每行批量导入敏感词、在线调整拦截/预审/打码动作与启停，以及手动禁言/提前解封用户。
- **风控策略热配置**：在线调整全部频控、格式限制、自动折叠阈值、外链预审、赛中自动锁评与全局审核模式。

---

## 升级与数据库迁移指引

1. 本版本新增幂等数据库迁移 [`backend/migrations/0010_comments_moderation.sql`](../../../backend/migrations/0010_comments_moderation.sql)，`hgoj-api` 启动时将自动在 PostgreSQL 咨询锁保护下执行：
   - 创建 `comment_target_type`、`comment_status`、`comment_report_reason`、`comment_report_status`、`sensitive_word_action` 枚举；
   - `users` 新增 `comment_muted_until`、`comment_mute_reason`；`problems` 与 `contests` 新增 `comments_locked`；
   - 创建 `comments`、`comment_likes`、`comment_reports`、`sensitive_words` 表及复合索引；
   - 在 `settings` 表幂等写入默认 `site.comment_config`。
2. 升级完成后，管理员可在 `/admin/comments` 的「敏感词与禁言」Tab 按行批量粘贴导入本地敏感词库。
3. **Breaking Changes**：无。所有既有 API 与数据完全向下兼容。

---

## 验证记录
- **后端**：`cargo clippy --workspace --all-targets -- -D warnings` 零告警；`cargo test --workspace` 全量 **52** 项单元测试通过（含抗绕过拆字/全角/零宽字符、ASCII 单词边界防代码误杀、启发式引流避开代码块与全量预审测试）。
- **契约与前端**：OpenAPI `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已同步至 `3.7.0`；`node frontend/scripts/check-i18n-keys.mjs`（1231 个静态键、1477 个双语键编译无误）、`vue-tsc --noEmit`、`vite build` 全部通过。
