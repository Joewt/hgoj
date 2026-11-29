# HGOJ v3.1.0 实施任务清单（TASKS）

> **版本**：`v3.1.0`（题库分类、题单与刷题体验升级）  
> **前置阅读**：[`AGENTS.md`](../../../AGENTS.md) · [`PRD.md`](PRD.md) · [`DESIGN.md`](DESIGN.md)  
> **实施状态**：代码、OpenAPI 契约、前端生产构建、种子脚本与发版文档已全部完成（2026-11-29）。

---

## Stage 1：数据库迁移与 DB 层底座（Rust `hgoj-domain` + `hgoj-db`）

- [x] **1.1 新增 Migration**：创建 `backend/migrations/0004_problem_taxonomy.sql`
  - 启用 `pg_trgm` 扩展
  - 创建 `problem_banks`（预置 `main`、`intro`、`contest`）、`tags`（预置 7 大分组 38 个标签）、`problem_tags`
  - 扩展 `problems` 表增加 `difficulty smallint NOT NULL DEFAULT 0` 与 `bank_id`（回填存量题至 `main`）及 GIN/复合索引
  - 创建 `problem_lists`（`official` / `course` / `personal` + 个人默认收藏夹唯一部分索引）与 `problem_list_items`
  - 创建 `user_problem_status` 并从历史 `submissions` 聚合回填
- [x] **1.2 领域类型扩展**：更新 `backend/crates/domain/src/types.rs`
  - 新增 `ProblemListKind`、`ProblemListVisibility`、`UserProblemSolveStatus` 及难度数值/编码解析辅助方法与单元测试
- [x] **1.3 DB 数据模型与新模块**：
  - 新增 `backend/crates/db/src/taxonomy.rs`（`problem_banks` / `tags` CRUD 与带可见性过滤的题目计数查询）
  - 新增 `backend/crates/db/src/problem_lists.rs`（题单 CRUD、个人默认收藏夹幂等获取/创建、题单条目增删重排、含完成进度聚合）
  - 扩展 `backend/crates/db/src/models.rs` 与 `problems.rs`（多维筛选/排序、两段式批量聚合、`pick_random_problem`、`get_user_problem_stats`、`batch_update_problems`）
- [x] **Stage 1 验证**：`cargo check` / `cargo test` 全量通过

---

## Stage 2：做题状态聚合强一致性接线

- [x] **2.1 提交入队同步**：`backend/crates/db/src/submissions.rs::create_submission` 同事务 upsert `user_problem_status`
- [x] **2.2 判题完成同步**：`finish_submission` 同事务在 `Accepted` 时升级为 `solved` 并记录 `first_ac_at`
- [x] **2.3 重判重算一致**：`rejudge_by_scope` 返回受影响的 `(user_id, problem_id)` 并同事务按 `submissions` 实际记录重算 `user_problem_status`
- [x] **Stage 2 验证**：`cargo test --workspace` 全量通过

---

## Stage 3：后端 REST API 与 OpenAPI 契约同步（`hgoj-api`）

- [x] **3.1 公开题库与分类路由**：更新 `backend/crates/api/src/routes/problems.rs`（`/problems`、`/problems/random`、`/problems/stats`、`/problem-banks`、`/tags`）
- [x] **3.2 统一题单与收藏夹路由**：新增 `backend/crates/api/src/routes/problem_lists.rs`（题单 CRUD、条目增删/重排、快捷收藏与所属题单查询、配额与防泄题校验）
- [x] **3.3 管理端路由扩展**：更新 `admin.rs` 并新增 `taxonomy_admin.rs`（`/admin/problems/batch`、`/admin/problem-banks`、`/admin/tags`）
- [x] **3.4 OpenAPI 注册与前端类型生成**：更新 `openapi.rs` 并刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`、`frontend/src/api/client.ts`
- [x] **Stage 3 验证**：`cargo test --workspace` 14/14 单元测试通过

---

## Stage 4：前端题库页、题单与题目详情重构（Vue 3）

- [x] **4.1 公共难度与样式工具**：更新 `theme.css`、新增 `utils/difficulty.ts` 与 `components/DifficultyBadge.vue`
- [x] **4.2 题库首页重构（`ProblemListView.vue`）**：分区 Tabs、精选专题卡片、分组折叠标签云、多维筛选/排序、URL 同步、随机一题、防剧透开关、星标收藏、右侧进度仪表盘与我的题单
- [x] **4.3 题单广场与详情页**：新增 `ProblemListsView.vue`（`/lists`）与 `ProblemListDetailView.vue`（`/lists/:id`），更新 `router/index.ts` 与 `PublicLayout.vue`
- [x] **4.4 题目详情页增强（`ProblemDetailView.vue`）**：难度徽章、分区链接、星标收藏、加入题单弹窗与防剧透算法标签
- [x] **Stage 4 验证**：`vue-tsc --noEmit` 零报错通过

---

## Stage 5：管理后台分类、题单与批量打标

- [x] **5.1 升级 `AdminProblemsView.vue`**：分区/难度/标签筛选、勾选批量分类打标、单题编辑分类
- [x] **5.2 新增 `AdminTaxonomyView.vue`（`/admin/taxonomy`）**：题库分区与算法标签 CRUD
- [x] **5.3 新增 `AdminProblemListsView.vue`（`/admin/problem-lists`）**：Admin 官方专题 + Teacher 课程题单管理
- [x] **5.4 后台导航与路由守卫**：更新 `router/index.ts` 与 `AdminLayout.vue`
- [x] **Stage 5 验证**：`vue-tsc --noEmit && vite build` 生产构建通过

---

## Stage 6：种子题库回填、验收与发版收尾

- [x] **6.1 升级 `scripts/seed-problem-bank.py`**：完成 33 题分类/难度/标签幂等回填与 4 套官方精选专题题单创建，脚本映射校验 100% 一致
- [x] **6.2 代码静态/构建与单元测试验收**：Rust workspace 14/14 单测通过，前端 `vue-tsc` 与 `vite build` 零报错通过
  > 注：待启动 Docker Compose 栈后可运行 `./scripts/demo-up.sh && API_URL=http://127.0.0.1:8080 python3 scripts/seed-problem-bank.py && bash scripts/full-compose-test.sh` 执行实机端到端回归与数据回填。
- [x] **6.3 发版同步**：版本号同步至 `3.1.0`（`Cargo.toml`、`package.json`、`openapi.rs`、`docs/openapi.json`），归档 `CHANGELOG.md`，编写 `RELEASE_NOTES.md`，更新 `docs/releases/README.md`、`AGENTS.md` 与 `README.md`
