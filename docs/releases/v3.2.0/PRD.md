# HGOJ v3.2.0 需求文档（PRD）— 管理端与关联场景可搜索实体选择器

> **版本**：`v3.2.0`（MINOR，向下兼容的交互升级与检索增强）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`v3.1.1 PRD`](../v3.1.1/PRD.md) · [`v3.1.2 CHANGELOG`](../../CHANGELOG.md)

---

## 1. 背景与痛点

`v3.0.0` ~ `v3.1.2` 已完成判题控制面、题库分类体系与全站中英文国际化，但管理后台及关联编排流程中仍有多处要求管理员/教师**手工记忆并填写数字 ID**，在实际教学与竞赛运维中暴露出明显痛点：

1. **心智负担重、来回切页低效**：
   - 在比赛「编排赛题」（`AdminContestsView.vue`）中，每道赛题仅提供数字框（`<el-input-number>`）且新增行默认填入 `1`，不展示题目标题、难度或可见性；出题人需要反复在新标签页打开题库查题号再切回填表。
   - 在代码查重（`AdminPlagiarismView.vue`）中，比赛与题目筛选均是裸文本输入框，管理员/教师必须先记住 `contest_id` / `problem_id` 才能过滤。
   - 在题单编排（`AdminProblemListsView.vue` → `ProblemListDetailView.vue`）中，向官方专题或课程题单加题只能手写逗号/空格分隔的题目 ID 列表，极易输错。
   - 在公开端全站提交状态页（`StatusView.vue`），按题目筛选同样需要手输题目 ID。
2. **高危操作缺少对象确认**：
   - 批量重判页（`AdminRejudgeView.vue`）按「单条提交 / 整道题目 / 整场比赛」共用一个裸 ID 输入框。一旦手抖输错一位数字，就可能误重判整场正在进行或历史大型比赛的全部提交，造成判题集群突发过载。
3. **教师角色在查重页体验断裂**：
   - `GET /api/v1/admin/plagiarism` 对 `Teacher` 强制要求传入自己创建的 `contest_id`，但前端页面首次挂载即无参请求，导致教师进入查重页直接收到 `403` 错误，且缺少下拉选择自建比赛的入口。
4. **大数据量下的检索与渲染风险**：
   - 随着题库积累到数千/上万道题、历史比赛达数百场、提交记录达到数十万乃至百万级，简单「下拉框一次性拉全量」会导致接口慢查询、浏览器 DOM 卡顿甚至内存崩溃。因此所有选择器必须从第一天起按**远程搜索 + 分页增量加载 + 精准回显**设计。

---

## 2. 版本目标与成功指标

**v3.2.0** 的目标是将管理端（及题单编排、提交状态筛选）所有手动输入实体 ID 的场景全面升级为**统一、可搜索、支持大数据量的实体选择器**，兼顾操作效率、高危防呆、RBAC 权限隔离与中英文国际化。

**成功指标（Definition of Success）**

| 指标 | 目标 |
| --- | --- |
| 管理端手填 ID 改造覆盖率 | 管理后台及题单编排页 100% 消除必填裸 ID 输入（共 4 个核心页面 6 处输入 + 公开端 `StatusView` 1 处） |
| 检索方式 | 所有选择器均同时支持「按数字 ID 精确命中」与「按标题/用户名等关键词模糊远程搜索」 |
| 大数据量性能 | 严禁一次性拉全量；默认每页 `page_size = 20`，支持下拉底部「加载更多」分页翻页与输入防抖（250ms），10 万题/百万提交规模下下拉交互无卡顿 |
| 已选项回显 | 初始值不在首页 20 条内、或切换关键词搜索后，已选 ID 始终正确显示完整标题/摘要，不退化为裸数字 |
| 权限与安全红线 | Admin 可搜隐藏题与全站比赛；Teacher 仅可搜公开题与自建比赛，零越权与隐藏题泄露 |
| 国际化与主题 | 新增文案 100% 同步 `zh-CN` / `en-US`，`pnpm i18n:check` 与 `pnpm typecheck` 零报错；亮/暗主题样式一致 |

---

## 3. 目标用户与核心场景

| 角色 | 典型场景 |
| --- | --- |
| **系统管理员（Admin）** | 编排校赛时搜索隐藏新题并挂载为 A/B/C 题；按比赛名和题名筛选代码查重记录；重判前通过搜索确认目标提交/题目/比赛详情后再提交 |
| **课程教师（Teacher）** | 创建课程测验并从公开题库搜索挑选赛题；进入查重页直接从下拉列表选择自己的比赛查看抄袭记录；在课程题单中搜索多选题目，或粘贴批量题号一次性导入 |
| **普通学生 / 访客** | 在提交状态页（`/status`）按题目标题或题号快速筛选某道题的提交记录，无需先记题号 |

---

## 4. 功能需求清单（FR）

### 4.1 通用远程搜索选择器基础设施（FR-01）

抽离 3 个面向业务域的可复用选择器组件，统一交互与大数据量承载能力：

1. **题目选择器（`ProblemSelector`）**：
   - 支持单选与多选（`multiple`），支持 `clearable`、`disabled`、禁用已选 ID 集合（`excludeIds` / `disabledIds`）。
   - **数据源权限分流**：`scope = 'admin'`（仅 Admin 使用，调用 `GET /api/v1/admin/problems`，含隐藏题）与 `scope = 'public'`（Teacher 与普通用户使用，调用 `GET /api/v1/problems`，仅公开题）。
   - 选项展示：`#ID`、题目标题、难度徽章（紧凑模式）、隐藏状态标签（仅 Admin 模式下对隐藏题显示）。
   - 支持按**纯数字 ID**（兼容 `#1001` / `P1001` 前缀去除）或**标题/来源关键词**远程搜索。
2. **比赛选择器（`ContestSelector`）**：
   - 支持单选与清除；调用 `GET /api/v1/admin/contests`（支持新增的 `q` 关键词参数，后端自动按角色过滤：Admin 全站 / Teacher 仅自建）。
   - 选项展示：`#ID`、比赛标题、赛制标签（`ACM`/`OI`）、状态标签（未开始/进行中/已结束）与起止时间简写。
   - 支持按**比赛 ID** 或**比赛标题**远程搜索。
3. **提交记录选择器（`SubmissionSelector`）**：
   - 用于管理员重判场景；调用 `GET /api/v1/submissions`（支持新增的 `q` 关键词参数，Admin 可见隐藏题提交）。
   - 选项展示：`#ID`、裁决结果徽章（`ResultBadge`）、题目（`#PID 标题`）、提交者（`昵称 @用户名`）、语言与提交时间。
   - 支持按**提交 ID**（兼容 `#1234`）、**用户名/昵称**或**题目标题**远程搜索；输入纯数字时优先走精确主键查询以保障百万级提交表毫秒响应。

### 4.2 大数据量下的交互与性能要求（FR-02）

为保证在数千上万题目、数百场比赛、百万级提交规模下依然流畅可用，3 个选择器必须统一满足：

1. **禁止全量拉取**：单次请求固定 `page_size = 20`；首次展开下拉默认加载第一页（题目按 ID 或默认序、比赛按开始时间倒序、提交按 ID 倒序即最近提交）。
2. **输入防抖与竞态保护**：搜索输入防抖 `250ms`；新请求发出时自动丢弃旧请求的过期响应，避免结果乱序闪烁。
3. **下拉增量分页（Load More）**：
   - 当 `已加载条数 < total` 时，在下拉列表底部展示计数提示（如「已显示 20 / 共 1,280 条」）与「加载更多」按钮，点击追加下一页。
   - 单次会话下拉列表累计渲染上限为 `100` 条（5 页）；达到上限且仍有更多数据时，底部提示「结果较多，请输入题号或标题关键词缩小范围」，防止 DOM 节点无限膨胀。
4. **已选项回显与缓存（Hydration）**：
   - 表单存在初始 ID（如编辑已有赛题、刷新回显）但该记录不在当前 20 条搜索结果中时，组件自动通过父级传入的 `initialOptions` 或单条详情接口补齐其展示信息并缓存于本地 `Map`，切换关键词时已选项标签不丢失、不退化成裸数字。
5. **键盘与清空体验**：支持一键清空（`clearable`）、清空搜索词后恢复默认列表、下拉加载态与无匹配空状态提示。

### 4.3 比赛管理「编排赛题」改造（FR-03）

- 改造 [`AdminContestsView.vue`](../../../frontend/src/views/admin/AdminContestsView.vue) 的「编排赛题」弹窗：
  - 将每行 `<el-input-number v-model="item.problem_id" />` 替换为 `ProblemSelector`（Admin 用 `scope="admin"`，Teacher 用 `scope="public"`）。
  - 打开弹窗时利用 `GET /api/v1/contests/{id}/problems` 已返回的 `{ problem_id, title }` 直接作为 `initialOptions` 回显，**零额外详情请求**。
  - 新增行时不再硬编码默认 `problem_id = 1`，改为 `null`（未选择状态），保存时校验所有行均已选择有效题目且无重复题号、无重复赛题编号（A/B/C）。
  - 在弹窗中支持快捷调整赛题顺序（上移/下移，自动或按需维护 `ordinal`）与重复题号禁用提示（当前比赛已选的题目在其他行下拉中标灰禁用）。

### 4.4 代码查重筛选改造与教师体验修复（FR-04）

- 改造 [`AdminPlagiarismView.vue`](../../../frontend/src/views/admin/AdminPlagiarismView.vue) 顶部筛选栏：
  - `contestId` 输入框替换为 `ContestSelector`（按标题或 ID 搜索比赛）。
  - `problemId` 输入框替换为 `ProblemSelector`（Admin 用 `scope="admin"`，Teacher 用 `scope="public"`）。
  - **教师体验修复**：当当前用户为 `Teacher` 且尚未选择比赛时，页面挂载后自动拉取其创建的比赛列表第一页；若存在比赛则默认选中最近一场并自动查询查重记录，若无比赛则展示友好空态提示，不再在进页瞬间弹出 `403` 报错。

### 4.5 批量重判防呆与目标预览改造（FR-05）

- 改造 [`AdminRejudgeView.vue`](../../../frontend/src/views/admin/AdminRejudgeView.vue)：
  - 保留「单条提交 / 整道题目 / 整场比赛」三个 `scope` 切换；切换 `scope` 时自动清空当前已选目标。
  - 根据 `scope` 动态渲染 `SubmissionSelector`、`ProblemSelector(scope="admin")` 或 `ContestSelector`。
  - 选中目标后，在提交按钮上方展示**只读目标摘要卡片**（例如：题目显示 `#ID 标题 · 总提交数 / 通过数`；比赛显示 `#ID 标题 · 赛题数 · 时间段`；提交显示 `#ID · 用户 · 题目 · 当前裁决`）。
  - 执行 `problem` 或 `contest` 级别的批量重判前，弹出 `ElMessageBox.confirm` 二次确认框，明确展示目标名称与 ID，防止误操作冲击判题队列。

### 4.6 题单编排「添加题目」改造（FR-06）

- 改造 [`ProblemListDetailView.vue`](../../../frontend/src/views/ProblemListDetailView.vue) 的「添加题目」弹窗（管理端 [`AdminProblemListsView.vue`](../../../frontend/src/views/admin/AdminProblemListsView.vue) 点击「编排题目」直达此页）：
  - 默认模式升级为 `ProblemSelector` 多选模式（`multiple`，Admin 在官方/课程题单下走 `scope="admin"` 或按题单类型走公开题，普通用户与 Teacher 走 `scope="public"`；已在当前题单中的题目自动标记禁用/过滤）。
  - 保留一个折叠/切换式的**「批量粘贴 ID」辅助模式**（支持逗号/空格/换行分隔，兼容老习惯与从外部表格批量复制导入），两种模式共用「章节分组」与「备注」字段。

### 4.7 公开端提交状态页题目筛选升级（FR-07）

- 改造 [`StatusView.vue`](../../../frontend/src/views/StatusView.vue) 顶部筛选栏：
  - 将 `filterProblemId` 裸文本输入框替换为 `ProblemSelector(scope="public")`，选中或清空后触发筛选，支持按题号或标题快速定位题目。

### 4.8 后端检索参数与索引增强（FR-08）

1. **`GET /api/v1/admin/contests`（及可选 `GET /api/v1/contests`）**：新增可选查询参数 `q: Option<String>`，支持按比赛 ID 精确匹配与标题模糊匹配（`ILIKE`），保持 Admin/Teacher 原有权限过滤不变。
2. **`GET /api/v1/submissions`**：新增可选查询参数 `q: Option<String>`：
   - 当 `q`（去除可选 `#` 前缀）为纯正整数时，精确匹配 `s.id = $id`（直接走主键索引，避免大表全扫）；
   - 当 `q` 为非纯数字文本时，匹配 `u.username` / `u.nickname` / `p.title`（`ILIKE`），严格保留原有的 `include_hidden_problems` 与 `viewer_user_id` 权限过滤。
3. **数据库搜索索引迁移（`0005_selector_search_indexes.sql`）**：复用 `0004` 已启用的 `pg_trgm` 扩展，为 `contests.title`、`users.nickname`、`users.username` 补充幂等 GIN trigram 索引，避免数据量增长后模糊检索退化为全表扫描。

---

## 5. 非功能需求与安全约束（NFR）

1. **防隐藏题泄题红线**：非 Admin 用户（含 Teacher）在任何选择器中调用的题目接口必须是 `GET /api/v1/problems`（强制 `is_visible = true`）；不得放宽 `/api/v1/admin/problems` 给 Teacher。
2. **RBAC 隔离**：Teacher 在比赛选择器与查重页中仅能检索到 `created_by == me` 的比赛；`GET /api/v1/submissions` 的 `q` 搜索不得泄露无权查看的隐藏题提交。
3. **向下兼容与契约同步**：后端新增的 `q` 参数均为 `Option<String>`，现有调用方零破坏；同步更新 `utoipa` 注解并运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。
4. **数据库迁移幂等**：`0005_selector_search_indexes.sql` 全部索引语句使用 `CREATE INDEX IF NOT EXISTS`，支持重复执行与零停机升级。
5. **亮/暗双主题**：选择器下拉项、摘要卡片、底部加载更多条全部使用 `theme.css` CSS 变量（`--bg-surface`、`--bg-subtle`、`--border-default`、`--text-primary`、`--text-secondary`），禁止硬编码颜色。
6. **国际化（i18n）**：全部新增占位符、加载更多、总数提示、空态、二次确认框文案同步写入 `zh-CN` 与 `en-US` 语言包，通过 `pnpm typecheck` 与 `pnpm i18n:check`。

---

## 6. 验收标准（Definition of Done）

- [ ] **通用组件能力**：`ProblemSelector`、`ContestSelector`、`SubmissionSelector` 均支持远程关键词搜索（防抖 250ms）、纯数字 ID 精确匹配、分页「加载更多」、100 条 DOM 上限提示与初始值回显。
- [ ] **比赛编排**：`AdminContestsView` 编排赛题弹窗可搜索选题目、展示标题与难度、防止重复选同一题、支持排序调整；Admin 可搜隐藏题，Teacher 仅可搜公开题且无 403。
- [ ] **代码查重**：`AdminPlagiarismView` 支持搜索选择比赛与题目；Teacher 进入页面不再报 403，默认展示/选择自建比赛。
- [ ] **批量重判**：`AdminRejudgeView` 按 `scope` 切换对应选择器，选中后展示目标详情摘要，整题/整赛重判前弹出二次确认框。
- [ ] **题单加题**：`ProblemListDetailView` 默认提供多选搜索加题（自动禁用已有题目），同时支持切换「批量粘贴 ID」模式。
- [ ] **提交状态**：`StatusView` 支持按题号/标题搜索筛选题目。
- [ ] **后端与契约**：`cargo check --workspace`、`cargo test --workspace` 通过；`./scripts/export-openapi.sh` 后无未同步 diff；迁移 `0005` 幂等生效。
- [ ] **前端门禁**：`cd frontend && pnpm typecheck && pnpm i18n:check && pnpm build` 全部通过；中英文与亮/暗主题逐页巡检无异常。

---

## 7. 范围外（Out of Scope）

1. 用户选择器（`UserSelector`）：当前管理端仅 `AdminUsersView` 涉及用户管理，已具备表格关键词搜索，暂无跨页面手填 `user_id` 场景，暂不引入未使用的组件。
2. 后端 `Accept-Language` 服务端文案本地化（留待后续迭代单独规划）。
3. 比赛编排中的拖拽排序（本期采用轻量的上移/下移按钮，保持零新增第三方依赖）。
4. 全文检索引擎（如 Meilisearch / Elasticsearch）引入；本期基于 PostgreSQL 18 原生主键索引 + `pg_trgm` GIN 索引即可稳定支撑十万级题目与百万级提交。

---

## 8. 风险与应对

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| 百万级 `submissions` 表模糊搜索 `q` 时 `COUNT(*)` 或 `ILIKE` 变慢 | 重判页提交搜索响应延迟 | 纯数字优先走主键精确查询 `s.id = $id`；文本搜索走 `users` / `problems` trigram 索引且前端强制 `250ms` 防抖与 `page_size = 20` |
| 远程搜索并发竞态导致下拉结果闪回旧关键词 | 选错目标实体 | 统一在 composable 中维护递增 `requestSeq`，响应返回时若序号过期直接丢弃 |
| 初始已选 ID 不在默认前 20 条内导致回显为纯数字 | 破坏选择体验 | 组件内部维护 `selectedCache: Map<number, Option>`，支持父级注入 `initialOptions` 或自动按 ID 拉取详情补齐 |
| Teacher 在比赛/查重/题单页误调 `/api/v1/admin/problems` | 触发 `403 Forbidden` | `ProblemSelector` 显式区分 `scope: 'admin' | 'public'`，业务页按 `auth.isAdmin` 自动传参 |
