# HGOJ v3.22.0 技术设计：列表、个人中心与后台布局重排

> **版本**：`v3.22.0`（MINOR） ｜ **日期**：2026-12-14
> **需求**：[PRD](PRD.md) ｜ **实施清单**：[TASKS](TASKS.md) ｜ **验收矩阵**：[LAYOUT_ACCEPTANCE](LAYOUT_ACCEPTANCE.md) ｜ 上一版：[v3.21.0](../v3.21.0/DESIGN.md)

---

## 1. 设计原则

- **只改布局**：只调整 CSS Grid / Flex 比例、容器约束、sticky 与抽屉交互；不改数据流、接口、权限、审计与路由层级。
- **令牌优先**：间距只用 `--space-*`，断点只用 `sm 640 / md 768 / lg 1024 / xl 1280`，颜色只用语义令牌。
- **主题共享**：不新增每主题布局分支；不修改 `frontend/src/styles/themes/*.css` 的颜色。
- **默认密度**：Element Plus 表格保持默认密度，不新增密度切换。
- **渐进交付**：题库 / 比赛 → 个人中心 / 用户主页 → 后台三个独立提交，每阶段单独跑门禁。
- **无新依赖**：不引入 Playwright、不新增 Web 字体、不新增运行时依赖。

## 2. 全局令牌与尺寸

| 项目 | 变更 |
| --- | --- |
| `--content-max-width` | 保持 `1320px`（v3.21.0 基线） |
| `--center-aside-width` | `240px → 220px` |
| `--profile-aside-width` | `296px → 280px` |
| 断点 | 不新增；沿用 `sm 640 / md 768 / lg 1024 / xl 1280` |
| 表格密度 | 全部保持默认 |
| 主题文件 | 不修改 |

## 3. 题库列表

### 3.1 页面结构

```text
.page-container.problemset-page
├── .bank-tabs-bar            （不变）
├── .main-grid                （列定义随统计栏折叠切换）
│   ├── .left-col
│   │   ├── .featured-section （不变）
│   │   ├── .filter-sticky    （sticky，包住筛选条）
│   │   │   ├── .desktop-filter（≥768px）
│   │   │   └── .mobile-filter-bar（<768px，「筛选」按钮）
│   │   └── ProblemTable      （不变，默认密度）
│   └── .sidebar-col#problem-sidebar
│       └── ProblemSidebar    （内部不变）
├── el-drawer（<768px 筛选抽屉，复用 ProblemFilterBar）
└── el-dialog（新建题单，不变）
```

- DOM 顺序保持：左列（题单 / 筛选 / 表格）在前，统计栏在后；`<1024px` 单列时统计栏自然落到表格下方，与现有行为一致。
- `.sidebar-col` 作为新的栅格子项包裹 `ProblemSidebar`，只为提供 `aria-controls` 目标与折叠隐藏，不改变组件内部结构。

### 3.2 粘性筛选条

```css
.filter-sticky {
  position: sticky;
  top: var(--nav-height);
  z-index: var(--z-sticky);
  background: var(--bg-canvas);
  padding-block: var(--space-2);
}
```

- `.page-container`、`.problemset-page`、`.left-col` 均无 `overflow: hidden`，sticky 不被截断；`.filter-sticky` 自身不设 `overflow`。
- 粘性层只覆盖筛选区，包含标签云与工具条；激活条件 chips 随之滚动。
- 移动端 `<768px` 隐藏 `.desktop-filter`，改为页内「筛选」按钮，不保留粘性（抽屉承担筛选入口）。

### 3.3 统计栏折叠

| 条件 | 默认 | 切换按钮 |
| --- | --- | --- |
| `≥1280px` | 展开 | 显示 |
| `1024–1279.98px` | 折叠 | 显示 |
| `<1024px` | 不受状态影响（单列显示在表格下方） | 隐藏 |

- 状态键：`hgoj_problem_sidebar_collapsed`（`'1'` 折叠 / `'0'` 展开）。
- helper 放入 `frontend/src/utils/problemLayout.ts`：

```ts
export const SIDEBAR_COLLAPSED_KEY = 'hgoj_problem_sidebar_collapsed'
export function defaultSidebarCollapsed(viewportWidth: number): boolean
export function readSidebarCollapsed(viewportWidth: number): boolean
export function writeSidebarCollapsed(collapsed: boolean): void
```

- `readSidebarCollapsed` 先读本地值；缺失或非法时回退 `defaultSidebarCollapsed(viewportWidth)`；只接受 `'0' / '1'`。
- 仅用户点击切换时写入本地键；窗口 resize 不重算（保持用户选择）。
- 栅格实现（CSS，避免重建表格）：

```css
.main-grid { grid-template-columns: minmax(0, 1fr) 290px; }
.main-grid.sidebar-collapsed { grid-template-columns: minmax(0, 1fr); }
@media (min-width: 1024px) {
  .main-grid.sidebar-collapsed .sidebar-col { display: none; }
}
@media (max-width: 1023.98px) {
  .main-grid { grid-template-columns: minmax(0, 1fr); }
}
```

- 切换按钮位于筛选工具条末尾：`aria-expanded`（是否展开）、`aria-controls="problem-sidebar"`、`title` 与可见文案 `problem.sidebar.showStats / hideStats`。
- `ProblemSidebar.vue` 内部数据与交互不变；隐藏由父级 `.sidebar-col` 负责。

### 3.4 移动端筛选抽屉

- 新增 `frontend/src/views/problems/ProblemFilterDrawer.vue`：
  - `el-drawer`，`direction="btt"`，`size="85%"`，`append-to-body`。
  - 内容区直接渲染 `ProblemFilterBar`（`variant="drawer"`），props / emit 与桌面完全一致，状态仍由 `ProblemListView` 单一持有。
  - 底部 `#footer`：`清空筛选`（复用 `problem.filters.clearAll`）与 `应用筛选`（新增 `problem.filters.applyFilters`）。
  - `variant="drawer"` 只影响样式：控件占满宽度、隐藏「随机一题」（桌面工具条保留），并压缩外边距。
- 交互：抽屉内筛选变更与桌面一致即时生效（复用现有 `@apply`）；「应用筛选」关闭抽屉并把分页归 1；「清空筛选」清空后保持抽屉打开，便于继续选择。
- 移动端「筛选」按钮显示已选条件数量（难度 + 标签 + 状态 + 收藏 + 关键词），`aria-expanded` 与 `aria-controls="problem-filter-drawer"`。
- 焦点：`el-drawer` 默认把焦点移入抽屉，关闭后回到触发按钮；底部按钮可 Tab 到并可 Enter / Space 触发。

### 3.5 表格与分页

- `ProblemTable.vue` 不变：默认密度、`scroll-x`、分页在卡片底部右侧。
- 统计栏折叠只改 `.main-grid` 列定义，表格不重新挂载。

## 4. 比赛列表

- `ContestsView.vue` 保持 `PageHeader + .surface-card.table-wrap + .scroll-x + el-table`。
- 不加状态 Tabs、不加搜索框；状态继续行内 `el-tag`。
- 列优先级不变（`useResponsiveColumns` 默认 `hideBelow: 'md'`）。
- `title` 列 `min-width: 220 → 260`，其余列宽不动。
- `.pager` 内边距改为令牌：`padding: var(--space-3) var(--space-4)`，仍右对齐并保留 `border-top`。
- 空态沿用 `EmptyState`，表格内居中由 Element Plus `#empty` 负责，不做额外偏移。

## 5. 个人中心与用户主页

### 5.1 个人中心

| 断点 | 菜单 | 间距 |
| --- | --- | --- |
| `≥1024px` | `var(--center-aside-width)` = `220px` | `var(--space-6)` |
| `<1024px` | `200px`（现有覆盖保留） | `var(--space-5)` |
| `<768px` | 单列 + 顶部横向 tabs | `var(--space-4)` |

- `ProfileLayout.vue` 栅格已使用令牌，仅令牌值变化；不改 header、`keep-alive` 与路由子页。
- `ProfileNav.vue` 保持 sticky 与分组；220px 下允许文案换行（不加 `nowrap`），active 指示条仍在左侧 `-var(--space-2)`，与 4px 圆角条对齐。
- 移动端横向 tabs、`aria-current` 与自动滚动逻辑不变。

### 5.2 用户主页

| 断点 | 侧栏 | 间距 |
| --- | --- | --- |
| `≥1024px` | `var(--profile-aside-width)` = `280px` | `var(--space-6)`（24px） |
| `<1024px` | `240px`（现有覆盖保留） | `var(--space-5)` |
| `<768px` | 单列 | `var(--space-4)` |

- `UserHomeView.vue`：`gap: var(--space-8) → var(--space-6)`；列定义继续使用令牌。
- `UserHomeAside.vue`：`avatar-wrap` 保持 `max-width: 260px`（280px 侧栏内留 20px 余量），昵称继续 `word-break: break-word`；移动端 72px 头像 + 顶部摘要不变。
- `OverviewTab.vue`：`grid-2` 保持 `1.15fr / 1fr`，`<1024px` 单列；不新增第三列，只做宽度回归。
- `RatingTab / SolvedTab` 只做宽度回归，不改结构。

## 6. 管理后台

### 6.1 PageHeader 扩展

```vue
defineProps<{ title: string; subtitle?: string; sticky?: boolean }>()
```

```css
.ui-page-header.is-sticky {
  position: sticky;
  top: 0;
  z-index: var(--z-sticky);
  background: var(--bg-canvas);
  padding-block: var(--space-2);
  margin-bottom: 0;
  padding-bottom: var(--space-4);
}
```

- 粘性时把原 `margin-bottom` 改为底部内边距，避免内容从卡片与页头之间的空隙露出。
- `<1024px`：`top: var(--nav-height)`，避让 `.mobile-admin-bar`（`position: sticky; top: 0; height: var(--nav-height)`）。
- 插槽 `breadcrumb / meta / actions` 与现有用法完全兼容；未传 `sticky` 时样式不变。

### 6.2 后台内容区滚动模型

- `.admin-content` 的 `overflow-x: auto` 会建立滚动容器，导致内部 `position: sticky` 相对该容器而非视口定位，页头实际不粘性。
- 改为 `overflow-x: clip`（不建立滚动容器），横向滚动继续由每张表格的 `.scroll-x` 承担。
- 内边距保持 `var(--space-6)`，`<1024px` 为 `var(--space-4) var(--space-3)`。

### 6.3 12 个后台页面迁移

| 页面 | 类型 | sticky | 操作区 |
| --- | --- | --- | --- |
| AdminAnnouncementsView | 列表 | 是 | 新建公告 |
| AdminAssetsView | 列表 | 是 | 刷新 |
| AdminAvatarsView | 列表 | 是 | 刷新（带待审徽标） |
| AdminCommentsView | 列表 | 是 | 刷新 |
| AdminContestsView | 列表 | 是 | 新建比赛 |
| AdminPlagiarismView | 列表 | 是 | 比赛 / 题目选择、相似度、筛选 |
| AdminPointsView | 配置 | 否 | — |
| AdminProblemListsView | 列表 | 是 | 新建题单 |
| AdminProblemsView | 列表 | 是 | 导入 FPS / 导入题目包 / 新建 |
| AdminSolutionsView | 列表 | 是 | 刷新 |
| AdminTaxonomyView | 列表 | 是 | 新建分区 / 新建标签 |
| AdminUsersView | 列表 | 是 | 批量新建 |

- 统一写法：

```vue
<PageHeader sticky :title="t('...title')" :subtitle="t('...subtitle')">
  <template #actions> ...原有按钮... </template>
</PageHeader>
```

- 删除各页 `.top-bar / .title / .sub / .top-actions / .actions` 中仅服务于旧标题栏的样式；保留页面内其他 `.actions` 语义类时改名为语义化局部类，避免误删。
- 操作按钮的 `v-if`、角色判断、事件与国际化键完全不变。
- `AdminSettingsView` 使用非粘性 `PageHeader`；`settings-card` 最大宽 `880px → 960px`。
- 对话框宽度不变；不把单列表单改成两列。

### 6.4 表格与分页

- `.table-card` 保持 `overflow: hidden` + 内部 `.scroll-x`。
- 卡片内分页统一：

```css
.pager {
  padding: var(--space-3) var(--space-4);
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}
```

- 不新增密度切换；不改 `el-pagination` 布局配置。
- 用户管理筛选条由固定 8 列 Grid 改为可换行 Flex（搜索框 `flex: 1 2 220px`、下拉 `flex: 0 1 150px`、按钮 `flex: 0 0 auto`），避免 `overflow-x: clip` 后 1280px 下「重置筛选」溢出卡片。

## 7. 移动端与可访问性

| 项目 | 设计 |
| --- | --- |
| 统计栏切换 | `aria-expanded` + `aria-controls="problem-sidebar"`；`<1024px` 隐藏按钮 |
| 筛选抽屉 | `el-drawer` 默认焦点管理；关闭后焦点回「筛选」按钮；底部按钮 Enter / Space 可触发 |
| 抽屉表单 | 控件 `width: 100%`；标签云按组分列；标签切换仍即时生效 |
| 后台粘性页头 | 桌面 `top: 0`；`<1024px` `top: var(--nav-height)`；背景遮住滚动内容 |
| 后台抽屉 | 保持 `min(80vw, 260px)`，分组与徽标不变 |
| 焦点环 | 沿用 `base.css` `:focus-visible`；新增按钮复用 `el-button` 默认焦点样式 |
| 横向滚动 | 题库 / 比赛 / 后台表格继续 `.scroll-x`；页面本身不产生横向滚动 |

## 8. 影响文件

前端：

- `frontend/src/styles/tokens.css`（`--center-aside-width` / `--profile-aside-width`）
- `frontend/src/utils/problemLayout.ts`（统计栏折叠 helper）
- `frontend/src/views/problems/ProblemListView.vue`
- `frontend/src/views/problems/ProblemFilterBar.vue`（`variant` prop + 统计栏切换按钮）
- `frontend/src/views/problems/ProblemFilterDrawer.vue`（新增）
- `frontend/src/views/ContestsView.vue`
- `frontend/src/views/profile/ProfileLayout.vue`
- `frontend/src/views/profile/ProfileNav.vue`（仅在 220px 下需要微调时）
- `frontend/src/views/user-home/UserHomeView.vue`
- `frontend/src/views/user-home/UserHomeAside.vue`
- `frontend/src/components/ui/PageHeader.vue`
- `frontend/src/layouts/AdminLayout.vue`
- `frontend/src/views/admin/AdminAnnouncementsView.vue`、`AdminAssetsView.vue`、`AdminAvatarsView.vue`、`AdminCommentsView.vue`、`AdminContestsView.vue`、`AdminPlagiarismView.vue`、`AdminPointsView.vue`、`AdminProblemListsView.vue`、`AdminProblemsView.vue`、`AdminSolutionsView.vue`、`AdminTaxonomyView.vue`、`AdminUsersView.vue`、`AdminSettingsView.vue`
- `frontend/src/i18n/locales/zh-CN/problem.ts`、`en-US/problem.ts`
- `frontend/tests/layout.test.ts`（统计栏默认折叠 helper）

文档：

- `docs/releases/v3.22.0/PRD.md`、`DESIGN.md`、`TASKS.md`、`LAYOUT_ACCEPTANCE.md`、`RELEASE_NOTES.md`
- `CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md`
- 版本号：`backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs`、`docs/openapi.json`

## 9. 测试设计

### 前端

- `frontend/tests/layout.test.ts` 扩展：
  - `defaultSidebarCollapsed(1280) === false`，`defaultSidebarCollapsed(1024) === true`，`defaultSidebarCollapsed(768) === true`。
  - 本地键 `'1' / '0'` 优先于默认值；非法值回退默认。
  - `writeSidebarCollapsed` 写入 `'1' / '0'`。
- 现有 `layout.test.ts`、`admin-settings.test.ts` 的数据流断言保持不变；如结构变化导致断言失败，按新结构同步选择器。
- `pnpm style:check / i18n:check / test / typecheck / build` 全绿。

### 后端

- 无代码变更，仅版本号同步；执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib` 门禁确认。

## 10. 风险与权衡

| 风险 | 说明 | 处理 |
| --- | --- | --- |
| sticky 失效 | 祖先 `overflow` 建立滚动容器 | 页面层无 `overflow`；后台 `.admin-content` 改 `overflow-x: clip` |
| 抽屉双实例 | 桌面与抽屉各一份 `ProblemFilterBar` | 状态只在父组件，props / emit 复用；仅一份可见 |
| 折叠状态刷新跳变 | 首屏默认与用户选择冲突 | `readSidebarCollapsed` 在 `onMounted` 一次性计算，避免 SSR / 首帧闪烁 |
| 后台页头遮挡 | 粘性背景不足或 top 偏移错误 | 背景 `--bg-canvas`、底部内边距；`<1024px` 用 `--nav-height` 偏移 |
| 12 页迁移遗漏 | 风格不一致 | 清单逐页替换 + 删除旧样式 + 截图复核 |
| 默认密度拥挤 | 1320px 列仍多 | 保留 `scroll-x`；只调标题列最小宽 |
| 主题回归 | 布局影响 5 套主题 | 不改颜色；固定矩阵截图；经典主题只允许布局差异 |
