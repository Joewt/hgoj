# HGOJ v3.2.0 发布说明 — 管理端与关联场景可搜索实体选择器

> **发布日期**：2026-11-30 ｜ **类型**：MINOR（向下兼容的交互升级与检索增强）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **数据库迁移**：`0005_selector_search_indexes.sql`（幂等索引） ｜ **API 契约变更**：可选查询参数 `q`（向下兼容）

---

## 1. 版本摘要

`v3.2.0` 全面消除了 HGOJ 管理后台及关联页面中「手工记忆并填写数字 ID」的痛点，建立了一套面向**大数据量场景**设计的通用远程搜索选择器基础设施（题目 / 比赛 / 提交记录），并完成 5 个核心页面的接入、高危重判防呆预览以及教师查重体验修复。

---

## 2. 核心亮点

1. **大数据量友好**：全套选择器均基于统一的 `useRemoteSelect` 状态机，严禁一次性拉全量；默认 `page_size = 20` 远程分页、250ms 输入防抖、递增 `requestSeq` 防并发竞态、下拉底部「加载更多」与 100 条 DOM 渲染上限引导搜索，并通过 `cacheMap` + `initialOptions`/单条详情补齐保证已选项始终回显真实标题。
2. **后端检索加速与主键快路径**：
   - 新增幂等迁移 `0005_selector_search_indexes.sql`，为 `contests.title`、`users.nickname`、`users.username` 补充 `pg_trgm` GIN 索引；
   - `GET /api/v1/admin/contests` / `GET /api/v1/contests` 新增可选 `q` 参数（支持 `#ID`/`CID` 精确匹配与标题模糊匹配）；
   - `GET /api/v1/submissions` 新增可选 `q` 参数，纯数字输入直接走主键 `s.id = $id` 快路径避免大表全扫，非数字匹配用户名、昵称与题目标题。
3. **比赛编排赛题升级**：`AdminContestsView` 赛题弹窗升级为 `ProblemSelector`，复用已有赛题标题零额外请求回显，支持防重复选题、上下调序、保存前合法性校验，以及 Admin（含隐藏题）与 Teacher（仅公开题）严格权限分流。
4. **代码查重筛选与教师体验修复**：`AdminPlagiarismView` 筛选栏接入 `ContestSelector` 与 `ProblemSelector`；修复教师进入查重页因无 `contest_id` 直接报 `403` 的问题，默认自动加载并选中其最近一场比赛。
5. **批量重判防呆升级**：`AdminRejudgeView` 按 `scope` 动态切换提交/题目/比赛选择器，选中后展示目标详情摘要卡片，整题/整赛批量重判前弹出二次确认框。
6. **题单加题与提交状态筛选**：`ProblemListDetailView` 默认升级为多选 `ProblemSelector`（自动禁用已有题目），同时保留「批量粘贴 ID」切换模式；公开端 `StatusView` 题目筛选同步升级为 `ProblemSelector`。
7. **全双语与暗黑主题一致**：全部新增文案同步写入 `zh-CN` / `en-US` 语言包并通过 `pnpm i18n:check`，所有样式复用 `theme.css` CSS 变量。

---

## 3. 升级与部署指南

### 3.1 数据库与后端
- 本版本包含幂等索引迁移 `backend/migrations/0005_selector_search_indexes.sql`，启动新版 `hgoj-api` 时将由 `sqlx` 自动执行，无需手工操作，也不涉及数据回填。
- 重新编译并部署后端镜像即可。

### 3.2 前端
```bash
cd frontend
pnpm typecheck
pnpm i18n:check
pnpm build
```

---

## 4. 兼容性与 Breaking Changes

- **无 Breaking Change**：所有新增查询参数（`q`）均为可选参数，未传参时接口行为与 `v3.1.2` 完全一致。
- **权限红线保持不变**：非 Admin 用户（含 Teacher）在所有题目选择器中均走 `GET /api/v1/problems`（强制 `is_visible = true`），严守防隐藏题泄题红线。

---

## 5. 验收记录

| 项目 | 结果 |
| --- | :---: |
| `cd backend && cargo check --workspace && cargo test --workspace` | ✅ 通过 |
| `./scripts/export-openapi.sh`（OpenAPI 契约与 `schema.d.ts` 同步） | ✅ 通过 |
| `cd frontend && pnpm typecheck`（TS 与双语 `MessageSchema` 校验） | ✅ 通过 |
| `cd frontend && pnpm i18n:check`（807 个静态键全覆盖） | ✅ 通过 |
| `cd frontend && pnpm build`（生产构建） | ✅ 通过 |
