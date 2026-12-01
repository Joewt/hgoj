# HGOJ v3.6.0 技术设计文档（DESIGN）— 全站双轨积分账本、成长等级与防刷风控底座

> **版本**：`v3.6.0`
> **对应需求**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)

---

## 1. 架构总览

本版本采用**「不可变幂等账本（Append-Only Ledger）+ 行锁串行化余额更新 + 领域层纯规则评估」**架构，确保高并发判题与多副本 API 下积分数据强一致，同时与判题主链路故障隔离。

```mermaid
flowchart TD
    Judge["judge_hub.rs\nSubmissionFinished (AC)"] -->|1. 主事务落盘| FinishSub["db/submissions.rs\nfinish_submission()\n返回 newly_solved + meta"]
    FinishSub -->|2. 独立容错事务| AwardAC["db/points.rs\naward_submission_ac_points()"]
    AwardAC -->|校验 visible / OI隐藏 / 日上限| LedgerTx["PG 事务: SELECT users FOR UPDATE\n+ INSERT point_ledger ON CONFLICT DO NOTHING\n+ UPDATE users balance & lifetime"]

    AdminUI["AdminPointsView / AdminContestsView\n/ AdminPlagiarismView"] -->|配置规则 / 手动调账\n/ 竞赛发分 / 查重追回 / 历史补发| PointsAPI["routes/points.rs\nrequire_admin + verify_csrf"]
    PointsAPI --> LedgerTx
    LedgerTx --> PG[(PostgreSQL 18\nusers + point_ledger + settings)]

    UserUI["UserProfileView / PublicLayout\n/ RanklistView"] -->|GET /api/v1/points/me\nGET /api/v1/points/ledger| PointsAPI
    PointsAPI -->|读取 PointsConfig| DomainPoints["domain/points.rs\n成长等级 + 权限门控评估\n(为 v3.7.0 讨论区复用)"]
```

**核心架构决策**：
1. **故障隔离**：`finish_submission` 先完成提交状态、题目计数与 `user_problem_status` 事务提交；积分发放作为紧随其后的独立容错调用，任何异常仅记 `warn!` 日志，绝不回滚或阻塞判题结果。
2. **双防线幂等**：
   - 业务层：`finish_submission` 在更新 `user_problem_status` 时原子返回 `newly_solved: bool`（是否由非 `solved` 首次跃迁为 `solved`）。
   - 存储层：`point_ledger.idempotency_key` 建 PostgreSQL 唯一约束，配合 `INSERT ... ON CONFLICT (idempotency_key) DO NOTHING`，彻底杜绝并发双发、重判重复发分、重复追回或重复竞赛发分。
3. **单用户行锁防日上限竞态**：每次对某用户记账前执行 `SELECT points_balance, lifetime_points FROM users WHERE id = $1 FOR UPDATE`，确保同一用户同时 AC 多道题时，每日刷题积分上限（`daily_practice_cap`）严格按串行顺序扣减，绝不穿透。

---

## 2. 数据库 Schema 与迁移设计

### 2.1 数据库迁移（`backend/migrations/0009_points_ledger.sql`）

遵循迁移红线（不修改 `0001`–`0008`，新建幂等迁移 `0009`）：

```sql
-- HGOJ v3.6.0 migration: Dual-track points ledger, growth level, and anti-abuse controls

-- 1. Point ledger reason enum (extensible for v3.7.0 community / bounty / shop)
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'point_reason') THEN
    CREATE TYPE point_reason AS ENUM (
      'problem_first_ac',
      'daily_first_ac',
      'contest_participation',
      'contest_medal',
      'historical_backfill',
      'admin_grant',
      'admin_spend',
      'admin_penalty',
      'plagiarism_clawback',
      'contest_dq_clawback'
    );
  END IF;
END $$;

-- 2. Dual-track balances on users
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS points_balance int NOT NULL DEFAULT 0 CHECK (points_balance >= 0),
  ADD COLUMN IF NOT EXISTS lifetime_points int NOT NULL DEFAULT 0 CHECK (lifetime_points >= 0);

-- 3. Contest points settlement marker
ALTER TABLE contests
  ADD COLUMN IF NOT EXISTS points_granted_at timestamptz;

-- 4. Append-only idempotent point ledger
CREATE TABLE IF NOT EXISTS point_ledger (
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  delta_balance   int    NOT NULL,
  delta_lifetime  int    NOT NULL,
  balance_after   int    NOT NULL CHECK (balance_after >= 0),
  lifetime_after  int    NOT NULL CHECK (lifetime_after >= 0),
  reason          point_reason NOT NULL,
  ref_type        text,
  ref_id          bigint,
  idempotency_key text UNIQUE,
  operator_id     bigint REFERENCES users(id) ON DELETE SET NULL,
  note            text   NOT NULL DEFAULT '',
  created_at      timestamptz NOT NULL DEFAULT now(),
  CHECK (delta_balance <> 0 OR delta_lifetime <> 0)
);

CREATE INDEX IF NOT EXISTS point_ledger_user_created_idx
  ON point_ledger (user_id, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS point_ledger_user_reason_created_idx
  ON point_ledger (user_id, reason, created_at DESC);

CREATE INDEX IF NOT EXISTS point_ledger_created_idx
  ON point_ledger (created_at DESC, id DESC);

-- 5. Seed default site.points_config (idempotent)
INSERT INTO settings (key, value) VALUES
  ('site.points_config', '{}'::jsonb)
ON CONFLICT (key) DO NOTHING;
```

> **设计说明**：
> - `idempotency_key text UNIQUE` 在 PostgreSQL 中允许多个 `NULL`（管理员手动调账不需要幂等键），而所有自动发分与追回均填充稳定格式的唯一键（如 `first_ac:42:1001`、`daily_ac:42:2026-12-01`、`contest_participate:5:42`、`contest_medal:5:42`、`clawback:first_ac:42:1001`、`clawback:contest:5:42`）。
> - `point_ledger_user_reason_created_idx` 让每日刷题积分上限查询 `SUM(delta_balance) WHERE user_id = $1 AND reason = 'problem_first_ac' AND created_at >= $day_start` 走纯索引范围扫描，耗时亚毫秒级。

---

## 3. 领域层模型与纯规则引擎（`hgoj-domain::points`）

新增 `backend/crates/domain/src/points.rs`：

### 3.1 `PointReason` 与 `PointsConfig`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "point_reason", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum PointReason {
    ProblemFirstAc,
    DailyFirstAc,
    ContestParticipation,
    ContestMedal,
    HistoricalBackfill,
    AdminGrant,
    AdminSpend,
    AdminPenalty,
    PlagiarismClawback,
    ContestDqClawback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PointsConfig {
    pub enabled: bool,
    pub first_ac_unrated: i32,
    pub first_ac_intro: i32,
    pub first_ac_easy: i32,
    pub first_ac_medium: i32,
    pub first_ac_hard: i32,
    pub daily_first_ac_bonus: i32,
    pub daily_practice_cap: i32,
    pub contest_participation_bonus: i32,
    pub contest_gold_bonus: i32,
    pub contest_silver_bonus: i32,
    pub contest_bronze_bonus: i32,
    // Reserved community capability gates for v3.7.0 (pure lifetime_points thresholds)
    pub comment_min_lifetime_points: i32,
    pub solution_min_lifetime_points: i32,
    pub bounty_min_lifetime_points: i32,
}
```

**默认值**：
- `enabled = true`
- `first_ac_{unrated,intro,easy,medium,hard} = 2 / 2 / 5 / 10 / 20`
- `daily_first_ac_bonus = 5`、`daily_practice_cap = 60`
- `contest_participation_bonus = 15`、`contest_{gold,silver,bronze}_bonus = 50 / 30 / 15`
- `comment_min_lifetime_points = 10`、`solution_min_lifetime_points = 50`、`bounty_min_lifetime_points = 100`

**校验规则（`PointsConfig::validate()`）**：
- 单题首 AC 分值、每日首 AC 奖励、竞赛奖励：`0..=1000`
- `daily_practice_cap`：`0..=10000`（`0` 表示当日不设上限或按业务约定：`0` 表示不限制，推荐显式规定 `0` 为**关闭首 AC 发放**、`1..=10000` 为日上限，避免歧义；默认 `60`）
- 社区门槛：`0..=100000`

### 3.2 成长等级与未来社区权限门控（纯函数）

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GrowthLevelInfo {
    pub level: u8,               // 0..=6
    pub code: String,            // "novice" | "apprentice" | "solver" | "specialist" | "veteran" | "master" | "legend"
    pub min_points: i32,
    pub next_level_points: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PointsCapabilities {
    pub can_comment: bool,
    pub can_post_solution: bool,
    pub can_create_bounty: bool,
    pub comment_min_points: i32,
    pub solution_min_points: i32,
    pub bounty_min_points: i32,
}
```

- `growth_level_for(lifetime_points: i32) -> GrowthLevelInfo`：
  - `0..10` → Lv.0 (`novice`, next `10`)
  - `10..50` → Lv.1 (`apprentice`, next `50`)
  - `50..200` → Lv.2 (`solver`, next `200`)
  - `200..500` → Lv.3 (`specialist`, next `500`)
  - `500..1200` → Lv.4 (`veteran`, next `1200`)
  - `1200..3000` → Lv.5 (`master`, next `3000`)
  - `>= 3000` → Lv.6 (`legend`, next `None`)
- `evaluate_capabilities(cfg, lifetime_points, role) -> PointsCapabilities`：
  - `Admin` / `Teacher` 默认全部放行（`true`）；
  - 普通 `User` 按 `lifetime_points >= threshold` 判定（注册阶段的邮箱验证由 `site.email_verification_required` 统一管控，此处不重复叠加）。
- **业务日边界（`UTC+8`）**：
  - `business_day_window_utc(now: DateTime<Utc>) -> (String, DateTime<Utc>)`：以 `FixedOffset::east_opt(8 * 3600)` 计算自然日标签 `YYYY-MM-DD` 与当日零点对应的 `DateTime<Utc>`，保证中国高校师生在午夜 00:00（北京时间）准时刷新每日打卡与每日上限。

---

## 4. 核心记账与防刷事务设计（`hgoj-db::points`）

### 4.1 通用原子记账原语（`apply_ledger_entry_tx`）

所有积分变动（无论自动发分、消费、追回还是管理员调账）统一通过一个内部原语执行：

```rust
pub struct LedgerEntryInput<'a> {
    pub user_id: i64,
    pub delta_balance: i32,
    pub delta_lifetime: i32,
    pub reason: PointReason,
    pub ref_type: Option<&'a str>,
    pub ref_id: Option<i64>,
    pub idempotency_key: Option<&'a str>,
    pub operator_id: Option<i64>,
    pub note: &'a str,
    /// When true (spend), reject if balance + delta_balance < 0.
    /// When false (clawback/penalty), clamp balance & lifetime to >= 0 and record actual delta.
    pub strict_balance_check: bool,
}
```

事务执行步骤：
1. 若 `idempotency_key` 非空，先检查是否已存在（或直接依赖 `ON CONFLICT (idempotency_key) DO NOTHING`）：
   - 先锁用户行：`SELECT points_balance, lifetime_points FROM users WHERE id = $1 FOR UPDATE`。
2. 计算实际变动 `(actual_db, actual_dl)` 与新余额 `(new_bal, new_life)`：
   - 若 `strict_balance_check == true` 且 `cur_bal + delta_balance < 0` → 返回 `Err(AppError::bad_request("insufficient_points", "可用积分不足"))`。
   - 否则：`new_bal = (cur_bal + delta_balance).max(0)`、`new_life = (cur_life + delta_lifetime).max(0)`、`actual_db = new_bal - cur_bal`、`actual_dl = new_life - cur_life`。
   - 若 `actual_db == 0 && actual_dl == 0` → 直接返回 `Ok(None)`（不写无意义零变动流水）。
3. 执行 `INSERT INTO point_ledger (...) VALUES (...) ON CONFLICT (idempotency_key) DO NOTHING RETURNING id`。
4. **仅当步骤 3 返回 `Some(ledger_id)` 时**，执行 `UPDATE users SET points_balance = $2, lifetime_points = $3 WHERE id = $1`。

> **面向 `v3.7.0` 悬赏/消费的零改动复用**：未来悬赏发帖时调用 `apply_ledger_entry_tx(delta_balance = -cost, delta_lifetime = 0, strict_balance_check = true)`，采纳最佳回答时调用 `apply_ledger_entry_tx(delta_balance = +reward, delta_lifetime = +reward_or_0)`，全部原子一致！

### 4.2 `finish_submission` 与 `award_submission_ac_points` 集成

1. 改造 `backend/crates/db/src/submissions.rs` 中 `finish_submission`：
   - 在 `input.result == JudgeResult::Accepted` 分支内，插入/更新 `user_problem_status` 前查询或通过 `RETURNING (xmax = 0 OR ...)` 判断该题是否**首次变为 `solved`**（最清晰可靠的方式：在 `tx` 内执行 `SELECT status FROM user_problem_status WHERE user_id = $1 AND problem_id = $2 FOR UPDATE`，若不存在或为 `'attempted'` 则 `newly_solved = true`，否则 `false`）。
   - `FinishedSubmissionMeta` 新增 `pub newly_solved: bool`。
2. 在 `judge_hub.rs` 中 `finish_submission` 返回 `Ok(Some(meta))` 且 `is_ac` 时调用 `award_submission_ac_points(&self.inner.pool, &meta, submission_id)`：
   - 加载 `PointsConfig`；若 `!cfg.enabled` 直接返回。
   - 查询题目 `(is_visible, difficulty)`；若 `!p.is_visible` 直接返回。
   - **传统 OI 隐藏反馈检查**：若 `meta.contest_id = Some(cid)`，查询该比赛 `(scoring_rule, rule_config, start_at, end_at, freeze_minutes, unfrozen_at)`；计算 `ContestVisibilityState::evaluate(...)`，若 `vis.is_oi_feedback_hidden` 为 `true`，直接返回（防侧信道泄密！）。
   - 开启事务并 `SELECT ... FROM users WHERE id = $1 FOR UPDATE`：
     - **分支 A（公开题首次 AC）**：若 `meta.newly_solved && cfg.daily_practice_cap > 0`：
       - 查询 `today_earned = COALESCE(SUM(delta_balance), 0)`（`reason = 'problem_first_ac' AND created_at >= day_start_utc`）。
       - `base = cfg.points_for_difficulty(p.difficulty)`，`award = base.min((cfg.daily_practice_cap - today_earned).max(0))`。
       - 若 `award > 0`，调用 `apply_ledger_entry_tx` 写入 `reason = ProblemFirstAc`、`idempotency_key = "first_ac:{uid}:{pid}"`、`ref_type = Some("problem")`、`ref_id = Some(pid)`。
     - **分支 B（每日首 AC 打卡）**：若 `cfg.daily_first_ac_bonus > 0`：
       - 调用 `apply_ledger_entry_tx` 写入 `reason = DailyFirstAc`、`idempotency_key = "daily_ac:{uid}:{YYYY-MM-DD}"`、`ref_type = Some("submission")`、`ref_id = Some(submission_id)`（每天自动幂等仅发一次）。
   - 提交事务。

### 4.3 竞赛发分与作弊追回

1. **竞赛发分（`grant_contest_points(pool, contest_id, operator_id)`）**：
   - 校验比赛存在、`now > contest.end_at` 且当前未封榜（`!vis.is_contest_frozen`）；否则返回 `400 contest_not_ended` / `contest_still_frozen`。
   - 调用 `compute_scoreboard(pool, &contest, true, false)` 获取最终实时正式榜（含奖牌）。
   - 对每位满足 `!row.is_starred && !row.is_disqualified && row.rank > 0 && has_positive` 的选手：
     - 若 `cfg.contest_participation_bonus > 0`：写入 `ContestParticipation`（幂等键 `contest_participate:{cid}:{uid}`）。
     - 若 `row.medal` 为 `Gold | Silver | Bronze` 且对应奖励 `> 0`：写入 `ContestMedal`（幂等键 `contest_medal:{cid}:{uid}`）。
   - 更新 `contests.points_granted_at = now()`，返回 `{ contest_id, rewarded_users, total_points_granted, granted_at }`。
2. **查重作弊追回（`clawback_problem_ac_points(pool, user_id, problem_id, extra_penalty, note, operator_id)`）**：
   - 查找 `point_ledger` 中 `idempotency_key = "first_ac:{uid}:{pid}"` 对应的已发分值 `orig_pts`（若无则 `0`）。
   - 追回总额 `claw = orig_pts + extra_penalty.max(0)`；若 `claw == 0` 返回 `400 nothing_to_clawback`。
   - 调用 `apply_ledger_entry_tx`（`delta_balance = -claw`, `delta_lifetime = -claw`, `reason = PlagiarismClawback`, `idempotency_key = "clawback:first_ac:{uid}:{pid}"`, `strict_balance_check = false`）。若已追回过（冲突未插入）则返回 `409 already_clawed_back`。
3. **比赛 DQ 追回（`clawback_contest_points(pool, contest_id, user_id, extra_penalty, note, operator_id)`）**：
   - 汇总 `point_ledger` 中 `idempotency_key IN ("contest_participate:{cid}:{uid}", "contest_medal:{cid}:{uid}")` 的已发总额，加上可选 `extra_penalty`，以幂等键 `clawback:contest:{cid}:{uid}` 写入 `ContestDqClawback`。
4. **历史公开题首 AC 一次性幂等补发（`backfill_historical_ac_points(pool, operator_id)`）**：
   - 扫描 `user_problem_status ups JOIN problems p ON p.id = ups.problem_id JOIN users u ON u.id = ups.user_id WHERE ups.status = 'solved' AND p.is_visible = true AND u.is_active = true` 且尚未存在 `point_ledger.idempotency_key = 'first_ac:' || ups.user_id || ':' || ups.problem_id` 的记录。
   - 按用户分组在事务中依次写入 `HistoricalBackfill`（使用 `first_ac:{uid}:{pid}` 幂等键，保证以后再重交也不会重复发分！），返回 `{ affected_users, awarded_entries, total_points_granted }`。

---

## 5. API 契约变更

所有接口与 Schema 均在 `backend/crates/api/src/openapi.rs` 注册并由 `./scripts/export-openapi.sh` 同步。

### 5.1 现有响应结构扩展（100% 向后兼容）

1. **`UserInfo`（`/api/v1/auth/me`）** 新增：
   - `points_balance: i32`
   - `lifetime_points: i32`
2. **`PublicUserProfile`（`GET /api/v1/users/{id}`）** 新增：
   - `lifetime_points: i32`
   - `growth_level: GrowthLevelInfo`
   - `points_balance: Option<i32>`（仅当查看者为本人或 `Admin` 时返回，他人查看为 `null`）
3. **`ContestRow`** 新增：
   - `points_granted_at: Option<DateTime<Utc>>`
4. **`PracticeRanklistItem` & `RatingRanklistItem`** 新增：
   - `lifetime_points: i32`（用于排行榜昵称旁轻量展示 `Lv.X` 成长等级徽章）

### 5.2 新增公开/本人接口

| 方法与路径 | 权限 | 说明 | 响应 |
| --- | :---: | --- | --- |
| `GET /api/v1/points/me` | 登录用户 | 获取本人双轨余额、成长等级、今日刷题积分进度（`today_practice_earned` / `daily_practice_cap` / `daily_bonus_claimed`）与未来社区权限门控状态（`PointsCapabilities`） | `MyPointsSummaryResponse` |
| `GET /api/v1/points/ledger` | 登录用户 | 分页查询**本人**积分流水（参数 `reason`, `page`, `page_size`） | `PaginatedResponse<PointLedgerItem>` |

### 5.3 新增管理接口（**全部仅限 `Admin`**，写操作均校验 CSRF）

| 方法与路径 | 说明 | 请求体 / 响应 |
| --- | --- | --- |
| `GET /api/v1/admin/points/config` | 读取当前全站积分与风控配置 | `PointsConfig` |
| `PATCH /api/v1/admin/points/config` | 更新全站积分规则、分值、日上限与社区门槛 | `PointsConfig` → `PointsConfig` |
| `GET /api/v1/admin/points/ledger` | 全站积分流水审计查询（支持 `user_id`, `q`, `reason`, `page`, `page_size`） | `PaginatedResponse<AdminPointLedgerItem>` |
| `POST /api/v1/admin/points/adjust` | 管理员手动调账（`mode`: `grant` \| `spend` \| `penalty`，`amount > 0`，必填 `note`） | `AdminAdjustPointsRequest` → `AdminPointLedgerItem` |
| `POST /api/v1/admin/points/clawback/problem` | 查重作弊追回某用户某题首 AC 积分 + 可选追加惩罚 | `{ user_id, problem_id, extra_penalty, note }` → `ClawbackPointsResponse` |
| `POST /api/v1/admin/points/clawback/contest` | 追回某用户在某场比赛获得的竞赛积分 + 可选追加惩罚 | `{ contest_id, user_id, extra_penalty, note }` → `ClawbackPointsResponse` |
| `POST /api/v1/admin/points/backfill` | 历史公开题首 AC 一次性幂等补发 | 无请求体 → `BackfillPointsResponse` |
| `POST /api/v1/admin/contests/{id}/grant-points` | 为已结束且已解榜比赛的正式选手发放完赛与奖牌积分（幂等） | 无请求体 → `GrantContestPointsResponse` |

### 5.4 新增错误码（同步至 `errors.codes.*`）
- `insufficient_points`（HTTP 400）
- `points_disabled`（HTTP 400）
- `nothing_to_clawback`（HTTP 400）
- `already_clawed_back`（HTTP 409）

---

## 6. 前端架构与 UI 设计

### 6.1 新增与改造组件规划

```text
frontend/src/
├── constants/pointsLevels.ts                  # 7 级成长等级元数据与颜色映射
├── components/
│   └── GrowthLevelBadge.vue                   # 通用成长等级徽章（Lv.0–Lv.6，亮/暗双主题）
├── layouts/
│   ├── PublicLayout.vue                       # 用户下拉菜单展示等级与可用积分余额
│   └── AdminLayout.vue                        # 侧边栏新增「积分管理（/admin/points）」（仅 Admin）
├── router/index.ts                            # 注册 /admin/points（requiresAdmin: true）
├── views/
│   ├── UserProfileView.vue                    # 展示等级徽章、可用积分、今日上限进度、社区权益解锁与个人流水表
│   ├── RanklistView.vue                       # 选手行旁展示轻量 Lv.X 徽章
│   └── admin/
│       ├── AdminPointsView.vue                # 积分规则与防刷配置 Tab + 全站流水审计/手动调账 Tab + 历史补发
│       ├── AdminContestsView.vue              # 已结束比赛操作列新增「发放积分」按钮（仅 Admin）
│       └── AdminPlagiarismView.vue            # 查重匹配行尾新增「追回积分」快捷按钮（仅 Admin）
└── i18n/locales/{zh-CN,en-US}/
    ├── points.ts                              # 新增：个人积分、流水原因、成长等级与权益解锁文案
    └── adminPoints.ts                         # 新增：管理端积分配置、调账、追回与补发文案
```

### 6.2 亮/暗双主题 CSS 变量（`frontend/src/styles/theme.css`）
- `--points-coin` / `--points-coin-bg`（暖金积分币色）
- `--level-0` .. `--level-6`（7 级成长等级主题色，兼顾亮/暗对比度）

---

## 7. 与 `v3.7.0` 讨论区 / 评论系统的无缝衔接

本版本落地后，未来开发 `v3.7.0`（讨论区 / 题解评论 / 悬赏求助）只需：
1. 在评论/发帖接口调用 `hgoj_domain::points::evaluate_capabilities(&points_cfg, user.lifetime_points, user.role)` 校验 `can_comment` / `can_post_solution` / `can_create_bounty`；
2. 扩展 `point_reason` 枚举新增 `bounty_lock` / `bounty_reward` / `bounty_refund` / `solution_featured` 并直接复用 `apply_ledger_entry_tx` 原子原语；
3. 前端直接读取 `GET /api/v1/points/me` 中的 `capabilities` 引导未达标的新手先去刷公开题解锁评论权限。
