# HGOJ v3.9.0 分阶段实施清单（TASKS）

> **版本**：`v3.9.0` ｜ **状态**：已发布（2026-12-02）
> **建议分支**：`feat/v3.9.0-profile-home`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md) ｜ **Demo**：[`demo/profile-demo.html`](demo/profile-demo.html)

---

## 阶段 0：版本规划与文档审阅
- [x] 第一版 PRD / DESIGN / TASKS，登记 `docs/releases/README.md` 与 `CHANGELOG.md`
- [x] 第一轮评审：包含我的提交/题单、使用 `/profile/*`、保留 `/change-password` 重定向
- [x] 第二版方案：拆分公开主页与个人中心、邮箱头像、热力图等；交互 Demo
- [x] 第二轮评审：头像默认 `cravatar`、加入个性签名、热力图按提交次数、本版本不做隐私开关；复核最新提交 `f83f0f4`（v3.8.0 走查修复：暗色 `plain` 标签对比度、抽屉按钮对齐、管理端侧栏 sticky）无冲突

## 阶段 1：后端与迁移
- [x] `migrations/0011_profile_avatar_bio.sql`（DESIGN §1）
- [x] `domain/src/profile.rs`（`AvatarProvider` / `avatar_url` / `activity_streaks`）+ 单测；`site.avatar_provider` 读取与 Admin 设置读写
- [x] `PublicUserProfile` / `UserInfo` 增加 `avatar_url`、`bio`、`problem_stats`（复用 `ProblemStatsResponse`）、`language_stats`
- [x] `PATCH /users/me` 支持 `bio`（≤160 字 + 复用评论敏感词库 `screen_profile_text`：mask 打码、block/review 拒绝）
- [x] `GET /users/{id}/activity`（可见性过滤、时区、连续天数、Redis 缓存）（连续天数纯函数单测；DB 集成测试待 Compose 环境验证）
- [x] utoipa 注册，执行 `./scripts/export-openapi.sh`
- [x] 验证：`cargo check --workspace && cargo test --workspace`、`cargo clippy -D warnings`、`cargo fmt --check`

## 阶段 2：前端基础组件与令牌
- [x] `tokens.css` 新增布局与热力图令牌（亮/暗）
- [x] `UserAvatar.vue`、`Identicon.vue`、`ActivityHeatmap.vue`、`DifficultyRing.vue`；`RatingChart` 增加段位背景
- [x] 顶栏用户菜单接入头像并调整菜单项（PRD FR-4.1）

## 阶段 3：公开主页 `/users/:id`
- [x] `views/user-home/`：外壳、左侧身份栏、3 个 Tab（`?tab=`）
- [x] 本人编辑资料入口；手机布局
- [x] 删除 `UserProfileView.vue`

## 阶段 4：个人中心 `/profile/*`
- [x] 路由嵌套、`/change-password` 重定向、强制改密守卫、两级标题
- [x] `ProfileLayout` / `ProfileNav`（桌面竖排 / 手机横向标签栏）
- [x] 概览、我的提交、我的题单、积分与成长、基本资料（含签名、头像说明、未保存确认）、账号安全
- [x] `StatusView` 支持 `?username=` 初始化筛选
- [x] 删除 `ChangePasswordView.vue`
- [x] Admin 系统设置增加头像来源选项

## 阶段 5：i18n、打磨与验收
- [x] `profile` / `nav` / `adminSettings` 中英文文案（`ProblemListsView` 支持 `?tab=personal` 深链）
- [x] 骨架屏、空状态、无障碍属性、减少动效
- [x] PRD §7 验收标准逐条走查（含手机 375px、亮/暗、三种头像状态；并修复走查发现的 4 项细节：提交/积分表宽溢出、时间列误译「耗时」、热力图桌面多余列滚动条、嵌套 `<main>` 与头像加载闪烁）
- [x] `pnpm style:check`（0 error，静态内联 48/60）、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build`；`cargo check/clippy/test`
- [x] `bash scripts/full-compose-test.sh`（Suites A–F 全通过）+ v3.9.0 9 项专项 E2E + 33 题种子导入 + 并发压测（`contest-stress-test.py` 2×API/2×Judge 154/154 零错 + 32 并发 719 RPS）+ 30.8 万提交/5039 用户数据量测试（定位并修复 `get_user_global_ranks` 全表扫描瓶颈，改为 Redis Hash O(1) 缓存 + `user_problem_status` 索引扫描 + `tokio::try_join!`，`/users/39` 从 200ms 降至 3.85ms）
- [x] 按 `docs/releases/README.md §4` 同步版本号 `3.9.0`、刷新 OpenAPI、归档 `CHANGELOG.md`、编写 `RELEASE_NOTES.md`、更新 `docs/releases/README.md` 与 `AGENTS.md` 并发布 `v3.9.0` Tag / Release
