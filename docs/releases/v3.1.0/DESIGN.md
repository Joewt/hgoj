# HGOJ v3.1.0 技术设计文档（DESIGN）— 题库分类、题单与刷题体验升级

> **版本与状态**：`v3.1.0`（规划中 · 方案 C 长远统一版 + 4 级难度体系）  
> **配套需求文档**：[`PRD.md`](PRD.md) ｜ **全局变更日志**：[`CHANGELOG.md`](../../../CHANGELOG.md)  
> **适用基线**：HGOJ v3（Rust `axum` + `sqlx` + PostgreSQL 18 + Redis 7 + Vue 3 + Element Plus）  
> **参考文档**：[`v3-spec-api-rbac-ui.md`](../../v3-spec-api-rbac-ui.md)、[`greenfield-rust-postgres-vue-plan.md`](../../greenfield-rust-postgres-vue-plan.md)  
> **交互标杆**：LeetCode 题库（`leetcode.cn/problemset/`）+ 高校教学与 ACM 集训场景（洛谷 / HydroOJ）

---

## 1. 背景与现状诊断

当前 HGOJ v3 已完成判题核心、竞赛、自定义测试运行、代码查重与分布式判题集群控制面，但题库页仍停留在早期平铺列表形态：

1. **数据库层**（`backend/migrations/0001_init.sql`）：
   - `problems` 表仅包含 `source text` 纯文本字段，缺少结构化的 **难度**、**题库分区**、**算法标签** 与 **题单** 模型。
   - `scripts/seed-problem-bank.py` 内置的 33 道经典算法题虽然在 `source` 中写了如 `HGOJ 经典题库 / 动态规划·背包` 的文本线索，但无法结构化检索，列表接口也未返回。
2. **后端查询与性能层**（`backend/crates/db/src/problems.rs`、`backend/crates/api/src/routes/problems.rs`）：
   - `GET /api/v1/problems` 仅支持 `q`（标题/题号模糊搜索）与分页，无法按难度、算法标签、题库分区、做题状态或题单筛选，也不支持多维排序与“随机一题”。
   - 列表查询对每行执行两次 `EXISTS (SELECT 1 FROM submissions ...)` 计算 `user_status`，当后续需要“按做题状态筛选”或“个人各难度进度统计”且提交量达到十万级以上时，会触发 `submissions` 扫描瓶颈。
3. **前端体验层**（`frontend/src/views/ProblemListView.vue`、`frontend/src/views/admin/AdminProblemsView.vue`）：
   - 题库首页缺少引导路径（专题题单）、标签云、多维筛选栏、难度可视化徽章、防剧透开关与个人刷题进度仪表盘。
   - 后台题目管理缺少难度/标签维护与批量打标工具，后续通过 FPS XML 批量导入题目后维护成本高。

### 1.1 长远设计目标

按 **30 题 → 3000+ 题、百万级提交、多学期课程教学 + 校赛/ACM 集训并存** 的 3–5 年演进规模设计，遵循以下原则：

- **正交解耦**：题库分区、算法标签、题单/收藏夹、原题来源四者职责清晰不混用。
- **统一抽象**：官方专题题单、教师课程题单、学生个人收藏夹/自定义题单复用同一套 `problem_lists` 模型。
- **无痛扩展**：难度采用稀疏整数编码（保留未评定兜底），支持未来任意插档或叠加精细 Rating。
- **查询高性能**：引入 `user_problem_status` 聚合表与 `pg_trgm` 索引，保障状态筛选与进度统计毫秒级响应。
- **安全不泄题**：隐藏题（`is_visible = false`）在所有公开计数、标签云、题单、统计与随机抽题中严格过滤。

---

## 2. 核心领域模型

### 2.1 难度体系：未评定 + 4 级（稀疏整数编码）

高校 OJ 同时服务大一编程入门生与 ACM/蓝桥杯竞赛选手，相比 LeetCode 的 3 级（简单/中等/困难），增设 **入门** 档能有效降低新生门槛；同时保留 **未评定** 档作为 FPS 批量导入或新建题目的默认兜底值。

**禁止使用 PostgreSQL `ENUM` 写死难度**，改用 `smallint` 稀疏数值（间隔 100），天然支持排序与未来无迁移插档（例如未来新增 `350 = 提高` 或 `500 = 进阶/省选`）：

| 存储值 (`difficulty`) | 语义编码 (`difficulty_code`) | 中文名称 | 适用题目定位 | 亮色/暗色徽章主色建议 |
| :---: | :---: | :---: | --- | --- |
| `0` | `unrated` | 未评定 | 新建未分级或 FPS 批量导入待整理题目 | 中性灰 (`#64748b` / `#94a3b8`) |
| `100` | `intro` | 入门 | 语法基础、简单枚举、基础模拟、一维前缀和/差分 | 青蓝 (`#0284c7` / `#38bdf8`) |
| `200` | `easy` | 简单 | 基础二分、贪心、基础数论、栈队列、入门线性 DP | 翠绿 (`#16a34a` / `#4ade80`) |
| `300` | `medium` | 中等 | 经典背包/LIS/LCS、单调栈/队列、BFS/回溯、并查集、最短路/MST | 琥珀橙 (`#d97706` / `#fbbf24`) |
| `400` | `hard` | 困难 | 树状数组/线段树、区间 DP、KMP/高级字符串、矩阵快速幂、复杂图论与几何 | 玫红 (`#dc2626` / `#f87171`) |

> **长远扩展位**：`problems` 表可预留 `rating smallint NULL`（如 `800..3500` 的精细难度分），Phase 1 不强制展示，后续需要接入竞赛 Rating 体系时无需破坏现有字段。

---

### 2.2 正交四维分类架构

```text
                        ┌─────────────────────────────────────────┐
                        │              Problem (题目)              │
                        │  difficulty (smallint)  |  source (text) │
                        └───────┬─────────────┬─────────────┬─────┘
                                │ N:1         │ M:N         │ M:N (带顺序与分组)
                                ▼             ▼             ▼
                  ┌──────────────────┐ ┌──────────────┐ ┌────────────────────────┐
                  │  problem_banks   │ │     tags     │ │     problem_lists      │
                  │    (题库分区)     │ │  (算法标签)   │ │  (统一题单与收藏夹)     │
                  ├──────────────────┤ ├──────────────┤ ├────────────────────────┤
                  │ • 主题库          │ │ 两层扁平分组： │ │ kind:                  │
                  │ • 入门与课程      │ │ group_name → │ │ • official (官方专题)   │
                  │ • 竞赛真题        │ │ tag          │ │ • course   (课程题单)   │
                  └──────────────────┘ └──────────────┘ │ • personal (收藏/自建)  │
                                                        └────────────────────────┘
```

各维度职责边界严格约定如下：

1. **题库分区（`problem_banks`，每题归属 1 个分区）**
   - 回答**“这道题属于哪块主业务库”**。
   - 数量少而稳定（初始 3 个，可由 Admin 在后台微调），呈现在题库页最顶部作为一级 Tab：
     - `main`：**主题库**（综合算法与数据结构题库，默认分区）
     - `intro`：**入门与课程**（程序设计基础、数据结构课程实验、语法入门）
     - `contest`：**竞赛真题**（校赛、蓝桥杯、省赛/ACM 选拔赛归档题）
2. **算法标签（`tags` + `problem_tags`，多对多）**
   - 回答**“这道题考察什么算法/知识点”**。
   - 采用 **两层扁平分组**（`group_name` → `tag`），不引入无限级树形分类（避免一题多知识点归属冲突）。
   - 支持后台动态增删改，标签展示支持 **防剧透开关**（前端一键隐藏标签与难度）。
3. **统一题单（`problem_lists` + `problem_list_items`，多对多有序）**
   - 回答**“按什么路径刷题 / 如何归集题目”**。
   - 通过 `kind` 与 `visibility` 统一三类业务：
     - `official`（官方精选专题）：展示在题库顶部卡片区（类似 LeetCode Study Plans / Hot 100），支持封面配色、简短描述、章节小标题（`section_title`）与排序。
     - `course`（课程/集训题单）：预留给 Teacher / Admin 编排学期实验或集训队专项训练（Phase 2 可直接挂接班级完成率看板）。
     - `personal`（个人收藏夹 / 自定义题单）：每位用户首次点击星标收藏时自动幂等创建默认收藏夹（`is_default_favorite = true`，如“我的收藏”），并允许自建多个自定义题单（如“待二刷”“易错题”），可设为私有或公开链接分享。
4. **原题来源（保留 `problems.source`）**
   - 回答**“这道题源自哪场比赛、教材或平台”**（如 `2025 湖南工学院校赛 A 题`、`HGOJ 经典题库`），保持轻量文本并纳入搜索范围，与 FPS 1.1/1.2 XML 导入导出完全兼容。

---

### 2.3 用户做题状态聚合（`user_problem_status`）

为解决列表状态筛选与个人各难度进度统计的性能问题，新增用户-题目聚合状态表 `user_problem_status`：

- 主键：`(user_id, problem_id)`
- 状态值：`status` 取 `'attempted' | 'solved'`（无记录即 `'todo'` / `'none'`）
- 统计字段：`attempt_count int`、`first_ac_at timestamptz`、`last_submitted_at timestamptz`

#### 强一致性维护契约（避免状态漂移）

| 触发事件 | 代码位置 | 更新逻辑 |
| --- | --- | --- |
| 历史数据初始化 | `0004_problem_taxonomy.sql` | 迁移执行时从 `submissions` 按 `(user_id, problem_id)` 一次性聚合回填 |
| 用户新提交 | `db::submissions::create_submission` | 同事务 `INSERT ... ON CONFLICT (user_id, problem_id) DO UPDATE`：若不存在则插入 `'attempted'`，`attempt_count + 1`，更新 `last_submitted_at`（若已是 `'solved'` 保持 `'solved'`） |
| 判题完成回写 | `db::submissions::finish_submission` | 同事务：若 `result == Accepted`，置 `status = 'solved'` 且 `first_ac_at = COALESCE(first_ac_at, now())`；否则确保至少为 `'attempted'` |
| 管理员重判 | `db::submissions::rejudge_by_scope` 及重判完成 | 重判完成后（或对受影响题目/提交对应的 `(user_id, problem_id)` 集合）按 `submissions` 实际记录重算 `status` 与 `first_ac_at`，防止原 AC 变 WA 后仍错误显示已通过 |
| 题目/用户删除 | 外键 `ON DELETE CASCADE` | 自动级联清理 |

---

## 3. PostgreSQL Schema 与 Migration 设计

新增迁移文件：`backend/migrations/0004_problem_taxonomy.sql`。

```sql
-- HGOJ v3.1 migration: Problem Banks, 4-Level Difficulty, Tags, Unified Problem Lists,
-- and User Problem Status Aggregation.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- 1. Problem Banks (题库分区)
CREATE TABLE IF NOT EXISTS problem_banks (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  slug        text NOT NULL UNIQUE,
  name        text NOT NULL,
  description text NOT NULL DEFAULT '',
  sort_order  int  NOT NULL DEFAULT 0,
  is_visible  boolean NOT NULL DEFAULT true,
  created_at  timestamptz NOT NULL DEFAULT now()
);

INSERT INTO problem_banks (slug, name, description, sort_order) VALUES
  ('main',    '主题库',     '综合算法与数据结构练习题库', 10),
  ('intro',   '入门与课程', '编程入门、语法基础与课程实验题', 20),
  ('contest', '竞赛真题',   '校赛、蓝桥杯与算法竞赛归档真题', 30)
ON CONFLICT (slug) DO NOTHING;

-- 2. Extend problems with sparse difficulty & bank_id
ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS difficulty smallint NOT NULL DEFAULT 0
    CHECK (difficulty BETWEEN 0 AND 1000),
  ADD COLUMN IF NOT EXISTS bank_id bigint REFERENCES problem_banks(id) ON DELETE SET NULL;

-- Backfill existing problems into default 'main' bank
UPDATE problems
SET bank_id = (SELECT id FROM problem_banks WHERE slug = 'main')
WHERE bank_id IS NULL;

CREATE INDEX IF NOT EXISTS problems_visible_bank_diff_idx
  ON problems (bank_id, difficulty, id ASC)
  WHERE is_visible = true;

CREATE INDEX IF NOT EXISTS problems_title_trgm_idx
  ON problems USING gin (title gin_trgm_ops);

CREATE INDEX IF NOT EXISTS problems_source_trgm_idx
  ON problems USING gin (source gin_trgm_ops)
  WHERE source IS NOT NULL;

-- 3. Algorithm / Topic Tags (两层扁平分组：group_name -> tag)
CREATE TABLE IF NOT EXISTS tags (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  slug        text NOT NULL UNIQUE,
  name        text NOT NULL UNIQUE,
  group_name  text NOT NULL DEFAULT '其他',
  color       text NOT NULL DEFAULT '#64748b',
  sort_order  int  NOT NULL DEFAULT 0,
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS problem_tags (
  problem_id bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  tag_id     bigint NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (problem_id, tag_id)
);
CREATE INDEX IF NOT EXISTS problem_tags_tag_idx ON problem_tags (tag_id, problem_id);

-- 4. Unified Problem Lists (官方专题 / 课程题单 / 个人收藏夹与自定义题单)
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'problem_list_kind') THEN
    CREATE TYPE problem_list_kind AS ENUM ('official', 'course', 'personal');
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'problem_list_visibility') THEN
    CREATE TYPE problem_list_visibility AS ENUM ('public', 'unlisted', 'private');
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS problem_lists (
  id                  bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  slug                text UNIQUE,
  title               text NOT NULL,
  description         text NOT NULL DEFAULT '',
  kind                problem_list_kind NOT NULL DEFAULT 'personal',
  visibility          problem_list_visibility NOT NULL DEFAULT 'private',
  owner_id            bigint REFERENCES users(id) ON DELETE CASCADE,
  is_default_favorite boolean NOT NULL DEFAULT false,
  is_featured         boolean NOT NULL DEFAULT false,
  cover_theme         text NOT NULL DEFAULT 'blue',
  sort_order          int  NOT NULL DEFAULT 0,
  created_at          timestamptz NOT NULL DEFAULT now(),
  updated_at          timestamptz NOT NULL DEFAULT now(),
  CHECK (kind <> 'personal' OR owner_id IS NOT NULL),
  CHECK (NOT is_default_favorite OR kind = 'personal')
);

CREATE UNIQUE INDEX IF NOT EXISTS problem_lists_user_default_fav_uidx
  ON problem_lists (owner_id)
  WHERE is_default_favorite = true;

CREATE INDEX IF NOT EXISTS problem_lists_kind_featured_idx
  ON problem_lists (kind, is_featured DESC, sort_order ASC, id ASC);

CREATE INDEX IF NOT EXISTS problem_lists_owner_idx
  ON problem_lists (owner_id, id DESC)
  WHERE owner_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS problem_list_items (
  list_id       bigint NOT NULL REFERENCES problem_lists(id) ON DELETE CASCADE,
  problem_id    bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  ordinal       int    NOT NULL DEFAULT 0,
  section_title text,
  note          text,
  added_at      timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (list_id, problem_id)
);
CREATE INDEX IF NOT EXISTS problem_list_items_order_idx
  ON problem_list_items (list_id, ordinal ASC, added_at ASC);
CREATE INDEX IF NOT EXISTS problem_list_items_problem_idx
  ON problem_list_items (problem_id);

-- 5. User Problem Status Aggregation (高速状态筛选与进度统计)
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'user_problem_solve_status') THEN
    CREATE TYPE user_problem_solve_status AS ENUM ('attempted', 'solved');
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS user_problem_status (
  user_id           bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  problem_id        bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  status            user_problem_solve_status NOT NULL,
  attempt_count     int NOT NULL DEFAULT 1 CHECK (attempt_count >= 1),
  first_ac_at       timestamptz,
  last_submitted_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, problem_id)
);

CREATE INDEX IF NOT EXISTS user_problem_status_user_status_idx
  ON user_problem_status (user_id, status, problem_id);

-- Backfill from existing submissions
INSERT INTO user_problem_status (user_id, problem_id, status, attempt_count, first_ac_at, last_submitted_at)
SELECT
  s.user_id,
  s.problem_id,
  CASE WHEN bool_or(s.result = 'accepted') THEN 'solved'::user_problem_solve_status
       ELSE 'attempted'::user_problem_solve_status
  END AS status,
  COUNT(*)::int AS attempt_count,
  MIN(COALESCE(s.judged_at, s.queued_at)) FILTER (WHERE s.result = 'accepted') AS first_ac_at,
  MAX(s.queued_at) AS last_submitted_at
FROM submissions s
GROUP BY s.user_id, s.problem_id
ON CONFLICT (user_id, problem_id) DO NOTHING;
```

### 3.1 预置标签分组与标准字典（初始 Seed）

| 分组 (`group_name`) | 预置标签 (`slug` / `name`) |
| --- | --- |
| **基础算法** | `simulation` 模拟、`enumeration` 枚举、`sorting` 排序、`prefix-sum` 前缀和、`difference` 差分、`binary-search` 二分、`greedy` 贪心、`divide-and-conquer` 分治、`two-pointers` 双指针、`high-precision` 高精度 |
| **数据结构** | `stack` 栈、`monotonic-stack` 单调栈、`monotonic-queue` 单调队列、`dsu` 并查集、`fenwick-tree` 树状数组、`segment-tree` 线段树、`heap` 堆/优先队列、`hash-table` 哈希表 |
| **动态规划** | `dp` 动态规划、`knapsack` 背包 DP、`interval-dp` 区间 DP、`sequence-dp` 序列 DP、`string-dp` 字符串 DP |
| **搜索** | `bfs` BFS、`dfs` DFS、`backtracking` 回溯 |
| **图论** | `graph` 图论、`shortest-path` 最短路、`mst` 最小生成树、`topo-sort` 拓扑排序 |
| **数学与数论** | `math` 数学、`number-theory` 数论、`prime-sieve` 素数筛、`fast-pow` 快速幂、`matrix` 矩阵加速 |
| **字符串与几何** | `string` 字符串、`kmp` KMP、`geometry` 计算几何 |

---

## 4. RBAC 权限矩阵与防泄题约束

沿用 [`v3-spec-api-rbac-ui.md`](../../v3-spec-api-rbac-ui.md) 的 4 类角色模型，新增资源权限定义如下：

| 操作 / 资源 | Guest | User | Teacher | Admin | 关键业务校验 |
| --- | :---: | :---: | :---: | :---: | --- |
| 浏览题库分区、标签列表与计数 | ✅ | ✅ | ✅ | ✅ | 非 Admin 仅统计 `problems.is_visible = true` 的题目 |
| 题库多维筛选 / 排序 / 随机一题 | ✅ | ✅ | ✅ | ✅ | Guest 传 `status` 筛选忽略或返回空；非 Admin 永远不返回隐藏题 |
| 查看个人难度进度统计 (`/problems/stats`) | 公开分布 | 本人进度 | 本人进度 | 本人进度 | Guest 返回各难度公开题总数（已通过为 0），登录态返回个人完成数 |
| 浏览公开官方/课程题单 | ✅ | ✅ | ✅ | ✅ | 题单内若混入隐藏题，非 Admin 自动过滤不展示且不计入总数 |
| 个人收藏（星标）& 自建个人题单 | ❌ | ✅ | ✅ | ✅ | 仅可修改/删除本人 `owner_id = me` 的 `personal` 题单；配额：每人 ≤ 20 个题单、单题单 ≤ 500 题 |
| 创建/维护课程题单 (`kind=course`) | ❌ | ❌ | 仅自建 | 全部 | Teacher 仅能管理 `owner_id = me` 的课程题单 |
| 官方专题题单 (`kind=official`) CRUD | ❌ | ❌ | ❌ | ✅ | 控制首页精选卡片展示与顺序 |
| 题库分区 / 标签 CRUD | ❌ | ❌ | ❌ | ✅ | 删除分区前将所属题 `bank_id` 迁回默认分区或置空；删除标签级联清理 `problem_tags` |
| 题目单题分类编辑 & **批量打标** | ❌ | ❌ | ❌ | ✅ | 单次批量操作上限 200 题，校验所有 `tag_id` / `bank_id` 存在性 |

> **隐藏题防泄题红线**：任何公开端点（`/problems`、`/problems/random`、`/problems/stats`、`/tags`、`/problem-banks`、`/problem-lists/{id}`）面向非 Admin 用户时，**必须强制附加 `p.is_visible = true` 过滤条件**，确保未开赛或私有赛的隐藏题不会通过标签计数、题单或随机抽题泄露。

---

## 5. HTTP API v1 契约设计

所有新增与变更接口均接入 `utoipa` OpenAPI 文档，并通过 `scripts/export-openapi.sh` 同步生成前端 TypeScript 类型（`frontend/src/api/schema.d.ts`）。

### 5.1 题库列表接口升级：`GET /api/v1/problems`

**Query 参数扩展**：

| 参数 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `q` | `string?` | — | 匹配题号（精确）、标题（模糊）、来源 `source`（模糊） |
| `bank` | `string?` | — | 题库分区 `slug`（如 `main` / `intro` / `contest`） |
| `difficulty` | `string?` | — | 逗号分隔的难度编码或数值，如 `intro,easy` 或 `100,200` |
| `tags` | `string?` | — | 逗号分隔的标签 `slug`，如 `dp,knapsack` |
| `tag_mode` | `string?` | `and` | 多标签匹配模式：`and`（同时包含，默认）或 `or`（任一包含） |
| `status` | `string?` | — | 仅登录有效：`todo`（未开始）/ `attempted`（尝试过）/ `solved`（已通过） |
| `list_id` | `i64?` | — | 仅返回指定题单内的题目（会校验题单可见权限） |
| `favorite_only` | `bool?` | `false` | 仅返回当前用户默认收藏夹中的题目 |
| `sort` | `string?` | `id` | 排序字段：`id` / `difficulty` / `ac_rate` / `submissions` / `accepted` |
| `order` | `string?` | `asc` | 排序方向：`asc` / `desc` |
| `page` / `page_size` | `i64` | `1 / 20` | 分页（`page_size` 上限 100） |

**响应项 `ProblemSummaryRow` 扩展字段**：

```json
{
  "id": 1001,
  "title": "0-1 背包问题",
  "difficulty": 300,
  "bank": { "id": 1, "slug": "main", "name": "主题库" },
  "tags": [
    { "id": 12, "slug": "dp", "name": "动态规划", "group_name": "动态规划", "color": "#7c3aed" },
    { "id": 13, "slug": "knapsack", "name": "背包 DP", "group_name": "动态规划", "color": "#8b5cf6" }
  ],
  "source": "HGOJ 经典题库 / 动态规划·背包",
  "time_limit_ms": 1000,
  "memory_limit_kb": 262144,
  "is_special_judge": false,
  "is_visible": true,
  "test_case_count": 8,
  "accepted_count": 42,
  "submission_count": 80,
  "user_status": "solved",
  "is_favorited": true
}
```

> 批量拉取 `tags` 时采用 **两段查询**（先查分页 `problem_ids`，再用 `WHERE problem_id = ANY($1)` 一次聚合 tags），避免多对多 `JOIN` 破坏分页与 `COUNT(*)` 准确性。

### 5.2 分类元信息、统计与随机一题

| 方法与路径 | 说明 | 核心返回 |
| --- | --- | --- |
| `GET /api/v1/problem-banks` | 获取所有可见题库分区及各分区公开题数 | `[{ id, slug, name, description, problem_count }]` |
| `GET /api/v1/tags?bank=` | 获取全部标签（按分组与排序）及当前分区下公开题数 | `[{ id, slug, name, group_name, color, problem_count }]` |
| `GET /api/v1/problems/random` | 复用 `/problems` 筛选参数随机返回 1 道题；支持 `exclude_solved=true`（默认） | `{ problem_id: i64 }`（无匹配时返回 `404`） |
| `GET /api/v1/problems/stats` | 获取当前用户刷题进度（支持按 `bank` 过滤） | `{ total_problems, solved_total, attempted_total, by_difficulty: [{ difficulty, total, solved, attempted }] }` |

### 5.3 统一题单与个人收藏夹

| 方法与路径 | 权限 | 说明 |
| --- | --- | --- |
| `GET /api/v1/problem-lists?kind=&featured=` | Guest+ | 浏览公开的官方专题 / 课程题单，或登录用户本人的 `personal` 题单；每项带 `problem_count` 与 `solved_count` |
| `GET /api/v1/problem-lists/{id}` | 按可见性 | 题单详情 + 有序题目列表（含 `ordinal`、`section_title`、`note`、难度、标签、`user_status`、`is_favorited`） |
| `POST /api/v1/problem-lists` | User+ | 创建题单（普通用户固定 `kind=personal`；Teacher 可建 `course`；Admin 可建任意 `kind`） |
| `PATCH /api/v1/problem-lists/{id}` | Owner / Admin | 编辑标题、描述、可见性、封面主题（不可删除/更改默认收藏夹的 `is_default_favorite` 标记） |
| `DELETE /api/v1/problem-lists/{id}` | Owner / Admin | 删除非默认收藏夹的题单 |
| `POST /api/v1/problem-lists/{id}/items` | Owner / Admin | 向题单批量添加题目 `[{ problem_id, section_title?, note? }]`（幂等去重） |
| `DELETE /api/v1/problem-lists/{id}/items/{problem_id}` | Owner / Admin | 从题单移除题目 |
| `PUT /api/v1/problem-lists/{id}/items/order` | Owner / Admin | 重排题单内题目顺序与章节标题 |
| `POST /api/v1/problems/{id}/favorite` | User+ | 一键收藏到默认收藏夹（若不存在默认收藏夹则自动创建），返回 `{ is_favorited: true, list_id }` |
| `DELETE /api/v1/problems/{id}/favorite` | User+ | 取消默认收藏夹中的收藏，返回 `{ is_favorited: false }` |

### 5.4 管理端接口扩展

| 方法与路径 | 权限 | 说明 |
| --- | --- | --- |
| `POST/PATCH/DELETE /api/v1/admin/problem-banks` | Admin | 题库分区增删改与排序 |
| `POST/PATCH/DELETE /api/v1/admin/tags` | Admin | 算法标签增删改、修改分组与配色 |
| `POST/PATCH /api/v1/admin/problems[/{id}]` | Admin | 扩展请求体，支持 `difficulty`、`bank_id`、`tag_ids: Vec<i64>` |
| `POST /api/v1/admin/problems/batch` | Admin | **批量分类打标**：传入 `problem_ids`（≤ 200），可选设置 `bank_id`、`difficulty`、`is_visible`、`add_tag_ids`、`remove_tag_ids`、`replace_tag_ids` |

---

## 6. 前端信息架构与交互设计

### 6.1 题库首页（`/problems` — `ProblemListView.vue`）

对标 LeetCode 经典两栏布局（桌面端左主区 ~75% + 右侧进度栏 ~25%，`< 1024px` 时右侧栏自动折叠至顶部）：

```text
┌────────────────────────────────────────────────────────────────────────────┐
│  题库分区 Tabs：[ 全部 (33) ]  [ 主题库 (25) ]  [ 入门与课程 (8) ]  [ 竞赛真题 ]  │
├─────────────────────────────────────────────────────┬──────────────────────┤
│  精选专题题单（横向 3–4 张紧凑卡片，点击进入 /lists/:id） │  我的刷题进度         │
│  ┌────────────┐ ┌────────────┐ ┌────────────┐       │  ╭───────╮           │
│  │ 新手入门10题│ │ 数据结构7题 │ │ 动态规划7题 │  ...  │  │ 12/33 │  入门 5/6  │
│  │ 进度 4/10  │ │ 进度 2/7   │ │ 进度 1/7   │       │  │ 已通过 │  简单 4/8  │
│  └────────────┘ └────────────┘ └────────────┘       │  ╰───────╯  中等 2/13 │
│                                                     │             困难 1/6  │
│  算法标签云（默认单行可折叠，带题数，支持多选 + AND/OR）│  [去刷未通过的题]     │
│  [动态规划 7] [数据结构 6] [数论 4] [图论 3] [展开▾] │                      │
├─────────────────────────────────────────────────────┤  我的题单 / 收藏      │
│  筛选栏：[难度▾] [状态▾] [排序▾] [仅看收藏]           │  ★ 我的收藏 (5)      │
│          [搜索题号/标题/来源...] [🎲 随机一题]       │  📑 待二刷 (3)       │
│          已选条件 Chips ×  [清空]   [👁 隐藏标签]    │  [+ 新建题单]        │
├─────────────────────────────────────────────────────┤                      │
│  状态 | #  | 题目 & 标签 (可隐藏)  | 难度 | 通过率 | ★│                      │
│  ✓   | 1  | 水仙花数 [枚举][模拟] | 入门 | 68.2% | ★│                      │
│  ⚠   | 21 | 0-1 背包 [DP][背包]  | 中等 | 41.5% | ☆│                      │
│  -   | 31 | 树状数组 [树状数组]   | 困难 | 28.0% | ☆│                      │
│  ...                                 [< 1 2 >]      │                      │
└─────────────────────────────────────────────────────┴──────────────────────┘
```

**关键交互细节**：
1. **URL Query 双向同步**：`bank`、`difficulty`、`tags`、`tag_mode`、`status`、`sort`、`order`、`q`、`page` 全部同步到路由 query，刷新页面、浏览器回退或分享链接不会丢失筛选条件。
2. **防剧透开关（`hgoj_hide_tags` 存 `localStorage`）**：开启后隐藏表格中的算法标签列与题目详情页的标签区（可选同时隐藏难度），适合赛前模拟与盲刷。
3. **标签云交互**：
   - 默认单行展示最热门标签（右侧「展开全部」按 `group_name` 分组展开），选中标签高亮并置顶为已选 Chip。
   - 多选 ≥ 2 个标签时显示 `AND / OR` 轻量切换胶囊（默认 `AND`）。
4. **一键随机一题**：在当前筛选范围内调用 `/api/v1/problems/random?exclude_solved=true`，若当前筛选已全 AC 则提示并可选允许抽已做题。

### 6.2 题单广场与题单详情页（`/lists`、`/lists/:id`）

- 新增前端路由：
  - `/lists`（`ProblemListsView.vue`）：分 Tab 浏览 **精选专题** / **课程题单** / **我的题单与收藏**，支持新建自定义题单。
  - `/lists/:id`（`ProblemListDetailView.vue`）：展示题单标题、说明、整体完成度进度条、按 `section_title` 分组展示的有序题目表格（含做题状态、难度、通过率、题单备注），Owner/Admin 可直接在页内调整顺序、添加/移除题目。
- 顶部导航栏（`PublicLayout.vue`）：可在「题库」旁新增「题单」入口，或作为题库内快速切换入口。

### 6.3 题目详情页增强（`ProblemDetailView.vue`）

- 题面头部新增元信息栏：**题库分区胶囊** + **难度彩色徽章** + **来源** + **收藏星标按钮** + **「加入题单」下拉弹窗**。
- 题面底部（或头部折叠区）展示 **算法标签**：当防剧透开关开启时，显示「点击查看算法标签」折叠提示，避免一进题就剧透解法。

### 6.4 管理后台升级

1. **`AdminProblemsView.vue`**：
   - 顶部增加按分区、难度、标签筛选。
   - 表格新增勾选列，选中 ≥ 1 行时弹出**批量操作工具栏**（批量改分区 / 批量设难度 / 批量追加或移除标签 / 批量上下架）。
   - 创建/编辑题目弹窗新增「所属分区」「难度分级」「算法标签多选（按分组下拉）」。
2. **新增 `AdminTaxonomyView.vue`（`/admin/taxonomy`，标签与分区管理）**：
   - 左侧管理题库分区（增删改、排序），右侧管理算法标签（按分组展示、编辑颜色与名称、查看关联题数）。
3. **新增 `AdminProblemListsView.vue`（`/admin/problem-lists`，专题与课程题单管理）**：
   - 管理员维护官方专题题单（是否首页推荐 `is_featured`、封面色、排序、编排题目与章节）；教师维护自己创建的 `course` 题单。

---

## 7. 存量 33 道经典种子题迁移映射表

升级 `scripts/seed-problem-bank.py`（同时提供幂等 SQL/脚本回填已有库中的 33 题），让部署后开箱即拥有完整的分区、4 级难度、算法标签和 4 套官方精选专题题单：

### 7.1 33 题分类与难度映射

| # | 题目 | 题库分区 | 4 级难度 | 算法标签 (`slug`) |
| :-: | --- | --- | :-: | --- |
| 1 | 水仙花数 | `intro` 入门与课程 | `100` 入门 | `enumeration`, `simulation` |
| 2 | 回文字符串判断 | `intro` 入门与课程 | `100` 入门 | `string`, `two-pointers` |
| 3 | 高精度大整数加法 | `intro` 入门与课程 | `100` 入门 | `simulation`, `high-precision` |
| 4 | 最大公约数与最小公倍数 | `intro` 入门与课程 | `100` 入门 | `math`, `number-theory` |
| 5 | 素数个数统计（筛法） | `main` 主题库 | `200` 简单 | `math`, `number-theory`, `prime-sieve` |
| 6 | 快速幂取模 | `main` 主题库 | `200` 简单 | `math`, `number-theory`, `fast-pow` |
| 7 | 斐波那契数列（矩阵快速幂） | `main` 主题库 | `400` 困难 | `math`, `fast-pow`, `matrix` |
| 8 | 静态区间和查询（前缀和） | `intro` 入门与课程 | `100` 入门 | `prefix-sum` |
| 9 | 批量区间加（一维差分） | `intro` 入门与课程 | `100` 入门 | `difference`, `prefix-sum` |
| 10 | 有序数组二分查找范围 | `intro` 入门与课程 | `200` 简单 | `binary-search` |
| 11 | 砍树（二分答案） | `main` 主题库 | `200` 简单 | `binary-search`, `greedy` |
| 12 | 合并重叠区间 | `main` 主题库 | `200` 简单 | `sorting`, `simulation` |
| 13 | 最多不相交活动安排 | `main` 主题库 | `200` 简单 | `greedy`, `sorting` |
| 14 | 最大连续子段和 | `main` 主题库 | `200` 简单 | `dp`, `sequence-dp` |
| 15 | 逆序对统计 | `main` 主题库 | `300` 中等 | `divide-and-conquer`, `sorting` |
| 16 | 合法括号序列判断 | `intro` 入门与课程 | `100` 入门 | `stack`, `string` |
| 17 | 单调栈模板（右侧首个更大元素） | `main` 主题库 | `300` 中等 | `stack`, `monotonic-stack` |
| 18 | 滑动窗口最大值（单调队列） | `main` 主题库 | `300` 中等 | `monotonic-queue` |
| 19 | 迷宫最短路径（BFS） | `main` 主题库 | `200` 简单 | `bfs`, `graph` |
| 20 | N 皇后问题方案数 | `main` 主题库 | `300` 中等 | `dfs`, `backtracking` |
| 21 | 0-1 背包问题 | `main` 主题库 | `300` 中等 | `dp`, `knapsack` |
| 22 | 完全背包问题 | `main` 主题库 | `300` 中等 | `dp`, `knapsack` |
| 23 | 最长严格上升子序列（LIS） | `main` 主题库 | `300` 中等 | `dp`, `sequence-dp`, `binary-search` |
| 24 | 最长公共子序列（LCS） | `main` 主题库 | `300` 中等 | `dp`, `string-dp` |
| 25 | 字符串编辑距离 | `main` 主题库 | `300` 中等 | `dp`, `string-dp`, `string` |
| 26 | 石子合并（链式区间 DP） | `main` 主题库 | `400` 困难 | `dp`, `interval-dp`, `prefix-sum` |
| 27 | 并查集模板（动态连通性） | `main` 主题库 | `300` 中等 | `dsu`, `graph` |
| 28 | 单源最短路径（Dijkstra） | `main` 主题库 | `300` 中等 | `graph`, `shortest-path`, `heap` |
| 29 | 最小生成树（Kruskal） | `main` 主题库 | `300` 中等 | `graph`, `mst`, `dsu`, `sorting` |
| 30 | 字典序最小拓扑排序 | `main` 主题库 | `300` 中等 | `graph`, `topo-sort`, `heap` |
| 31 | 树状数组（单点修改与区间查询） | `main` 主题库 | `400` 困难 | `fenwick-tree` |
| 32 | KMP 字符串模式匹配 | `main` 主题库 | `400` 困难 | `string`, `kmp` |
| 33 | 海伦公式求三角形面积（Special Judge） | `main` 主题库 | `200` 简单 | `geometry`, `math` |

> 难度分布统计：入门 7 题 / 简单 9 题 / 中等 13 题 / 困难 4 题（呈合理的金字塔过渡）。

### 7.2 预置 4 个官方精选专题题单（`kind = 'official', is_featured = true`）

1. **《新手入门必刷》**（`slug: beginner-essentials`，10 题）：水仙花数、回文字符串、高精度加法、GCD/LCM、前缀和、差分、二分查找范围、合法括号序列、合并区间、海伦公式。
2. **《数据结构核心模板》**（`slug: data-structures-core`，7 题）：合法括号序列、单调栈、单调队列、逆序对统计、并查集、树状数组、KMP 字符串匹配。
3. **《动态规划专项突破》**（`slug: dp-mastery`，7 题）：最大连续子段和、0-1 背包、完全背包、LIS、LCS、字符串编辑距离、石子合并。
4. **《图论、搜索与数论进阶》**（`slug: graph-search-math`，9 题）：迷宫 BFS、N 皇后、并查集、Dijkstra、Kruskal、拓扑排序、素数筛、快速幂、矩阵快速幂。

---

## 8. 分阶段实施路线与验收清单

### Phase 1：完整底座与核心闭环（推荐本次一次性实施）

1. **数据库层**：新增 `backend/migrations/0004_problem_taxonomy.sql` 及对应 `hgoj-db` 模块（`problem_banks`、`tags`、`problem_lists`、`user_problem_status` 与升级后的 `problems` 查询）。
2. **状态一致性接线**：在 `create_submission`、`finish_submission`、`rejudge_by_scope` 中同步维护 `user_problem_status`。
3. **后端 API & OpenAPI**：实现第 5 节全部公开与管理端路由，更新 `openapi.rs` 并重新导出 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。
4. **前端页面**：
   - 重构 `ProblemListView.vue`（分区 Tab、专题卡片、标签云、筛选/排序/随机一题/防剧透、右侧进度与收藏侧栏、URL 同步）。
   - 新增 `ProblemListsView.vue` 与 `ProblemListDetailView.vue`。
   - 增强 `ProblemDetailView.vue`（难度、分区、可隐藏标签、收藏/加入题单）。
   - 升级 `AdminProblemsView.vue`（单题编辑 + 批量打标）并新增 `AdminTaxonomyView.vue`、`AdminProblemListsView.vue`。
5. **种子脚本与测试**：升级 `scripts/seed-problem-bank.py` 写入 33 题完整分类与 4 个精选专题；补充集成/E2E 验收用例。

### Phase 2：教学与运营深化（零 Schema 破坏）

- **教师课程题单看板**：基于 `problem_lists(kind='course')` + `user_problem_status` 统计选课/班级学生的题单完成矩阵。
- **错题自动归集视图**：基于 `user_problem_status(status='attempted')` 在题库或个人中心提供「历史未 AC 错题本」快捷入口。
- **FPS XML 扩展**：导入/导出时可选读写 `<difficulty>` 与 `<tag>` 扩展节点，未提供时默认落入 `difficulty=0`（未评定）。
- **高频计数缓存**：当公开题量超过 2000 题时，利用现有 Redis 7 对 `/tags` 与 `/problem-banks` 公开题数增加 60s 短缓存（后台变更时主动失效）。

### Phase 3：竞赛精细化（远期预留）

- 启用 `problems.rating`（如 `800–3500` 精细分）与难度区间滑块筛选。
- 支持学生对已 AC 题目提交难度/标签建议（管理员审核入库）。
- 基于用户已 AC 标签分布的薄弱知识点雷达图与下一题推荐。

### 验收标准（Definition of Done）

- [ ] **功能闭环**：分区切换、4 级难度筛选、多标签 AND/OR 筛选、做题状态筛选、多维排序、随机一题、防剧透开关、收藏与自定义题单、官方专题题单全部正常工作。
- [ ] **状态一致性**：新提交、判题 AC/WA、管理员重判后，`user_problem_status`、题库状态图标与右侧进度统计严格一致。
- [ ] **安全与防泄题**：隐藏题（`is_visible=false`）对未登录用户及普通用户不会出现在任何列表、标签计数、分区计数、题单、统计或随机抽题中。
- [ ] **管理效率**：后台支持单题编辑分类、标签/分区/题单维护以及多选题目批量打标。
- [ ] **类型与构建**：`cargo check` / `cargo test`、OpenAPI 导出、`pnpm type-check` / `pnpm build` 及种子脚本幂等运行全部通过。
