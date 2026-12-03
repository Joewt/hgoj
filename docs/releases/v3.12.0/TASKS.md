# HGOJ v3.12.0 实施清单（TASKS）— 首页内容优化与导航文案调整

> **版本**：`v3.12.0` ｜ MINOR ｜ 关联：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md)

## 阶段零：规划与评审（已完成）

- [x] 编写 [`PRD.md`](PRD.md)（背景 / 目标 / FR / NFR / 验收标准 / 不在范围）
- [x] 编写 [`DESIGN.md`](DESIGN.md)（布局栅格 / 聚合接口契约 / 组件拆分 / i18n 键 / 视觉规范 / 性能与安全 / 演进）
- [x] 制作首页效果图原型 [`demo/home-demo.html`](demo/home-demo.html)，渲染 [`home-light.png`](demo/home-light.png) / [`home-dark.png`](demo/home-dark.png)（桌面 1440）
- [x] 评审通过：不加额外模块、升级 v3.12.0（新增聚合接口）、保留 Hero 渐变 / 通过率第 5 格 / 前三名金银铜

## 阶段一：文案调整（已应用）

- [x] `nav.status`：提交状态 → 提交（zh）/ Status → Submissions（en）
- [x] `nav.ranklist`：排行榜 → 排名（zh）/ Ranklist → Ranking（en）
- [x] `status.title`：提交状态 → 提交（zh）/ Submission Status → Submissions（en）
- [x] `ranklist.title`：全站排行榜 → 全站排名（zh）/ Global Ranklist → Global Ranking（en）
- [x] `adminSettings.ranklistExcludeStaff`、`profile.nicknameHelp` 交叉引用同步（zh / en）
- [x] `pnpm i18n:check` 通过

## 阶段二：后端聚合接口

- [x] `backend/crates/api/src/routes/extras.rs` 新增 `home_stats`：`tokio::try_join!` 并发 overview / 7 日趋势 / 公告 5 条 / 赛事聚焦 / 最近提交 10 条 / 精选题单 3 个
- [x] 赛事聚焦单条 SQL（`hgoj_db::contests::get_home_contest_spotlight`）：进行中 → 最早未开始 → 最近结束，不返回 `description_md`
- [x] 最近提交复用 `db_list_submissions`（`include_hidden_problems=false`）与 `to_submission_summary`
- [x] 精选题单复用 `list_problem_lists`（featured），公告复用 `list_announcements`（public，5 条）
- [x] 新增 `HomeStatsResponse` / `HomeContestSpotlight` ToSchema
- [x] `routes/mod.rs` 注册 `GET /api/v1/stats/home`，`openapi.rs` 注册路径与 schema
- [x] `cargo fmt` / `cargo check -p hgoj-api` / `cargo clippy -p hgoj-api --all-targets -- -D warnings`

## 阶段三：契约生成

- [x] `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] 确认 `HomeStatsResponse` 类型在前端可用（`api/client.ts` 导出别名）

## 阶段四：前端数据层

- [x] 新增 `frontend/src/composables/useHomeDashboard.ts`
  - [x] `onMounted` 并发请求 `GET /api/v1/stats/home` 与 `GET /api/v1/ranklist/practice?scope=all&sort=solved&page_size=5`
  - [x] 聚合区与排名两套独立 `loading / error`，各自支持重试
  - [x] 30s 倒计时 tick 与 `onBeforeUnmount` 清理；跨过起止时间重新计算状态
  - [x] Rating 榜懒加载（`loadRating()`，仅请求一次）
  - [x] 今日通过率计算（0 提交显示 `—`）
- [x] 抽取纯函数 `contestPhase()` / `contestRemainingMs()` / `todayPassRate()`

## 阶段五：首页组件与布局

- [x] `components/home/HomeHero.vue`（标题 / 副标题 / 三个 CTA，随机一题跳转）
- [x] `components/home/ContestSpotlight.vue`（状态、时间、题数、Rated、评分制、进入按钮）
- [x] `components/home/RecentSubmissions.vue`（10 行、`ResultBadge`、相对时间、`masked`）
- [x] `components/home/RankPreview.vue`（刷题 / Rating Tab、前三名次色、我的排名、完整排名）
- [x] `components/home/FeaturedLists.vue`（前 3 个题单、进度条、`cover_theme` 色条）
- [x] 重写 `views/HomeView.vue`：Hero + 数据概览（含通过率）+ 主栏/侧栏栅格 + 公告弹窗保留
- [x] 空态 / 骨架 / 错误重试接入 `SkeletonBlock` / `EmptyState`

## 阶段六：i18n 与响应式

- [x] `zh-CN/home.ts`、`en-US/home.ts` 新增 `hero.randomProblem`、`stats.passRate`、`spotlight.*`、`recent.*`、`rank.*`、`lists.*`、`trend.viewAll`
- [x] 断点验证：≥1280 双列、1024–1279 双列收窄、768–1023 单列、<768 精简列（1440 / 1024 / 768 / 390 均无横向溢出）
- [x] 修复移动端侧栏 `align-items: start` 导致的卡片宽度不一致、趋势图 7 列换行问题
- [x] 亮 / 暗主题下名次色、进度条、赛事卡片对比度检查
- [x] 键盘可达性与 `aria-label`（可点击行、Tab `role="tab"`、倒计时 `aria-live="off"`）

## 阶段七：验收与发布准备

- [x] `cd frontend && pnpm i18n:check`（1500 静态键 / 1784 语言包键）
- [x] `cd frontend && pnpm typecheck`
- [x] `cd frontend && pnpm style:check`（0 error，静态内联样式 46/60）
- [x] `cd frontend && pnpm build`
- [x] `cd backend && cargo test --workspace`（30 + 3 + 29 + 10 全部通过）
- [x] 本地真实链路：demo 数据导入独立 PG/Redis + 新 API + `vite dev`，验证页面、隐藏题过滤、Rating 懒加载与四档宽度
- [x] 版本号 3.12.0（`Cargo.toml` / `package.json` / `openapi.rs`）
- [x] 编写 `RELEASE_NOTES.md`，`CHANGELOG.md` 归档到 `[3.12.0] - 2026-12-03`
- [x] 更新 `docs/releases/README.md` 版本总览（待发布）与 `AGENTS.md` 当前基线
- [x] 生产 / 演示部署成功且线上版本为 `3.12.0`（Demo 工作流 47013611373，生产工作流 47016779205，`hgoj.ac/api/openapi.json` 返回 3.12.0）
