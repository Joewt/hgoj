# HGOJ v3.5.0 技术设计文档（DESIGN）— 竞赛排名规则引擎、专业赛榜与全站排行榜

> **版本**：`v3.5.0`
> **对应需求**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)

---

## 1. 架构总览

本版本将原本耦合在 `db/contests.rs` 中简化的榜单计算逻辑拆分为**「纯内存排名引擎（`hgoj-domain::scoreboard`）+ 数据加载与缓存层（`hgoj-db` + `redis_bus`）+ 安全脱敏与控制接口（`hgoj-api`）」**三层，同时在前端构建模块化的规则配置面板与专业排行榜组件。

```mermaid
flowchart TD
    AdminUI["AdminContestsView\n预设模板 + 细项规则面板\n赛题分值/气球 + 参赛者打星/DQ"] -->|POST/PATCH/PUT| ContestAPI["routes/contests.rs\nRBAC + CSRF + 规则校验"]
    ContestAPI -->|写入 rule_config / unfrozen_at\ncontest_problems / contest_participants| PG[(PostgreSQL 18)]
    ContestAPI -->|主动失效缓存| Redis[(Redis 7\nscoreboard TTL 3s)]

    BoardUI["ContestDetailView\nScoreboardPanel + RuleDialog\n+ CellSubmissionsDrawer"] -->|GET /contests/{id}/scoreboard| BoardAPI["routes/contests.rs\n封榜视角决策 + OI 隐藏判断"]
    BoardAPI -->|命中缓存直接返回| Redis
    BoardAPI -->|未命中则查询| DBLoad["db/contests.rs\n加载赛题 + 参赛者标记 + 赛内提交"]
    DBLoad --> PG
    DBLoad --> Engine["domain/scoreboard.rs\n纯函数排名引擎\nACM / LeetCode / OI\n封榜? / 并列 / 打星 / 奖牌"]
    Engine -->|回填短缓存| Redis
    Engine --> BoardAPI

    BoardUI -->|点击单元格| SubAPI["GET /contests/{id}/submissions\n封榜/OI 结果脱敏守卫"]
    SubAPI --> PG
```

**核心设计原则**：
1. **纯函数排名引擎**：将全部排序、罚时、封榜 `?`、平局破局、打星/DQ、一血、奖牌线与题目统计逻辑抽入无 IO 的纯函数模块，支持在 `cargo test` 中通过数十组表驱动单元测试对每一条竞赛规则进行 100% 确定性验证。
2. **规则驱动而非硬编码**：所有赛制差异沉淀为强类型的 `ContestRuleConfig`（持久化为 `contests.rule_config jsonb`），并按 `scoring_rule` 自动补全缺省字段，确保存量比赛零迁移成本。
3. **封榜与传统 OI 防旁路一致性**：同一套 `ContestVisibilityState`（封榜态、OI 隐藏反馈态）同时驱动榜单、赛内提交、提交详情与 SSE 推送，避免信息在不同接口间泄露。

---

## 2. 数据库 Schema 与迁移设计

### 2.1 数据库迁移（`backend/migrations/0008_contest_ranking_rules.sql`）

遵循迁移红线（不修改 `0001`–`0007`，新建幂等迁移 `0008`）：

```sql
-- HGOJ v3.5.0 migration: Configurable contest ranking rules, LeetCode mode,
-- per-problem weights & balloon colors, manual unfreeze, starred/DQ participants,
-- global practice ranklist indexes, and contest Rating system.

-- 1. Extend scoring_rule enum with 'leetcode' (PostgreSQL 12+ supports transactional ADD VALUE)
ALTER TYPE scoring_rule ADD VALUE IF NOT EXISTS 'leetcode';

-- 2. Extend contests with structured rule_config JSONB, manual unfreeze & rating metadata
ALTER TABLE contests
  ADD COLUMN IF NOT EXISTS rule_config jsonb NOT NULL DEFAULT '{}'::jsonb,
  ADD COLUMN IF NOT EXISTS unfrozen_at timestamptz,
  ADD COLUMN IF NOT EXISTS is_rated boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS rating_calculated_at timestamptz;

-- 3. Extend contest_problems with per-problem score weight and optional balloon color
ALTER TABLE contest_problems
  ADD COLUMN IF NOT EXISTS score int NOT NULL DEFAULT 100
    CHECK (score >= 0 AND score <= 10000),
  ADD COLUMN IF NOT EXISTS balloon_color text
    CHECK (balloon_color IS NULL OR balloon_color ~ '^#[0-9A-Fa-f]{6}$');

-- 4. Optional participant override table (starred / disqualified)
-- Normal contestants do NOT need a row here; only overrides are stored.
CREATE TABLE IF NOT EXISTS contest_participants (
  contest_id      bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  user_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  is_starred      boolean NOT NULL DEFAULT false,
  is_disqualified boolean NOT NULL DEFAULT false,
  remark          text NOT NULL DEFAULT '',
  updated_by      bigint REFERENCES users(id) ON DELETE SET NULL,
  updated_at      timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (contest_id, user_id)
);
CREATE INDEX IF NOT EXISTS contest_participants_contest_idx
  ON contest_participants (contest_id);

-- 5. Global Contest Rating columns on users & per-contest rating history
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS rating int NOT NULL DEFAULT 1500,
  ADD COLUMN IF NOT EXISTS max_rating int NOT NULL DEFAULT 1500,
  ADD COLUMN IF NOT EXISTS rated_contest_count int NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS users_rating_rank_idx
  ON users (rating DESC, rated_contest_count DESC, id ASC)
  WHERE is_active = true AND rated_contest_count > 0;

CREATE TABLE IF NOT EXISTS user_rating_history (
  contest_id    bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  user_id       bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  rank          int    NOT NULL,
  old_rating    int    NOT NULL,
  new_rating    int    NOT NULL,
  delta         int    NOT NULL,
  calculated_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (contest_id, user_id)
);
CREATE INDEX IF NOT EXISTS user_rating_history_user_idx
  ON user_rating_history (user_id, calculated_at DESC, contest_id DESC);

-- 6. Composite indexes accelerating contest scoreboard & global practice ranklist
CREATE INDEX IF NOT EXISTS submissions_contest_scoreboard_idx
  ON submissions (contest_id, queued_at ASC, id ASC)
  WHERE contest_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS user_problem_status_solved_first_ac_idx
  ON user_problem_status (first_ac_at DESC, user_id)
  WHERE status = 'solved' AND first_ac_at IS NOT NULL;

-- 7. Site setting for global ranklist staff filtering (default false for compatibility)
INSERT INTO settings (key, value) VALUES
  ('site.ranklist_exclude_staff', 'false'::jsonb)
ON CONFLICT (key) DO NOTHING;
```

> **说明**：PostgreSQL 18 允许在迁移事务中执行 `ALTER TYPE ... ADD VALUE IF NOT EXISTS 'leetcode'`，只要本迁移脚本内不立刻向表中插入 `'leetcode'` 值即可（本迁移仅做 DDL，无新枚举值 DML，完全安全）。

---

## 3. 领域模型与规则配置（`hgoj-domain`）

### 3.1 `ScoringRule` 枚举扩展

在 `backend/crates/domain/src/types.rs` 扩展：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "scoring_rule", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ScoringRule {
    Acm,
    Oi,
    Leetcode,
}
```

### 3.2 `ContestRuleConfig` 强类型模型（`backend/crates/domain/src/contest_rules.rs`）

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PenaltyMode {
    /// ACM/ICPC: sum of (ac_time + wrong_attempts * penalty) over all solved problems
    Cumulative,
    /// LeetCode: max(ac_time) + sum(wrong_attempts * penalty) over all solved problems
    MaxAcPlusPenalty,
    /// No time penalty (rank purely by solved/score)
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TimePrecision {
    /// Truncate relative time to whole minutes (classic ICPC)
    Minute,
    /// Exact second precision, formatted as HH:MM:SS (HUSTOJ / LeetCode)
    Second,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TieBreaker {
    /// Exact ties share the same rank (e.g. 1, 1, 3)
    Standard,
    /// ICPC style: compare last effective AC/score time ascending, then share rank if still equal
    LastAcTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OiScoreStrategy {
    /// IOI: keep highest score across submissions
    Best,
    /// Traditional OI: keep last non-ignored submission within contest window
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MedalMode {
    None,
    Ratio,
    Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MedalKind {
    Gold,
    Silver,
    Bronze,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ContestRuleConfig {
    pub penalty_per_wrong_sec: i32,
    pub penalty_mode: PenaltyMode,
    pub time_precision: TimePrecision,
    pub ignored_penalty_results: Vec<JudgeResult>,
    pub tie_breaker: TieBreaker,
    pub show_zero_solved: bool,
    pub exclude_managers_from_rank: bool,
    pub starred_can_first_blood: bool,
    pub oi_score_strategy: OiScoreStrategy,
    pub oi_hide_feedback_during_contest: bool,
    pub freeze_after_end: bool,
    pub show_frozen_pending: bool,
    pub medal_mode: MedalMode,
    pub medal_gold: u32,
    pub medal_silver: u32,
    pub medal_bronze: u32,
    pub medal_require_solved: bool,
    pub show_balloon: bool,
    pub show_school: bool,
}
```

### 3.3 按 `ScoringRule` 推导默认值与向后兼容解析

存量比赛数据库中的 `rule_config` 为 `{}`，反序列化时使用 `ContestRuleConfig::from_json_with_defaults(scoring_rule, &json_val)`（先取该赛制默认结构体，再逐字段合并 JSON 中已存在的键）：

| 字段 | `Acm` 默认值 | `Leetcode` 默认值 | `Oi` 默认值 |
| --- | :---: | :---: | :---: |
| `penalty_per_wrong_sec` | `1200` (20m) | `300` (5m) | `0` |
| `penalty_mode` | `Cumulative` | `MaxAcPlusPenalty` | `None` |
| `time_precision` | `Minute` | `Second` | `Second` |
| `ignored_penalty_results` | `[CE, IE]` | `[CE, IE]` | `[CE, IE]` |
| `tie_breaker` | `Standard` | `Standard` | `Standard` |
| `show_zero_solved` | `true` | `true` | `true` |
| `exclude_managers_from_rank` | `false` | `false` | `false` |
| `starred_can_first_blood` | `false` | `false` | `false` |
| `oi_score_strategy` | `Best` | `Best` | `Best` |
| `oi_hide_feedback_during_contest` | `false` | `false` | `false` |
| `freeze_after_end` | `false` | `false` | `false` |
| `show_frozen_pending` | `true` | `true` | `true` |
| `medal_mode` | `None` | `None` | `None` |
| `medal_gold/silver/bronze` | `10 / 20 / 30` | `10 / 20 / 30` | `10 / 20 / 30` |
| `medal_require_solved` | `true` | `true` | `true` |
| `show_balloon` | `true` | `false` | `false` |
| `show_school` | `true` | `true` | `true` |

**写入合法性校验（`ContestRuleConfig::validate()`）**：
- `penalty_per_wrong_sec` 必须在 `0..=7200`（0 秒至 2 小时）。
- `medal_mode == Ratio` 时：`medal_gold <= 100 && medal_silver <= 100 && medal_bronze <= 100 && medal_gold + medal_silver + medal_bronze <= 100`。
- `medal_mode == Count` 时：三项均 `<= 10000`。
- `ignored_penalty_results` 自动去重且不允许包含 `Accepted`（若包含则报 `422 validation_error`）。

---

## 4. 纯函数排名引擎算法设计（`hgoj-domain::scoreboard`）

### 4.1 封榜与隐藏状态判定（`ContestVisibilityState`）

给定 `contest`（`start_at`, `end_at`, `freeze_minutes`, `unfrozen_at`, `scoring_rule`, `rule_config`）与 `now`：

1. **计算 `freeze_at`**：
   - 若 `freeze_minutes > 0`，则 `freeze_at = Some(max(start_at, end_at - Duration::minutes(freeze_minutes)))`；否则 `None`。
2. **计算 `is_contest_frozen`（比赛当前对公众是否封榜）**：
   - 若 `freeze_at` 为 `None` → `false`；
   - 若 `unfrozen_at.is_some()` → `false`（管理员已手动解榜）；
   - 若 `now < freeze_at` → `false`（尚未到封榜时间）；
   - 若 `now <= end_at` → `true`（赛末封榜窗口内）；
   - 若 `now > end_at` → `rule_config.freeze_after_end`（赛后持续封榜直至手动解榜）。
3. **计算 `is_oi_feedback_hidden`（传统 OI 赛中隐藏状态）**：
   - `scoring_rule == Oi && rule_config.oi_hide_feedback_during_contest && now <= end_at`（赛后自动解除）。
4. **管理员视角决策**：
   - 普通用户 / 游客：`effective_frozen = is_contest_frozen`，`effective_oi_hidden = is_oi_feedback_hidden`，`include_dq = false`。
   - 管理员 / 本场创建教师：
     - 若请求 `?view=frozen`：`effective_frozen = is_contest_frozen`，`effective_oi_hidden = false`，`include_dq = false`（预览选手封榜效果）。
     - 默认或 `?view=live`：`effective_frozen = false`，`effective_oi_hidden = false`，`include_dq = true`（实时完整视角，带 `is_manager_live_view = true`）。

### 4.2 提交扫描与单元格聚合（O(N) 单趟扫描）

数据库按 `queued_at ASC, id ASC` 拉取 `contest_id = $1 AND queued_at >= start_at AND queued_at <= end_at` 的提交（**包含 `queued` / `judging` / `finished`**，排除 `failed`）。

对每条提交 `sub`（按用户分桶）：

1. **身份判定**：
   - 查 `participants` 覆盖表得到 `(is_starred, is_disqualified, remark)`。
   - 若 `rule_config.exclude_managers_from_rank == true` 且该提交用户为 `Admin` 或 `contest.created_by`，则视为 `is_starred = true`。
   - 若 `is_disqualified == true`：
     - 若 `!include_dq`：直接跳过（不计入公开榜、题目统计与一血）。
     - 若 `include_dq`：仍计算其单元格供管理员复盘，但**永远不参与**一血、题目公开统计与奖牌计算，且排名固定为 `0` 并置底展示 `DQ`。

2. **相对开赛时间计算**：
   - `raw_sec = (sub.queued_at - contest.start_at).num_seconds().max(0)`
   - 若 `time_precision == Minute`：`eff_sec = (raw_sec / 60) * 60`（向下取整到分钟，分钟数 = `raw_sec / 60`）
   - 若 `time_precision == Second`：`eff_sec = raw_sec`

3. **封榜与评测中分支**：
   - 若 `sub.status` 为 `Queued | Judging`：
     - 对 ACM / LeetCode：若该单元格尚未 `solved`，`cell.pending_attempts += 1`。
     - 对 OI：`cell.pending_attempts += 1`。
     - 不再执行结果结算。
   - 若 `effective_frozen == true` 且 `sub.queued_at >= freeze_at`：
     - 若 `rule_config.show_frozen_pending == true`：
       - 对 ACM / LeetCode：仅当该单元格尚未在封榜前 `solved` 时，`cell.pending_attempts += 1`（并计入 `problem_stats.pending_count`）。
       - 对 OI：`cell.pending_attempts += 1`。
     - 不揭晓 `sub.result` 与分数，直接 `continue`。

4. **按赛制结算（`sub.status == Finished` 且在可见窗口内）**：
   - **`Acm` & `Leetcode`**：
     - 若 `cell.solved == true`：忽略后续重复提交。
     - `cell.attempt_count += 1`（统计用）。
     - 若 `sub.result == Accepted`：
       - `cell.solved = true`
       - `cell.ac_time_sec = Some(eff_sec)`，`cell.ac_time_min = Some(eff_sec / 60)`
       - `cell.score = Some(problem.score as f64)`（LeetCode 累加分值；ACM 保留便于统一展示）
       - **一血判定**：若 `!is_disqualified && (!is_starred || rule_config.starred_can_first_blood)` 且该题尚未记录一血：
         - 标记 `cell.first_blood = true`，记录 `first_blood_user_id` 与 `first_blood_time_sec = Some(eff_sec)`。
         - （注：若多人在精确同一秒且处于 `time_precision == Minute` 的同一分钟先后提交，按 `queued_at ASC, id ASC` 先到者获一血。）
     - 否则（非 AC）：
       - 若 `!rule_config.ignored_penalty_results.contains(&result)`：
         - `cell.wrong_attempts += 1`
   - **`Oi`**：
     - 忽略的提交（仅 `OiScoreStrategy::Last` 下跳过 `ignored_penalty_results` 如 CE/IE；若用户对该题全部提交均为 CE/IE 则 `cell.score = Some(0.0)`）。
     - 计算当次得分：`s = if result == Accepted { problem.score as f64 } else { ((pass_rate.unwrap_or(0.0) * problem.score as f64) * 10.0).round() / 10.0 }`（保留 1 位小数，上限 `problem.score`）。
     - 若 `oi_score_strategy == Best`：当 `cell.score.map(|prev| s > prev).unwrap_or(true)` 时更新 `cell.score = Some(s)`、`cell.ac_time_sec = Some(eff_sec)`；若 `s >= problem.score as f64 && problem.score > 0` 则 `cell.solved = true`。
     - 若 `oi_score_strategy == Last`：直接覆盖 `cell.score = Some(s)`、`cell.ac_time_sec = Some(eff_sec)`、`cell.solved = (s >= problem.score as f64 && problem.score > 0)`。
     - **一血判定**：首次达到满分（`cell.solved == true`）且符合打星/DQ 条件时标记 `cell.first_blood = true`。

### 4.3 个人汇总指标计算

对每位选手聚合 `cells`：
- `solved_count = cells.iter().filter(|c| c.solved).count() as i32`
- `total_score = cells.iter().filter_map(|c| c.score).sum::<f64>()`（保留 1 位小数）
- `finish_time_sec`（末次有效 AC/得分时间）：
  - `Acm` / `Leetcode`：`cells.iter().filter(|c| c.solved).filter_map(|c| c.ac_time_sec).max()`
  - `Oi`：`cells.iter().filter(|c| c.score.unwrap_or(0.0) > 0.0).filter_map(|c| c.ac_time_sec).max()`
- `penalty_sec`（总罚时/完赛总用时，秒）：
  - `PenaltyMode::None` → `0`
  - `PenaltyMode::Cumulative` → `Σ_{c.solved} (c.ac_time_sec.unwrap_or(0) + c.wrong_attempts as i64 * penalty_per_wrong_sec as i64)`
  - `PenaltyMode::MaxAcPlusPenalty` → 若 `solved_count == 0` 则 `0`，否则 `finish_time_sec.unwrap_or(0) + Σ_{c.solved} (c.wrong_attempts as i64 * penalty_per_wrong_sec as i64)`
- `penalty_min = penalty_sec / 60`（向下兼容既有字段）
- 过滤：`if !rule_config.show_zero_solved && !is_disqualified`:
  - `Acm`：`solved_count == 0` 跳过；
  - `Leetcode` / `Oi`：`total_score <= 0.0` 跳过。

### 4.4 排序、并列排名与奖牌线计算

#### 1. 排序比较键（`RankSortKey`）

将每位选手（非 `DQ` 排在前，`DQ` 统一置底）按如下主序排序：

| 赛制 | 第 1 优先级 | 第 2 优先级 | 第 3 优先级（`tie_breaker == LastAcTime` 时启用） | 确定性兜底（不影响并列判定） |
| --- | --- | --- | --- | --- |
| **`Acm`** | `solved_count` DESC | `penalty_sec` ASC | `finish_time_sec.unwrap_or(i64::MAX)` ASC | `user_id` ASC |
| **`Leetcode`** | `score_x10` DESC | `penalty_sec` ASC | `finish_time_sec.unwrap_or(i64::MAX)` ASC | `user_id` ASC |
| **`Oi`** | `score_x10` DESC | `solved_count` DESC | `finish_time_sec.unwrap_or(i64::MAX)` ASC | `user_id` ASC |

> **注**：`score_x10 = (total_score * 10.0).round() as i64`，避免浮点精度抖动影响排序与并列判断。

#### 2. 排名编号与打星跳过（Standard Competition Ranking: `1, 1, 3`）

遍历已排序的 `rows`：
- 维护 `official_seen: i32 = 0`、`last_official_key: Option<RankSortKey> = None`、`last_official_rank: i32 = 0`。
- 若 `row.is_disqualified` 或 `row.is_starred`：
  - `row.rank = 0`（前端与 CSV 按 `is_disqualified` 显示 `DQ`，按 `is_starred` 显示 `*`）。
- 否则（正式选手）：
  - `official_seen += 1`
  - 若 `last_official_key == Some(row_key)`：`row.rank = last_official_rank`（**共享并列排名**）
  - 否则：`row.rank = official_seen`，更新 `last_official_key` 与 `last_official_rank`。

#### 3. 奖牌线计算（参考 HUSTOJ，支持并列顺延）

若 `rule_config.medal_mode != MedalMode::None` 且 `!effective_frozen`（**已确认**：封榜期间公开榜不展示奖牌，`medal = None`、`medal_cutoffs = None`；解榜后统一亮牌，管理员实时视角正常展示）：
1. 计算有效基数 `effective_official_count`：
   - 统计满足 `!is_starred && !is_disqualified && (!medal_require_solved || has_positive_result)` 的正式选手数。
2. 计算金/银/铜名额上限 `(g_end, s_end, b_end)`：
   - `MedalMode::Ratio`：
     - `g_cnt = ((effective_official_count as u64 * medal_gold as u64) + 99) / 100`（向上取整，且 `medal_gold == 0` 时为 0）
     - `s_cnt = ((effective_official_count as u64 * medal_silver as u64) + 99) / 100`
     - `b_cnt = ((effective_official_count as u64 * medal_bronze as u64) + 99) / 100`
   - `MedalMode::Count`：`g_cnt = medal_gold`、`s_cnt = medal_silver`、`b_cnt = medal_bronze`。
   - 区间上限：`g_end = g_cnt`、`s_end = g_end + s_cnt`、`b_end = s_end + b_cnt`。
3. 逐行颁牌（利用 Competition Ranking 自然实现并列共享奖牌）：
   - 仅针对正式选手且满足 `(!medal_require_solved || has_positive_result)`：
   - `1 <= row.rank <= g_end` → `Some(MedalKind::Gold)`
   - `g_end < row.rank <= s_end` → `Some(MedalKind::Silver)`
   - `s_end < row.rank <= b_end` → `Some(MedalKind::Bronze)`
   - 其余 → `None`。

---

## 5. 防泄密守卫与缓存架构

### 5.1 封榜与传统 OI 提交脱敏守卫

抽离公共函数 `mask_submission_for_contest_policy(...)`，应用于 4 处读取路径：

1. **`GET /api/v1/contests/{id}/submissions`**：
   - 新增可选查询参数：`user_id: Option<i64>`、`problem_id: Option<i64>`（用于排行榜点击单元格下钻）。
   - 若 `contest.hide_other_submissions && !can_manage`：强制 `user_id = viewer_id`（拒绝查他人）。
   - **传统 OI 赛中隐藏（`is_oi_feedback_hidden && !can_manage`）**：对该比赛所有提交（含本人）将 `result = None`、`pass_rate = None`、`time_ms = None`、`memory_kb = None`，新增 `is_masked: true`。
   - **封榜防泄密（`is_contest_frozen && !can_manage`）**：对**非本人**且 `queued_at >= freeze_at` 的提交同样脱敏（`result = None`、`pass_rate = None`、`time_ms = None`、`memory_kb = None`、`is_masked = true`）；本人提交仍可看自己的判题结果（ICPC 惯例）。
2. **`GET /api/v1/submissions`（全站提交列表）**：
   - 对于关联了处于「传统 OI 赛中隐藏」或「封榜期且非本人」比赛的提交记录，应用同样脱敏逻辑（通过 LEFT JOIN `contests` 轻量判断），彻底封堵通过全站状态页旁路偷窥。
3. **`GET /api/v1/submissions/{id}`（提交详情）& `GET /api/v1/submissions/{id}/events`（SSE）**：
   - 若关联比赛处于「传统 OI 赛中隐藏」且查看者非管理员/创建教师（**已确认**）：统一隐藏 `result`、`pass_rate`、`judge_detail`、`time_ms`、`memory_kb`、`compile_output`、`runtime_output`（仅展示 `status` 与 `is_masked = true`），比赛结束后自动完整揭晓。
   - 若关联比赛处于「封榜期」且查看者非管理员/创建教师且**非提交者本人**：同样隐藏 `result` / `pass_rate` / `judge_detail` / `time_ms` / `memory_kb`。

---

## 5A. 全站全局排行榜与竞赛 Rating 引擎设计

### 5A.1 全站刷题排行榜查询设计（`hgoj-db::ranklist`）

数据源基于 `v3.1.0` 已维护强一致的 `user_problem_status` + `problems` + `users`，严格满足**防隐藏题泄题红线**（`p.is_visible = true`）与活跃账号约束（`u.is_active = true`）：

- **时间窗口过滤（`scope`: `all | day | week | month | year`）**：
  - `all`：不限时间（统计历史全部已 AC 公开题）。
  - `day`：`first_ac_at >= now() - interval '24 hours'`（或当日零点 UTC+8/最近 24h，建议采用滑动窗口 `1 day / 7 days / 30 days / 365 days` 与 HUSTOJ `d/w/m/y` 一致，零时区歧义）。
  - 仅统计在窗口内 `status = 'solved'` 且满足 `p.is_visible = true` 的记录；若 `scope != all`，仅展示窗口内至少通过 1 题的活跃用户。
- **难度加权分公式（`weighted_score`）**：
  - `difficulty < 150`（未评定 `0` / 入门 `100`）→ `1 分`
  - `150..249`（简单 `200`）→ `2 分`
  - `250..349`（中等 `300`）→ `4 分`
  - `>= 350`（困难 `400`）→ `8 分`
- **排序与并列排名（PostgreSQL 窗口函数 `RANK()`）**：
  - `sort = solved`（默认）：`RANK() OVER (ORDER BY solved_count DESC, submission_count ASC, weighted_score DESC)`
  - `sort = weighted`：`RANK() OVER (ORDER BY weighted_score DESC, solved_count DESC, submission_count ASC)`
  - 筛选（`q` / `school`）在计算全站排名后应用，确保**搜索或按学院筛选时保留选手的全站真实名次**，同时单独计算 `my_row`（当前登录用户的全站排名行）。
- **人员过滤**：读取 `site.ranklist_exclude_staff`；为 `true` 时附加 `u.role = 'user'`。

### 5A.2 竞赛 Rating 算法与时间轴重算（`hgoj-domain::rating`）

采用经典、稳定且可复现的 **Codeforces / 多人 Elo 期望排名模型**（纯函数实现于 `backend/crates/domain/src/rating.rs`）：

1. **胜率与期望排名（Seed）**：
   - 参赛选手集合为该场 Rated 比赛中所有**正式（`!is_starred && !is_disqualified`）且至少有 1 次赛内提交**的选手（人数 `N >= 2`）。
   - 选手 `i` 战胜选手 `j` 的先验概率：
     $$P_{i,j} = \frac{1}{1 + 10^{(R_j - R_i)/400}}$$
   - 选手 `i` 的期望排名：`seed_i = 1 + Σ_{j != i} P_{j,i}`。
2. **目标排名与表现分（Performance Rating）**：
   - 实际排名采用并列最大名次归一化（`actual_rank_i`：若 2 人并列第 1，按 `1.5` 或标准最大名次 `2` 取中位；此处取并列区间的算术中位 `(rank_start + rank_end) / 2.0`，公平处理并列）。
   - 几何平均目标排名：`m_i = sqrt(seed_i * actual_rank_i)`。
   - 在区间 `[1, 4000]` 上通过二分查找求解满足 `1 + Σ_{j != i} 1 / (1 + 10^{(R_j - perf_i)/400}) == m_i` 的表现分 `perf_i`。
3. **平滑更新与零和防膨胀校准**：
   - 初始步长 `delta_i = round((perf_i - R_i) / 2.0)`。
   - 零和修正：`inc = -sum(delta_i) / N - 1`，令 `delta_i += inc`（并做小幅边界保护，如单场最小 Rating 不低于 `1`），防止长期通货膨胀。
   - `new_rating_i = max(1, R_i + delta_i)`。
4. **全时间轴事务重算（`recalculate_all_rated_contests`）**：
   - 管理员对某场已结束且已解榜的 `is_rated = true` 比赛点击「结算 / 重算 Rating」时：
     1. 校验 `contest.is_rated == true`、`now > contest.end_at` 且当前未封榜（`!is_contest_frozen`）；否则返回 `400 contest_not_eligible_for_rating`。
     2. 将该比赛标记为 `rating_calculated_at = now()`（若尚未标记）。
     3. 在单个 PostgreSQL 事务内：
        - 重置所有用户的 `rating = 1500, max_rating = 1500, rated_contest_count = 0`，清空 `user_rating_history`。
        - 按 `end_at ASC, id ASC` 顺序遍历全部 `is_rated = true AND rating_calculated_at IS NOT NULL` 的比赛。
        - 对每场比赛调用纯函数排名引擎（实时非封榜正式视角）得出最终名次，再调用 `calculate_contest_ratings` 依次更新内存中的用户 Rating 状态，批量写入 `user_rating_history` 与 `users`。
     4. 事务提交后主动失效 Redis 缓存（`hgoj:ranklist:*`）。
   - **优势**：无论管理员何时事后取消作弊者成绩（DQ）、补标打星或微调规则，重算结果永远严格可复现、零脏数据！

### 5A.3 全局榜缓存策略
- Redis 缓存键：`hgoj:ranklist:practice:{scope}:{sort}:{exclude_staff}` 与 `hgoj:ranklist:rating:{exclude_staff}`，TTL `15 秒`。
- 主动失效时机：结算/重算 Rating、修改站点设置 `ranklist_exclude_staff`、管理员禁用/启用用户或改角色时主动 `DEL`。

### 5.2 Redis 短 TTL 榜单缓存（`redis_bus.rs`）

- **缓存键**：`hgoj:scoreboard:{contest_id}:{view_bucket}`，其中 `view_bucket` 为：
  - `pub`（普通公开视角，自动随 `is_contest_frozen` 变化时可附带 `:f` / `:u` 区分，即 `pub:f`、`pub:u`、`mgr:live`）
- **TTL**：`3 秒`（高并发校赛下 500 人每 15s 自动刷新，DB QPS 从 ~35 降至 ~0.3，延迟 ≤ 3s）。
- **主动失效**：在以下写操作成功时调用 `redis.invalidate_scoreboard(contest_id)`（批量 `DEL` 该比赛所有分桶键）：
  - `PATCH /api/v1/admin/contests/{id}`（修改规则/时间/封榜时长）
  - `PUT /api/v1/admin/contests/{id}/problems`（改赛题/分值/气球）
  - `POST /api/v1/admin/contests/{id}/unfreeze` & `/refreeze`
  - `PUT` / `DELETE /api/v1/admin/contests/{id}/participants/{user_id}`
  - `POST /api/v1/admin/rejudge`（当重判涉及该比赛时）
- **过滤在内存中执行**：缓存存放该比赛完整计算后的 `ScoreboardResponse`，当请求带 `q` / `school` / `official_only` 时，在 API 层从完整结果快速提取 `my_row` 并过滤 `rows`，保证「全场正式排名」与「我的排名」永远准确且不产生缓存碎片。

---

## 6. API 契约变更

所有变更通过 `utoipa` 声明并在 `backend/crates/api/src/openapi.rs` 注册，运行 `./scripts/export-openapi.sh` 自动同步 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。

### 6.1 扩展现有结构（全部向后兼容）

1. **`ContestRow`** 新增字段：
   - `rule_config: ContestRuleConfig`
   - `unfrozen_at: Option<DateTime<Utc>>`
   - `is_rated: bool`
   - `rating_calculated_at: Option<DateTime<Utc>>`
2. **`CreateContestRequest` & `UpdateContestRequest`** 新增可选字段：
   - `rule_config: Option<ContestRuleConfig>`（创建时不传则按 `scoring_rule` 写入默认配置；更新时不传保持不变，传入则完整校验并保存）
   - `is_rated: Option<bool>`（仅 `Admin` 可设为 `true`，`Teacher` 尝试设为 `true` 时返回 `403 forbidden`）
3. **`ContestProblemRow` & `ContestProblemAssignment`** 新增字段：
   - `score: i32`（`ContestProblemAssignment` 中 `#[serde(default = "default_problem_score")]` 默认 `100`）
   - `balloon_color: Option<String>`（`#[serde(default)]`）
4. **`ScoreboardQuery`（新增 `GET /api/v1/contests/{id}/scoreboard` 与 `/scoreboard/export` 查询参数）**：
   - `q: Option<String>`（搜索用户名/昵称/学校）
   - `school: Option<String>`（按学校精确筛选）
   - `official_only: Option<bool>`（隐藏打星选手）
   - `view: Option<String>`（`"live" | "frozen"`，仅对管理员/创建教师生效）
5. **`ScoreboardProblemCell`** 扩展：
   - 保留 `label`, `problem_id`, `solved`, `first_blood`, `ac_time_min`, `wrong_attempts`, `score`
   - 新增 `ac_time_sec: Option<i64>`, `pending_attempts: i32`, `max_score: i32`, `attempt_count: i32`
6. **`ScoreboardRow`** 扩展：
   - 保留 `rank`（正式选手 1-based 支持并列；打星/DQ 为 `0`）, `user_id`, `username`, `nickname`, `school`, `solved_count`, `penalty_min`, `total_score`, `problems`
   - 新增 `penalty_sec: i64`, `finish_time_sec: Option<i64>`, `medal: Option<MedalKind>`, `is_starred: bool`, `is_disqualified: bool`, `remark: Option<String>`（仅管理员可见 `remark`）
7. **`ScoreboardResponse`** 扩展：
   - 保留 `contest_id`, `scoring_rule`, `is_frozen`, `server_time`, `problems`, `rows`
   - 新增 `rule_config: ContestRuleConfig`, `scoreboard_hidden: bool`, `freeze_at: Option<DateTime<Utc>>`, `unfrozen_at: Option<DateTime<Utc>>`, `is_manager_live_view: bool`, `total_official_count: i32`, `medal_cutoffs: Option<MedalCutoffs>`, `problem_stats: Vec<ScoreboardProblemStat>`, `my_row: Option<ScoreboardRow>`, `schools: Vec<String>`
8. **`SubmissionSummary` & `SubmissionDetail`** 扩展：
   - 新增 `#[serde(default)] pub is_masked: bool`（标识因封榜或传统 OI 赛中隐藏而脱敏）
9. **`PublicUserProfile`** 扩展：
   - 新增 `rating: i32`、`max_rating: i32`、`rated_contest_count: i32`、`global_solved_rank: Option<i32>`、`global_rating_rank: Option<i32>`
10. **`SiteSettings` & `UpdateSiteSettingsRequest`** 扩展：
   - 新增 `#[serde(default)] pub ranklist_exclude_staff: bool`（默认 `false`）

### 6.2 新增公开与管理接口

#### 公开全局排行榜接口
| 方法与路径 | 说明 | 查询参数 / 响应 |
| --- | --- | --- |
| `GET /api/v1/ranklist/practice` | 全站刷题排行榜（严格过滤隐藏题） | `scope=all\|day\|week\|month\|year`, `sort=solved\|weighted`, `q`, `school`, `page`, `page_size` → `PracticeRanklistResponse`（含 `items`, `total`, `page`, `page_size`, `my_row`, `schools`） |
| `GET /api/v1/ranklist/rating` | 全站竞赛 Rating 排行榜 | `q`, `school`, `page`, `page_size` → `RatingRanklistResponse`（含 `items`, `total`, `page`, `page_size`, `my_row`, `schools`） |
| `GET /api/v1/users/{id}/rating-history` | 指定用户的 Rated 竞赛历史与 Rating 走势 | 无 → `Vec<UserRatingHistoryItem>`（含 `contest_id`, `contest_title`, `rank`, `old_rating`, `new_rating`, `delta`, `calculated_at`） |

#### 管理接口（除注明仅 Admin 外，其余允许 Admin 或 `contest.created_by == me` 的 Teacher，均需 CSRF）
| 方法与路径 | 说明 | 请求体 / 响应 |
| --- | --- | --- |
| `POST /api/v1/admin/contests/{id}/unfreeze` | 手动一键正式解榜（写入 `unfrozen_at = now()` 并清缓存） | 无请求体 → `200 ContestRow` |
| `POST /api/v1/admin/contests/{id}/refreeze` | 清除手动解榜状态（`unfrozen_at = null` 并清缓存） | 无请求体 → `200 ContestRow` |
| `POST /api/v1/admin/contests/{id}/calculate-rating` | **仅 Admin**：结算/重算该场已结束且已解榜 Rated 比赛的全站 Rating（事务时间轴重放） | 无请求体 → `200 CalculateRatingResponse`（含 `contest_id`, `affected_users`, `recalculated_contests`, `calculated_at`） |
| `GET /api/v1/admin/contests/{id}/participants` | 列出本场比赛全部参赛者覆盖记录（打星 / DQ） | `200 Vec<ContestParticipantRow>` |
| `PUT /api/v1/admin/contests/{id}/participants/{user_id}` | 设置或更新某用户的打星 / 取消成绩状态及备注 | `{ is_starred, is_disqualified, remark }` → `200 ContestParticipantRow` |
| `DELETE /api/v1/admin/contests/{id}/participants/{user_id}` | 移除覆盖记录，恢复为普通正式选手 | `204 No Content` |

---

## 7. 前端架构与 UI 设计

### 7.1 新增与改造组件规划

```text
frontend/src/
├── constants/contestPresets.ts                  # 5 套规则预设模板、12 色默认气球色板、7 级 Rating 段位映射与时间格式化
├── components/
│   ├── RatingBadge.vue                          # 通用竞赛 Rating 段位色徽章与称号提示
│   ├── RatingChart.vue                          # 个人主页轻量纯 SVG Rating 走势折线图（含段位背景带与 hover 提示）
│   └── contest/
│       ├── ContestRuleEditor.vue                # 管理端规则配置组件（预设模板卡片 + 可折叠细项表单）
│       ├── ContestParticipantsDialog.vue        # 管理端参赛者打星 / DQ 管理弹窗（集成远程用户搜索）
│       ├── ContestRuleSummaryBar.vue            # 公开端规则摘要横幅 + 规则详情弹窗 + 奖牌图例
│       ├── ContestScoreboardTable.vue           # 专业赛内排行榜（我的排名置顶、筛选工具栏、气球/奖牌/汇总行/自适应列）
│       └── ScoreboardCellDrawer.vue             # 点击单元格弹出该选手该题提交记录抽屉
├── layouts/PublicLayout.vue                     # 顶部导航新增「排行榜（/ranklist）」入口
├── router/index.ts                              # 注册 /ranklist 公开路由
├── views/
│   ├── RanklistView.vue                         # 全站全局排行榜页（刷题总榜/周期榜 + 竞赛 Rating 榜双 Tab、我的排名置顶）
│   ├── UserProfileView.vue                      # 集成全站排名、Rating 段位徽章与 Rating 历史折线/表格
│   ├── ContestDetailView.vue                    # 集成新版规则摘要、赛内排行榜、单元格抽屉与管理员结算 Rating 入口
│   ├── ContestsView.vue                         # 列表页展示赛制徽章（ACM / LeetCode / OI）与 Rated 标识
│   └── admin/
│       ├── AdminContestsView.vue                # 集成规则编辑器、is_rated 开关、结算 Rating、赛题分值/气球与打星弹窗
│       └── AdminSettingsView.vue                # 新增「全局排行榜排除管理员与教师」开关
└── styles/theme.css                             # 新增金/银/铜牌、封榜 ?、OI 分数色阶与 7 级 Rating 段位亮/暗双主题变量
```

### 7.2 亮/暗双主题 CSS 变量规划（`frontend/src/styles/theme.css`）

- `--medal-gold` / `--medal-gold-bg`（琥珀金）
- `--medal-silver` / `--medal-silver-bg`（冷银灰）
- `--medal-bronze` / `--medal-bronze-bg`（古铜橙）
- `--cell-frozen` / `--cell-frozen-bg`（封榜/评测中 `?` 冰蓝）
- `--cell-partial-high` / `--cell-partial-mid` / `--cell-partial-low`（OI 得分率分档底色）
- `--rating-newbie` / `--rating-pupil` / `--rating-specialist` / `--rating-expert` / `--rating-cm` / `--rating-master` / `--rating-gm`（7 级 Rating 段位色）

### 7.3 国际化（i18n）规划

新增独立命名空间 `ranklist.ts`（`zh-CN` / `en-US`）并同步扩充 `nav.ts`、`profile.ts`、`contestDetail.ts`、`adminContests.ts`、`adminSettings.ts`、`contests.ts`、`status.ts` 与 `errors.ts`：
- 覆盖全部 5 套预设名称与描述、全部规则配置项标签与帮助说明、金/银/铜牌与打星/DQ 提示、封榜/解榜确认框、传统 OI 隐藏提示、全局刷题榜/Rating 榜、7 级段位称号与个人主页 Rating 走势。
- 严格遵循 `CONVENTIONS.md`（字面 `@` 转义为 `{'@'}`），提交前执行 `pnpm i18n:check`。

---

## 8. 存量兼容与升级影响分析

| 影响面 | 兼容性策略 |
| --- | --- |
| 存量 `contests` 数据 | `rule_config` 默认 `{}`，读取时按 `scoring_rule`（`acm` / `oi`）自动补全经典默认值，零数据迁移风险 |
| 存量 `contest_problems` 数据 | `score` 默认 `100`，`balloon_color` 默认 `NULL`（按序号回退内置色板） |
| 既有 API 调用方 | `CreateContestRequest` / `UpdateContestRequest` / `SetContestProblemsRequest` 新字段全部可选；`ScoreboardResponse` 保留全部旧字段名与类型 |
| 既有 E2E 脚本（`e2e-smoke.sh`、`full-compose-test.sh`） | `exclude_managers_from_rank` 默认 `false`，`solved_count` / `first_blood` / `penalty_min` 等断言 100% 保持通过 |
| 历史提交与重判 | 规则调整即时作用于排行榜重算，无需对历史提交执行重判；重判完成后自动失效榜单缓存 |
