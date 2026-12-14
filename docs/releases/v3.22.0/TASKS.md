# HGOJ v3.22.0 实施清单

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 验收矩阵：[LAYOUT_ACCEPTANCE](LAYOUT_ACCEPTANCE.md) ｜ 上一版：[v3.21.0](../v3.21.0/PRD.md)

## Steps

- [x] 1. 补齐 v3.22.0 文档、版本号与验收矩阵
- [x] 2. 题库列表：粘性筛选、可折叠统计栏、移动端筛选抽屉
- [x] 3. 比赛列表：全宽表格、列优先级与分页位置
- [x] 4. 个人中心与用户主页：收窄侧栏、放宽内容
- [x] 5. 管理后台：统一 PageHeader、列表页粘性页头、表单宽度
- [x] 6. 移动端与键盘可访问性回归
- [x] 7. 跨主题人工截图矩阵与门禁验证
- [x] 8. 发布说明与版本交接

---

## 1. 文档、版本号与验收矩阵

- [x] 补全 `docs/releases/v3.22.0/PRD.md`（背景、范围、决策、验收标准）。
- [x] 补全 `docs/releases/v3.22.0/DESIGN.md`（三处布局、断点、交互、可访问性）。
- [x] 按本清单展开 `docs/releases/v3.22.0/TASKS.md`。
- [x] 新增 `docs/releases/v3.22.0/LAYOUT_ACCEPTANCE.md` 人工截图矩阵。
- [x] 版本号统一到 `3.22.0`：
  - `backend/Cargo.toml` 的 `[workspace.package].version`
  - `frontend/package.json` 的 `version`
  - `backend/crates/api/src/openapi.rs` 的 `info(version = ...)`
  - `desktop/Cargo.toml` 的 `[workspace.package].version` 与 `desktop/hgoj-tauri/tauri.conf.json` 的 `version`（桌面端 5 处一致性门禁）
  - `docs/openapi.json` 的 `info.version`（运行导出脚本）
- [x] 确认无后端契约、无迁移、无 OpenAPI 字段变更（`schema.d.ts` 无契约漂移）。

**验证**：`git diff --stat` 确认只涉及文档与版本号；`./scripts/export-openapi.sh` 后 `schema.d.ts` 无契约变化。

**备注**：v3.22.0 PRD / DESIGN / TASKS / LAYOUT_ACCEPTANCE 已落地；版本号同步到 `3.22.0`，`Cargo.lock` 随之更新；`./scripts/export-openapi.sh` 重新导出后 `schema.d.ts` 无契约漂移，`docs/openapi.json` 仅 `info.version` 变化；发布时补同步 `desktop/Cargo.toml` 与 `tauri.conf.json` 到 `3.22.0`（桌面 CI 5 处版本门禁，`prepare-desktop.sh --check-versions` 通过）。

## 2. 题库列表：粘性筛选、可折叠统计栏、移动端筛选抽屉

- [x] `frontend/src/utils/problemLayout.ts` 新增 `SIDEBAR_COLLAPSED_KEY`、`defaultSidebarCollapsed`、`readSidebarCollapsed`、`writeSidebarCollapsed`。
- [x] `ProblemListView.vue`：
  - [x] 用 `.filter-sticky` 包住筛选区，`top: var(--nav-height)`、背景 `--bg-canvas`、`z-index: var(--z-sticky)`。
  - [x] `.sidebar-col#problem-sidebar` 包裹统计栏，`aria-controls` 目标可用。
  - [x] `sidebarCollapsed` 初始化：`≥1280px` 展开、`1024–1279.98px` 折叠；仅用户切换时写本地键。
  - [x] `.main-grid` 展开 `minmax(0,1fr) 290px` / 折叠 `minmax(0,1fr)`，`<1024px` 单列且侧栏位于表格下方。
  - [x] 移动端「筛选」按钮 + `ProblemFilterDrawer`；应用后关闭并回第 1 页。
- [x] `ProblemFilterBar.vue`：
  - [x] 新增 `sidebarCollapsed` / `showSidebarToggle` props 与 `toggle-sidebar` emit。
  - [x] 工具条末尾「统计栏」切换按钮，`aria-expanded` + `aria-controls`。
  - [x] 新增 `variant?: 'default' | 'drawer'`，`drawer` 下控件占满宽度、隐藏随机按钮。
- [x] 新增 `ProblemFilterDrawer.vue`：`el-drawer`（btt）、底部清空 / 应用、复用同一筛选状态。
- [x] 新增文案 `problem.sidebar.showStats / hideStats`、`problem.filters.openFilters / applyFilters`，zh-CN / en-US 同步。
- [x] 标签云、分区、难度、状态、排序、随机抽题、收藏逻辑不变。
- [x] 表格保持默认密度与底部右侧分页。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm i18n:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：新增 `SIDEBAR_COLLAPSED_KEY` 与 `defaultSidebarCollapsed / readSidebarCollapsed / writeSidebarCollapsed`；`ProblemListView` 加入 sticky 筛选层、统计栏折叠（≥1280 展开、1024–1279 折叠、<1024 单列在表格下方）与 360px 筛选抽屉；`ProblemFilterBar` 新增 `stats-toggle`、`variant="drawer"`；新增 `ProblemFilterDrawer.vue`。实测 1440 默认 `1280px`（表格占满，展开时 `970+290`）、1024 默认折叠 `976px`、切换后 `666+290` 且刷新保留，滚动 700px 后筛选条 `top=56`；360 抽屉打开、底部「清空全部 / 应用筛选」可用，页面 0 横向溢出。`pnpm style:check / i18n:check / test / typecheck / build` 全绿（186 个前端用例）。

## 3. 比赛列表：全宽表格、列优先级与分页位置

- [x] `ContestsView.vue` 保持 `PageHeader` + 单张全宽表格；无状态 Tabs、无搜索。
- [x] 保持 `id / title / status` 主列与 `startAt / duration / problemCount` 次列优先级。
- [x] `title` 列 `min-width` 220 → 260；其余列宽不动。
- [x] `.pager` 内边距改为令牌，仍右下对齐并保留顶部分隔线。
- [x] 空态与行内状态标签保持；数据请求与分页行为不变。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：标题列 `min-width: 260`，`.pager` 改用 `--space-3 / --space-4` 令牌；无状态 Tabs、无搜索框。实测 1440 表格宽 1278、1024 为 982、768 为 726 且标题列均为 260，页面 0 横向溢出；本地演示库无比赛数据，空态与分页右下位置已确认。

## 4. 个人中心与用户主页：收窄侧栏、放宽内容

- [x] `tokens.css`：`--center-aside-width: 220px`、`--profile-aside-width: 280px`。
- [x] `ProfileLayout.vue`：桌面 220px，`<1024px` 200px，`<768px` 单列 + 横向 tabs；header 与 `keep-alive` 不变。
- [x] `ProfileNav.vue`：220px 下长文案换行、active 指示条位置正常；移动端 tabs 不变。
- [x] `UserHomeView.vue`：栅格 `280px + minmax(0,1fr)`，`gap: var(--space-6)`；`<1024px` 240px，`<768px` 单列。
- [x] `UserHomeAside.vue`：280px 下头像、昵称、语言条、badges 不溢出；移动端 72px 摘要不变。
- [x] `OverviewTab.vue`：`grid-2` 保持 1.15 / 1；RatingChart、heatmap、recent list 不横向溢出。
- [x] `RatingTab / SolvedTab` 宽度回归，不改结构。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：`tokens.css` 侧栏令牌改为 220px / 280px；`UserHomeView` 栅格间距 32 → 24px。实测 1280：个人中心 `220px + 996px`、用户主页 `280px + 936px / gap 24px`；1024 保持 `220 + 740` / `280 + 680`；768 为 `200 + 500` / `240 + 460`；360 单列且个人中心横向 tabs 可滚动、用户主页 72px 头像摘要正常；各视口 0 横向溢出。ProfileNav 在 220px 下文案未截断，active 指示条位置正常。

## 5. 管理后台：统一 PageHeader、列表页粘性页头、表单宽度

- [x] `PageHeader.vue` 新增 `sticky?: boolean`；粘性背景、`top` 与内边距；`<1024px` 偏移 `--nav-height`；插槽兼容。
- [x] `AdminLayout.vue`：`.admin-content` 改 `overflow-x: clip` 以支持 sticky；内边距不变。
- [x] 12 个页面迁移到 `PageHeader`（列表页 sticky）：
  - [x] AdminAnnouncementsView
  - [x] AdminAssetsView
  - [x] AdminAvatarsView
  - [x] AdminCommentsView
  - [x] AdminContestsView
  - [x] AdminPlagiarismView
  - [x] AdminPointsView（非 sticky）
  - [x] AdminProblemListsView
  - [x] AdminProblemsView
  - [x] AdminSolutionsView
  - [x] AdminTaxonomyView
  - [x] AdminUsersView
- [x] 删除各页重复 `.top-bar / .title / .sub` 样式；按钮权限判断、文案与事件不变。
- [x] `AdminSettingsView.vue`：标题改 `PageHeader`（非 sticky）；`settings-card` 最大宽 960px；页签、脏标记、离开确认、`?tab=` 深链不变。
- [x] 表格保持默认密度；卡片内分页统一 `padding` + `border-top` + 右下对齐。
- [x] 侧栏保持 224px / 64px 折叠与分组；筛选条不粘性。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm i18n:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：`PageHeader` 新增 `sticky`，粘性时底部留白并入内边距、`<1024px` 偏移 `--nav-height`；`AdminLayout .admin-content` 改 `overflow-x: clip` 使 sticky 生效，横向滚动交给表格 `.scroll-x`。12 个页面（11 个列表 sticky + 积分配置非 sticky）与站点设置页全部迁移，删除旧 `.top-bar / .title / .sub / .actions` 样式；设置页表单最大宽 960px；比赛 / 题目分页内边距改令牌。实测 /admin/problems 在 1280 / 1024 滚动 812/500px 后页头 `top=0`、768 / 360 为 `top=56`（避开移动端工具条）；全部 20 个后台路由在 1280 / 768 均 0 横向溢出、0 内容被 `clip` 截断；settings-card 在 1280 为 960px。另将用户管理筛选条改为可换行 Flex，修复 1280px 下「重置筛选」溢出卡片。

## 6. 移动端与键盘可访问性回归

- [x] 统计栏切换按钮 `aria-expanded` / `aria-controls` 正确；折叠后表格占满宽度。
- [x] 筛选抽屉打开焦点进入、关闭回「筛选」按钮；底部按钮键盘可操作。
- [x] 后台粘性页头不遮挡表格首行与分页；`<1024px` 正确避让移动端工具条。
- [x] 后台移动端抽屉、题库表格横向滚动、比赛表格横向滚动在 360px 正常。
- [x] 所有新增样式只使用令牌，无写死颜色与静态内联样式。

**验证**：浏览器人工检查 + `pnpm style:check`。

**备注**：键盘实测：`.stats-toggle` Tab 聚焦后 Enter / Space 均切换（`aria-expanded` true→false→true，`aria-controls="problem-sidebar"`，写入 `1` / `0`，栅格 `922px 290px` ↔ `1232px`）；焦点环为 `outline: solid 2px` + `box-shadow` 3px（按钮、筛选、后台页头操作区一致）。360px「筛选」按钮 Enter 打开抽屉，焦点进入 `.el-drawer__sr-focus`，`#problem-filter-drawer` 与底部两个按钮存在；Escape 关闭并回到「筛选」按钮（补充 document 级 Escape 兜底后连续 3 轮开合均正常）；抽屉 X 按钮关闭同样归还焦点。后台 360px 抽屉分组 5 组 / 18 个链接、焦点进入抽屉；题库 360px 表格宽 334px 与容器一致，无页面横向溢出。

## 7. 跨主题人工截图矩阵与门禁验证

- [x] 按 `LAYOUT_ACCEPTANCE.md` 执行 5 主题 × 亮 / 暗 × 360 / 768 / 1024 / 1280 的题库、比赛、个人中心、用户主页、后台列表截图。
- [x] 1440 抽查经典、极客、纸感。
- [x] 检查横向溢出、表格列截断、pager 位置、统计栏切换、筛选抽屉、PageHeader sticky、后台移动端抽屉。
- [x] 记录未执行项与原因。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm i18n:check
pnpm test
pnpm typecheck
pnpm build

cd ../backend
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --lib
```

**备注**：CDP 矩阵生成 404 张截图、630 条页面指标，覆盖 5 主题 × 亮/暗 × 360/768/1024/1280 + 经典/极客/纸感 1440，页面含题库（默认 / 切换 / 抽屉）、比赛、个人中心、用户主页、后台用户/题目/比赛列表与设置。横向溢出 0；筛选条滚动后 `top=56`（26 次）；1024 默认折叠、1280/1440 默认展开且穿插刷新保留；比赛标题列 260/260/448/704/744px；后台页头滚动后桌面 `top=0`、移动 `top=56`；设置表单 1280/1440 为 960px；个人中心 220px、用户主页 280px/24px。人工目检 24 张代表性截图（含 5 套主题）。门禁：`style:check` 0 error、`i18n:check` 通过、`test` 186 例、`typecheck`、`build` 通过；后端 `fmt` / `clippy` / `test`（185 例）通过。数据见 `LAYOUT_VERIFY.json`。

## 8. 发布说明与版本交接

- [x] 新增 `docs/releases/v3.22.0/RELEASE_NOTES.md`。
- [x] 更新 `CHANGELOG.md` 与 `docs/releases/README.md`。
- [x] 更新 `AGENTS.md`：基线切换到 `v3.22.0`，后续候选回到教学班级 / 答疑 / 积分商店。
- [x] 全部 TASKS 勾选并记录验证结果。
- [x] 汇总未执行的人工验收项与后续动作。

**验证**：文档链接可达；版本总览表状态与版本号一致。

**备注**：新增 `RELEASE_NOTES.md`；`CHANGELOG.md` 增加 `[3.22.0] - 2026-12-14` 并更新 Unreleased；`docs/releases/README.md` 增加 v3.22.0 行；`AGENTS.md` 基线与阅读地图切换到 v3.22.0，后续候选回到教学班级 / 答疑 / 积分商店。未执行项：全量 404 张截图逐张目检、1440 Solarized/Nord、真实移动设备、Safari/Firefox、大数据量分页、清单外后台页面的 PageHeader 迁移，已在 `LAYOUT_ACCEPTANCE.md` §9 说明。

---

## 约束

- 不新增每主题独立布局分支，不修改 `styles/themes/*.css` 颜色。
- 不新增后端契约与迁移；版本号同步不算契约变更。
- 所有新增文案 zh-CN / en-US 同步，运行 `pnpm i18n:check`。
- 颜色只允许出现在 `tokens.css` 与 `styles/themes/*.css`。
- 每个阶段完成后勾选并记录验证结果。
- 遇到计划与代码冲突先停下说明，不自行改变已确认决策。
