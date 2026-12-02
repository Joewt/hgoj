# HGOJ v3.9.0 发布说明（Release Notes）

> **版本**：`v3.9.0` ｜ **发布日期**：2026-12-02 ｜ **类型**：MINOR（个人主页与个人中心重构、邮箱头像、个性签名、提交热力图与大库排行缓存优化）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

`v3.9.0` 将原本纵向堆叠在单页的 `/profile` 与 `/users/:id` 重构为职责分明的「**公开主页** + **个人中心**」双入口，并补齐邮箱头像、个性签名、提交热力图与大库性能优化：

1. **GitHub / LeetCode 风格公开主页（`/users/:id`）**：
   - **左栏身份信息**：大头像、昵称、`@username`、个性签名、成长等级与 Rating 徽章、学校、角色、全站解题/Rating 排名、注册时间与常用语言 Top 3 比例条（本人额外显示「编辑资料」按钮）；桌面吸顶，手机自动转为 72px 头像与昵称并排。
   - **右侧三标签页（`?tab=overview|rating|solved`）**：
     - **概览**：按难度分组的解题进度环（`DifficultyRing`）、提交统计卡片、提交活跃热力图（`ActivityHeatmap`，支持过去一年与自然年切换、活跃天数/最长连续/当前连续）、Rating 走势小卡与最近通过列表；
     - **竞赛 Rating**：支持 Codeforces 风格段位背景着色的 `RatingChart` 与比赛历史表；
     - **已解题目**：支持题号搜索、升序/降序切换与分批展开。
2. **左侧菜单 + 右侧功能区个人中心（`/profile/*`）**：
   - 拆分为 6 个独立子路由，刷新、分享、浏览器前进/后退均可准确定位，手机端自动转为顶部吸顶横向标签栏：
     - **我的**：概览（`/profile/overview`，含问候语、可用积分/成长值/今日练习/连续提交指标卡、待攻克题目、成长权益与最近提交）、我的提交（`/profile/submissions`，支持结果/语言筛选并深链状态页）、我的题单（`/profile/lists`，深链题单页个人标签）、积分与成长（`/profile/points`，流水分页同步 `?page=`）；
     - **设置**：基本资料（`/profile/settings`，昵称/个性签名/学校编辑、未保存离开确认、头像预览与账号信息只读展示）、账号安全（`/profile/security`，收拢修改密码表单与强制改密流程）；
     - 另提供「我的公开主页 ↗」直达入口；旧链接 `/change-password` 保留并自动重定向至 `/profile/security`。
3. **邮箱哈希头像与个性签名**：
   - 后端基于邮箱 SHA-256 哈希生成 `avatar_url`（`d=404`），邮箱原文不暴露给前端；站点默认采用国内可访问的 **Cravatar**（兼容 Gravatar），管理员可在「系统设置」中切换 `cravatar` / `gravatar` / `none`。
   - 前端新增 `UserAvatar` 与 `Identicon`（5×5 确定性对称图案头像），底层常驻默认图案、`<img>` 加载完成后淡入，离线或未设头像时零裂图、零白闪。
   - 新增最多 160 字符的个性签名（`users.bio`），复用 v3.7.0 敏感词库抗绕过筛查（`mask` 打码、`block`/`review` 拒绝）。
4. **个人主页全站排名 O(1) 缓存优化**：
   - 大数据量压测（5,039 用户 / 30.8 万提交）发现原 `get_user_global_ranks` 每次访问 `/api/v1/users/{id}` 均会全表扫描 `submissions` 与 `user_problem_status`。
   - 新增 `get_all_user_global_ranks` + Redis Hash 缓存 `hgoj:ranklist:global_ranks:{ex}`（`HMGET` O(1) 查询、单飞锁防击穿、60s TTL、接入 `invalidate_ranklists`），`get_user_submission_stats` 改走 `user_problem_status` Index Only Scan，`get_public_user` 并行 `tokio::try_join!`，30.8 万提交库下 `/api/v1/users/{id}` 热缓存延迟由 `200.30 ms` 降至 **`3.85 ms`**（提升约 52×）。

---

## 2. 升级与迁移说明

- **数据库迁移**：新增 [`backend/migrations/0011_profile_avatar_bio.sql`](../../../backend/migrations/0011_profile_avatar_bio.sql)（服务启动时自动幂等执行）：
  - `users` 表新增可空列 `bio varchar(160)`；
  - `settings` 表写入默认配置 `site.avatar_provider = "cravatar"`（已存在则保留）；
  - `submissions` 表新增复合索引 `submissions_user_queued_idx (user_id, queued_at)` 支撑热力图查询。
- **API 契约（向下兼容增量变更）**：
  - 新增 `GET /api/v1/users/{id}/activity`（支持 `?year=`，严格排除隐藏题，按 `Asia/Shanghai` 分天统计，Redis 10 分钟缓存）；
  - `PublicUserProfile` 新增 `avatar_url`、`bio`、`problem_stats`、`language_stats`；`UserInfo` 新增 `avatar_url`、`bio`；
  - `PATCH /api/v1/users/me` 新增可选字段 `bio`；`SiteSettings` / `PATCH /api/v1/admin/settings` 新增 `avatar_provider`。
- **Breaking Changes**：无。旧链接 `/profile` 自动进入 `/profile/overview`，`/change-password` 自动重定向至 `/profile/security`，`/users/:id` 保持不变。

---

## 3. 验证记录

- **后端质量门禁**：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全通过（新增 4 项 `avatar_url` / `AvatarProvider` / `activity_streaks` / `screen_profile_text` 单元测试）。
- **前端质量门禁**：`pnpm style:check`（`0 errors, 0 warning(s), 48/60 static inline styles`）、`pnpm i18n:check`（`1338` 静态键全覆盖、`zh-CN`/`en-US` 编译无误）、`pnpm typecheck`、`pnpm build` 全通过。
- **Docker Compose 全量 E2E**：`scripts/full-compose-test.sh`（Suites A–F 全通过）、v3.9.0 9 项专项接口验收（含隐藏题隔离红线、敏感词绕过拦截、强制改密与 Redis 缓存验证）及 33 题种子导入全通过。
- **浏览器实机走查**：桌面 `1440×900` 亮/暗主题与移动 `375×812` 全路径走查通过，并修复 4 项细节（提交/积分表桌面列宽溢出、时间列误译「耗时」、热力图幽灵列滚动条、嵌套 `<main>` 地标与头像加载白闪）。
- **压测与大数据量验证**：
  - 基线 32 并发读取：16,319 请求、**719.2 RPS、0 错误**（P50 `40.3 ms`）；
  - 多副本竞赛压测（`scripts/contest-stress-test.py`，2×API + 2×Judge）：154/154 实判完成无偏差、36/36 跨副本 SSE 完整、32 并发读风暴 13,872 请求（**504.3 RPS、0 错误**）；
  - 5,039 用户 / 1,050 题 / 308,190 提交大库 `EXPLAIN (ANALYZE, BUFFERS)` 与压测：验证新索引生效并落地 Redis Hash 排名缓存优化。
