# HGOJ v3.2.0 技术设计（DESIGN）— 可搜索实体选择器与大数据量远程检索

> **需求文档**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`docs/v3-spec-api-rbac-ui.md`](../../v3-spec-api-rbac-ui.md) · [`v3.1.1 DESIGN`](../v3.1.1/DESIGN.md) · [`frontend/src/i18n/CONVENTIONS.md`](../../../frontend/src/i18n/CONVENTIONS.md)

---

## 1. 现状与瓶颈分析

| 页面 | 当前实现 | 对应后端接口 | 现状缺口 |
| --- | --- | --- | --- |
| `AdminContestsView.vue` | `<el-input-number v-model="item.problem_id" />` | `GET /api/v1/admin/problems`（仅 Admin）<br>`GET /api/v1/problems`（公开） | 题目搜索已有 `q`，但前端未接入选择器；Teacher 需走公开接口 |
| `AdminPlagiarismView.vue` | 2 个 `<el-input>` 填 `contestId` / `problemId` | `GET /api/v1/admin/contests`（无 `q`）<br>`GET /api/v1/admin/problems` | 比赛列表缺 `q` 搜索；Teacher 首次挂载无 `contest_id` 会直接 403 |
| `AdminRejudgeView.vue` | 1 个 `<el-input>` 共用 `submission` / `problem` / `contest` | `GET /api/v1/submissions`（无 `q`）<br>`GET /api/v1/admin/problems`<br>`GET /api/v1/admin/contests` | 提交列表缺 `q` 搜索；无目标预览与整题/整赛二次确认 |
| `ProblemListDetailView.vue` | `<el-input v-model="addForm.problemIdsText" />` | `GET /api/v1/problems` / `/admin/problems` | 仅支持手填 ID 字符串，无法搜题多选 |
| `StatusView.vue` | `<el-input v-model="filterProblemId" />` | `GET /api/v1/problems` | 需手填题号，无法按标题搜索 |

**大数据量场景核心约束**：
- **题目表（`problems`）**：未来可能达 10,000+ 条，已有 `problems_title_trgm_idx` 与 `problems_source_trgm_idx`（`0004` 迁移）。
- **比赛表（`contests`）**：未来可达 500–5,000 条，当前无标题 trigram 索引，且 `list_contests` 尚未支持 `q`。
- **提交表（`submissions`）**：高频增长核心表，可能达 100 万+ 行；下拉检索绝不可全表扫，必须针对纯数字提交号走主键快路径，并配合 `users` / `problems` 索引与严格分页。

---

## 2. 数据库迁移设计（`0005_selector_search_indexes.sql`）

遵循 `AGENTS.md` 迁移红线（不修改 `0001`–`0004`，新增递增编号 `0005`，全量幂等）：

```sql
-- HGOJ v3.2.0 migration: Trigram indexes for selector remote search (contests & users)
-- pg_trgm extension and problems_{title,source}_trgm_idx were already created in 0004.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE INDEX IF NOT EXISTS contests_title_trgm_idx
  ON contests USING gin (title gin_trgm_ops);

CREATE INDEX IF NOT EXISTS users_nickname_trgm_idx
  ON users USING gin (nickname gin_trgm_ops);

CREATE INDEX IF NOT EXISTS users_username_trgm_idx
  ON users USING gin ((username::text) gin_trgm_ops);
```

> 说明：`problems.id`、`contests.id`、`submissions.id` 均为主键 B-Tree 索引；`problems.title` / `problems.source` 在 `0004` 已有 GIN trigram 索引。本次迁移无表结构变更、无数据回填，仅补充 3 条幂等索引。

---

## 3. 后端 API 与 SQL 增量设计

### 3.1 比赛列表关键词搜索（`GET /api/v1/admin/contests` & `GET /api/v1/contests`）

- **路由文件**：`backend/crates/api/src/routes/contests.rs`
- **DB 文件**：`backend/crates/db/src/contests.rs`

新增 `ListContestsQuery`（替换 `admin_list_contests` 与 `list_public_contests` 的 `PageQuery`，完全向下兼容）：

```rust
#[derive(Debug, Deserialize, IntoParams)]
pub struct ListContestsQuery {
    /// Optional keyword: exact contest ID or case-insensitive title match.
    pub q: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}
```

`db::contests::list_contests` 新增 `query: Option<&str>` 参数：
- 对 `query` 做 `trim()`，若去除可选前导 `#` / `C` / `c` 后可解析为正 `i64`，同时绑定 `exact_id: Option<i64>` 与 `pattern: Option<String>`（`%q%`）：
  ```sql
  WHERE ($1 OR c.is_visible = true)
    AND ($2::bigint IS NULL OR c.created_by = $2)
    AND (
        $3::text IS NULL
        OR c.title ILIKE $3
        OR ($4::bigint IS NOT NULL AND c.id = $4)
    )
  ```
- **RBAC 保持不变**：`admin_list_contests` 中 `Admin` 传 `only_created_by = None`，`Teacher` 传 `only_created_by = Some(user.id)`。

### 3.2 提交列表关键词搜索（`GET /api/v1/submissions`）

- **路由文件**：`backend/crates/api/src/routes/submissions.rs`
- **DB 文件**：`backend/crates/db/src/submissions.rs`

在 `ListSubmissionsQuery` 与 `ListSubmissionsFilter` 中新增可选字段 `pub q: Option<String>`：

- **大数据量 SQL 策略（双路径）**：
  1. 解析 `trimmed = q.trim()`；尝试将 `trimmed.trim_start_matches('#')` 解析为 `i64`（仅当 `> 0`）：
     - **纯数字快路径**（如用户输入 `1024` 或 `#1024`）：
       `WHERE ... AND s.id = $exact_id`
       直接命中 `submissions` 主键索引，**O(log N) 毫秒级响应**，即使表中有百万行提交也无性能抖动。
     - **文本搜索路径**（如用户输入用户名、昵称或题目标题片段）：
       ```sql
       AND (
           u.username::text ILIKE $pattern
           OR u.nickname ILIKE $pattern
           OR p.title ILIKE $pattern
       )
       ```
       依赖 `users_username_trgm_idx`、`users_nickname_trgm_idx` 与 `problems_title_trgm_idx`；配合前端 `page_size = 20` 与 `ORDER BY s.id DESC`，快速返回最近匹配的 20 条记录。
  2. **可见性红线不变**：保留 `($1 OR p.is_visible = true OR s.user_id = $2)`，非 Admin 无法通过 `q` 搜索探测隐藏题提交。

### 3.3 题目搜索（复用现有接口，无需改契约）

- `GET /api/v1/admin/problems?q=...&page=...&page_size=20`（Admin 专用，含隐藏题）
- `GET /api/v1/problems?q=...&page=...&page_size=20`（Teacher / 公开用户专用，强制 `is_visible = true`）
- **小优化**：`db::problems::list_problems` 当前已支持 `CAST(p.id AS text) = $3`，可在前端搜索前先对纯数字形式（如 `#1001` / `P1001`）规范化为 `1001` 再传给 `q`，无需额外改后端或可顺手支持 `p.id = $exact_id` 走主键索引。

### 3.4 OpenAPI 同步

修改上述查询参数后，执行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`（遵循单一事实源红线，禁止手改 `schema.d.ts`）。

---

## 4. 前端通用远程选择器架构设计

### 4.1 组件选型与大数据量取舍

| 方案 | 优点 | 缺点 | 结论 |
| --- | --- | --- | --- |
| **`el-select` + `remote` + `#footer` 增量分页 + 渲染上限（100 条）** | 原生支持复杂多行 `#default` 选项模板、多选 `collapse-tags`、暗黑 CSS 变量完美兼容、零新增依赖 | 超大列表需靠分页上限引导搜索 | ✅ 采用 |
| `el-select-v2`（虚拟滚动） | 适合一次性加载 5,000+ 条本地选项 | 远程分页追加场景不如 `#footer` 直观，自定义多行选项高度受限、与现有 `el-select` 样式差异大 | 否 |

**核心设计原则**：大数据量下拉选择的关键不是把 10,000 条塞进浏览器虚拟滚动，而是**服务端分页检索 + 250ms 防抖 + 精确 ID 优先 + 底部按需加载更多 + 已选项缓存回显**。

### 4.2 公共 Composable：`frontend/src/composables/useRemoteSelect.ts`

抽离统一的状态机，供 3 个实体选择器复用，避免重复编写防抖、分页与回显逻辑：

```ts
export interface RemotePageResult<T> {
  items: T[]
  total: number
}

export interface UseRemoteSelectOptions<T extends { id: number }> {
  pageSize?: number          // 默认 20
  maxLoaded?: number         // 单次会话最多累计加载条数，默认 100（5 页）
  debounceMs?: number        // 默认 250ms
  fetchPage: (query: string, page: number, pageSize: number) => Promise<RemotePageResult<T>>
  fetchById?: (id: number) => Promise<T | null>
}
```

**内部状态与关键机制**：

1. **竞态防串（Request Sequence）**：
   - 每次发起远程请求递增 `let reqSeq = 0`；响应回来时若 `mySeq !== reqSeq` 则直接丢弃，杜绝慢请求覆盖新关键词结果。
2. **输入防抖（250ms）**：
   - `handleRemoteSearch(query)` 清理上一个 `setTimeout`，延迟 `250ms` 后重置 `page = 1` 发起请求；当下拉框首次打开且尚未加载过时，立即加载 `query = ''` 的第一页（无需防抖）。
3. **增量分页（Load More）**：
   - 暴露 `hasMore`（`items.length < total && items.length < maxLoaded`）、`reachedCap`（`items.length >= maxLoaded && items.length < total`）与 `loadMore()`。
   - `loadMore()` 请求 `page + 1`，按 `id` 去重后追加至 `items`。
4. **已选项回显与缓存（`selectedMap: Map<number, T>`）**：
   - 暴露 `seedOptions(list: T[])`：父组件可将已有数据（如比赛已挂载题目列表的 `{ id, title }`）直接注入缓存，**零额外网络请求**。
   - 暴露 `ensureSelectedLoaded(ids: number[])`：监听 `modelValue` 变化，若存在 `id` 既不在 `items` 也不在 `selectedMap`，并发调用 `fetchById(id)`（去重且限制并发）补齐并写入 `selectedMap`。
   - 计算属性 `displayOptions`：将当前远程列表 `items` 与「不在 `items` 中的当前已选 `selectedMap` 条目」合并展示，确保切换关键词或初始回显时，输入框/标签始终显示真实标题而不是裸数字。
5. **短时缓存（可选轻量优化）**：
   - 同一组件实例在弹窗打开期间保留最近一次空关键词首屏结果，反复开关下拉框无需重复请求；通过 `reset()` 在权限/scope 变更时清空缓存。

### 4.3 三个业务选择器组件

放置于 `frontend/src/components/selectors/`：

```text
frontend/src/components/selectors/
├── ProblemSelector.vue       # 题目选择器（单选/多选，admin/public 分流）
├── ContestSelector.vue       # 比赛选择器（单选，自动按角色过滤）
└── SubmissionSelector.vue    # 提交选择器（单选，纯数字主键快路径）
```

#### 1. `ProblemSelector.vue`

- **Props**：
  - `modelValue: number | number[] | null`
  - `multiple?: boolean`（默认 `false`）
  - `scope?: 'admin' | 'public'`（默认 `'public'`；Admin 在管理端传 `'admin'`）
  - `disabledIds?: number[]`（禁用已选题目，如赛题防重、题单已有题）
  - `initialOptions?: ProblemOption[]`（父级已有元数据直接注入回显）
  - `placeholder?: string`、`clearable?: boolean`、`size?: 'small' | 'default' | 'large'`
- **Events**：`update:modelValue`、`select(option | options)`（回传完整选中对象供父组件展示摘要）。
- **查询规范化**：搜索词若形如 `#1001` 或 `P1001`（不区分大小写），自动提取 `1001` 传给后端 `q`。
- **选项模板**：
  ```text
  #1001  A + B Problem                    [入门] [隐藏]
  ```
- **底部 `#footer` 插槽**：
  - 左侧显示 `t('common.selector.showingCount', { shown, total })`；
  - 右侧：若 `hasMore` 显示「加载更多」按钮（带 loading）；若 `reachedCap` 显示提示「结果较多，请输入关键词筛选」。

#### 2. `ContestSelector.vue`

- **Props**：
  - `modelValue: number | null`
  - `initialOptions?: ContestOption[]`
  - `placeholder?: string`、`clearable?: boolean`、`size?: 'small' | 'default' | 'large'`
- **Events**：`update:modelValue`、`select(contest | null)`、`loaded(items)`（供 `AdminPlagiarismView` 在 Teacher 模式下感知首屏比赛列表并自动选中最近一场）。
- **选项模板**：
  ```text
  #12  2026 校赛热身赛                     [ACM] [进行中]
       2026-11-30 09:00 ~ 12:00
  ```

#### 3. `SubmissionSelector.vue`

- **Props**：
  - `modelValue: number | null`
  - `placeholder?: string`、`clearable?: boolean`
- **Events**：`update:modelValue`、`select(submission | null)`
- **检索策略**：
  - 用户输入纯数字（或 `#12345`）：先调 `GET /api/v1/submissions?q=12345&page=1&page_size=20`（后端走主键精确查询），极速定位；
  - 输入用户名/昵称/题名或空串：拉取匹配的最近 20 条提交，支持底部「加载更多」。
- **选项模板**：
  ```text
  #10248  [AC]  #1001 A + B Problem
          张三 (@zhangsan) · C++17 · 2026-11-30 10:12
  ```

---

## 5. 各页面交互改造方案

### 5.1 比赛编排赛题（`AdminContestsView.vue`）

- 将 `assignedProblems` 行结构扩展为 `{ problem_id: number | null; label: string; ordinal: number; title?: string }`。
- 打开弹窗调用 `GET /api/v1/contests/{id}/problems` 后，将返回列表转换为 `initialOptions` 注入 `ProblemSelector`，免去回显额外请求。
- 每行展示：`[标签输入框 A/B/C]` + `[ProblemSelector (scope = auth.isAdmin ? 'admin' : 'public', disabledIds = 其他行已选 ID)]` + `[上移 / 下移 / 移除]`。
- `addProblemRow()` 推入 `problem_id: null`，不再默认填 `1`；弹窗宽度由 `540px` 放宽至 `680px` 以完整展示题目标题与难度徽章。
- `saveProblems()` 提交前前端校验：每行必须选择题目、不得存在重复 `problem_id` 或重复 `label`。

### 5.2 代码查重（`AdminPlagiarismView.vue`）

- 顶部筛选栏将 `contestId` / `problemId` 两个 `el-input` 分别改为 `ContestSelector` 与 `ProblemSelector`（宽度 `240px`~`260px`，响应式换行）。
- `contestId` / `problemId` 状态类型从 `string` 改为 `number | null`。
- **Teacher 默认引导**：
  - 若 `!auth.isAdmin`，页面挂载时不直接无参调 `GET /api/v1/admin/plagiarism`，而是先拉取 `GET /api/v1/admin/contests?page=1&page_size=20`；
  - 若返回比赛非空，默认选中 `items[0].id` 并立即触发 `fetchMatches()`；若为空，显示友好空态（提示先创建比赛），彻底消除进入页面即弹 403 的问题。

### 5.3 批量重判（`AdminRejudgeView.vue`）

- `form.id` 类型改为 `number | null`，并记录 `selectedSummary`（选中对象元数据）。
- 监听 `form.scope` 切换：清空 `form.id` 与 `selectedSummary`。
- 表单目标控件按 `scope` 切换：
  - `submission` → `<SubmissionSelector v-model="form.id" @select="..." />`
  - `problem` → `<ProblemSelector v-model="form.id" scope="admin" @select="..." />`
  - `contest` → `<ContestSelector v-model="form.id" @select="..." />`
- 选中后在表单下方渲染一块使用 `--bg-subtle` 与 `--border-default` 的**目标摘要卡片**（展示名称、ID 与关键统计）。
- 当 `scope === 'problem'` 或 `scope === 'contest'` 时，点击提交先弹出 `ElMessageBox.confirm` 二次确认，展示目标名称与 ID，确认后再调用 `POST /api/v1/admin/rejudge`。

### 5.4 题单添加题目（`ProblemListDetailView.vue`）

- 弹窗内增加模式切换（`el-segmented` 或 `el-radio-group`）：
  1. **搜索选择（默认）**：`<ProblemSelector v-model="addForm.problemIds" multiple :scope="selectorScope" :disabled-ids="existingProblemIds" />`（`selectorScope`：仅 `auth.isAdmin` 时可用 `'admin'`，其余 `'public'`）。
  2. **批量粘贴 ID（辅助）**：保留原文本域，支持逗号/空格/换行分隔，方便从 Excel/旧文档一次性粘入几十道题号。
- 弹窗宽度微调至 `520px`，两种模式共享「章节分组」与「备注」字段，提交统一组装 `POST /api/v1/problem-lists/{id}/items`。

### 5.5 公开端提交状态页（`StatusView.vue`）

- 将顶部筛选栏 `filterProblemId` 从 `<el-input>` 替换为 `<ProblemSelector v-model="filterProblemId" scope="public" size="small" style="width: 220px" @change="handleFilter" />`。
- `filterProblemId` 类型改为 `number | null`，清空即解除题目筛选。

---

## 6. 国际化（i18n）与样式约定

1. **命名空间规划**（同步写入 `zh-CN` 与 `en-US`）：
   - `common.ts` 新增 `common.selector.*`：
     - `problemPlaceholder` / `contestPlaceholder` / `submissionPlaceholder`
     - `loading` / `noMatch` / `loadMore` / `showingCount`（`已显示 {shown} / 共 {total} 条`） / `refineHint`（`结果较多，请输入关键词筛选`）
     - `hiddenBadge`（`隐藏` / `Hidden`）
   - `adminContests.ts`：新增赛题校验提示（未选题目、重复题目、重复编号）与排序按钮提示。
   - `adminPlagiarism.ts`：新增教师无比赛空态与选择器占位符。
   - `adminRejudge.ts`：新增目标摘要字段标签、整题/整赛二次确认框标题与文案。
   - `lists.ts`：新增「搜索选择 / 批量粘贴 ID」模式切换文案。
2. **暗黑模式**：选择器 `#footer` 分割线、摘要卡片、次要元信息统一使用 `var(--bg-surface)`、`var(--bg-subtle)`、`var(--border-default)`、`var(--text-primary)`、`var(--text-secondary)`，零硬编码色值。
3. **CI 门禁**：完成后执行 `pnpm typecheck` 与 `pnpm i18n:check` 验证双语键 100% 一致与零缺失键。

---

## 7. 涉及文件清单

**新增**
- `backend/migrations/0005_selector_search_indexes.sql`
- `frontend/src/composables/useRemoteSelect.ts`
- `frontend/src/components/selectors/ProblemSelector.vue`
- `frontend/src/components/selectors/ContestSelector.vue`
- `frontend/src/components/selectors/SubmissionSelector.vue`

**修改（后端）**
- `backend/crates/db/src/contests.rs`（`list_contests` 支持 `q`）
- `backend/crates/api/src/routes/contests.rs`（`ListContestsQuery` 与 `utoipa` 注解）
- `backend/crates/db/src/submissions.rs`（`ListSubmissionsFilter` 支持 `q` 与纯数字主键快路径）
- `backend/crates/api/src/routes/submissions.rs`（`ListSubmissionsQuery` 与 `utoipa` 注解）
- `backend/Cargo.toml`、`backend/crates/api/src/openapi.rs`（发版时版本号同步至 `3.2.0`）
- `docs/openapi.json`、`frontend/src/api/schema.d.ts`（通过 `./scripts/export-openapi.sh` 自动生成）

**修改（前端）**
- `frontend/src/views/admin/AdminContestsView.vue`
- `frontend/src/views/admin/AdminPlagiarismView.vue`
- `frontend/src/views/admin/AdminRejudgeView.vue`
- `frontend/src/views/ProblemListDetailView.vue`
- `frontend/src/views/StatusView.vue`
- `frontend/src/i18n/locales/{zh-CN,en-US}/{common,adminContests,adminPlagiarism,adminRejudge,lists}.ts`
- `frontend/package.json`（发版时版本号同步至 `3.2.0`）

---

## 8. 测试与验收策略

| 层级 | 验证内容 |
| --- | --- |
| 后端单测 / 编译 | `cd backend && cargo check --workspace && cargo test --workspace`；验证 `q` 为纯数字、中文标题、空串及非法字符时 SQL 正常执行且无 SQL 注入风险 |
| 数据库迁移 | 启动 PostgreSQL 18 验证 `0005_selector_search_indexes.sql` 幂等执行，并用 `EXPLAIN` 抽查 `submissions` 主键快路径与 `contests` trigram 索引 |
| OpenAPI 契约 | `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `schema.d.ts` |
| 前端静态门禁 | `cd frontend && pnpm typecheck && pnpm i18n:check && pnpm build` |
| 端到端 & 角色验收 | 分别以 `Admin`、`Teacher`、`User` 账号实测：比赛编排（含隐藏题与公开题分流）、查重筛选（Teacher 无 403）、重判摘要与二次确认、题单多选与批量粘贴、提交状态筛选；同时验证 >20 条数据下的「加载更多」、防抖、中英文切换与亮/暗主题 |
