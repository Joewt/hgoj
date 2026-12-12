# HGOJ v3.18.0 技术设计（DESIGN）

> **版本**：`v3.18.0`（MINOR） ｜ **日期**：2026-12-10 ｜ **迁移**：`0018_community_and_ux.sql`
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 总体架构与模块落位

本版沿用既有分层架构：`hgoj-domain`（纯领域模型与校验，无 IO）→ `hgoj-db`（PostgreSQL 事务与查询）→ `hgoj-api`（HTTP/OpenAPI/RBAC/CSRF/审计）→ `frontend`（Vue 3 + Pinia + Element Plus 按需引入）。判题控制面（`hgoj-judge`）保持完全解耦，不涉及任何改动。

| 模块 | 后端新增/改动 | 数据库变更（`0018`） | 前端新增/改动 |
| --- | --- | --- | --- |
| **A. 独立题解与打赏** | `domain::solutions`、`db::solutions`、`api::routes::solutions`、`domain::points`（新枚举） | `solutions` / `solution_likes` / `solution_reports` / `solution_tips`、`problems.solutions_locked`、`point_reason` 追加 2 值 | `ProblemSolutionsPanel`、`SolutionEditorDialog`、`SolutionDetailDrawer`、`SolutionTipDialog`、`SolutionsSection`、`AdminSolutionsView` |
| **B. 站内通知中心** | `domain::notifications`、`db::notifications`、`api::routes::notifications`、清理任务 | `notifications` 表与索引 | `NotificationBell.vue`（顶栏浮层）、`NotificationsSection.vue`（`/profile/notifications`）、`stores/notifications.ts` |
| **C. 题目多组样例** | `domain::types::ProblemSample`、`db::problems`、`routes::{admin,fps}` | `problems.samples jsonb` + 存量单样例回填 | `ProblemStatementPanel`、`ProblemDetailView`、`AdminProblemsView`、`WorkbenchView` |
| **D. 活跃会话管理** | `domain::sessions`（UA 解析）、`db::sessions`、`routes::{auth,passkeys,device_auth}` | `sessions` 追加 `public_id/ip/user_agent/auth_method/client_type/device_label/last_seen_at` | `ActiveSessionsCard.vue`（嵌入 `SecuritySection.vue`） |
| **E. 自助换绑邮箱** | `mail::{EmailPurpose::ChangeEmail, templates}`、`routes::auth`、`db::users` | 无新表（复用 `users` + Redis OTP + `email_send_logs` + `audit_logs`） | `ChangeEmailDialog.vue`（嵌入 `SecuritySection.vue`） |
| **F. 前端拆包优化** | 无 | 无 | `vite.config.ts`、`main.ts`、`MarkdownView.vue`、`vitest.config.ts`、`package.json` |

---

## 2. 数据库设计（`backend/migrations/0018_community_and_ux.sql`）

> 全部语句保证幂等（`IF NOT EXISTS` / `ON CONFLICT DO NOTHING`）；不修改 `0001`–`0017` 任何已发布迁移。新加枚举值在同事务内不用于 DML，满足 PostgreSQL 18 事务迁移安全规则。

### 2.1 积分枚举扩展（题解打赏）

```sql
ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'solution_tip_sent';
ALTER TYPE point_reason ADD VALUE IF NOT EXISTS 'solution_tip_received';
```

### 2.2 独立题解、点赞、举报与打赏表

```sql
ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS solutions_locked boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS samples jsonb NOT NULL DEFAULT '[]'::jsonb;

-- 存量单组样例幂等回填
UPDATE problems
SET samples = jsonb_build_array(
  jsonb_build_object(
    'input', sample_input,
    'output', sample_output,
    'explanation', ''
  )
)
WHERE samples = '[]'::jsonb
  AND (sample_input <> '' OR sample_output <> '');

CREATE TABLE IF NOT EXISTS solutions (
  id                bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  problem_id        bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  author_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  language_id       smallint REFERENCES languages(id) ON DELETE SET NULL,
  title             text   NOT NULL CHECK (char_length(title) BETWEEN 4 AND 120),
  summary           text   NOT NULL DEFAULT '',
  content_md        text   NOT NULL,
  content_hash      text   NOT NULL,
  status            comment_status NOT NULL DEFAULT 'published',
  is_pinned         boolean NOT NULL DEFAULT false,
  is_featured       boolean NOT NULL DEFAULT false,
  like_count        int    NOT NULL DEFAULT 0 CHECK (like_count >= 0),
  report_count      int    NOT NULL DEFAULT 0 CHECK (report_count >= 0),
  tip_count         int    NOT NULL DEFAULT 0 CHECK (tip_count >= 0),
  tip_points_total  int    NOT NULL DEFAULT 0 CHECK (tip_points_total >= 0),
  client_ip         text   NOT NULL DEFAULT '',
  matched_rules     jsonb  NOT NULL DEFAULT '[]'::jsonb,
  moderated_by      bigint REFERENCES users(id) ON DELETE SET NULL,
  moderation_reason text   NOT NULL DEFAULT '',
  moderated_at      timestamptz,
  edited_at         timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS solutions_problem_rank_idx
  ON solutions (problem_id, is_pinned DESC, is_featured DESC, like_count DESC, created_at DESC)
  WHERE status = 'published';

CREATE INDEX IF NOT EXISTS solutions_problem_lang_idx
  ON solutions (problem_id, language_id, created_at DESC)
  WHERE status = 'published';

CREATE INDEX IF NOT EXISTS solutions_author_created_idx
  ON solutions (author_id, created_at DESC);

CREATE INDEX IF NOT EXISTS solutions_status_created_idx
  ON solutions (status, created_at DESC);

CREATE TABLE IF NOT EXISTS solution_likes (
  solution_id bigint NOT NULL REFERENCES solutions(id) ON DELETE CASCADE,
  user_id     bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at  timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (solution_id, user_id)
);

CREATE TABLE IF NOT EXISTS solution_reports (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  solution_id  bigint NOT NULL REFERENCES solutions(id) ON DELETE CASCADE,
  reporter_id  bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  reason       comment_report_reason NOT NULL,
  detail       text   NOT NULL DEFAULT '',
  status       comment_report_status NOT NULL DEFAULT 'open',
  handled_by   bigint REFERENCES users(id) ON DELETE SET NULL,
  handled_note text   NOT NULL DEFAULT '',
  handled_at   timestamptz,
  created_at   timestamptz NOT NULL DEFAULT now(),
  UNIQUE (solution_id, reporter_id)
);

CREATE INDEX IF NOT EXISTS solution_reports_status_idx
  ON solution_reports (status, created_at DESC);

CREATE TABLE IF NOT EXISTS solution_tips (
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  solution_id     bigint NOT NULL REFERENCES solutions(id) ON DELETE CASCADE,
  tipper_id       bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  recipient_id    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  amount          int    NOT NULL CHECK (amount > 0),
  message         text   NOT NULL DEFAULT '',
  idempotency_key text,
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tipper_id, idempotency_key),
  CHECK (tipper_id <> recipient_id)
);

CREATE INDEX IF NOT EXISTS solution_tips_solution_idx
  ON solution_tips (solution_id, created_at DESC);

CREATE INDEX IF NOT EXISTS solution_tips_tipper_created_idx
  ON solution_tips (tipper_id, created_at DESC);

CREATE INDEX IF NOT EXISTS solution_tips_tipper_solution_idx
  ON solution_tips (tipper_id, solution_id);

INSERT INTO settings (key, value) VALUES
  ('site.solution_config', '{}'::jsonb)
ON CONFLICT (key) DO NOTHING;
```

> **设计说明**：`solutions.status` 复用 `comment_status`、`solution_reports.reason/status` 复用 `comment_report_reason / comment_report_status`，确保审核语义、前端状态标签与治理体验 100% 统一。`solutions.tip_count` 统计打赏人次；展示“打赏人数”时使用 `COUNT(DISTINCT tipper_id)`。

### 2.3 站内通知表（`notifications`）

```sql
CREATE TABLE IF NOT EXISTS notifications (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id     bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind        text   NOT NULL,
  i18n_key    text   NOT NULL,
  payload     jsonb  NOT NULL DEFAULT '{}'::jsonb,
  actor_id    bigint REFERENCES users(id) ON DELETE SET NULL,
  actor_nickname   text NOT NULL DEFAULT '',
  actor_avatar_url text,
  link_path   text,
  dedupe_key  text,
  is_read     boolean NOT NULL DEFAULT false,
  read_at     timestamptz,
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS notifications_user_read_created_idx
  ON notifications (user_id, is_read, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS notifications_user_kind_created_idx
  ON notifications (user_id, kind, created_at DESC, id DESC);

CREATE UNIQUE INDEX IF NOT EXISTS notifications_user_dedupe_uidx
  ON notifications (user_id, dedupe_key)
  WHERE dedupe_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS notifications_created_idx
  ON notifications (created_at);
```

> **扩展性设计**：`kind` 使用 `text` 且不设 CHECK 约束（同 `audit_logs` 模式），未来新增通知类型无需迁移。`i18n_key` + `payload` 让中英文切换实时生效，且保留前端 fallback 文案以防未知 key。`actor_id` 仅用于关联；`actor_nickname` / `actor_avatar_url` 为写入时快照，用户改名或注销后通知仍可展示。

### 2.4 活跃会话扩展（`sessions` 表增量列）

```sql
ALTER TABLE sessions
  ADD COLUMN IF NOT EXISTS public_id    uuid,
  ADD COLUMN IF NOT EXISTS ip           text NOT NULL DEFAULT '',
  ADD COLUMN IF NOT EXISTS user_agent   text NOT NULL DEFAULT '',
  ADD COLUMN IF NOT EXISTS auth_method  text NOT NULL DEFAULT 'password',
  ADD COLUMN IF NOT EXISTS client_type  text NOT NULL DEFAULT 'web',
  ADD COLUMN IF NOT EXISTS device_label text NOT NULL DEFAULT '',
  ADD COLUMN IF NOT EXISTS last_seen_at timestamptz NOT NULL DEFAULT now();

-- 存量会话先回填再收紧约束，避免 volatile 默认值触发整表重写与长时间 AccessExclusiveLock
UPDATE sessions SET public_id = gen_random_uuid() WHERE public_id IS NULL;
ALTER TABLE sessions ALTER COLUMN public_id SET DEFAULT gen_random_uuid();
ALTER TABLE sessions ALTER COLUMN public_id SET NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS sessions_public_id_uidx
  ON sessions (public_id);

CREATE INDEX IF NOT EXISTS sessions_user_active_idx
  ON sessions (user_id, last_seen_at DESC)
  WHERE user_id IS NOT NULL;
```

> **实现注意**：新增 `SessionRow` 字段时，必须同步更新 `create_session` / `find_valid_session` / `rotate_session_for_user` 的 SELECT/RETURNING 列清单与 `auth_extract.rs` 中 `sample_session()` 测试构造，否则会在运行时触发 `ColumnNotFound`。

---

## 3. 领域模型与核心算法（`hgoj-domain`）

### 3.1 `domain::solutions`
- `SolutionConfig`（对应 `site.solution_config`）：
  ```rust
  pub struct SolutionConfig {
      pub enabled: bool,                           // true
      pub moderation_mode: CommentModerationMode,  // Auto
      pub require_ac_to_post: bool,                // true
      pub max_solutions_per_user_per_problem: i32, // 3 (1..=20)
      pub min_content_len: i32,                    // 20 (10..=500)
      pub max_content_len: i32,                    // 30_000 (1000..=100_000)
      pub max_lines: i32,                          // 0 = 不限
      pub max_links: i32,                          // 20 (0..=100)
      pub auto_hide_report_threshold: i32,         // 3 (1..=50)
      pub tip_enabled: bool,                       // true
      pub tip_min_amount: i32,                     // 1 (1..=100)
      pub tip_max_single: i32,                     // 100 (1..=5000)
      pub tip_max_per_solution_per_user: i32,      // 200 (1..=10000)
      pub tip_daily_cap_per_user: i32,             // 500 (1..=50000)
  }
  ```
- `SolutionSort`: `recommended`（默认：`is_pinned DESC, is_featured DESC, (like_count * 2 + tip_points_total) DESC, created_at DESC`）| `newest` | `most_liked` | `most_tipped`。
- 敏感词扫描：新增 `evaluate_solution_content`（或 `screen_sensitive_text`），复用 `evaluate_comment_content` 的敏感词匹配与脱敏部分，但长度/行数/外链按 `SolutionConfig` 校验；不得直接套用 `CommentConfig` 的 2000 字/40 行/2 链接限制。
- 标题校验：`validate_solution_title` 固定 `4..=120` 字符，与 DB `CHECK` 及前端表单保持一致。
- `SolutionEligibility` / `SolutionEligibilityReason`: `Ok | Disabled | ReadOnly | Muted | EmailUnverified | InsufficientPoints | AcRequired | ProblemLocked | ActiveContest | LimitReached`。

### 3.2 `domain::types::ProblemSample`
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProblemSample {
    pub input: String,
    pub output: String,
    #[serde(default)]
    pub explanation: String,
}
```
- 纯函数校验 `validate_problem_samples(samples: &[ProblemSample]) -> Result<(), AppError>`：
  - 数量 `<= 20`；
  - 单组 `input.len() <= 65_536`、`output.len() <= 65_536`、`explanation.chars().count() <= 2000`；
  - 不允许存在 `input`/`output`/`explanation` 全空的无效条目（自动过滤或拒绝）；
  - 单题所有样例的 `input + output + explanation` 合计建议限制在 `512 KB` 内，避免公开详情响应过大。
- 兼容归一函数 `normalize_problem_samples(samples: Option<Vec<ProblemSample>>, sample_input: &str, sample_output: &str) -> (Vec<ProblemSample>, String, String)`：
  - 若传入 `Some(list)`：使用 `list`，同时将 `list.first()` 同步回 `(sample_input, sample_output)`（若 `list` 为空则回写空串）。
  - 若传入 `None`（旧客户端）：当 `sample_input` 或 `sample_output` 非空时构造单元素 `samples`，否则为空数组。

### 3.3 `domain::sessions::SessionMeta` 与轻量设备识别
- 纯函数 `parse_device_label(user_agent: &str, client_type: &str) -> String`：
  - 无需引入外部 regex/UA crate；通过子串规则**从最具体到最通用**识别（HGOJ Desktop / Arc / Edge / Firefox / Chrome / Safari）与系统（macOS / Windows / Linux / iOS / Android），返回如 `"Chrome · macOS"`、`"HGOJ Desktop · Windows"`，未知时返回 `"Web Browser"` / `"Desktop Client"`。Arc 的 UA 含 Chrome，必须在 Chrome 之前匹配。
- 识别 `client_type`：设备授权交换（`device_auth::exchange_device_token`）固定标记为 `"desktop"`，普通登录/注册/通行密钥若 UA 包含 `HGOJDesktop` 则 `"desktop"` 否则 `"web"`。

### 3.4 `domain::notifications`
- 常量化通知分类 `NotificationKind`（字符串常量，便于扩展）：
  - `comment_reply`、`solution_tipped`、`solution_featured`、`content_moderated`、`points_changed`、`security_alert`。
- 校验函数 `sanitize_link_path(path: Option<&str>) -> Option<String>`：仅接受以 `/` 开头、不以 `//` 或 `/\` 开头、不含反斜杠/控制字符、长度 ≤ 256 的站内相对路径，防止开放重定向注入。

---

## 4. 关键事务与安全机制（`hgoj-db` & `hgoj-api`）

### 4.1 题解打赏原子事务（防死锁 + 防重 + 防刷）

```text
BEGIN TRANSACTION
1. 查询 solution (FOR UPDATE) 校验 status == 'published' 且 problem.is_visible == true 且不在进行中比赛（锁住题解行，避免后续更新 `tip_count` 时与并发打赏发生锁升级死锁）
2. 校验 tipper_id != solution.author_id
3. 按 min(tipper_id, author_id) -> max(tipper_id, author_id) 顺序执行：
   SELECT id, is_active, points_balance, lifetime_points FROM users WHERE id IN ($1, $2) ORDER BY id FOR UPDATE
4. 校验 author.is_active == true；校验 tipper.points_balance >= amount
5. 检查当日（UTC+8 业务日窗口，复用 business_day_window_utc）tipper 已打赏总额 + amount <= tip_daily_cap_per_user
6. 检查 tipper 对该 solution 累计打赏 + amount <= tip_max_per_solution_per_user
7. INSERT INTO solution_tips (..., idempotency_key)
   - 唯一约束为 `(tipper_id, idempotency_key)`；若命中冲突，按 `tipper_id + idempotency_key` 回查原记录并校验 `solution_id` / `amount` 一致后返回幂等结果，不重复扣款
8. 写入两条 point_ledger：
   - tipper: reason = 'solution_tip_sent',     delta_balance = -amount, delta_lifetime = 0
   - author: reason = 'solution_tip_received', delta_balance = +amount, delta_lifetime = 0
   （均使用 `solution_tip:{tip_id}:sent` / `:received` 作为账本幂等键，同时更新双方 `users.points_balance`）
9. UPDATE solutions SET tip_count = tip_count + 1, tip_points_total = tip_points_total + amount WHERE id = $1
   （`tip_count` 为打赏人次；展示“打赏人数”时另用 `COUNT(DISTINCT tipper_id)`）
COMMIT
10. 事务提交后 best-effort 写入 `solution_tipped` 站内通知给作者
```

### 4.2 题解防泄题统一谓词
- 复用 `comments` 侧的活跃比赛检测函数（抽为共享 DB 查询 `is_problem_in_active_contest(pool, problem_id)`）：
  ```sql
  SELECT EXISTS (
    SELECT 1
    FROM contest_problems cp
    JOIN contests c ON c.id = cp.contest_id
    WHERE cp.problem_id = $1
      AND c.start_at <= now()
      AND c.end_at >= now()
  )
  ```
- 公开读题解接口与写题解接口面对非 Admin 均须校验：
  1. `problem.is_visible == true`（否则 404）；
  2. `!is_problem_in_active_contest`（否则 403 `problem_in_active_contest`）。
- 隐藏题解（`pending_review`）仅作者本人与 Admin 可在列表/详情中查看；`deleted_*` / `hidden_by_reports` 仅 Admin 可在管理端查看（作者在 `/profile/solutions` 可见自己的删除状态与 `moderation_reason`）。

### 4.3 自助换绑邮箱完整流程
1. `POST /api/v1/auth/email-code` 扩展 `purpose: "change_email"`：
   - 必须已登录 + `verify_csrf` + 按站点配置校验人机验证（图形验证码 / Turnstile）。
   - `req.email` 必填：格式校验、规范化小写、不可与当前邮箱相同、查库确认未被他人占用（已占用复用 `409 email_already_registered`）。
   - Redis 三层限流（同用户冷却 60s / 同新邮箱日限 / 同 IP 限流）。
   - 渲染双语模板 `render_change_email_verification_email` 并经多通道邮件路由发送，记入 `email_send_logs`。
2. `POST /api/v1/auth/change-email`：
   - 请求体：`{ current_password, new_email, code }`；必须已登录 + `verify_csrf`。
   - 验证 `current_password`（复用 Argon2 `verify_password`；失败记 `auth_email_change` denied 审计，带登录同等级防爆破限流）。
   - 原子消费 Redis OTP（`purpose = "change_email"`，校验 `new_email` 一致）。
   - DB 事务：
     - 再次检查 `new_email` 未被占用（防并发竞态，唯一约束冲突同样映射 `409 email_already_registered`）。
     - `UPDATE users SET email = $1, email_verified = true, email_verified_at = now() WHERE id = $2`。
     - 若原用户 `!old_email_verified`：尝试使用幂等键 `email_verify:{user_id}` 发放首次验证积分（与 `verify_email` 共用逻辑，终身至多 1 次）。
     - 删除该用户除当前会话外的所有会话，并轮换当前会话（写新 `Set-Cookie` 与新 `csrf_token`）。
     - 响应体返回更新后的 `user`、`csrf_token` 与 `points_awarded`，供前端立即刷新登录态并提示首验积分。
   - 事务提交后：
     - 记录 `audit_logs`（`auth_email_change`，通过 handler 内 `AuthAuditSpec` / `record_auth_*` 写入，不经 Admin registry；`details` 含 `old_email_masked` / `new_email_masked`）。
     - 写入 `security_alert` 站内通知。
     - 若原邮箱原先已验证且外部邮件通道可用，异步向**旧邮箱**发送变更提醒邮件（`best-effort`，不暴露新邮箱全称，仅脱敏展示）。

### 4.4 活跃会话追踪与 `last_seen_at` 节流
- 所有认证会话创建点（`auth::login`、`auth::register`、`passkeys::finish_passkey_login`、`device_auth::exchange_device_token`、`auth::change_password`、`auth::change_email`）统一传入 `SessionMeta { ip, user_agent, auth_method, client_type, device_label }`。
- `load_session_context` 加载已登录有效会话时，检查 `Utc::now() - session.last_seen_at > Duration::minutes(5)`：满足时异步 `tokio::spawn` 执行轻量 `UPDATE sessions SET last_seen_at = now(), ip = COALESCE(NULLIF($2, ''), ip) WHERE id = $1`，既保证活跃时间准确，又完全不阻塞请求路径。
- `GET /api/v1/auth/sessions` 只返回当前用户未过期会话，以 `public_id` 标识，按 `is_current DESC, last_seen_at DESC` 排序。
- `DELETE /api/v1/auth/sessions/{public_id}` 必须按 `public_id + user_id` 删除并禁止删除当前会话；`revoke-others` 同样限定 `user_id`，避免 IDOR。

---

## 5. API 契约汇总（注册至 `openapi.rs`）

### 5.1 独立题解与打赏
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| `GET` | `/api/v1/problems/{id}/solutions` | 公开（防隐藏/防赛中） | 分页列表，支持 `language_id` / `featured_only` / `sort` / `page` / `page_size`；同时返回当前用户 `eligibility` |
| `POST` | `/api/v1/problems/{id}/solutions` | User + CSRF | 发表题解 |
| `GET` | `/api/v1/solutions/{id}` | 公开（防隐藏/防赛中） | 题解详情（含完整 Markdown、作者信息、是否已赞、最近打赏列表） |
| `PATCH` | `/api/v1/solutions/{id}` | 作者 / Admin + CSRF | 编辑题解（重新触发敏感词检测） |
| `DELETE` | `/api/v1/solutions/{id}` | 作者 / Admin + CSRF | 软删除题解 |
| `POST` | `/api/v1/solutions/{id}/like` | User + CSRF | 幂等点赞/取消点赞（禁止自赞） |
| `POST` | `/api/v1/solutions/{id}/report` | User + CSRF | 举报题解（达阈值自动折叠） |
| `POST` | `/api/v1/solutions/{id}/tip` | User + CSRF | 积分打赏（`{ amount, message?, client_request_id? }`；`client_request_id` 按 tipper 维度幂等） |
| `GET` | `/api/v1/solutions/{id}/tips` | 公开（防隐藏/防赛中） | 分页查询题解打赏记录 |
| `GET` | `/api/v1/solutions/config` | 公开 | 返回 `tip_enabled` / `tip_min_amount` / `tip_max_single` / `moderation_mode` 等公开配置 |
| `GET` | `/api/v1/solutions/me` | User | 我的题解列表（含待审/被删原因） |
| `GET` | `/api/v1/admin/solutions` | Admin | 管理端题解列表（状态/题目/作者/精华筛选） |
| `GET` | `/api/v1/admin/solutions/summary` | Admin | 管理端题解 KPI 概览 |
| `GET` | `/api/v1/admin/solutions/{id}` | Admin | 管理端题解详情（含举报明细与命中规则） |
| `POST` | `/api/v1/admin/solutions/{id}/moderate` | Admin + CSRF | 审核通过 / 拒绝删除 / 恢复 / 设精华 / 取消精华 / 置顶 / 取消置顶 |
| `PATCH` | `/api/v1/admin/problems/{id}/solutions-lock` | Admin + CSRF | 锁定 / 解锁单题题解区 |
| `GET` / `PATCH` | `/api/v1/admin/solutions/config` | Admin (+CSRF) | 读取 / 更新 `site.solution_config` |

### 5.2 站内通知中心
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| `GET` | `/api/v1/notifications/unread-count` | User | 返回 `{ unread_count: i64 }` |
| `GET` | `/api/v1/notifications` | User | 分页通知列表（支持 `unread_only`、`kind`、`page`、`page_size`） |
| `POST` | `/api/v1/notifications/{id}/read` | User + CSRF | 标记单条通知已读 |
| `POST` | `/api/v1/notifications/read-all` | User + CSRF | 标记全部（或指定 `kind`）通知已读 |
| `DELETE` | `/api/v1/notifications/{id}` | User + CSRF | 删除单条通知 |

> **积分变动通知**：`grant_contest_points` 需返回逐用户发放明细（或提供可查询的发放结果），以便事务提交后生成 `points_changed` 通知；同一用户参与奖与奖牌合并为一条。

### 5.3 题目多组样例（向后兼容扩展）
- `ProblemRow`、`CreateProblemRequest`、`UpdateProblemRequest` 新增字段：`samples: Vec<ProblemSample>`（请求中 `Option<Vec<ProblemSample>>`），保留 `sample_input` / `sample_output` 自动双写同步。
- `ProblemRow` 同时派生 `ToSchema` 与 `FromRow`，`samples` 使用 `#[sqlx(json)] pub samples: Vec<ProblemSample>`（或 `#[schema(value_type = Vec<ProblemSample>)]`），不要直接暴露 `sqlx::types::Json<T>`，避免 `ToSchema` 未实现导致编译失败。
- 新增字段后需同步更新 `get_problem_by_id_for_viewer` / `create_problem` / `update_problem` 的 SELECT/RETURNING 列清单，以及所有 `ProblemRow` 字面量测试构造，否则会在运行时触发 `ColumnNotFound`。
- 其他含 jsonb 的公开 DTO（如 `solutions.matched_rules`、`notifications.payload`）同样使用 `serde_json::Value` 或 `#[schema(value_type = ...)]`，不要直接放 `sqlx::types::Json<T>`。

### 5.4 活跃会话与自助换绑邮箱
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| `GET` | `/api/v1/auth/sessions` | User | 列出本人全部活跃会话（含 `public_id`（DTO 序列化为 `String`，避免额外引入 `utoipa` `uuid` feature）、`is_current`、`device_label`、`client_type`、`auth_method`、`ip`、`created_at`、`last_seen_at`、`expires_at`） |
| `DELETE` | `/api/v1/auth/sessions/{public_id}` | User + CSRF | 撤销指定非当前会话 |
| `POST` | `/api/v1/auth/sessions/revoke-others` | User + CSRF | 一键下线其他全部会话 |
| `POST` | `/api/v1/auth/change-email` | User + CSRF | 自助换绑邮箱（`{ current_password, new_email, code }`），成功返回 `{ user, csrf_token, points_awarded }` |

### 5.5 审计动作注册
- **管理端**（`backend/crates/api/src/audit/registry.rs` 的 `ADMIN_ACTIONS`）：新增 `solution_moderate`、`solution_config_update`、`problem_solutions_lock_update`。
- **账号安全**（handler 内 `AuthAuditSpec` / `record_auth_*`，不经 Admin registry）：新增 `auth_email_change`、`auth_session_revoke`、`auth_session_revoke_others`。

---

## 6. 前端架构与拆包方案（`frontend/`）

### 6.1 新增页面与组件落位
- **题解模块**：
  - `src/components/solutions/ProblemSolutionsPanel.vue`：嵌入 `ProblemStatementPanel.vue`（与题目描述、讨论并列 3 个 Tab，比赛态隐藏）。
  - `src/components/solutions/SolutionDetailDrawer.vue` 与 `SolutionEditorDialog.vue`（支持 Markdown 预览 + 语言选择 + 摘要）。
  - `src/components/solutions/SolutionTipDialog.vue`（快捷档位 `5 / 10 / 20 / 50` 按公开配置过滤 + 自定义金额 + 留言 + 余额展示）。
  - `src/views/profile/sections/SolutionsSection.vue`（`/profile/solutions`，加入 `profile/menu.ts`）。
  - `src/views/admin/AdminSolutionsView.vue`（`/admin/solutions`，加入 `AdminLayout.vue`「用户社区」分组）。
- **通知中心**：
  - `src/stores/notifications.ts`：管理 `unreadCount`、60s 轮询（仅登录态 + 页面可见时触发）、`visibilitychange` / `focus` 刷新、已读状态同步。
  - `src/components/notifications/NotificationBell.vue`：嵌入 `PublicLayout.vue` 顶栏右侧（头像前），弹出最近 8 条通知浮层。
  - `src/views/profile/sections/NotificationsSection.vue`（`/profile/notifications`，加入 `profile/menu.ts`）。
- **多组样例**：
  - `ProblemStatementPanel.vue`：循环渲染 `problem.samples`（兜底单组旧字段），每组支持「复制输入」「复制输出」「填入自测」。
  - `AdminProblemsView.vue`：动态样例编辑器（新增、删除、上移/下移、说明输入）。
  - `WorkbenchView.vue`：直接映射 `problem.samples` 数组，兼容既有批量测试逻辑。
- **安全设置增强（`SecuritySection.vue`）**：
  - 邮箱区块接入 `ChangeEmailDialog.vue`（当前密码 + 新邮箱 + 人机验证 + 验证码倒计时）。
  - 新增 `ActiveSessionsCard.vue`（活跃会话列表、单条踢出、下线其他全部设备）。
- **国际化命名空间**：
  - 新增 `src/i18n/locales/{zh-CN,en-US}/solutions.ts`、`notifications.ts`，并扩展 `profile.ts`、`problemDetail.ts`、`admin.ts`、`points.ts`、`errors.ts`（含新错误码如 `problem_in_active_contest`、`cannot_tip_self`、`tip_limit_exceeded` 等，复用已有 `insufficient_points` / `email_already_registered`，全部使用 snake_case）。

### 6.2 Element Plus 按需引入与 Vite 8 / rolldown 拆包设计
1. **依赖引入**（先查 npm 最新稳定版本，遵循依赖新鲜度红线）：
   - devDependencies 引入 `unplugin-vue-components` 与 `unplugin-auto-import`（支持 Vite 8）。
2. **`vite.config.ts` 配置要点**：
   - 使用 `Components({ resolvers: [ElementPlusResolver({ importStyle: 'css' })], dts: false })` 与 `AutoImport({ resolvers: [ElementPlusResolver({ importStyle: 'css' })], dts: false })`（或显式为 `ElMessage` / `ElMessageBox` 引入对应 CSS，避免手写遗漏并兼容 `vue-tsc`）。
   - **样式守卫**：
     - 保留 `element-plus/theme-chalk/dark/css-vars.css` 在 `main.ts`（确保亮/暗三态切换与 `tokens.css` 桥接 100% 生效）。
     - 在 `main.ts` 保留基础 CSS 变量 `element-plus/theme-chalk/base.css`（确保 `el-fade` 过渡与通用 `:root` 变量在首屏可用），其余组件样式按需自动加载。
     - `v-loading` 指令在按需模式下显式注册 `app.use(ElLoading)` 或由 resolver 自动注入，确保全站 `v-loading` 行为不回归。
   - **KaTeX 样式下沉**：从 `main.ts` 移除 `import 'katex/dist/katex.min.css'`，移入 `src/components/MarkdownView.vue`。
   - **Rolldown `codeSplitting` 拆分**（Vite 8.4 + Rolldown 1.3 已废弃 `rollupOptions` 与 `advancedChunks`；使用 `build.rolldownOptions.output.codeSplitting.groups`）：
     - `vue-core`：`vue` / `vue-router` / `pinia` / `vue-i18n` / `@tanstack/vue-query`
     - `element-plus`：`element-plus` / `@element-plus/icons-vue`
     - `codemirror`：`codemirror` / `@codemirror/*` / `@lezer/*`
     - `markdown`：`markdown-it` / `katex` / `dompurify`
3. **测试与 Cloudflare Workers 构建兼容**：
   - 验证 `vitest` 单测在移除全局 `app.use(ElementPlus)` 后正常解析组件（必要时在 Vitest 配置中复用 `Components` 插件或保持测试中 `global.stubs` 一致）。
   - 验证 `CF_BUILD=1 pnpm cf:build` 与 `pnpm build` 产物均达标（主入口 JS `≤ 350 kB`，gzip `≤ 120 kB`）。

---

## 7. 环境变量与运维配置

| 变量名 | 默认值 | 说明 |
| --- | --- | --- |
| `NOTIFICATION_RETENTION_DAYS` | `90` | 站内通知自动保留天数；`0` 关闭自动清理；合法范围 `0..=3650` |

- 每日清理后台任务（`backend/crates/api/src/main.rs`）与 `audit_logs` 保留任务并列执行，按配置清理过期通知。
- `deploy/.env.prod.example` 同步补充 `NOTIFICATION_RETENTION_DAYS` 示例说明。
- 同步更新 `deploy/docker-compose.yml`、`deploy/docker-compose.prod.yml`、`deploy/docker-compose.demo.yml`、`deploy/docker-compose.demo-prod.yml`，显式透传 `NOTIFICATION_RETENTION_DAYS`（默认 90），否则 `.env` 中的配置不会进入 API 容器。

---

## 8. 风险点与应对

| 风险 | 应对策略 |
| --- | --- |
| 打赏并发扣款导致死锁或余额透支 | 题解行 `FOR UPDATE` 串行化 + 按 `min(id) -> max(id)` 固定顺序锁用户行 + `CHECK (points_balance >= 0)` 兜底 + `(tipper_id, idempotency_key)` 唯一约束防重（回查同样带 `tipper_id`） |
| 赛中借公开题题解泄题 | 复查并共享 `is_problem_in_active_contest` 拦截规则，读/写/打赏/详情全部校验 |
| Element Plus 按需引入遗漏指令或命令式组件样式（如 `ElMessage`/`ElMessageBox`/`v-loading`） | 显式验证全站命令式调用与 `v-loading`，并在 `main.ts` 保留 `base.css` + `dark/css-vars.css` + `ElLoading` + `ElMessage`/`ElMessageBox` 样式 |
| 换绑邮箱绕过防刷或重复领取首验积分 | 强制当前密码 + 新邮箱 OTP + Redis 三层限流 + 复用 `email_verify:{user_id}` 终身幂等键 |
| 存量单样例题目或旧版脚本不兼容 | `0018` 自动回填 `samples`；读写双同步 `sample_input`/`sample_output` 与 `samples[0]` |
