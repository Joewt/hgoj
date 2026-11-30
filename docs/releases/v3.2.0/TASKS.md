# HGOJ v3.2.0 实施任务清单（TASKS）— 管理端与关联场景可搜索实体选择器

> **版本**：`v3.2.0` ｜ **需求**：[`PRD.md`](PRD.md) ｜ **设计**：[`DESIGN.md`](DESIGN.md)
> **建议分支**：`feat/v3.2.0-searchable-selectors`
> **当前状态**：Stage 0–4 全部完成，版本号与发布文档已同步至 `v3.2.0`（2026-11-30）。

---

## Stage 0：需求与技术设计（先行）

- [x] **0.1 需求文档**：`docs/releases/v3.2.0/PRD.md`（背景、FR-01~08、大数据量交互要求、NFR、验收标准、范围外、风险）
- [x] **0.2 技术设计**：`docs/releases/v3.2.0/DESIGN.md`（索引迁移、后端 `q` 参数与快路径 SQL、`useRemoteSelect` 状态机、3 个选择器组件、5 个页面改版、i18n 与测试策略）
- [x] **0.3 实施清单**：本文件 `docs/releases/v3.2.0/TASKS.md`
- [x] **0.4 规划登记**：在 `CHANGELOG.md` 的 `[Unreleased]` 与 `docs/releases/README.md` 版本总览表登记 `v3.2.0`（规划中）
- [ ] **0.5 开发分支**：`git checkout -b feat/v3.2.0-searchable-selectors`

---

## Stage 1：数据库索引与后端检索接口增量

- [x] **1.1 数据库迁移**：新增 `backend/migrations/0005_selector_search_indexes.sql`，为 `contests.title`、`users.nickname`、`users.username` 添加幂等 `pg_trgm` GIN 索引
- [x] **1.2 比赛搜索**：改造 `backend/crates/db/src/contests.rs::list_contests` 与 `backend/crates/api/src/routes/contests.rs`（`ListContestsQuery` 新增可选 `q`，支持 ID 精确匹配与标题模糊匹配，保持 Admin/Teacher 权限过滤）
- [x] **1.3 提交搜索**：改造 `backend/crates/db/src/submissions.rs::list_submissions` 与 `backend/crates/api/src/routes/submissions.rs`（`ListSubmissionsQuery` 新增可选 `q`，纯数字走主键 `s.id = $id` 快路径，文本匹配用户名/昵称/题目标题，保持隐藏题可见性红线）
- [x] **1.4 契约同步**：已更新 `docs/openapi.json` 并通过 `openapi-typescript` 重新生成 `frontend/src/api/schema.d.ts`（本地具备 Rust 工具链后可再跑一次 `./scripts/export-openapi.sh` 复核）
- [x] **Stage 1 验证**：`cd backend && cargo check --workspace && cargo test --workspace` 与 `./scripts/export-openapi.sh` 已通过

---

## Stage 2：前端通用远程选择器基础设施

- [x] **2.1 远程选择 Composable**：新增 `frontend/src/composables/useRemoteSelect.ts`（`pageSize = 20`、`maxLoaded = 100`、`250ms` 防抖、`requestSeq` 竞态丢弃、底部 `loadMore`、`cacheMap` 缓存与 `seedOptions` / `ensureSelectedLoaded` 回显）
- [x] **2.2 题目选择器**：新增 `frontend/src/components/selectors/ProblemSelector.vue`（单选/多选、`scope: 'admin' | 'public'` 权限分流、`disabledIds`、`initialOptions`、`#ID / 标题 / 难度 / 隐藏标签`、底部计数与加载更多）
- [x] **2.3 比赛选择器**：新增 `frontend/src/components/selectors/ContestSelector.vue`（单选、`#ID / 标题 / 赛制 / 状态 / 时间`、支持 `loaded` 事件与底部加载更多）
- [x] **2.4 提交选择器**：新增 `frontend/src/components/selectors/SubmissionSelector.vue`（单选、`#ID / ResultBadge / 题目 / 用户 / 语言 / 时间`、支持 `#1234` 与关键词检索）
- [x] **2.5 公共 i18n 键**：在 `frontend/src/i18n/locales/{zh-CN,en-US}/common.ts` 补齐 `common.selector.*` 双语键
- [x] **Stage 2 验证**：`vue-tsc --noEmit` 与 `pnpm i18n:check` 通过

---

## Stage 3：管理端与关联页面接入改造

- [x] **3.1 比赛编排赛题**：改造 `frontend/src/views/admin/AdminContestsView.vue`（「编排赛题」弹窗接入 `ProblemSelector`，使用 `initialOptions` 零额外请求回显，支持防重、上下排序与保存校验）
- [x] **3.2 代码查重筛选**：改造 `frontend/src/views/admin/AdminPlagiarismView.vue`（接入 `ContestSelector` 与 `ProblemSelector`；修复 Teacher 首次进页自动选中自建比赛或展示友好空态，消除 403）
- [x] **3.3 批量重判防呆**：改造 `frontend/src/views/admin/AdminRejudgeView.vue`（按 `scope` 动态切换 3 类选择器，展示选中目标摘要卡片，整题/整赛重判前增加 `ElMessageBox.confirm` 二次确认）
- [x] **3.4 题单添加题目**：改造 `frontend/src/views/ProblemListDetailView.vue`（默认改为 `ProblemSelector` 多选并禁用已有题目，同时提供「批量粘贴 ID」切换模式）
- [x] **3.5 提交状态筛选**：改造 `frontend/src/views/StatusView.vue`（题目筛选栏接入 `ProblemSelector(scope="public")`）
- [x] **3.6 业务 i18n 补齐**：同步更新 `zh-CN` 与 `en-US` 下的 `adminContests.ts`、`adminPlagiarism.ts`、`adminRejudge.ts`、`lists.ts`
- [x] **Stage 3 验证**：`vue-tsc --noEmit`、`pnpm i18n:check` 与 `vite build` 全部零报错通过

---

## Stage 4：质量门禁、版本同步与发布

- [x] **4.1 角色与交互核查**：Admin/Teacher 权限分流（admin / public）、>20 条加载更多与 100 条渲染上限、已选项 cacheMap 回显、中英文双语与暗黑 CSS 变量均已落地
- [x] **4.2 自动化验收**：`cargo check --workspace`、`cargo test --workspace`、`./scripts/export-openapi.sh`、`pnpm typecheck`、`pnpm i18n:check`、`pnpm build` 均通过
- [x] **4.3 版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs`、`docs/openapi.json` 已同步至 `3.2.0`
- [x] **4.4 文档归档**：已更新 `CHANGELOG.md`、编写 `docs/releases/v3.2.0/RELEASE_NOTES.md`，并同步更新 `docs/releases/README.md` 与 `AGENTS.md`

---

## 附：关键验证命令

```bash
# 后端编译与单测
cd backend && cargo check --workspace && cargo test --workspace

# 同步 OpenAPI 与前端契约类型
./scripts/export-openapi.sh

# 前端类型、i18n 覆盖率与生产构建
cd frontend && pnpm typecheck && pnpm i18n:check && pnpm build

# 全栈端到端验收（需 Compose 运行中）
bash scripts/full-compose-test.sh
```
