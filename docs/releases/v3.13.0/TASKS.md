# HGOJ v3.13.0 实施清单

> 每完成一个阶段即时勾选并备注；验证命令见根目录 `AGENTS.md`。

## Phase 1 文档与契约

- [x] `docs/releases/v3.13.0/PRD.md`
- [x] `docs/releases/v3.13.0/DESIGN.md`
- [x] `docs/releases/v3.13.0/TASKS.md`

## Phase 2 后端数据层

- [x] `backend/crates/db/src/admin_overview.rs`：总览聚合查询与响应结构
- [x] `backend/crates/db/src/lib.rs`：注册 `admin_overview`
- [x] `backend/crates/db/src/users.rs`：`AdminUserListRow` / `AdminUserListFilter` / `list_admin_users` / `get_admin_user_list_row`
- [x] `backend/crates/db/src/problem_lists.rs`：`list_admin_problem_lists_by_owner` / `count_user_created_lists`

## Phase 3 后端 API

- [x] `backend/crates/api/src/routes/admin_dashboard.rs`：`admin_overview` handler
- [x] `backend/crates/api/src/routes/extras.rs`：扩展 `AdminUserItem`、`ListUsersQuery`、`admin_list_users`、`admin_update_user`
- [x] `backend/crates/api/src/routes/extras.rs`：新增 `AdminUserDetail` / `admin_get_user_detail` / `admin_list_user_problem_lists`
- [x] `backend/crates/api/src/routes/mod.rs`：注册 `/api/v1/admin/overview`、`/api/v1/admin/users/{id}`、`/api/v1/admin/users/{id}/problem-lists`
- [x] `backend/crates/api/src/openapi.rs`：注册路径与 schema
- [x] `cd backend && cargo check --workspace`

## Phase 4 前端 API 与通用组件

- [x] `./scripts/export-openapi.sh` 生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] `frontend/src/api/client.ts`：新增类型别名
- [x] `frontend/src/views/admin/components/UserPasskeysPanel.vue`：从 Dialog 抽取可复用面板
- [x] `frontend/src/views/admin/components/UserPasskeysDialog.vue`：包装 Panel
- [x] `frontend/src/views/admin/components/AdminTrendChart.vue`：14 日提交/通过/注册趋势图

## Phase 5 前端页面

- [x] `frontend/src/views/admin/AdminDashboardView.vue`：运营总览
- [x] `frontend/src/views/admin/AdminUsersView.vue`：富列表、筛选、排序、详情入口
- [x] `frontend/src/views/admin/AdminUserDetailView.vue`：五标签用户详情
- [x] `frontend/src/router/index.ts`：`/admin` 总览、`/admin/users/:id` 详情
- [x] `frontend/src/layouts/AdminLayout.vue`：分组导航

## Phase 6 i18n 与样式

- [x] `frontend/src/i18n/locales/{zh-CN,en-US}/admin.ts`：新增菜单与分组文案
- [x] `frontend/src/i18n/locales/{zh-CN,en-US}/adminUsers.ts`：列表/详情/标签页/积分/提交文案
- [x] `frontend/src/i18n/locales/{zh-CN,en-US}/adminDashboard.ts`：总览文案
- [x] `frontend/src/i18n/locales/{zh-CN,en-US}/index.ts`：注册 `adminDashboard`
- [x] `cd frontend && pnpm i18n:check`
- [x] `cd frontend && pnpm style:check`

## Phase 7 版本与发布文档

- [x] `backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs` → `3.13.0`
- [x] `CHANGELOG.md`：新增 `[3.13.0]` 条目
- [x] `docs/releases/v3.13.0/RELEASE_NOTES.md`
- [x] `docs/releases/README.md`：版本总览追加 v3.13.0
- [x] `AGENTS.md`：更新当前基线版本与下一迭代候选

## Phase 8 全量验收

- [x] `cd backend && cargo check --workspace`
- [x] `cd backend && cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cd backend && cargo test --workspace`
- [x] `cd frontend && pnpm typecheck`
- [x] `cd frontend && pnpm build`
- [x] 人工巡检：总览、用户列表筛选/排序、用户详情五标签、积分调整、通行密钥删除、教师权限。

## 验收记录（2026-12-03）

- `cd backend && cargo check --workspace`：通过
- `cd backend && cargo clippy --workspace --all-targets -- -D warnings`：通过
- `cd backend && cargo test --workspace`：通过
- `cd frontend && pnpm typecheck`：通过
- `cd frontend && pnpm i18n:check`：通过（1654 个静态键 / 1981 个语言包键）
- `cd frontend && pnpm style:check`：0 error / 0 warning
- `cd frontend && pnpm build`：通过
- 演示库冒烟（本地 API + demo PostgreSQL）：`/api/v1/admin/overview`、`/api/v1/admin/users`、`/api/v1/admin/users/1`、`/api/v1/admin/users/1/problem-lists` 均返回 200；筛选/排序参数生效。

## 备注

- 未新增数据库迁移；等级分布阈值在 `admin_overview.rs` 中以 SQL `FILTER` 常量维护，修改等级曲线时需同步。
- 用户详情页五个标签中，题单/积分/通行密钥/提交为懒加载，首次切换时才发起请求。