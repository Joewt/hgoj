# HGOJ v3.21.0 技术设计：核心页布局重排

> **版本**：`v3.21.0`（MINOR） ｜ **日期**：2026-12-14
> **需求**：[PRD](PRD.md) ｜ **实施清单**：[TASKS](TASKS.md) ｜ **验收矩阵**：[LAYOUT_ACCEPTANCE](LAYOUT_ACCEPTANCE.md) ｜ 上一版：[v3.20.0](../v3.20.0/DESIGN.md)

---

## 1. 设计原则

- **布局共享**：所有主题共用一套布局；主题只影响颜色、字体、圆角、阴影与动效。
- **令牌优先**：间距只使用 `--space-*`，断点只使用 `sm/md/lg/xl` 四档，宽度使用 `--content-max-width`。
- **渐进调整**：只调整 CSS Grid / Flex 比例、容器约束与交互，不改数据流、接口、路由层级。
- **经典主题不变优先**：`styles/themes/classic.css` 不新增任何覆盖值；布局变化允许统一影响所有主题。
- **不引入新依赖**：不引入 Playwright、不新增 Web 字体、不使用每主题布局分支。

## 2. 全局宽度与容器

| 项目 | 变更 |
| --- | --- |
| `frontend/src/styles/tokens.css` | `--content-max-width: 1240px` → `1320px` |
| `frontend/src/styles/theme.css` | `.page-container` 继续使用 `var(--content-max-width)`，不改结构 |
| `frontend/src/layouts/PublicLayout.vue` | `.nav-inner` 的 `max-width: 1440px` → `var(--content-max-width)` |
| 断点 | 不新增；继续 `sm 640 / md 768 / lg 1024 / xl 1280` |

- 1320px 是全局令牌变更，v3.22.0 的列表 / 个人中心 / 后台会同步变宽；本期只做全站不溢出抽查。
- 导航与 `.page-container` 水平内边距继续使用 `--space-5`（`<768px` 为 `--space-3`），确保左右边缘对齐。

## 3. 顶部导航

### 3.1 数据结构

新增 `frontend/src/constants/publicNav.ts`：

```ts
export interface PublicNavChild {
  key: string
  labelKey: string
  to: string
}

export interface PublicNavGroup {
  key: string
  labelKey: string
  to: string
  children: PublicNavChild[]
  activePrefixes: string[]
}

export interface PublicNavLink {
  key: string
  labelKey: string
  to: string
  activePrefixes: string[]
}
```

| 入口 | 大屏（≥1280px） | 中屏（768–1279.98px） | 移动端（<768px） |
| --- | --- | --- | --- |
| 首页 | 扁平 `/` | — | — |
| 题库 | 扁平 `/problems` | 分组主入口 `/problems` | 分组主入口 |
| 题单 | 扁平 `/lists` | 题库下拉子项 | 题库子项 |
| 比赛 | 扁平 `/contests` | 分组主入口 `/contests` | 分组主入口 |
| 讨论 / 社区 | 扁平 `/discussions` | 无子项主入口 `/discussions` | 无子项主入口 |
| 排名 | 扁平 `/ranklist` | 比赛下拉子项 | 比赛子项 |
| 提交 | 扁平 `/status` | 无子项主入口 `/status` | 无子项主入口 |

导出：

- `PUBLIC_NAV`：中屏 / 移动端 4 个主入口（题库、比赛、社区、提交）。
- `PUBLIC_NAV_FLAT`：大屏 7 个扁平入口。
- `isNavGroupActive(group, path)`：父项高亮。
- `isNavLinkActive(link, path)`：大屏扁平入口高亮（提交包含 `/submissions`）。
- `isNavPathActive(to, path)`：子项 / 移动端链接精确或前缀命中。

### 3.2 桌面导航

- `≥1280px`：显示 `PUBLIC_NAV_FLAT` 的 7 个扁平 `router-link`。
- `768–1279.98px`：显示 `PUBLIC_NAV` 的 4 个主入口；有 `children` 的题库 / 比赛使用 `el-dropdown` + `trigger="click"`，菜单项通过 `@command` 调用 `router.push`；社区 / 提交保持普通 `router-link`。
- 父项按钮：
  - `aria-haspopup="menu"`、`:aria-expanded`（由 `@visible-change` 维护）。
  - 当前分组高亮复用 `isNavGroupActive`。
  - 下箭头仅作视觉提示，不新增按钮。
- 下拉项加 `aria-current="page"`（命中当前路由时）。
- 父项按 Enter 打开，Escape 关闭并返回触发项；下拉菜单内 Escape 同样关闭。
- 右侧语言切换、主题三档、管理入口、通知、用户菜单不变。
- `768–1023.98px` 只压缩 `nav-left` 间距、品牌文字宽度与用户昵称显示；管理入口改为图标按钮（保留 `title` / `aria-label`），不新增断点。
- 焦点可见：父项按钮与链接统一使用 `outline: 2px solid var(--brand-primary)`。

### 3.3 移动端抽屉

- 保持 `el-drawer`、`direction="rtl"`、`size="min(80vw, 320px)"`。
- 复用 `PUBLIC_NAV`：
  - 每个分组渲染主入口链接；
  - 有子项时在下方渲染排除同 `to` 的子链接（题库下显示题单、比赛下显示排名）；
  - 当前链接使用 `aria-current="page"`。
- 语言 / 主题偏好区、用户信息与操作区保持在抽屉下方。
- 路由变化时关闭抽屉（现有行为保留）。
- 抽屉打开 / 关闭的焦点管理沿用 `el-drawer` 默认行为，验收时人工确认。

## 4. 首页

### 4.1 hero

| 断点 | 列 | 间距 / 内边距 |
| --- | --- | --- |
| `>=1280px` | `minmax(0, 1fr) 340px` | `gap: var(--space-6)`；`padding: var(--space-5) var(--space-6)` |
| `768–1279.98px` | `minmax(0, 1fr) 320px` | `gap: var(--space-5)`；`padding: var(--space-4) var(--space-5)` |
| `<1024px` | 单列 | 保持压缩内边距 |

- 标题继续 `--fs-4xl`，`<768px` 为 `--fs-3xl`。
- hero 按钮组保持 `flex-wrap: wrap`，360px 可换行。
- 无 `spotlight` 数据时右侧保留「赛事聚焦」占位卡片（`暂无赛事` + `全部比赛` 链接），hero 仍维持桌面双列，避免右栏塌陷；`<1024px` 占位卡片随 hero 单列堆叠。

### 4.2 数据带

| 断点 | 栅格 | 说明 |
| --- | --- | --- |
| `>=1280px` | `repeat(4, minmax(0, 1fr)) 220px` | 4 统计 + 通过率 |
| `768–1279.98px` | `repeat(4, minmax(0, 1fr)) 200px` | 通过率压到 200px |
| `<1024px` | `repeat(2, minmax(0, 1fr))` + 通过率 `1 / -1` | 2 列统计 + 通过率整行 |
| `<768px` | 同 `<1024px` | 隐藏 `.stat-extra` |

- 统计格 `padding: var(--space-3) var(--space-4)`；通过率格同步压缩。
- 统计数字继续使用 `StatTile` 的 `--fs-3xl`，不在本版调整字号。

### 4.3 内容栅格

| 断点 | 主 / 侧 |
| --- | --- |
| `>=1280px` | `minmax(0, 1.9fr) minmax(0, 1fr)` |
| `768–1279.98px` | `minmax(0, 1.7fr) minmax(0, 1fr)` |
| `<1024px` | 单列 |

- 内容顺序不变：主栏最近提交 → 趋势 → 社区热议；侧栏排名 → 公告 → 精选题单。
- 不新增组件、不改 `useHomeDashboard` 数据请求。

## 5. 题目详情工作区

### 5.1 分栏比例

- 默认 `leftRatio = 52`。
- `localStorage` 键：`hgoj_problem_split_ratio`。
- 初始化：读取、`Number`、`clamp(28, 70)`；非法值回退 52。
- 拖拽结束写回；键盘调整后同样写回。
- 分隔条：
  - `role="separator"`、`aria-orientation="vertical"`。
  - `aria-valuemin="28"`、`aria-valuemax="70"`、`:aria-valuenow`。
  - `tabindex="0"`。
  - `ArrowLeft / ArrowRight` 调整 2%。
  - `Enter / Space` 恢复 52%。
  - `aria-label` 使用新增文案 `problemDetail.layout.splitDivider`。
- 拖拽使用 Pointer Events（覆盖 mouse / touch / pen），根据工作区容器宽度换算百分比；`touch-action: none` 防止移动端滚动误触。
- `<1024px` 堆叠布局隐藏分隔条，题面在上、编辑器在下。

### 5.2 题面面板

- 移除内联 `width` 静态写法，改为：
  - 根节点 `:style="isSplitLayout ? { '--split-left': `${leftRatio}%` } : undefined"`。
  - CSS `.statement-pane { width: var(--split-left, 52%); }`。
- 堆叠布局由父级 `.stacked` / `<1024px` 强制 `width: 100%`。
- 左侧 Tab、题面内容、收藏 / 题单 / 布局按钮行为不变。

### 5.3 编辑器工具栏

- 桌面保持单行优先；`<768px` 右侧按钮组换行并占满整行，提交按钮保持可见。
- `1024–1279.98px` 分栏编辑器宽度不足时隐藏「重置模板」，优先保留语言、字号、自测与提交；`1280px+` 恢复完整按钮。
- 不新增按钮；现有按钮、事件与 props 不变。

### 5.4 编辑器高度

- 桌面手动堆叠（`.stacked .editor-pane`）：`height: clamp(520px, 62vh, 720px)`。
- `<1024px`：`min-height: clamp(460px, 60vh, 620px)`，`height: auto`。
- `<768px`：`min-height: clamp(420px, 58vh, 560px)`。
- 结果面板仍位于编辑器下方，粘性提交栏在 `<768px` 保持可见。

## 6. 结果面板

### 6.1 高度与持久化

- `localStorage` 键：`hgoj_problem_result_height`。
- 默认 32%，范围 20–44%，非法值回退 32。
- 桌面根节点高度：`clamp(20%, var(--result-height, 32%), 44%)`。
- `<1024px`：`height: auto`、`max-height: 50vh`，隐藏拖拽把手。
- 面板内容区继续 `overflow-y: auto`。
- 不改变 Run / Submit 切换、状态、耗时 / 内存、查看详情、关闭、TestcaseGrid 与输出渲染。

### 6.2 拖拽把手

- 位于面板顶部，视觉上为细横条 + 居中抓手。
- `role="separator"`、`aria-orientation="horizontal"`、`tabindex="0"`。
- `aria-valuemin="20"`、`aria-valuemax="44"`、`:aria-valuenow`。
- 上下方向键调整 2%；`Enter / Space` 恢复 32%。
- Pointer Events 拖拽，按父级编辑器 pane 高度换算百分比；`touch-action: none`。
- `aria-label` 使用新增文案 `problemDetail.layout.resultDivider`。
- `<1024px` 不显示把手，不绑定拖拽。

## 7. 移动端与可访问性

| 项目 | 设计 |
| --- | --- |
| 导航 | `<768px` 打开现有抽屉；4 组主入口 + 子项；偏好与用户操作在底部 |
| 首页 360px | hero 单列、按钮换行、统计 2 列、通过率整行、内容单列 |
| 题目详情 360px | 题面 / 编辑器堆叠；结果面板不超过 50vh；粘性提交栏可见 |
| 导航键盘 | Tab 到父项，Enter / Space 打开，方向键切换菜单项，Escape 关闭 |
| 分栏键盘 | 方向键调整 2%，Enter / Space 恢复 52% |
| 结果面板键盘 | 上下方向键调整 2%，Enter / Space 恢复 32% |
| 焦点环 | 沿用 `base.css` 的 `:focus-visible`；新增按钮显式补充 |
| 抽屉焦点 | 验证打开后焦点进入抽屉、关闭后回到触发按钮（`el-drawer` 默认） |

## 8. 影响文件

前端：

- `frontend/src/styles/tokens.css`
- `frontend/src/layouts/PublicLayout.vue`
- `frontend/src/constants/publicNav.ts`（新增）
- `frontend/src/utils/problemLayout.ts`（新增，分栏 / 结果高度 clamp 与持久化）
- `frontend/src/views/HomeView.vue`
- `frontend/src/views/problem-detail/ProblemDetailView.vue`
- `frontend/src/views/problem-detail/ProblemStatementPanel.vue`
- `frontend/src/views/problem-detail/EditorToolbar.vue`
- `frontend/src/views/problem-detail/SubmissionResultDrawer.vue`
- `frontend/src/i18n/locales/zh-CN/nav.ts`、`en-US/nav.ts`（新增 `community`）
- `frontend/src/i18n/locales/zh-CN/problemDetail.ts`、`en-US/problemDetail.ts`（新增分隔条文案）
- `frontend/tests/layout.test.ts`（新增）

文档：

- `docs/releases/v3.21.0/PRD.md`、`DESIGN.md`、`TASKS.md`
- `docs/releases/v3.21.0/LAYOUT_ACCEPTANCE.md`（新增）
- `docs/releases/v3.21.0/RELEASE_NOTES.md`
- `docs/releases/v3.22.0/PRD.md`、`DESIGN.md`、`TASKS.md`（占位）
- `docs/v3-spec-api-rbac-ui.md`（同步导航与题目详情布局规范）
- `CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md`
- 版本号：`backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs`、`docs/openapi.json`

## 9. 测试设计

### 前端

- `frontend/tests/layout.test.ts`：
  - `PUBLIC_NAV` 恰好 4 个主入口，子项与前缀正确。
  - `PUBLIC_NAV_FLAT` 恰好 7 个扁平入口，`isNavLinkActive` 覆盖首页与嵌套路由。
  - `isNavGroupActive` / `isNavPathActive` 覆盖 `/problems/{id}`、`/lists`、`/contests/{id}`、`/ranklist`、`/discussions`、`/status`、`/submissions/{id}`。
  - `clampSplitRatio` / `clampResultHeight` 边界与非法值。
  - `readStoredNumber` / `writeStoredNumber` 的 `localStorage` 读写与异常容错。
- 现有 `home-and-chrome.test.ts`、`v318-features.test.ts` 不改变数据流，预期无需修改；若断言受结构影响则同步更新。
- `pnpm style:check`、`pnpm i18n:check`、`pnpm test`、`pnpm typecheck`、`pnpm build` 全绿。

### 后端

- 无代码变更；执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib` 门禁确认。

## 10. 风险与权衡

| 风险 | 说明 | 处理 |
| --- | --- | --- |
| 1320px 全局宽度 | v3.22 页面可能出现横向溢出 | 本期全站抽查；保留 `scroll-x`；v3.22 精细调整 |
| 导航分组降低发现率 | 题单 / 排名入口变深 | 父项高亮、下拉完整文案、移动端子项直接可见 |
| 分栏比例与拖拽 | 比例跳动 / 移动端误触 | clamp、Pointer Events、键盘操作、恢复默认 |
| 结果面板挤压编辑器 | 编辑器过小 | 20%–44% 限制、默认 32%、可恢复 |
| 经典主题基准 | 布局变化影响所有主题 | 不改颜色；截图为布局差异 |
| 人工矩阵遗漏 | 某主题 / 视口回归 | 固定清单 + 每阶段截图归档 |
| 下拉触屏体验 | 点击无响应 | `trigger="click"`；移动端不使用下拉 |
