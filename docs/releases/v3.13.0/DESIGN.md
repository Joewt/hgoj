# HGOJ v3.13.0 技术设计 — 管理后台扩充

> 版本：`v3.13.0` ｜ 数据库迁移：**无** ｜ 影响面：管理端只读聚合 + 用户管理写操作沿用现有接口

## 1. 设计总览

```text
backend/
├── crates/db/src/admin_overview.rs      # 新增：运营总览聚合查询
├── crates/db/src/users.rs               # 扩展：管理端用户列表富字段/筛选/排序、单用户列表行
├── crates/db/src/problem_lists.rs       # 扩展：按 owner 分页查询用户题单、统计创建题单数
├── crates/api/src/routes/admin_dashboard.rs  # 新增：GET /api/v1/admin/overview
├── crates/api/src/routes/extras.rs      # 扩展：用户列表参数、用户详情接口、题单接口
├── crates/api/src/routes/mod.rs         # 注册新路由
└── crates/api/src/openapi.rs            # 注册 OpenAPI

frontend/src/
├── views/admin/AdminDashboardView.vue   # 新增：运营总览
├── views/admin/AdminUserDetailView.vue  # 新增：用户 360 详情
├── views/admin/AdminUsersView.vue       # 改造：富列表 + 筛选 + 详情入口
├── views/admin/components/UserPasskeysPanel.vue  # 新增：可复用通行密钥面板
├── views/admin/components/UserPasskeysDialog.vue # 改造：包装 Panel
├── views/admin/components/AdminTrendChart.vue     # 新增：14 日提交/通过/注册趋势图
├── layouts/AdminLayout.vue              # 改造：分组导航 + 总览入口
├── router/index.ts                      # 新增路由 /admin、/admin/users/:id
└── i18n/locales/{zh-CN,en-US}/adminDashboard.ts  # 新增命名空间
    i18n/locales/{zh-CN,en-US}/adminUsers.ts       # 扩展文案
```

## 2. 数据库与查询设计（无迁移）

### 2.1 总览聚合

`hgoj_db::admin_overview::get_admin_overview(pool)` 通过 `tokio::try_join!` 并发执行以下只读查询（单次页面请求）：

| 数据 | 来源 | 说明 |
| --- | --- | --- |
| 用户、积分总额与等级分布 | `users`、`user_passkeys` | 单次扫描 `users` 同时计算用户增长/风控指标、`SUM(points_balance)` / `SUM(lifetime_points)` 与 Lv.0–Lv.6 等级分布（阈值与 `growth_level_for` 保持一致并通过单元测试校验）；另查 `COUNT(DISTINCT user_id)` 统计已绑定通行密钥用户。 |
| 今日积分流水 | `point_ledger` | 按 `created_at >= date_trunc('day', now())` 汇总今日发放、今日消耗与流水条数（走 `point_ledger_created_idx`）。 |
| 内容指标 | `problems`、`problem_lists`、`contests`、`comments`、`comment_reports` | 并发统计可见/隐藏题、题单总数/个人/公开、可见进行中/即将开始比赛、待审评论、未处理举报、今日评论。 |
| 判题队列与节点 | `submissions`、`judge_nodes` | 拆分为独立 `WHERE status = 'queued'` / `WHERE status = 'judging'` 标量子查询命中部分索引 `submissions_queue_idx` / `submissions_judging_idx`；今日提交/通过直接复用 14 日趋势最后一日，避免二次扫描 `submissions`。 |
| 14 日趋势 | `generate_series` + `submissions` + `users` | 按自然日 `queued_at::date` / `created_at::date` 聚合；无数据补 0。 |
| 最近注册 | `users` | 按 `created_at DESC, id DESC` 取 8 条。 |

> 说明：队列/判题中/今日积分流水/待审评论/举报/节点状态均命中现有索引；`submissions` 尚无单独的 `queued_at` 索引，已通过复用趋势结果避免重复扫描，后续超大规模可加 Redis 30s TTL 或新增 `submissions(queued_at)` 索引。

### 2.2 用户列表

`hgoj_db::users::list_admin_users(pool, &AdminUserListFilter)`：

- 使用 CTE `page_users` 先按筛选与排序取出当前页 20–100 个用户，再对页内用户做 `LEFT JOIN LATERAL` 统计，避免全表逐用户聚合。
- 统计项：`passkey_count`、`submission_count`、`solved_count`（`user_problem_status.status='solved' AND problems.is_visible`）、`problem_list_count`（`owner_id = u.id AND NOT is_default_favorite`）。
- 搜索复用 `hgoj_db::search::like_pattern`（转义 `%`/`_`/`\`），字段：`username`、`email`、`nickname`。
- 排序白名单：`id` / `created_at` / `last_login` / `points` / `lifetime` / `rating`；方向 `asc|desc`。禁止拼接未白名单字段。

### 2.3 用户题单

`hgoj_db::problem_lists::list_admin_problem_lists_by_owner(pool, owner_id, page, page_size)`：

- `WHERE owner_id = $1 AND is_default_favorite = false`，按 `updated_at DESC, id DESC` 分页。
- 复用 `ProblemListSummaryRow`；`problem_count` 包含隐藏题（管理员视图），`solved_count` 以被查看用户为 viewer。
- 另提供 `count_user_created_lists(pool, user_id)` 供详情页计数。

## 3. API 契约

### 3.1 `GET /api/v1/admin/overview`（Admin）

新增路由文件 `routes/admin_dashboard.rs`，`require_admin` 后返回：

```jsonc
{
  "generated_at": "2026-12-03T02:00:00Z",
  "users": {
    "total": 1280, "new_today": 6, "new_7d": 42, "new_30d": 190,
    "active_7d": 310, "active_30d": 720, "disabled": 8,
    "email_unverified": 66, "muted": 3, "passkey_users": 120
  },
  "points": {
    "total_balance": 182340, "total_lifetime": 421980,
    "today_earned": 1280, "today_spent": 320, "ledger_entries_today": 96
  },
  "content": {
    "visible_problems": 420, "hidden_problems": 38,
    "total_lists": 210, "personal_lists": 168, "public_lists": 150,
    "contests_ongoing": 1, "contests_upcoming": 2,
    "comments_pending": 4, "comments_open_reports": 2, "comments_today": 37
  },
  "judging": {
    "queued": 3, "judging": 5, "nodes_online": 2, "nodes_total": 3,
    "oldest_queue_secs": 42,
    "today_submissions": 860, "today_accepted": 512, "today_acceptance_rate": 0.5953
  },
  "level_distribution": [{ "level": 0, "users": 900 }],
  "trend": [{ "date": "2026-11-20", "submissions": 120, "accepted": 70, "registrations": 4 }],
  "recent_users": [{ "id": 1, "username": "alice", "nickname": "Alice", "role": "user", "school": null, "created_at": "..." }]
}
```

### 3.2 `GET /api/v1/admin/users`（Admin，扩展）

Query：

| 参数 | 类型 | 说明 |
| --- | --- | --- |
| `q` | string | 用户名/昵称/邮箱模糊搜索（LIKE 转义） |
| `role` | `user`/`teacher`/`admin` | 角色 |
| `active` | bool | 启用状态 |
| `email_verified` | bool | 邮箱验证状态 |
| `sort` | `id`/`created_at`/`last_login`/`points`/`lifetime`/`rating` | 排序字段，默认 `id` |
| `order` | `asc`/`desc` | 默认 `desc` |
| `page` / `page_size` | int | 默认 1 / 20，page_size 上限 100 |

响应 `PaginatedResponse<AdminUserItem>`，`AdminUserItem` 新增：

`points_balance`, `lifetime_points`, `growth_level`, `rating`, `max_rating`, `rated_contest_count`, `submission_count`, `solved_count`, `problem_list_count`, `comment_muted_until`, `is_muted`。

`PATCH /api/v1/admin/users/{id}` 响应同步使用扩展后的 `AdminUserItem`（更新后重新查询列表行）。

### 3.3 `GET /api/v1/admin/users/{id}`（Admin，新增）

响应 `AdminUserDetail`：

- 基础：`id/username/email/email_verified/email_verified_at/nickname/school/role/is_active/must_change_password/bio/created_at/last_login_at/avatar_url`。
- 成长与积分：`points_balance/lifetime_points/growth_level`。
- 竞赛：`rating/max_rating/rated_contest_count/global_rating_rank`。
- 刷题：`global_solved_rank/total_submissions/accepted_submissions/accepted_rate/solved_problem_count/problem_stats/language_stats`。
- 运营：`passkey_count/problem_list_count/comment_muted_until/comment_mute_reason/is_muted`。

实现复用 `find_by_id`、`count_user_passkeys`、`count_user_created_lists`、`get_user_submission_stats`、`get_user_problem_stats(..., include_hidden=false)`、`get_user_language_stats(..., false, 5)`、`load_user_global_ranks_cached`、`growth_level_for`、`avatar_url`。

### 3.4 `GET /api/v1/admin/users/{id}/problem-lists`（Admin，新增）

Query：`page`、`page_size`（默认 1/20，上限 100）。响应 `PaginatedResponse<ProblemListSummaryRow>`。

### 3.5 复用接口

| 用途 | 接口 | 说明 |
| --- | --- | --- |
| 通行密钥列表/删除/清空 | `GET/DELETE /api/v1/admin/users/{id}/passkeys`、`DELETE /api/v1/admin/users/{id}/passkeys/{passkey_id}` | 已有，无需改动 |
| 积分流水 | `GET /api/v1/admin/points/ledger?user_id=` | 已有，详情页按用户过滤 |
| 调整积分 | `POST /api/v1/admin/points/adjust` | 已有，详情页复用 |
| 提交记录 | `GET /api/v1/submissions?user_id=` | 已有；Admin 自动 `include_hidden_problems=true` |
| 活跃热力 | `GET /api/v1/users/{id}/activity` | 已有 |

## 4. 前端设计

### 4.1 路由与权限

```ts
{ path: '', name: 'admin-dashboard', meta: { requiresAdmin: true, titleKey: 'admin.menu.dashboard' }, component: AdminDashboardView }
{ path: 'users/:id', name: 'admin-user-detail', meta: { requiresAdmin: true, titleKey: 'admin.menu.userDetail' }, component: AdminUserDetailView }
```

- `/admin` 不再重定向；教师访问由路由守卫重定向 `/admin/contests`（`requiresAdmin` 已实现）。
- 侧栏「总览」仅 `Admin` 显示。

### 4.2 运营总览 `AdminDashboardView.vue`

- 页头：标题、副标题、最后更新时间、刷新按钮（含 loading）。
- KPI 网格：6 个 `StatTile`（总用户、今日新增、今日提交、今日通过率、可见题目、待判队列）。
- 图表行：`AdminTrendChart`（14 日提交/通过/注册三序列）+ 积分经济卡（余额/累计/今日收支 + 等级分布条）。
- 运营行（2×2 网格）：用户增长卡（今日/7/30 日新增、7/30 日活跃、禁用、未验证邮箱、禁言、通行密钥用户）、内容与社区卡、判题健康度卡、快捷入口卡。
- 最近注册用户表（8 条）→ `/admin/users/:id`。
- 数据加载失败展示 `el-alert` + 重试；无数据展示 0。

### 4.3 用户列表 `AdminUsersView.vue`

- 筛选区：关键词、角色、状态、邮箱验证、排序字段、升降序；「重置」按钮。
- 表格列：用户（昵称 + ID/@username + 最近登录 + 禁言标签）、邮箱（验证标签）、角色、等级/成长值、积分余额、AC/提交、题单、通行密钥、状态、操作。Rating 与最高 Rating 在详情页展示；列表仍支持按 Rating 排序。
- 操作：详情（主按钮）、通行密钥、更多（修改邮箱 / 重置密码）。
- 保留批量生成账号弹窗与 CSV 导出。
- 筛选变化统一走 `page=1` 再请求；分页大小 20/50/100。

### 4.4 用户详情 `AdminUserDetailView.vue`

- 页头卡片：`UserAvatar`（avatar_url）、昵称、@username、角色/状态/邮箱验证标签、学校、注册时间、最近登录；右侧「返回列表」「修改邮箱」「重置密码」。
- 概览：4 个 KPI（积分余额、累计成长值/Lv、通过题数、Rating）+ 排名信息 + `DifficultyRing` + 语言分布进度条 + 资料描述列表 + 禁言提示。
- 题单：表格（标题/类型/可见性/题目数/已通过/精选/更新时间/打开）。
- 积分流水：原因筛选 + 表格 + 分页 + 「调整积分」弹窗（授予/消费/惩罚）。
- 通行密钥：`UserPasskeysPanel`。
- 提交：表格（ID/题目/结果/语言/耗时/内存/时间）+ 分页。
- 各 tab 懒加载：首次切换时才请求；已加载数据在组件生命周期内缓存。

### 4.5 导航分组 `AdminLayout.vue`

```text
总览        /admin
题库内容    /admin/problems, /admin/taxonomy, /admin/problem-lists
竞赛判题    /admin/contests, /admin/plagiarism, /admin/rejudge, /admin/judges, /admin/languages
用户社区    /admin/users, /admin/points, /admin/comments, /admin/announcements
系统        /admin/settings
```

`navItems` 增加 `group` 字段，模板按 group 分段渲染 `<div class="nav-group">` + 小标题；折叠态隐藏小标题与文字，仅保留 Tooltip。

## 5. 安全与一致性

- 所有新接口 `require_admin`；无写接口新增。
- 用户详情返回邮箱、禁言原因等仅 Admin 可见；不进入公开接口。
- 用户列表与总览均不缓存敏感数据；响应不包含密码哈希、webauthn user id。
- 总览统计口径与业务页保持一致：今日 = `date_trunc('day', now())`（数据库时区），与现有 `StatsOverview` 一致。
- 不修改 `problems/accepted_count`、`user_problem_status`、`point_ledger` 等聚合逻辑。

## 6. 兼容与发布

- 无迁移、无数据回填；旧前端调用 `GET /api/v1/admin/users` 仍兼容（新增字段向后兼容）。
- `AdminUserItem` 新增字段只会扩大响应；`PATCH` 响应由前端按需读取。
- 版本号：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs` 统一 `3.13.0`。
- 发布前重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。

## 7. 风险与对策

| 风险 | 对策 |
| --- | --- |
| 总览聚合在超大库上变慢 | 单页 7 条聚合、现有索引；后续可加 30s Redis 缓存或物化视图 |
| 用户列表 LATERAL 统计放大 | CTE 先分页再统计；页大小上限 100 |
| 详情页请求过多 | 基础信息 1 个接口；5 个 tab 懒加载，单 tab 1–2 个请求 |
| 导航改动影响教师 | 沿用 `adminOnly` 过滤与现有路由守卫；`/admin` 对教师重定向 |