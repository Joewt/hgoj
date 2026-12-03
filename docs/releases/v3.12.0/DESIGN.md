# HGOJ v3.12.0 技术设计（DESIGN）— 首页内容优化与导航文案调整

> **版本**：`v3.12.0` ｜ PATCH ｜ 关联：[PRD](PRD.md) ｜ [TASKS](TASKS.md) ｜ [效果图原型](demo/home-demo.html)

---

## 0. 评审用原型

| 文件 | 说明 |
| --- | --- |
| [demo/home-light.png](demo/home-light.png) | 桌面 1440 · 亮色主题 |
| [demo/home-dark.png](demo/home-dark.png) | 桌面 1440 · 暗色主题 |
| [demo/home-demo.html](demo/home-demo.html) | 自包含原型（无外部依赖），`?theme=dark` 切换主题 |

> 原型中的数字、昵称、比赛名均为演示数据，仅用于评审布局、密度与视觉层级；实现时全部来自真实接口。

---

## 1. 设计目标与约束

- **零数据库改动**：不新增迁移；仅新增一个聚合读接口 `GET /api/v1/stats/home`，其余接口保持不变。
- **失败隔离**：聚合区域与排名卡片两套独立状态；聚合失败时 Hero 与排名仍可用，排名失败只降级排名卡片。
- **令牌优先**：仅使用 `frontend/src/styles/tokens.css` 的颜色/间距/字号/圆角/动效令牌与既有 `surface-card`、`SectionCard`、`StatTile`、`ResultBadge`、`RatingBadge`、`SkeletonBlock`、`EmptyState`，禁止硬编码色值。
- **可替换**：数据编排收敛到 `useHomeDashboard()`，页面组件只消费 props，后续增加缓存或 SSE 时无需改动组件。

## 2. 信息架构与布局

```text
┌──────────────────────────────────────────────────────────────────────┐
│ [HGOJ]  首页 题库 题单 比赛 排名 提交          中文 主题  [管理后台] 用户 │
├──────────────────────────────────────────────────────────────────────┤
│ Hero（通栏，品牌渐变卡片）                                            │
│  欢迎使用 HGOJ                        ┌──────── 赛事聚焦 ────────┐   │
│  副标题…                              │ [进行中] 2026 冬季新生赛  │   │
│  [开始刷题] [查看比赛] [随机一题]      │ ACM · 8 题 · Rated        │   │
│                                       │ 剩余 1 小时 24 分          │   │
│                                       │ [进入比赛]                │   │
│                                       └───────────────────────────┘   │
├──────────────────────────────────────────────────────────────────────┤
│ 数据概览（通栏 surface-card）：今日提交 | 今日通过 | 公开题目 | 注册用户 │
│                                        今日通过率 63.4%              │
├────────────────────────────────┬─────────────────────────────────────┤
│ 主栏 1.75fr                    │ 侧栏 1fr                            │
│ ┌ 最近提交 ────────────────┐   │ ┌ 排名 [刷题|Rating] ────────────┐  │
│ │ #12480 A+B Problem  …    │   │ │ 1  林晓宇        通过 312 题   │  │
│ │ #12479 区间求和      …    │   │ │ 2  alice        通过 298 题   │  │
│ │ …（10 行，含查看全部）     │   │ │ 3  张伟         通过 276 题   │  │
│ └──────────────────────────┘   │ │ 我的排名 #42 · 完整排名 →      │  │
│ ┌ 近 7 日提交趋势 ──────────┐   │ └────────────────────────────────┘  │
│ │ 柱状图（既有 TrendChart）  │   │ ┌ 最新公告 ─────────────────────┐  │
│ └──────────────────────────┘   │ │ 置顶 关于 12 月月赛报名…       │  │
│                                │ │ 系统维护通知 …                 │  │
│                                │ └────────────────────────────────┘  │
│                                │ ┌ 精选题单 ─────────────────────┐  │
│                                │ │ ● 新生入门 20 题  已通过 8/20  │  │
│                                │ │ ● 动态规划 32 题  已通过 3/32  │  │
│                                │ │ ● 图论进阶 28 题              │  │
│                                │ └────────────────────────────────┘  │
└────────────────────────────────┴─────────────────────────────────────┘
```

**栅格**：页面沿用 `.page-container`（`--content-max-width: 1240px`）。内容区使用 CSS Grid：

| 断点 | 布局 |
| --- | --- |
| `≥1280px` | `grid-template-columns: minmax(0, 1.75fr) minmax(0, 1fr)`，侧栏 sticky 关闭（内容高度差异大，sticky 易错位） |
| `1024–1279px` | 同上，列宽改 `1.5fr 1fr`，趋势图与排名同步收窄 |
| `768–1023px` | 单列，顺序：最近提交 → 趋势 → 排名 → 公告 → 精选题单（主栏在前、侧栏在后） |
| `<768px` | 单列，Hero 按钮整行、赛事卡片下沉、最近提交隐藏「用户 / 语言」列 |

## 3. 数据来源与请求编排

首屏只有 2 个请求，Rating 榜懒加载：

| 模块 | 接口 | 关键参数 | 失败策略 |
| --- | --- | --- | --- |
| 概览 / 趋势 / 公告 / 赛事 / 提交 / 题单 | `GET /api/v1/stats/home` | — | 聚合区错误态 + 重试，Hero 与排名不受影响 |
| 排名（刷题） | `GET /api/v1/ranklist/practice` | `scope=all&sort=solved&page=1&page_size=5` | 排名卡片错误态 |
| 排名（Rating） | `GET /api/v1/ranklist/rating` | `page=1&page_size=5` | 首次切 Tab 才请求，失败显示卡内错误 |

### 3.1 后端聚合接口契约

`GET /api/v1/stats/home`（匿名可读，登录时返回本人视角的 `featured_lists.solved_count` 与提交脱敏结果）：

```json
{
  "overview": {
    "today_submissions": 1284,
    "today_accepted": 812,
    "total_problems": 486,
    "total_users": 2317,
    "total_submissions": 1284930
  },
  "trend": [{ "date": "2026-11-27", "total": 812, "accepted": 431 }],
  "announcements": [
    { "id": 12, "title": "2026 冬季新生赛报名", "content_md": "...", "is_pinned": true, "published_at": "2026-12-03T02:00:00Z", "author_nickname": "admin" }
  ],
  "spotlight": {
    "id": 7,
    "title": "2026 冬季新生赛（正式赛）",
    "start_at": "2026-12-03T06:00:00Z",
    "end_at": "2026-12-03T08:00:00Z",
    "scoring_rule": "acm",
    "is_rated": true,
    "problem_count": 8
  },
  "recent_submissions": [
    {
      "id": 12480,
      "user_id": 42,
      "username": "stud2024",
      "nickname": "stud2024",
      "problem_id": 1001,
      "problem_title": "A + B Problem",
      "contest_id": null,
      "language_name": "C++17",
      "status": "finished",
      "result": "accepted",
      "is_masked": false,
      "queued_at": "2026-12-03T00:48:00Z"
    }
  ],
  "featured_lists": [
    { "id": 3, "title": "新生入门", "cover_theme": "emerald", "problem_count": 20, "solved_count": 8 }
  ]
}
```

实现要点（`backend/crates/api/src/routes/extras.rs::home_stats`）：

1. 使用 `tokio::try_join!` 并发 6 组查询，任一失败返回既有 `AppError` 错误体。
2. `spotlight` 用单条 SQL 按优先级取 1 行，不返回 `description_md`：
   ```sql
   SELECT id, title, start_at, end_at, scoring_rule, is_rated,
          (SELECT COUNT(*) FROM contest_problems cp WHERE cp.contest_id = c.id) AS problem_count
   FROM contests c
   WHERE c.is_public = true AND c.is_visible = true
   ORDER BY
     CASE WHEN now() BETWEEN c.start_at AND c.end_at THEN 0
          WHEN c.start_at > now() THEN 1
          ELSE 2 END,
     CASE WHEN c.start_at > now() THEN c.start_at END ASC NULLS LAST,
     c.end_at DESC
   LIMIT 1
   ```
3. `recent_submissions` 复用 `db_list_submissions`（`include_hidden_problems = false`）与 `to_submission_summary`（提升为 `pub(crate)`），保证隐藏题过滤与赛中脱敏和 `/status` 完全一致。
4. `featured_lists` 复用 `list_problem_lists(pool, None, true, false, viewer_id, is_admin)`，截断前 3 条；`announcements` 复用 `list_announcements(pool, false, 1, 5)`；趋势复用 `get_submission_trend(pool, 7)`。
5. 新增 `HomeStatsResponse` / `HomeContestSpotlight` ToSchema，在 `openapi.rs` 注册路径与 schema。

### 3.2 前端编排

`useHomeDashboard()` 在 `onMounted` 并发请求聚合接口与刷题排名；聚合成功即写入 `overview / trend / announcements / spotlight / recentSubmissions / featuredLists`，失败只标记聚合错误。`loadRating()` 首次切 Tab 时请求并缓存（本次会话不重复请求）。

**关键细节**：

1. 比赛优先级由后端计算，前端只按 `start_at / end_at` 判断展示状态与倒计时，不再请求比赛列表。
2. 隐藏题过滤、赛中脱敏、比赛与题单可见性均由后端完成，前端不二次判断。
3. 排名接口响应已含 `my_row`（登录时）；首页只消费 `items` 与 `my_row`。
4. 聚合接口返回的题单已按 `is_default_favorite DESC, is_featured DESC, sort_order ASC` 排序并截断。

## 4. 前端实现

### 4.1 文件结构

```text
backend/crates/api/src/
├── routes/extras.rs                      # 新增 home_stats 聚合 handler
├── routes/submissions.rs                 # to_submission_summary 提升为 pub(crate) 复用
└── openapi.rs                            # 注册 /api/v1/stats/home 与 HomeStatsResponse

frontend/src/
├── api/schema.d.ts                       # 由 scripts/export-openapi.sh 生成
├── views/HomeView.vue                    # 仅保留编排：Hero + 三段式布局 + 公告弹窗
├── composables/useHomeDashboard.ts       # 取数、状态机、赛事筛选、倒计时 tick、懒加载 Rating
├── components/home/
│   ├── HomeHero.vue                      # 标题 / 副标题 / CTA / 随机一题
│   ├── ContestSpotlight.vue              # 赛事聚焦卡片
│   ├── RecentSubmissions.vue             # 最近提交列表
│   ├── RankPreview.vue                   # 排名 Top 5 + Tab + 我的排名
│   └── FeaturedLists.vue                 # 精选题单（最多 3 个）
└── i18n/locales/{zh-CN,en-US}/home.ts    # 新增 home.recent / home.rank / home.lists / home.spotlight / home.stats.passRate
```

`HomeView.vue` 目标 ≤ 220 行；子组件均为纯展示 + 事件，不直接发请求（数据由 composable 注入），便于快照式评审与后续替换数据源。

### 4.2 状态机

```ts
type ModuleState<T> = { data: T | null; loading: boolean; error: boolean }
```

- 首屏：全部模块 `loading=true`，渲染骨架；模块完成即置 `ready`。
- 空数据（如无比赛、无精选题单）走 `empty` 分支，不展示错误。
- 错误：卡片内 `<EmptyState variant="error" @retry="reloadModule">`，重试只重发该模块请求。

### 4.3 交互细节

| 交互 | 行为 |
| --- | --- |
| 赛事倒计时 | 每 30s 更新一次展示文本（分/小时/天粒度），`onBeforeUnmount` 清理 `setInterval`；跨过开始/结束时间时重新筛选赛事 |
| 排名 Tab | `practice` 默认；切到 `rating` 且未加载过才请求，重复切换不重复请求 |
| 最近提交行 | `router-link` 包裹整行，键盘可聚焦；`is_masked` 仍进入详情，由详情页脱敏 |
| 公告 | 保留首页原生 `el-dialog` + `MarkdownView`，点击条目打开 |
| 「随机一题」 | 复用既有 `GET /api/v1/problems/random`，成功后 `router.push('/problems/{id}')`；失败 `ElMessage` 提示 |
| 通过率 | 前端计算 `today_accepted / today_submissions`，`0` 提交显示 `—`，保留 1 位小数 |

### 4.4 复用与新增组件边界

- 复用：`StatTile`、`SectionCard`（标题 + 右侧 extra 链接）、`SkeletonBlock`、`EmptyState`、`ResultBadge`、`RatingBadge`、`TrendChart`、`MarkdownView`、`formatRelativeTime` / `formatDateTime`。
- 新增：仅上述 5 个 `components/home/*` 展示组件；不新增通用 UI 原语，避免设计系统碎片化。
- 名次徽标：前 3 名使用 `--medal-gold/silver/bronze` 与对应 `-bg` 令牌，其余使用 `--text-secondary`；不做奖牌图标。

## 5. i18n 键设计

```ts
home: {
  hero: { title, subtitle, startProblems, viewContests, randomProblem },
  stats: { todaySubmissions, todayAccepted, publicProblems, registeredUsers, passRate },
  spotlight: {
    title, running, upcoming, ended, problems, rated, enter, allContests,
    remaining: '剩余 {time}', startsIn: '距开始 {time}', empty
  },
  recent: {
    title, viewAll, empty, columns: { problem, user, result, language, time },
    masked: '赛中隐藏'
  },
  rank: {
    title, viewAll, myRank: '我的排名 #{rank}',
    tabs: { practice: '刷题', rating: '竞赛 Rating' },
    metric: { solved: '通过 {count} 题' }, empty
  },
  lists: { title, viewAll, empty, problemCount: '{count} 题', solved: '已通过 {solved}/{total}' },
  announcements: { …既有… },
  trend: { …既有… }
}
```

文案规则：

- 所有新增文案同时写入 `zh-CN` / `en-US`；`en-US` 由 `MessageSchema` 校验键结构。
- 数字与计单位使用 `tabular-nums`；时间使用 `formatRelativeTime`（已有 `common.time.*`）。
- 不出现字面 `@`，避免 linked message 编译失败。

## 6. 视觉规范

| 元素 | 规范 |
| --- | --- |
| Hero 卡片 | `--radius-xl`、渐变 `linear-gradient(135deg, var(--accent-blue-bg), var(--accent-purple-bg))` 叠加 `--bg-surface` 底，1px `--border-default`；标题 `--fs-3xl/--fw-bold`；副标题 `--fs-md/--text-secondary` |
| 数据概览 | 通栏 `surface-card` + 4 等分网格，单元格间 1px `--border-default` 分隔；数值沿用 `StatTile`（`--fs-3xl`） |
| 模块卡片 | `SectionCard`：头部 `--space-4 --space-5`，标题 `--fs-lg/--fw-bold`，右侧链接 `--fs-sm/--text-secondary` |
| 最近提交行 | 高度 44px，行间 `--border-default`，hover `--bg-hover`；提交号 `--font-mono/--fs-xs/--text-tertiary`；题目标题 `--fs-base/--fw-medium` 单行省略 |
| 排名行 | 高度 52px；名次徽标 24×24、`--radius-sm`；昵称 `--fs-base/--fw-medium`，学校/分数说明 `--fs-xs/--text-secondary`；右侧指标 `tabular-nums` |
| 精选题单条 | 左侧 6px 色条（`--accent-*` 按 `cover_theme`），标题 `--fs-base/--fw-medium`，进度条 4px `--radius-pill`，填充 `--brand-primary` |
| 动效 | hover 仅改背景/颜色，`--duration-fast`；不引入位移/缩放，避免首页抖动 |

> 动态宽度（进度条、柱状图高度）属于数据驱动样式，按 `frontend/src/styles/README.md` 要求加 `style-allow` 注释说明。

## 7. 性能与容量

| 项 | 估算 |
| --- | --- |
| 首屏请求 | 2 个并发 GET（聚合接口 + 刷题排名），Rating 榜切 Tab 才请求；原首页为 3 个 |
| 响应体积 | 聚合响应 ≈ 15–30 KB（公告 Markdown + 10 条提交 + 3 个题单）；排名 5 条 ≈ 2 KB |
| 服务端开销 | 聚合内 6 组查询并发；`/ranklist/practice`、`/ranklist/rating` 命中 Redis 15s 缓存；提交查询走既有 `(user_id, queued_at)` 索引 |
| 渲染 | 所有列表 ≤ 10 行，无虚拟滚动需求 |

**风险**：聚合接口使首页数据共享同一失败边界（单接口 500 即整块降级），通过「Hero/排名独立」与整块重试缓解；后续可加 10s 短缓存与细粒度降级（见 §11）。

## 8. 安全与合规

- **防泄题红线**：聚合接口的 `recent_submissions` 复用 `/api/v1/submissions` 的 `include_hidden_problems=false` 与 `is_masked` 脱敏逻辑；前端不做任何本地缓存或拼接隐藏题信息。
- **Ranking 口径**：站点 `ranklist_exclude_staff` 由后端生效，首页不提供绕过参数。
- **CSRF/RBAC**：本次全部为 GET 公开读，无状态变更接口。

## 9. 兼容、回滚与测试

- 无迁移、无新依赖；回滚需还原新增聚合路由与 schema 注册、`HomeView.vue`、`home.ts`，并删除 `components/home/*`、`useHomeDashboard.ts`；旧接口保持可用，前端可单独回退到分片请求。
- 测试：
  - 后端：`cargo fmt` / `cargo clippy -- -D warnings` / `cargo test --workspace`；本地启动 API 连接 demo PG/Redis，校验聚合返回、未登录视角、隐藏题提交不出现、`spotlight` 优先级（进行中 > 未开始 > 已结束）。
  - 前端：`RankPreview` Tab 懒加载只请求一次；`RecentSubmissions` 的 `masked` 徽标与空态；通过率 0 提交边界。
  - 门禁：`pnpm i18n:check`、`pnpm typecheck`、`pnpm style:check`、`pnpm build`。
  - 手工：1440 / 1024 / 390 三档 + 亮暗双主题；聚合接口 500 与排名接口 500 两种降级。

## 10. 文案调整清单（含文件路径）

| 文件 | 键 | 新值（zh / en） |
| --- | --- | --- |
| `frontend/src/i18n/locales/zh-CN/nav.ts` | `status` / `ranklist` | `提交` / `排名` |
| `frontend/src/i18n/locales/en-US/nav.ts` | `status` / `ranklist` | `Submissions` / `Ranking` |
| `frontend/src/i18n/locales/zh-CN/status.ts` | `title` | `提交` |
| `frontend/src/i18n/locales/en-US/status.ts` | `title` | `Submissions` |
| `frontend/src/i18n/locales/zh-CN/ranklist.ts` | `title` | `全站排名` |
| `frontend/src/i18n/locales/en-US/ranklist.ts` | `title` | `Global Ranking` |
| `frontend/src/i18n/locales/zh-CN/adminSettings.ts` | `ranklistExcludeStaff` | `全站排名排除管理员与教师` |
| `frontend/src/i18n/locales/en-US/adminSettings.ts` | `ranklistExcludeStaff` | `Exclude admins & teachers from global ranking` |
| `frontend/src/i18n/locales/zh-CN/profile.ts` | `nicknameHelp` | `显示在主页、排名与评论区。` |
| `frontend/src/i18n/locales/en-US/profile.ts` | `nicknameHelp` | `Shown on your profile, ranking and comments.` |

## 11. 演进路线

1. **缓存与降级**：为 `/api/v1/stats/home` 的匿名结果加 10s Redis 短缓存；后续可把各字段改为 `Option` 实现细粒度降级。
2. **个性化 Hero**：登录后展示「我的成长等级 / 积分 / 今日 AC」，需要在 `auth/me` 或聚合响应中补充当日统计。
3. **比赛轻量化参数**：若后续首页需要更多赛事信息，为 `/api/v1/contests` 增加 `status=active|upcoming|ended` 与 `brief=true`。
4. **实时化**：最近提交接入 SSE，替换当前一次性加载。
5. **报名人数 / 题单封面**：需新增字段，属于后续 MINOR 迭代。
