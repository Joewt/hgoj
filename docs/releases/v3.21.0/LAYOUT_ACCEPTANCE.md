# HGOJ v3.21.0 布局验收矩阵（截图与检查记录）

> **版本**：`v3.21.0` ｜ **日期**：2026-12-14 ｜ **状态**：自动化验收通过，保留代表性人工目检
> **关联**：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md) ｜ [TASKS](TASKS.md) ｜ [完整检测数据](LAYOUT_REPORT.json) ｜ [交互检测](LAYOUT_INTERACTION.json) ｜ [可访问性检测](LAYOUT_A11Y.json)

---

## 1. 使用说明

- 本矩阵用于 v3.21.0 核心页（导航、首页、题目详情）的跨主题 / 跨视口验收。
- 每个单元格覆盖：
  - **首页**：hero、数据带、主 / 侧内容、公告省略号、趋势图。
  - **题目详情**：桌面分栏 / 移动端堆叠、结果面板、粘性提交栏。
  - **导航**：`≥1280px` 7 个扁平入口；`768–1279.98px` 4 个主入口（题库 / 比赛下拉）；`<768px` 抽屉按 4 组展示。
- 图例：
  - `✅` 通过（自动截图 + 自动横向溢出检测，或已实测交互）。
  - `✅*` 截图已生成并通过自动横向溢出检测；人工目检范围见 §7。
  - `👁` 已人工查看代表性截图。
  - `⏳` 待人工复核。
  - `—` 不适用 / 未执行。

## 2. 全量矩阵（5 主题 × 亮 / 暗 × 360 / 768 / 1024 / 1280）

> 每格均已生成首页、题目详情、结果面板截图；360 额外生成抽屉截图。完整 149 张截图的指标见 `LAYOUT_REPORT.json`。
>
> 导航实测：1280 / 1440 显示 7 个扁平入口；768 / 1024 显示 4 个主入口（题库 / 比赛下拉）；360 显示抽屉分组。`LAYOUT_REPORT.json` 的 `flatVisible` / `groupedVisible` 字段记录了每个视口的实际状态。

| 主题 | 模式 | 360 | 768 | 1024 | 1280 |
| --- | --- | :---: | :---: | :---: | :---: |
| classic | light | ✅* | ✅* | ✅* | ✅* 👁 |
| classic | dark | ✅* | ✅* | ✅* | ✅* |
| geek | light | ✅* | ✅* | ✅* | ✅* 👁 |
| geek | dark | ✅* | ✅* | ✅* | ✅* |
| paper | light | ✅* | ✅* | ✅* | ✅* |
| paper | dark | ✅* | ✅* | ✅* | ✅* 👁 |
| solarized | light | ✅* | ✅* | ✅* 👁 | ✅* |
| solarized | dark | ✅* | ✅* | ✅* 👁 | ✅* |
| nord | light | ✅* | ✅* | ✅* 👁 | ✅* |
| nord | dark | ✅* | ✅* | ✅* | ✅* 👁 |

## 3. 1440px 抽查

| 主题 | 模式 | 导航 | 首页 | 题目详情 |
| --- | --- | :---: | :---: | :---: |
| classic | light | ✅ | ✅ 👁 | ✅ 👁 |
| classic | dark | ✅ | ✅ | ✅ |
| geek | light | ✅ | ✅ | ✅ |
| geek | dark | ✅ | ✅ 👁 | ✅ |
| paper | light | ✅ | ✅ | ✅ |
| paper | dark | ✅ | ✅ | ✅ |

> 按计划 1440px 只抽查经典、极客、纸感；Solarized / Nord 在 1440px 未生成截图，列为待人工复核项。

## 4. 重点检查项

| 检查项 | 360 | 768 | 1024 | 1280 | 1440 |
| --- | :---: | :---: | :---: | :---: | :---: |
| 页面无横向滚动 / 溢出 | ✅ | ✅ | ✅ | ✅ | ✅ |
| hero 按钮可换行、不重叠 | ✅ 👁 | ✅ 👁 | ✅ | ✅ 👁 | ✅ 👁 |
| 右侧赛事聚焦空态保留 | ✅ 👁 | ✅ 👁 | ✅ | ✅ 👁 | ✅ 👁 |
| 数据带数字不换行 / 不溢出 | ✅ 👁 | ✅ 👁 | ✅ | ✅ 👁 | ✅ 👁 |
| 通过率进度条与文案完整 | ✅ 👁 | ✅ 👁 | ✅ | ✅ 👁 | ✅ 👁 |
| 公告标题省略号正常 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 趋势图 / 图表不横向溢出 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 导航大屏 7 扁平 / 中屏 4 分组不拥挤 | — | ✅ 👁 | ✅ 👁 | ✅ 👁 | ✅ 👁 |
| 导航下拉可点击 / 可键盘操作 | — | ✅ | ✅ 👁 | — | — |
| 抽屉分组完整、可滚动 | ✅ 👁 | ✅ | — | — | — |
| 题面 / 编辑器默认 52 / 48 | — | — | — | ✅ 👁 | ✅ 👁 |
| 堆叠布局题面在上、编辑器在下 | ✅ 👁 | ✅ | ✅ | — | — |
| 分栏拖拽 / 方向键可调 | — | — | — | ✅ | ✅ |
| 刷新后分栏比例保留 | — | — | — | ✅ | ✅ |
| 结果面板默认 32% / 最大 44% | — | — | — | ✅ | ✅ |
| 结果面板拖拽 / 方向键可调 | — | — | — | ✅ | ✅ |
| 刷新后结果高度保留 | — | — | — | ✅ | ✅ |
| 移动端结果面板不超过 50vh | ✅ | ✅ | ✅ | — | — |
| 粘性提交栏不被结果面板遮挡 | ✅ 👁 | ✅ | ✅ | — | — |
| 焦点环可见（导航 / 分隔条 / 把手） | ✅ | ✅ | ✅ | ✅ | ✅ |
| 经典主题仅布局变化、无配色变化 | ✅ 👁 | ✅ 👁 | ✅ 👁 | ✅ 👁 | ✅ 👁 |

## 4.1 1320px 全站不溢出抽查

| 页面 | 结果 | 说明 |
| --- | --- | --- |
| `/problems` 题库列表 | ✅ | 1320px，横向溢出 0 |
| `/contests` 比赛列表 | ✅ | 1320px，横向溢出 0 |
| `/ranklist` 排名 | ✅ | 1320px，横向溢出 0 |
| `/lists` 题单 | ✅ | 1320px，横向溢出 0 |
| `/discussions` 讨论 | ✅ | 1320px，横向溢出 0 |
| `/users/1` 用户主页 | ✅ | 1320px，横向溢出 0 |
| `/profile/overview` 个人中心 | ⏳ | 未登录，跳转 `/login`；待登录态人工复核 |
| `/admin/problems` 管理后台 | ⏳ | 未登录，跳转 `/login`；待登录态人工复核 |

- 完整数据：[`LAYOUT_SPOTCHECK_1320.json`](LAYOUT_SPOTCHECK_1320.json)。
- 抽查截图：[题库](screenshots/v321-1320-problems.png)、[比赛](screenshots/v321-1320-contests.png)、[用户主页](screenshots/v321-1320-user-home.png)。

## 5. 可访问性实测

| 项目 | 预期 | 结果 |
| --- | --- | --- |
| 导航父项 Tab 聚焦 | 焦点环可见 | ✅ |
| 导航父项 Enter / Space | 打开下拉 | ✅（1024px，`aria-expanded=true`） |
| 下拉项方向键 / Enter | 可切换并跳转 | ✅（Element Plus 菜单项与 `@command`） |
| 下拉 Escape | 关闭下拉并回到触发项 | ✅（1024px，实测 `aria-expanded=false`，焦点回到 `.nav-group-trigger`） |
| 分栏分隔条 Tab 聚焦 | 焦点环可见 | ✅ |
| 分栏 ArrowLeft / ArrowRight | 每次调整 2% | ✅（52 → 56） |
| 分栏 Enter / Space | 恢复 52% | ✅ |
| 结果把手 Tab 聚焦 | 焦点环可见 | ✅ |
| 结果把手 ArrowUp / ArrowDown | 每次调整 2% | ✅（32 → 36） |
| 结果把手 Enter / Space | 恢复 32% | ✅ |
| 移动端抽屉打开 | 焦点进入抽屉 | ✅（`.el-drawer__sr-focus`，`role=dialog`） |
| 移动端抽屉关闭 | 焦点回到触发按钮 | ✅（回到「打开导航菜单」按钮） |
| 当前页 `aria-current="page"` | 导航 / 抽屉正确标记 | ✅ |

完整数据见 [`LAYOUT_A11Y.json`](LAYOUT_A11Y.json) 与 [`LAYOUT_INTERACTION.json`](LAYOUT_INTERACTION.json)。

## 6. 交互与持久化实测

在 1280px 下使用真实页面实测：

| 项目 | 初始 | 操作 | 结果 |
| --- | --- | --- | --- |
| 分栏比例 | 52% | 方向键右 ×2 | 56%，写入 `hgoj_problem_split_ratio` |
| 分栏比例刷新 | 56% | 刷新页面 | 仍为 56% |
| 分栏恢复 | 56% | Enter | 52% |
| 分栏拖拽 | 52% | 向右拖 60px | 56.7%，写入本地键 |
| 结果高度 | 32% | 方向键上 ×2 | 36%，写入 `hgoj_problem_result_height` |
| 结果高度刷新 | 36% | 刷新并重新打开面板 | 仍为 36% |
| 结果恢复 | 36% | Enter | 32% |
| 结果拖拽 | 32% | 向上拖 45px | 37.3%，写入本地键 |

## 7. 代表性截图（已人工目检）

| 截图 | 验证点 |
| --- | --- |
| [classic-light-1280-home](screenshots/v321-classic-light-1280-home.png) | 1320px 内容宽度、大屏 7 个扁平入口、右侧赛事聚焦空态、数据带 4+1、主 / 侧 1.9 / 1 |
| [classic-light-1280-problem](screenshots/v321-classic-light-1280-problem.png) | 桌面 52 / 48 分栏、工具栏单行 |
| [classic-light-1280-result](screenshots/v321-classic-light-1280-result.png) | 结果面板默认 32% |
| [classic-light-1024-nav-dropdown](screenshots/v321-classic-light-1024-nav-dropdown.png) | 中屏 4 个主入口、题库下拉 |
| [classic-light-1024-problem](screenshots/v321-classic-light-1024-problem.png) | 1024px 分栏、工具栏单行、宽屏压缩重置按钮 |
| [classic-light-768-home](screenshots/v321-classic-light-768-home.png) | 768px 导航不拥挤、数据带 2 列 + 通过率整行 |
| [classic-light-360-home](screenshots/v321-classic-light-360-home.png) | 360px hero 单列、按钮可换行、统计 2 列 |
| [classic-light-360-problem](screenshots/v321-classic-light-360-problem.png) | 360px 题面 / 编辑器堆叠 |
| [classic-light-360-drawer](screenshots/v321-classic-light-360-drawer.png) | 抽屉按题库 / 比赛 / 社区 / 提交分组 |
| [classic-light-360-result](screenshots/v321-classic-light-360-result.png) | 移动端结果面板内联、粘性提交栏可见 |
| [geek-dark-1280-home](screenshots/v321-geek-dark-1280-home.png) | 极客暗色、布局共享 |
| [paper-dark-768-home](screenshots/v321-paper-dark-768-home.png) | 纸感暗色、768px 布局 |
| [solarized-dark-1024-problem](screenshots/v321-solarized-dark-1024-problem.png) | Solarized 暗色、1024px 分栏 |
| [nord-dark-360-result](screenshots/v321-nord-dark-360-result.png) | Nord 暗色、360px 结果面板与粘性栏 |

## 8. 自动化门禁记录

| 命令 | 结果 | 备注 |
| --- | --- | --- |
| `pnpm style:check` | ✅ | 0 error，0 warning，静态内联样式 34/60 |
| `pnpm i18n:check` | ✅ | 2626 个静态键均存在，中英文编译无误 |
| `pnpm test` | ✅ | 23 个测试文件、182 个用例通过 |
| `pnpm typecheck` | ✅ | 通过 |
| `pnpm build` | ✅ | 通过（仅保留既有 chunk size 警告） |
| `cargo fmt --all -- --check` | ✅ | 无后端代码变更 |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | 无后端代码变更 |
| `cargo test --workspace --lib` | ✅ | 185 个后端单测通过 |

## 9. 未执行 / 待人工复核项

1. **全量截图逐张目检**：149 张截图全部生成并通过自动横向溢出检测；本期人工目检了 §7 的 14 张代表性截图。剩余截图未逐张人工目检，列为发布前人工复核项。
2. **1440px Solarized / Nord**：按计划 1440px 仅抽查经典、极客、纸感；Solarized / Nord 的 1440px 未生成截图。
3. **真实移动设备**：360px 使用 Chrome 设备模拟，未在真实 iOS / Android 设备上验证软键盘弹出、触摸拖拽与安全区。
4. **其他浏览器**：仅使用 Chromium 内核（Chrome 159）验证，未在 Safari / Firefox 上复测。
5. **登录态页面**：截图浏览器为未登录态；`/profile/overview` 与 `/admin/problems` 在 1320px 抽查时跳转 `/login`，个人中心 / 后台的 1320px 精细布局待登录态人工复核。登录后的用户菜单、通知、管理入口在 OpenChamber 浏览器 618px 视口下抽查过，但未纳入 5 主题 × 视口矩阵。
6. **视觉回归基线**：本期按计划不使用 Playwright / 像素比对，经典主题只通过代表性截图确认“仅布局变化”。

> 结论：核心布局、响应式断点、分栏 / 结果面板交互、键盘可访问性与全量横向溢出检测通过；上述未执行项需在发布前由人工补齐或在发布说明中标注为已知限制。
