# HGOJ v3.23.0 技术设计：教学竞赛闭环与判题进阶

> **版本**：`v3.23.0`（MINOR） ｜ **日期**：2026-12-14
> **需求**：[PRD](PRD.md) ｜ **实施清单**：[TASKS](TASKS.md) ｜ **验收矩阵**：[ACCEPTANCE](ACCEPTANCE.md) ｜ 上一版：[v3.22.0](../v3.22.0/DESIGN.md)

---

## 1. 设计原则

- **迁移只增不改**：新增 `0021` – `0025`，历史迁移保持原样；所有脚本尽可能幂等。
- **单一事实源**：判题语言、枚举、OpenAPI 契约均在既有定义处扩展；前端 `schema.d.ts` 只由导出脚本生成。
- **受控例外最小化**：隐藏作业题只对「作业所属班级成员」开放，不扩大到管理员以外的任意路径。
- **统计隔离显式化**：虚拟提交相关查询逐条写 `virtual_round_id IS NULL`，由集成测试锁死。
- **先做高风险**：Subtask 计分第一，后续阶段复用其 `score / score_max` 语义。
- **不无关重构**：只改本版需求涉及的文件；文件 I/O、SSE、导入都在既有模式上扩展。

## 2. 数据模型

### 2.1 `0021_subtask_scoring.sql`

```sql
ALTER TYPE judge_result ADD VALUE IF NOT EXISTS 'partially_accepted';

CREATE TABLE IF NOT EXISTS problem_subtasks (
  problem_id bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  key        text   NOT NULL,
  ordinal    int    NOT NULL DEFAULT 0,
  points     int    NOT NULL CHECK (points > 0),
  depends_on text[] NOT NULL DEFAULT '{}',
  PRIMARY KEY (problem_id, key)
);

CREATE TABLE IF NOT EXISTS problem_subtask_cases (
  problem_id   bigint NOT NULL,
  subtask_key  text   NOT NULL,
  case_name    text   NOT NULL,
  PRIMARY KEY (problem_id, case_name),
  FOREIGN KEY (problem_id, subtask_key)
    REFERENCES problem_subtasks (problem_id, key) ON DELETE CASCADE
);

ALTER TABLE submissions
  ADD COLUMN IF NOT EXISTS score numeric(7,2),
  ADD COLUMN IF NOT EXISTS score_max int,
  ADD COLUMN IF NOT EXISTS subtask_scores jsonb;
```

校验在应用层完成：分值总和 > 0、依赖无环、启用的题目每个 `.in` 必须归属某组。

### 2.2 `0022_contest_clarifications.sql`

```sql
CREATE TABLE IF NOT EXISTS contest_clarifications (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  contest_id   bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  problem_id   bigint REFERENCES problems(id) ON DELETE SET NULL,
  label        text,
  asker_id     bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  question_md  text   NOT NULL,
  answer_md    text,
  answered_by  bigint REFERENCES users(id) ON DELETE SET NULL,
  answered_at  timestamptz,
  is_private   boolean NOT NULL DEFAULT false,
  is_withdrawn boolean NOT NULL DEFAULT false,
  created_at   timestamptz NOT NULL DEFAULT now(),
  updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS contest_clarifications_contest_idx
  ON contest_clarifications (contest_id, id DESC);
CREATE INDEX IF NOT EXISTS contest_clarifications_problem_idx
  ON contest_clarifications (contest_id, problem_id);
```

### 2.3 `0023_virtual_contest.sql`

```sql
CREATE TABLE IF NOT EXISTS contest_virtual_rounds (
  id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  contest_id    bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  created_by    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  start_at      timestamptz NOT NULL,
  end_at        timestamptz NOT NULL,
  join_deadline timestamptz NOT NULL,
  created_at    timestamptz NOT NULL DEFAULT now(),
  CHECK (end_at > start_at)
);

CREATE TABLE IF NOT EXISTS contest_virtual_members (
  round_id  bigint NOT NULL REFERENCES contest_virtual_rounds(id) ON DELETE CASCADE,
  user_id   bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  joined_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (round_id, user_id)
);

ALTER TABLE submissions
  ADD COLUMN IF NOT EXISTS virtual_round_id bigint
    REFERENCES contest_virtual_rounds(id) ON DELETE CASCADE;
CREATE INDEX IF NOT EXISTS submissions_virtual_round_idx
  ON submissions (virtual_round_id, id DESC) WHERE virtual_round_id IS NOT NULL;
```

### 2.4 `0024_class_homework.sql`

`class_groups`（`slug` citext 唯一、`owner_id`、`invite_code` 唯一、归档标记）、`class_members`（班级内 `student_no` 唯一）、`class_co_teachers`、`class_invite_links`、`class_homeworks`、`homework_problems`、`homework_extensions`，并为 `submissions` 增加 `homework_id`、`users` 增加 `owning_class_id`（`ON DELETE SET NULL`）。

### 2.5 `0025_testdata_model_solutions.sql`

`problem_model_solutions`（`(problem_id, tag)` 主键、`language_id`、`source`、`source_sha256`、`is_primary`）、`testdata_regen_jobs`（`status`、`dispatch_token`、`judge_worker`、`api_instance_id`、`judge_attempts`、`testdata_sha256`、输出 / 错误、时间戳）、`submissions.testdata_sha256`。

## 3. 阶段 1：Subtask 计分

### 3.1 协议

- `SubmissionDispatchPayload`：`scoring_mode: Option<ScoringMode>`（`acm | oi | leetcode | subtask` 由比赛规则或题目配置决定）、`subtasks: Vec<SubtaskSpec>`。
- `SubtaskSpec { key, points, depends_on, cases }`；`SubtaskResult { key, points, max_points, solved, depends_on_met }`。
- `SubmissionJudgeOutcome { score, score_max, subtasks }`。
- `JudgeCaseDetail` 增加 `subtask / points / max_points`（`serde(default)`，jsonb 向后兼容）。
- `JudgeResult::PartiallyAccepted` 仅用于展示，AC 计数仍按 `score == score_max`。

### 3.2 判题机

- `score_subtasks` 取代 `aggregate_pass_rate`：组内最小用例得分 × 组分数；依赖按拓扑排序，前置未满分则跳过并记 0；总分为各组和。
- 早退条件：非 subtask 模式且已失败；subtask 模式必须执行依赖满足的组。
- case 归属优先使用 payload 映射；无映射时用 `subtask_prefix` 兼容。
- `JUDGE_OI_MODE` 仍可读取，但仅在没有 payload 计分模式时作为回退。

### 3.3 DB 与 API

- `claim_next_submission` 联查 `problems` 子任务配置、`contest_problems.score` 与比赛 `scoring_rule`，组装 payload。
- `finish_submission` 写 `score / score_max / subtask_scores`，`score == score_max` 才执行 accepted 计数与状态更新。
- 重判重置新字段；`accepted_count` 重算使用 `result='accepted'` 且 `score = score_max`。
- `GET/PUT /api/v1/admin/problems/{id}/subtasks`；`GET .../testdata` 返回推断分组。

## 4. 阶段 2：赛中答疑

- Redis 通道 `hgoj:contest_events`，`ContestEvent { contest_id, kind, clarification_id, asker_id, is_private, server_time }`。
- `GET /api/v1/contests/{id}/clarifications/events`（SSE）按订阅者身份逐事件过滤私密内容。
- `GET /api/v1/contests/{id}/clarifications`：公开 + 本人私密 + 管理者全部。
- `POST`：CSRF、5 次 / 60 秒、仅赛中、题目必须属于该赛、Markdown ≤ 8 KiB。
- `PATCH .../{cid}`：管理者答复 / 改私密；提问者赛中撤回。
- 答复写 `notifications`（`dedupe_key = clarification_reply:{cid}`），动作登记 `audit/registry.rs`。

## 5. 阶段 3：虚拟参赛

- `ContestEffectiveWindow { start, end, freeze_at, is_virtual }`，`ContestVisibilityState::evaluate` 接受窗口覆盖。
- 所有 `contest.start_at / end_at` 判定点改为窗口参数：比赛详情、提交、题目读、评论、题解。
- 隔离清单（逐条写 `virtual_round_id IS NULL` 或显式排除）：提交创建 / 完成、判题积分与查重、正式榜单、Rating 重放、练习榜、查重、比赛重判、公开 Status、赛内提交 Tab、AC 积分早退。
- 接口：`POST /contests/{id}/virtual`、`POST /contests/{id}/virtual/{rid}/join`、`GET /contests/{id}/virtual`、`GET /contests/{id}/virtual/{rid}/scoreboard`（缓存键 `hgoj:vscoreboard:{rid}`）。
- 虚拟提交优先级 25；校验成员、局未结束、题目归属。

## 6. 阶段 4：班级与作业

- 权限：班级路由 `requiresTeacherOrAdmin`；所有权 `owner_id = me OR me IN class_co_teachers`。
- 建号：CSV 预览 + apply，用户名 `{slug}_{student_no}`，一次性凭据，复用批量建号密码逻辑。
- 入班：邀请码 / 邀请链接，幂等，记录班级级学号。
- 作业：CRUD、题目分值排序、个人延期；提交带 `homework_id`，以 `queued_at` 落在 `[start, effective_due]` 判定按时。
- 隐藏作业题：新增窄查询 `problem_visible_to_user`（可见 / 本人 / 作业班级成员 / Admin），公开列表 / 统计 / 随机 / 题单逐一补条件。
- 矩阵与导出：成员 × 题目状态；CSV UTF-8 BOM 流式。

## 7. 阶段 5：测资与标程

- 题目 CRUD 改 `require_teacher_or_admin` + `created_by = me`；测资、SPJ、子任务、标程、单文件、造数据、导入同规则。
- `GET/PUT/DELETE /admin/problems/{id}/testdata/files/{name}`：顶层 `.in/.out`、拒绝分隔符 / NUL / 符号链接；32 MiB / 256 MiB；`If-Match` 目录哈希，409。
- 写入：`BEGIN; SELECT 1 FROM problems WHERE id=$1 FOR UPDATE;` → 校验哈希 → UUID 临时文件 → fsync → rename → 重算哈希 → `update_testdata_metadata` → `COMMIT`；I/O 走 `spawn_blocking`。
- `TestDataInfoResponse` 增加 `testdata_sha256 / data_updated_at`；内部下载以 `.version` sidecar 为准。
- 标程 CRUD；`POST .../files/{name}/regenerate` 建任务并发 `DispatchHint`（priority 5）；判题新增 `DispatchTestdataRegen / TestdataRegenFinished`，输出上限 16 MiB；`POST .../regen/{job_id}/apply` 写 `.out`。

## 8. 阶段 6：题包导入

- 抽取 `packages.rs` 的 ZIP 安全读取为共享模块；`NormalizedImport` 统一题面、样例、限制、测资、checker、标程、资产与警告。
- `persist_imported_problem`：staging → 事务建题 → rename → 哈希 → 编译 checker（成功才置 SPJ）→ 保存标程。
- `POST /admin/problems/import/preview`：包暂存 `.imports/{token}.zip`（TTL），返回题 / 跳过 / 警告 / 包哈希。
- `POST /admin/problems/import/apply`：按 token 逐题事务 + staging，失败回滚该题并报告。
- Polygon：`problem.xml`、`tests/NN` + `NN.a`、`checkers/`、`solutions/`、`files/`；HTML → Markdown。
- Hydro：`problem.yaml`、`problem_zh.md`、`testdata/config.yaml`、`additional_file/`；`.ans → .out`；映射 subtasks 分值。
- 新依赖 `quick-xml` 与维护中的 YAML crate（取最新稳定版）；`testlib.h` 随仓库提供。

## 9. 前端结构

| 页面 / 组件 | 变更 |
|---|---|
| `TestcaseGrid.vue` | 按 subtask 分组、显示得分 / 满分 / 组状态 |
| `SubmissionDetailView.vue`、`SubmissionResultDrawer.vue` | 子任务汇总块 |
| `AdminProblemDataView.vue` | 子任务编辑器、文件表操作、CodeMirror 纯文本、标程与重造、冲突重载、重判提示 |
| `ContestDetailView.vue` | 答疑 Tab、虚拟角标 / 倒计时、隐藏答疑与讨论 |
| `ContestClarifications.vue` | 列表、提问、答复、广播 / 私密、未答复徽标 |
| `ProblemDetailView.vue` | 赛内提问入口、虚拟提交带 `virtual_round_id`、作业提交带 `homework_id` |
| `AdminClassesView.vue`、`ClassesView.vue`、`ClassDetailView.vue` | 班级、名单、作业、矩阵、导出、邀请、协作者 |
| `ContestsView.vue` | 已结束比赛「开虚拟局」与局列表 |
| `CodeEditor.vue` | 新增 `text` 纯文本语言模式 |

新增 i18n 命名空间 `classes`、`homework`；`contestDetail` / `submission` / `adminProblemData` / `contests` / `errors` 中英同步。

## 10. 关键风险与缓解

1. 判题协议不向后兼容：发布说明写明判题节点需同批升级；payload 字段用 `Option` / 默认值降低误读。
2. `JUDGE_OI_MODE` 行为变更：保留一个版本兼容读取，仅当 payload 缺失时生效。
3. `PartiallyAccepted` 影响 `result == Accepted` 的统计：逐处改为 `score == score_max` / 既有语义不变。
4. 虚拟提交污染：11 处显式排除 + 集成测试。
5. 测资多副本一致性：行锁 + 哈希 + sidecar + `If-Match`；并发冲突返回 409。
6. 防泄题例外：成员 + 作业归属的窄查询，公开列表 / 搜索 / 随机题逐一验证。
7. Teacher 建题权：所有题目写接口补 `created_by = me` 所有权校验；重判仍 Admin。
8. 导入攻击面：ZIP 条目数 / 解压总量 / 单文件上限、拒绝绝对路径与 `..`、HTML 转 Markdown 后仍走安全渲染。
9. SSE 私密答疑：逐订阅者过滤，禁止按 `contest_id` 广播私密事件。
