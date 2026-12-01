# HGOJ v3.9.0 技术设计文档（DESIGN）：个人主页与个人中心重构

> **版本**：`v3.9.0`（第二版方案）
> **配套文档**：[`PRD.md`](PRD.md) · [`TASKS.md`](TASKS.md) · 交互 Demo：[`demo/profile-demo.html`](demo/profile-demo.html)

---

## 0. 影响面总览

| 层 | 是否变更 | 说明 |
| --- | --- | --- |
| 数据库迁移 | **是** | 新增 `0011_profile_avatar_bio.sql`：`users.bio`、`site.avatar_provider` 默认配置 |
| 后端 / OpenAPI | **是（增量、向下兼容）** | `PublicUserProfile` / `UserInfo` 新增可选字段；新增 `GET /api/v1/users/{id}/activity`；`PATCH /users/me` 支持 `bio`；系统设置支持 `avatar_provider` |
| 判题 | 否 | — |
| 前端 | **是** | 公开主页、个人中心布局与 6 个子页、头像组件、热力图组件、路由与导航、i18n |
| CI | 否 | 沿用现有门禁 |

---

## 1. 数据库：`0011_profile_avatar_bio.sql`

```sql
-- HGOJ v3.9.0: profile bio & avatar provider
ALTER TABLE users ADD COLUMN IF NOT EXISTS bio varchar(160);

INSERT INTO settings (key, value)
VALUES ('site.avatar_provider', '"cravatar"'::jsonb)
ON CONFLICT (key) DO NOTHING;

-- 热力图按 (user_id, queued_at) 范围聚合（submissions 无 created_at，提交时间列为 queued_at）
CREATE INDEX IF NOT EXISTS submissions_user_queued_idx
  ON submissions (user_id, queued_at);
```

> 实施核对：`submissions` 现有索引仅 `(user_id, id DESC)`，无时间前缀索引，故新增。

---

## 2. 后端 API

### 2.1 头像地址计算（`api/src/avatar.rs`，纯函数 + 单测）

```rust
pub enum AvatarProvider { Cravatar, Gravatar, None }

pub fn avatar_url(provider: AvatarProvider, email: &str) -> Option<String> {
    let hash = hex::encode(Sha256::digest(email.trim().to_lowercase().as_bytes()));
    match provider {
        AvatarProvider::Cravatar => Some(format!("https://cravatar.cn/avatar/{hash}?d=404&s=320")),
        AvatarProvider::Gravatar => Some(format!("https://www.gravatar.com/avatar/{hash}?d=404&s=320")),
        AvatarProvider::None => None,
    }
}
```

- 选用 SHA-256（Gravatar 与 Cravatar 均已支持），不用 MD5。
- `d=404`：用户没设置头像时返回 404，由前端回落到默认图案头像，便于区分「有头像 / 没头像」。
- 头像来源从 `settings` 读取，复用现有站点配置缓存。

### 2.2 响应字段扩展（均为新增可选字段，向下兼容）

```rust
// routes/extras.rs
pub struct PublicUserProfile {
    // ... 现有字段不变
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    /// 复用 v3.1.0 `ProblemStatsResponse`（按难度 solved/attempted/total，仅公开题）
    pub problem_stats: ProblemStatsResponse,
    /// 按通过提交数统计的常用语言，最多 5 个（仅公开题）
    pub language_stats: Vec<UserLanguageStat>,
}
// hgoj_db::profile::UserLanguageStat { language_id: i16, name: String, accepted: i64 }

// routes/auth.rs
pub struct UserInfo { /* ... */ pub avatar_url: Option<String>, pub bio: Option<String> }

// PATCH /api/v1/users/me
pub struct UpdateProfileRequest { pub nickname: String, pub school: Option<String>, pub bio: Option<String> }
```

- `bio`：去除首尾空白后最长 160 个字符（按 Unicode 字符计数），超长返回 `AppError::Validation`，前端用 `errors.codes.*` 显示本地化提示；签名接入 v3.7.0 敏感词检测（`moderation::check_text`），命中时拒绝保存。
- `problem_stats` 直接复用 `get_user_problem_stats(pool, None, Some(user_id), include_hidden=false)`；前端 `DifficultyRing` 按 `utils/difficulty.ts` 把稀疏难度值聚合为 5 档展示。
- 已解统计沿用 `solved_problem_ids` 的可见性过滤逻辑（红线 1）。

### 2.3 新增 `GET /api/v1/users/{id}/activity`

```text
GET /api/v1/users/{id}/activity?year=2026      # 省略 year = 过去 365 天
200 → UserActivityResponse
{
  "range_start": "2025-12-02", "range_end": "2026-12-01",
  "days": [{ "date": "2026-11-30", "submissions": 7, "accepted": 3 }],   // 只返回非零日
  "total_submissions": 1284, "active_days": 163,
  "max_streak": 21, "current_streak": 7,
  "available_years": [2026, 2025]
}
```

```sql
SELECT (s.created_at AT TIME ZONE $tz)::date AS d,
       count(*) AS submissions,
       count(*) FILTER (WHERE s.result = 'accepted') AS accepted
FROM submissions s
JOIN problems p ON p.id = s.problem_id
WHERE s.user_id = $1
  AND s.created_at >= $start AND s.created_at < $end
  AND ($is_admin OR p.is_visible = true)          -- 红线 1：隐藏题不计入
GROUP BY d ORDER BY d;
```

- 时区：使用站点配置时区（缺省 `Asia/Shanghai`），与前端日期显示一致。
- 连续天数在 Rust 中按 `days` 计算；`available_years` 取用户注册年到当前年。
- 缓存：Redis key `user_activity:v1:{id}:{year|last}`，TTL 600s（统计口径对所有访客一致，始终排除隐藏题，因此无需区分访客身份）；缓存的 `range_end` 与当天不一致时视为过期；新提交不主动清缓存（允许最多 10 分钟延迟）。
- 限流：沿用公开读接口的 IP 限流策略。
- `#[utoipa::path]` + `ToSchema`，在 `openapi.rs` 注册；运行 `./scripts/export-openapi.sh`。

### 2.4 系统设置

- `GET/PUT /api/v1/admin/settings` 增加 `avatar_provider: "cravatar" | "gravatar" | "none"`（只有 Admin 能改，校验 CSRF）。
- `AdminSettingsView` 的「站点」分组增加单选项，并附说明「外部头像服务会收到用户邮箱的哈希值」。

### 2.5 复用的现有接口

| 用途 | 接口 |
| --- | --- |
| 待攻克 | `GET /api/v1/problems?status=attempted&page_size=5`（已有当前用户解题状态过滤） |
| 最近通过 | `GET /api/v1/submissions?user_id=&result=accepted&page_size=6` |
| 我的提交 | `GET /api/v1/submissions?user_id=&result=&language_id=&page=` |
| 我的题单 | `GET /api/v1/problem-lists?mine=true` |
| 积分 | `GET /api/v1/points/me`、`GET /api/v1/points/ledger` |
| Rating | `GET /api/v1/users/{id}/rating-history` |
| 改密 | `POST /api/v1/auth/password`（`auth.changePassword`） |

> 「最近通过」只展示题号和时间，查不到题目标题时只显示题号，不新增接口。

---

## 3. 前端结构

```text
frontend/src/
├── components/
│   ├── UserAvatar.vue              # avatar_url → <img>，加载失败 / 为空 → Identicon；props: user, size
│   ├── Identicon.vue               # 5×5 对称 SVG，根据 username 哈希生成，颜色取 --accent-* 令牌
│   ├── ActivityHeatmap.vue         # 53×7 网格 + 月份/星期标签 + 图例 + 连续天数摘要 + 年份切换
│   └── DifficultyRing.vue          # SVG 环形进度 + 难度分行
├── views/user-home/                # 公开主页 /users/:id
│   ├── UserHomeView.vue            # 二栏外壳 + Tab（?tab=）
│   ├── UserHomeAside.vue           # 头像、昵称、签名、徽章、元信息、常用语言
│   └── tabs/{OverviewTab,RatingTab,SolvedTab}.vue
└── views/profile/                  # 个人中心 /profile/*
    ├── ProfileLayout.vue           # 页头 + 左菜单 + <router-view>
    ├── ProfileNav.vue              # 分组菜单（桌面竖排 / 手机横向标签栏）
    ├── menu.ts
    └── sections/{Overview,Submissions,Lists,Points,Settings,Security}Section.vue
```

删除：`views/UserProfileView.vue`、`views/ChangePasswordView.vue`。`RatingChart.vue` 保留，增加 `bands` 属性以绘制段位背景。

### 3.1 路由

```ts
{ path: 'users/:id', name: 'user-home', meta: { titleKey: 'nav.userProfile' },
  component: () => import('@/views/user-home/UserHomeView.vue') },          // Tab 由 ?tab= 驱动
{ path: 'profile', component: () => import('@/views/profile/ProfileLayout.vue'),
  meta: { requiresAuth: true, titleKey: 'nav.profile' },
  children: [
    { path: '', redirect: { name: 'profile-overview' } },
    { path: 'overview',    name: 'profile-overview',    meta: { titleKey: 'profile.menu.overview' },    component: () => import('@/views/profile/sections/OverviewSection.vue') },
    { path: 'submissions', name: 'profile-submissions', meta: { titleKey: 'profile.menu.submissions' }, component: ... },
    { path: 'lists',       name: 'profile-lists',       meta: { titleKey: 'profile.menu.lists' },       component: ... },
    { path: 'points',      name: 'profile-points',      meta: { titleKey: 'profile.menu.points' },      component: ... },
    { path: 'settings',    name: 'profile-settings',    meta: { titleKey: 'profile.menu.settings' },    component: ... },
    { path: 'security',    name: 'profile-security',    meta: { titleKey: 'profile.menu.security' },    component: ... },
  ] },
{ path: 'change-password', redirect: '/profile/security' },
```

- 强制改密守卫目标改为 `'/profile/security'`。
- `i18n/title.ts` 支持「子标题 - 父标题 - HGOJ」两级标题。
- 公开主页不再重定向本人，保持「本人与他人看到同一页」。

### 3.2 数据加载

| 页面 | 首屏请求 | 按需加载 |
| --- | --- | --- |
| 公开主页·概览 | `users/{id}`、`users/{id}/activity` | `rating-history`（Rating 卡）、最近通过 |
| 公开主页·Rating | — | `rating-history`（与概览共用缓存） |
| 公开主页·已解 | — | 无（`solved_problem_ids` 已在资料中；题号块统一使用 AC 配色，按题着色列为后续可选项） |
| 个人中心布局 | 用 `auth.user`（已有），不额外请求 | — |
| 个人中心·概览 | `points/me`、`users/{me}/activity`（连续提交天数）、`problems?status=attempted`、`submissions?user_id=` | — |
| 其他子页 | 各自接口 | `<keep-alive>` 保留列表状态 |

### 3.3 关键组件说明

**UserAvatar**
```vue
<img v-if="url && !failed" :src="url" :alt="t('profile.avatar.alt', { name })" loading="lazy"
     referrerpolicy="no-referrer" @error="failed = true" />
<Identicon v-else :seed="username" />
```
- 尺寸用 `size` 属性按预设档位 `xs 24 / sm 32 / md 40 / lg 72 / xl 260` 映射到 class，避免内联样式；
- 本次会话内记住加载失败的地址，避免同一用户的头像在多处重复请求。

**ActivityHeatmap**
- CSS Grid：`grid-template-columns: 28px repeat(53, var(--heat-cell))`，`--heat-cell: 11px`；颜色 5 档 `--heat-0..4`（亮/暗两套，写在 `tokens.css` 新增的「数据可视化」分区）；
- 分档阈值：0 / 1–2 / 3–5 / 6–9 / ≥10；
- 每格 `aria-label="2026-11-30：7 次提交"`；整体 `role="img"`，附可见的文字摘要；
- 窄屏外层 `.scroll-x`，初始滚动到最右（最近日期）；
- 月份和星期标签使用 `Intl.DateTimeFormat(locale)`，跟随当前语言。

**ProfileNav**
- 不使用 `el-menu`，用 `<nav><ul><router-link>` 自行实现：当前项使用 `--bg-active` 背景加左侧 4px `--brand-primary` 指示条；
- 手机端（< 768px）：`display:flex; overflow-x:auto`，隐藏分组标题和图标，当前项改为底部指示条，`position: sticky; top: var(--nav-height)`。

### 3.4 样式令牌新增（`tokens.css`）

```css
/* Layout */
--profile-aside-width: 296px;
--center-aside-width: 240px;
/* Data viz: activity heatmap */
--heat-0: #ebedf0; --heat-1: #bbf7d0; --heat-2: #4ade80; --heat-3: #16a34a; --heat-4: #166534;
html.dark { --heat-0: #1e293b; --heat-1: #14532d; --heat-2: #15803d; --heat-3: #22c55e; --heat-4: #86efac; }
```

数据驱动的样式（Rating 颜色、进度百分比、语言比例条宽度、热力图格子位置）按 `styles/README.md` 加 `style-allow` 注释，或改用 CSS 自定义属性（`:style="{ '--pct': pct + '%' }"`）。

---

## 4. 国际化

`profile` 命名空间新增（中英文同步）：

```ts
menu:     { groupMine, groupSettings, overview, submissions, lists, points, settings, security, publicHome, navLabel },
home:     { selfBanner, enterCenter, editProfile, joinedAt, solvedRank, ratingRank, languages, tabs: { overview, rating, solved } },
overview: { solveProgress, submitStats, acceptRate, recentAc, viewAll, ratingCurrent, ratingMax, ratingContests },
activity: { title, titleYear, pastYear, activeDays, maxStreak, currentStreak, less, more, cell },
dashboard:{ greeting: { morning, afternoon, evening }, balance, lifetime, todayPractice, streak, todo, todoHint, capabilities, recentSubs },
settings: { bio, bioHelp, avatar, avatarFromCravatar, avatarFromGravatar, avatarDefault, accountInfo, unsavedConfirm, ... },
security: { title, password, email, emailChangeLater },
avatar:   { alt },
```

`nav` 命名空间新增 `myHome`、`settings`。文案中的字面 `@` 必须写成 `{'@'}`。

---

## 5. 安全与红线核对

| 红线 | 措施 |
| --- | --- |
| 1 隐藏题不泄露 | `activity`、`solved_by_difficulty`、`language_stats` 对非 Admin 都加 `is_visible = true` 过滤 |
| 2 RBAC / CSRF | `PATCH /users/me`（bio）与 settings 修改沿用 `verify_csrf`；`avatar_provider` 只有 Admin 能改 |
| 3 OpenAPI 单一事实源 | 新字段、新接口都加上 utoipa 标注并注册；重新生成 `schema.d.ts` |
| 5 迁移 | 新文件 `0011`，可重复执行（`IF NOT EXISTS` / `ON CONFLICT DO NOTHING`） |
| 7 样式令牌 | 只用令牌，新增令牌写进 `tokens.css` |
| 8 i18n | 全部文案用 `t()`，中英文同步 |
| 隐私 | 前端拿不到邮箱原文，只拿到哈希后的地址；管理员可关闭外部头像 |

---

## 6. 风险

| 风险 | 应对 |
| --- | --- |
| Cravatar / Gravatar 不可用或很慢 | `loading="lazy"` + 失败回落默认头像 + 管理员可设为 `none` |
| 提交量大的用户聚合慢 | `(user_id, created_at)` 索引 + 10 分钟 Redis 缓存 + 只按天汇总 |
| 公开主页「已解」按难度着色需要题目难度 | 资料接口已返回 `solved_by_difficulty` 计数；按题着色需要 `solved_problems: [{id, difficulty}]`，作为实施时的可选项（不改变 `solved_problem_ids` 原有字段） |
| 旧链接 `/profile` 原先展示的是公开资料 | 落到个人中心概览，页头提供「查看我的公开主页」 |

---

## 7. 测试

- 后端：`avatar_url` 单测（大小写/空白规范化、三种来源）；`activity` 集成测试（隐藏题不计入、跨年、连续天数）；`bio` 长度与敏感词校验。
- 前端：`style:check` / `i18n:check` / `typecheck` / `build`。
- 手工走查：{他人主页, 本人主页, 个人中心 6 个子页, 强制改密} × {1440, 1024, 768, 375} × {亮, 暗} × {有头像, 无头像, provider=none}。
- 回归：`bash scripts/full-compose-test.sh`。
