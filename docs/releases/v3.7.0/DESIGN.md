# HGOJ v3.7.0 技术设计文档（DESIGN）：社区评论区与内容安全治理体系

> **版本**：`v3.7.0`
> **配套文档**：[`PRD.md`](PRD.md) · [`TASKS.md`](TASKS.md)

---

## 1. 数据库 Schema 与迁移（`0010_comments_moderation.sql`）

严格遵守 `AGENTS.md` 数据库迁移红线：不修改 `0001`–`0009`，新增幂等脚本 `backend/migrations/0010_comments_moderation.sql`。

### 1.1 枚举类型
```sql
CREATE TYPE comment_target_type AS ENUM ('problem', 'contest');

CREATE TYPE comment_status AS ENUM (
  'published',
  'pending_review',
  'hidden_by_reports',
  'deleted_by_author',
  'deleted_by_admin'
);

CREATE TYPE comment_report_reason AS ENUM (
  'spam',
  'abuse',
  'illegal',
  'spoiler',
  'off_topic',
  'other'
);

CREATE TYPE comment_report_status AS ENUM ('open', 'resolved', 'dismissed');

CREATE TYPE sensitive_word_action AS ENUM ('block', 'review', 'mask');
```

### 1.2 既有表轻量扩展
- `users` 新增用户禁言字段：
  - `comment_muted_until timestamptz`（`NULL` 表示未禁言；大于 `now()` 表示禁言中；设为 `'9999-12-31T23:59:59Z'` 表示永久禁言）
  - `comment_mute_reason text NOT NULL DEFAULT ''`
- `problems` 新增 `comments_locked boolean NOT NULL DEFAULT false`
- `contests` 新增 `comments_locked boolean NOT NULL DEFAULT false`

### 1.3 新增表结构

#### (1) `comments` — 多态两层楼中楼评论主表
```sql
CREATE TABLE IF NOT EXISTS comments (
  id                bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  target_type       comment_target_type NOT NULL,
  target_id         bigint NOT NULL,
  root_id           bigint REFERENCES comments(id) ON DELETE CASCADE,
  parent_id         bigint REFERENCES comments(id) ON DELETE SET NULL,
  reply_to_user_id  bigint REFERENCES users(id) ON DELETE SET NULL,
  author_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  content_md        text   NOT NULL,
  content_hash      text   NOT NULL,
  contains_spoiler  boolean NOT NULL DEFAULT false,
  is_pinned         boolean NOT NULL DEFAULT false,
  status            comment_status NOT NULL DEFAULT 'published',
  like_count        int    NOT NULL DEFAULT 0 CHECK (like_count >= 0),
  reply_count       int    NOT NULL DEFAULT 0 CHECK (reply_count >= 0),
  report_count      int    NOT NULL DEFAULT 0 CHECK (report_count >= 0),
  client_ip         text   NOT NULL DEFAULT '',
  matched_rules     jsonb  NOT NULL DEFAULT '[]'::jsonb,
  moderated_by      bigint REFERENCES users(id) ON DELETE SET NULL,
  moderation_reason text   NOT NULL DEFAULT '',
  moderated_at      timestamptz,
  edited_at         timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now()
);
```
**核心索引**：
- `comments_target_root_idx ON comments (target_type, target_id, is_pinned DESC, created_at DESC) WHERE root_id IS NULL`（顶层评论列表）
- `comments_root_created_idx ON comments (root_id, created_at ASC) WHERE root_id IS NOT NULL`（楼中楼子回复）
- `comments_status_created_idx ON comments (status, created_at DESC)`（审核队列）
- `comments_author_created_idx ON comments (author_id, created_at DESC)`（用户历史与反刷查询）
- `comments_hash_created_idx ON comments (content_hash, created_at DESC)`（重复指纹去重）
- `comments_ip_created_idx ON comments (client_ip, created_at DESC)`（按 IP 追溯/批量清理水军）

#### (2) `comment_likes` — 幂等点赞表
```sql
CREATE TABLE IF NOT EXISTS comment_likes (
  comment_id bigint NOT NULL REFERENCES comments(id) ON DELETE CASCADE,
  user_id    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (comment_id, user_id)
);
```

#### (3) `comment_reports` — 举报审计表
```sql
CREATE TABLE IF NOT EXISTS comment_reports (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  comment_id  bigint NOT NULL REFERENCES comments(id) ON DELETE CASCADE,
  reporter_id bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  reason      comment_report_reason NOT NULL,
  detail      text   NOT NULL DEFAULT '',
  status      comment_report_status NOT NULL DEFAULT 'open',
  handled_by  bigint REFERENCES users(id) ON DELETE SET NULL,
  handled_note text  NOT NULL DEFAULT '',
  handled_at  timestamptz,
  created_at  timestamptz NOT NULL DEFAULT now(),
  UNIQUE (comment_id, reporter_id)
);
```
索引：`comment_reports_status_created_idx ON comment_reports (status, created_at DESC)`、`comment_reports_comment_idx ON comment_reports (comment_id)`。

#### (4) `sensitive_words` — 后台热管理敏感词库
```sql
CREATE TABLE IF NOT EXISTS sensitive_words (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  word        text NOT NULL,
  normalized  text NOT NULL,
  action      sensitive_word_action NOT NULL DEFAULT 'block',
  category    text NOT NULL DEFAULT 'general',
  is_enabled  boolean NOT NULL DEFAULT true,
  created_by  bigint REFERENCES users(id) ON DELETE SET NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  UNIQUE (normalized)
);
```

#### (5) `settings` 默认风控配置种子
幂等写入 `('site.comment_config', '{}'::jsonb)`，应用层通过 `CommentConfig::from_json_with_defaults` 解析补齐默认值。

---

## 2. 领域层纯规则引擎（`backend/crates/domain/src/comments.rs`）

无 IO、可独立单元测试的核心内容安全引擎：

### 2.1 配置结构 `CommentConfig`
| 字段 | 默认值 | 说明 |
| --- | :---: | --- |
| `enabled` | `true` | 全站评论区总开关 |
| `moderation_mode` | `"auto"` | `auto` / `pre_moderate` / `readonly` |
| `min_length` / `max_length` | `2` / `2000` | 单条评论字符数范围 |
| `max_lines` | `40` | 最大换行数（防长空行霸屏） |
| `max_links` | `2` | 单条最大 URL 数量（超限拦截） |
| `cooldown_seconds` | `15` | 单用户两次发评最短间隔 |
| `rate_limit_10m_user` | `5` | 单用户 10 分钟最多发评数 |
| `rate_limit_daily_user` | `30` | 单用户 `UTC+8` 自然日上限 |
| `rate_limit_10m_ip` | `15` | 同 IP 10 分钟最多发评数 |
| `daily_report_limit` | `10` | 单用户每日举报上限 |
| `edit_window_minutes` | `15` | 作者发布后可编辑窗口（分钟） |
| `review_external_links` | `true` | 包含外部链接或疑似联系方式（QQ/微信/手机号）时自动进入 `pending_review` |
| `auto_hide_report_threshold` | `3` | 累计不同用户举报数达到该值自动折叠为 `hidden_by_reports`（`0` 关闭） |
| `lock_during_active_contest` | `true` | 公开题若挂载于进行中的比赛，自动临时锁定该题评论 |

### 2.2 抗绕过规范化与内容审查算法（无 ReDoS）
1. **`normalize_for_match(input)`**：
   - 剔除零宽字符（`U+200B..U+200F`, `U+FEFF`, `U+2060`, `U+00AD`）及控制字符；
   - 全角 ASCII / 标点转半角（`FF01..FF5E` → `21..7E`，全角空格 `3000` → 空格）；
   - Unicode 小写化；
   - 生成两个视图：
     - `compact_text`：压缩连续空白，用于常规匹配与计算去重指纹 `content_hash = sha256(compact_text)`；
     - `stripped_text`：移除穿插干扰符（空格、常见标点 `*._-~|/\\` 等），用于检测 `违*禁*词` / `微.信.号` 等拆字绕过。
2. **敏感词匹配（`evaluate_content`）**：
   - 对启用的 `sensitive_words` 执行大小写无关 + `stripped_text` 匹配（纯线性字符串扫描，零正则回溯风险）：
     - 任一 `block` 命中 → 直接返回 `ModerationDecision::Block { matched }`；
     - 否则若存在 `review` 命中，或命中启发式引流检测（外部 `http(s)://` URL、连续 11 位大陆手机号模式、关键词 `vx/wechat/微信/qq群/加群/代写/包过` 等且 `review_external_links = true`）→ 标记 `needs_review = true`；
     - 对所有命中的 `mask` 词执行原文本段替换（保留原长度位置替换成 `***`）。
   - 若全局 `moderation_mode == PreModerate` 且发帖人非教师/管理员，强制 `needs_review = true`。
   - 最终产出：`ModerationOutcome { action: Publish | PendingReview | Block, sanitized_md, content_hash, matched_rules }`。
3. **单元测试覆盖**：
   - 全角/零宽字符/穿插星号绕过测试；
   - `block > review > mask` 优先级测试；
   - 链接超限、换行超限、长度边界测试；
   - 手机号/微信/URL 启发式引流触发预审测试；
   - 配置参数校验测试。

---

## 3. 后端 REST API 契约（`backend/crates/api/src/routes/comments.rs`）

所有接口均补充 `#[utoipa::path]` 并在 `openapi.rs` 注册，所有状态变更接口强制 `verify_csrf`。

### 3.1 公开与用户接口
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| `GET` | `/api/v1/comments` | 可选登录 | 查询指定目标评论：`target_type`, `target_id`, `sort`（`hot`/`newest`/`oldest`）, `page`, `page_size`。返回顶层评论（内嵌前 3 条子回复 + `reply_count`）、`target_locked`、`lock_reason`、`can_comment`、`can_manage`、`mute_until`、`moderation_mode`。已发布评论对所有人可见，`pending_review` 仅对作者本人与 Admin 可见。 |
| `GET` | `/api/v1/comments/{id}/replies` | 可选登录 | 分页获取指定顶层评论下的全部二级回复（`page`, `page_size`）。 |
| `POST` | `/api/v1/comments` | 登录 + 门槛 + CSRF | 发表顶层评论或二级回复（`target_type`, `target_id`, `parent_id?`, `content_md`, `contains_spoiler?`）。严格校验可见性/锁评/赛中防泄题/禁言/成长值/Redis 频控/指纹去重/敏感词引擎。 |
| `PATCH` | `/api/v1/comments/{id}` | 作者(窗口内)/Admin + CSRF | 编辑评论内容或 `contains_spoiler`，重走敏感词与格式校验，写入 `edited_at`。 |
| `DELETE` | `/api/v1/comments/{id}` | 作者/管理教师(自建赛)/Admin + CSRF | 软删除评论（作者标记 `deleted_by_author`，管理角色标记 `deleted_by_admin`）。 |
| `POST` | `/api/v1/comments/{id}/like` | 登录(未禁言) + CSRF | 切换点赞状态（幂等），返回 `{ liked, like_count }`。 |
| `POST` | `/api/v1/comments/{id}/report` | 登录(达标+未禁言) + CSRF | 举报评论（`reason`, `detail`），写入 `comment_reports` 并原子递增 `report_count`，达阈值自动置为 `hidden_by_reports`。 |
| `POST` | `/api/v1/comments/{id}/pin` | Admin / 自建赛 Teacher + CSRF | 置顶或取消置顶顶层评论（`is_pinned`）。 |
| `PATCH` | `/api/v1/comments/target-lock` | Admin / 自建赛 Teacher + CSRF | 锁定或解锁指定题目/比赛评论区（`target_type`, `target_id`, `locked`）。 |

### 3.2 管理员治理中心接口（全部 `require_admin` + `verify_csrf`）
| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` / `PATCH` | `/api/v1/admin/comments/config` | 读写 `site.comment_config` 风控策略与全局模式 |
| `GET` | `/api/v1/admin/comments` | 全站评论检索（支持 `status`、`has_open_reports`、`target_type`、`target_id`、`author_id`、`client_ip`、`q`、分页），返回含 `client_ip`、`matched_rules`、未处理举报列表 |
| `POST` | `/api/v1/admin/comments/{id}/moderate` | 审核处分动作：`approve`（通过/恢复并驳回举报）、`delete`（删评并标记举报成立，可选附带 `mute_hours` 或永久禁言 + `penalty_points` 联动 `v3.6.0` 扣分）、`dismiss_reports`（保留评论仅驳回举报） |
| `POST` | `/api/v1/admin/comments/batch-delete` | 批量清理水军评论（按 `comment_ids` 或按 `author_id` / `client_ip` 清理最近 N 小时内的评论） |
| `GET` / `POST` | `/api/v1/admin/comments/sensitive-words` | 敏感词列表与新增/批量导入（每行一条） |
| `PATCH` / `DELETE` | `/api/v1/admin/comments/sensitive-words/{id}` | 修改敏感词动作/启用状态或删除 |
| `GET` / `POST` | `/api/v1/admin/comments/mutes` | 查看当前被禁言用户列表、对指定用户设置限时/永久禁言或解除禁言（`POST /api/v1/admin/comments/mutes/{user_id}/unmute`） |

### 3.3 赛中防泄题校验细节
- 访问 `target_type = problem` 时：
  1. 校验题目存在；若 `!problem.is_visible && !is_admin`，返回 `404`。
  2. 若 `cfg.lock_during_active_contest` 为真，查询是否存在进行中比赛挂载该题：
     ```sql
     SELECT EXISTS (
       SELECT 1 FROM contest_problems cp
       JOIN contests c ON c.id = cp.contest_id
       WHERE cp.problem_id = $1 AND c.start_at <= now() AND c.end_at >= now()
     )
     ```
     若存在，则该题评论区对外呈现 `target_locked = true, lock_reason = "active_contest"`，非 Admin 禁止发评（且默认隐藏列表或仅管理员可见，彻底杜绝赛中借评论区传答案）。
- 访问 `target_type = contest` 时：
  1. 校验比赛访问权限（密码赛需已通过校验，隐藏赛仅创建教师/Admin 可见）。
  2. 若比赛未结束（`now() <= end_at`）或开启了 `freeze_after_end` 且 `unfrozen_at IS NULL`，则 `target_locked = true, lock_reason = "contest_not_ended"`，非管理员/创建教师禁止发评。

---

## 4. 前端交互与组件架构

### 4.1 通用评论组件（`frontend/src/components/comments/`）
- `CommentSection.vue`（核心可复用组件，接收 `targetType: 'problem' | 'contest'` 与 `targetId: number`）：
  - 顶部状态栏：评论总数、排序切换（热门/最新/最早）、管理角色可见的「锁定/解锁评论区」按钮；
  - 锁定/只读/未登录/成长值不足/禁言状态下的清晰横幅提示（含去登录或查看个人成长值引导）；
  - Markdown 编辑器（支持「编辑 / 预览」切换、字数统计、`包含思路/代码（剧透折叠）` 复选框、提交后若进入 `pending_review` 立即弹出审核中提示并展示在列表中供作者可见）；
  - 顶层评论卡片 + 内嵌二级回复列表 + 「展开更多回复」分页按钮 + 行内回复框；
  - 操作区：点赞、回复、编辑（窗口内）、删除、举报弹窗、管理角色置顶按钮。
- `MarkdownView.vue` 增加可选 prop `commentMode?: boolean`：启用时通过 `DOMPurify` 禁用 `img` 标签，并对 `a` 标签追加 `target="_blank" rel="noopener noreferrer nofollow"`。

### 4.2 页面集成
- `ProblemDetailView.vue`：左侧面板新增轻量 Tab 栏 `题面` / `讨论`（仅非比赛做题路径 `!contestId` 显示），懒加载 `CommentSection`，不拖慢首屏题面渲染。
- `ContestDetailView.vue`：新增 `讨论` Tab，赛后自动开放复盘讨论。
- `AdminCommentsView.vue`（`/admin/comments`，仅 Admin）：4 个 Tab（`审核与举报队列`、`全站评论检索`、`敏感词与禁言`、`风控策略配置`），并在 `AdminLayout.vue` 侧边栏与 `router/index.ts` 注册入口。

### 4.3 双语国际化与主题
- 新增 `frontend/src/i18n/locales/{zh-CN,en-US}/comments.ts` 与 `adminComments.ts`，注册到 `index.ts`；
- 同步更新 `admin.ts`（`menu.comments`）、`problemDetail.ts`、`contestDetail.ts`、`errors.ts`（新增错误码：`comments_disabled`、`comments_readonly`、`comments_locked`、`comment_points_required`、`comment_muted`、`comment_rate_limited`、`comment_duplicate`、`comment_blocked_by_policy`、`comment_edit_expired`、`already_reported`、`report_rate_limited`）；
- 所有样式变量复用 `frontend/src/styles/theme.css`（新增极少量剧透遮罩与置顶角标变量，兼容亮/暗双主题）。
