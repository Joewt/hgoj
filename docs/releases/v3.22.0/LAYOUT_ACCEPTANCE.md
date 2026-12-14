# HGOJ v3.22.0 布局验收矩阵（截图与检查记录）

> **版本**：`v3.22.0` ｜ **日期**：2026-12-14 ｜ **状态**：自动化验收通过，保留人工目检与发布前复核项
> **关联**：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md) ｜ [TASKS](TASKS.md) ｜ [检测数据](LAYOUT_VERIFY.json) ｜ 上一版：[v3.21.0 LAYOUT_ACCEPTANCE](../v3.21.0/LAYOUT_ACCEPTANCE.md)

---

## 1. 使用说明

- 本矩阵用于 v3.22.0 三处布局重排（题库 / 比赛、个人中心 / 用户主页、管理后台）的跨主题 / 跨视口验收。
- 每个单元格覆盖：
  - **题库**：粘性筛选条、统计栏默认展开 / 折叠与切换、360px 筛选抽屉、表格横向滚动、分页位置。
  - **比赛**：全宽表格、标题列宽度、行内状态标签、右下分页、无状态 Tabs / 搜索。
  - **个人中心**：220px 侧栏、内容区宽度、360px 横向 tabs。
  - **用户主页**：280px 侧栏、24px 栅格间距、Rating / 热力图 / 最近通过、360px 顶部摘要。
  - **后台**：11 个列表页 `PageHeader` 与粘性页头、筛选条随内容滚动、表格与分页、设置页 960px 表单。
- 图例：
  - `✅` 通过（CDP 截图 + 自动横向溢出 / 关键尺寸检测）。
  - `✅*` 截图已生成并通过自动检测，人工目检范围见 §7。
  - `👁` 已人工查看。
  - `⏳` 待人工复核。
  - `—` 不适用 / 未执行。

## 2. 全量矩阵（5 主题 × 亮 / 暗 × 360 / 768 / 1024 / 1280）

> 每个单元格均生成题库、比赛、个人中心、用户主页、后台用户 / 题目 / 比赛列表、后台设置的截图；360px 额外生成筛选抽屉截图，≥1024px 额外生成统计栏切换与滚动后粘性截图。
> 自动检测结果：**404 张截图、630 条页面指标，横向溢出 0**，详见 `LAYOUT_VERIFY.json`。

| 主题 | 模式 | 360 | 768 | 1024 | 1280 |
| --- | --- | :---: | :---: | :---: | :---: |
| classic | light | ✅* 👁 | ✅* 👁 | ✅* 👁 | ✅* 👁 |
| classic | dark | ✅* | ✅* | ✅* | ✅* 👁 |
| geek | light | ✅* | ✅* 👁 | ✅* | ✅* |
| geek | dark | ✅* | ✅* | ✅* | ✅* 👁 |
| paper | light | ✅* | ✅* | ✅* | ✅* |
| paper | dark | ✅* | ✅* | ✅* | ✅* 👁 |
| solarized | light | ✅* | ✅* | ✅* | ✅* 👁 |
| solarized | dark | ✅* | ✅* | ✅* 👁 | ✅* |
| nord | light | ✅* | ✅* | ✅* | ✅* |
| nord | dark | ✅* | ✅* | ✅* | ✅* 👁 |

## 3. 1440px 抽查

| 主题 | 模式 | 题库 | 比赛 | 个人中心 | 用户主页 | 后台列表 | 后台设置 |
| --- | --- | :---: | :---: | :---: | :---: | :---: | :---: |
| classic | light | ✅ 👁 | ✅ | ✅ | ✅ | ✅ | ✅ |
| geek | dark | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| paper | light | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

> 按计划 1440px 只抽查经典、极客、纸感；Solarized / Nord 的 1440px 未生成截图，列为待复核项。

## 4. 重点检查项

| 检查项 | 360 | 768 | 1024 | 1280 | 1440 |
| --- | :---: | :---: | :---: | :---: | :---: |
| 页面无横向滚动 / 溢出 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 题库桌面筛选条滚动时粘性（`top=56`） | — | ✅ | ✅ | ✅ | ✅ |
| 题库统计栏 1024–1279 默认折叠、≥1280 默认展开 | — | — | ✅ | ✅ | ✅ |
| 统计栏切换后表格占满宽度、无重建闪烁 | — | — | ✅ 👁 | ✅ 👁 | ✅ |
| 统计栏切换状态刷新后保留 | — | — | ✅ | ✅ | ✅ |
| 360px 题库「筛选」打开抽屉、底部按钮固定 | ✅ 👁 | — | — | — | — |
| 抽屉应用后关闭并回第 1 页 | ✅ | — | — | — | — |
| 题库表格横向滚动 / 不超出页面 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 题库分页位于卡片底部右侧 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 比赛无状态 Tabs / 无搜索框 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 比赛标题列 360 / 768 为 260px，1024 / 1280 / 1440 为 448 / 704 / 744px | ✅ | ✅ | ✅ | ✅ | ✅ |
| 比赛行内状态标签与右下分页 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 个人中心侧栏 220px、内容无溢出 | — | — | ✅ | ✅ 👁 | ✅ |
| 个人中心 360px 横向 tabs 可滚动 | ✅ 👁 | — | — | — | — |
| 用户主页侧栏 280px、间距 24px | — | — | ✅ | ✅ 👁 | ✅ |
| 用户主页 Rating / 热力图 / recent 不溢出 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 用户主页 360px 顶部 72px 摘要正常 | ✅ 👁 | — | — | — | — |
| 后台 11 个列表页 `PageHeader` 一致 | — | ✅ | ✅ | ✅ 👁 | ✅ |
| 后台列表页页头滚动粘性 | — | ✅ | ✅ | ✅ 👁 | ✅ |
| 后台粘性页头不遮挡表格首行 / 分页 | — | ✅ | ✅ | ✅ 👁 | ✅ |
| 后台筛选条随内容滚动（不粘性） | — | ✅ | ✅ | ✅ | ✅ |
| 后台设置页表单最大宽 960px（1280 / 1440） | — | — | ✅ | ✅ 👁 | ✅ |
| 后台移动端抽屉 5 组 / 18 个链接 | ✅ | ✅ | — | — | — |
| 表格保持 Element Plus 默认密度 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 经典主题仅布局变化、无配色变化 | ✅ | ✅ | ✅ | ✅ | ✅ |
| 焦点环可见（统计栏 / 抽屉 / 页头操作区） | ✅ | ✅ | ✅ | ✅ | ✅ |

## 5. 可访问性实测

| 项目 | 预期 | 结果 |
| --- | --- | --- |
| 统计栏切换 Tab 聚焦 | 焦点环可见 | ✅ `outline: solid 2px` + `box-shadow` 3px |
| 统计栏切换 Enter | 展开 / 折叠并写本地键 | ✅ `aria-expanded` true→false，`localStorage=1` |
| 统计栏切换 Space | 展开 / 折叠并写本地键 | ✅ false→true，`localStorage=0` |
| 统计栏切换 `aria-expanded` / `aria-controls` | 与状态一致、指向 `problem-sidebar` | ✅ |
| 移动端「筛选」按钮 | `aria-expanded` / `aria-controls` 正确 | ✅ 关闭时为 `false` 且不输出无效 `aria-controls` |
| 筛选抽屉打开 | 焦点进入抽屉 | ✅ `.el-drawer__sr-focus` |
| 筛选抽屉关闭 | 焦点回到「筛选」按钮 | ✅ Escape / 关闭按钮两条路径均验证 |
| 抽屉底部按钮 | Tab 可达、Enter / Space 生效 | ✅「清空全部」「应用筛选」 |
| 抽屉内下拉 Escape | 先关闭下拉、不误关抽屉 | ✅（代码级核对：Element Plus 下拉 `stopPropagation`，抽屉兜底监听尊重 `defaultPrevented`） |
| 后台 `PageHeader` 操作区 | Tab 可达、焦点环可见 | ✅ 3 个操作按钮 |
| 后台移动端抽屉 | 打开后焦点进入、分组完整 | ✅ 5 组 / 18 个链接 |
| 长列表滚动 | 粘性页头保持可见 | ✅ 1280 / 1024 `top=0`，768 / 360 `top=56` |

## 6. 交互与持久化实测

| 项目 | 初始 | 操作 | 结果 |
| --- | --- | --- | --- |
| 统计栏（1440 / 1280） | 展开 `970/922 + 290` | 点击「隐藏统计栏」 | ✅ 折叠为 `1280 / 1232` |
| 统计栏刷新 | 折叠 | 刷新页面 | ✅ 保持折叠（`hgoj_problem_sidebar_collapsed=1`） |
| 统计栏（1024 首次） | 折叠 `976` | 首次进入 | ✅ 切换后 `666 + 290` 并记忆 |
| 筛选抽屉 | 关闭 | 点击「筛选」 | ✅ `el-drawer` btt 85%，底部按钮固定 |
| 抽屉应用 | 第 2 页 | 点击「应用筛选」 | ✅ 关闭并回第 1 页 |
| 后台页头 | 顶部 | 滚动 500–900px | ✅ `admin/problems` 页头 `top=0`（移动端 56） |
| 后台设置表单 | — | 1280 / 1440 | ✅ `settings-card` 宽 960px |

## 7. 代表性截图（已人工目检）

| 截图 | 验证点 |
| --- | --- |
| [classic-light-1440-problems](screenshots/v322-classic-light-1440-problems.png) | 1440px 统计栏展开、粘性筛选条、表格与分页 |
| [classic-light-1280-problems](screenshots/v322-classic-light-1280-problems.png) | 1280px 默认展开、1320 内容宽度 |
| [classic-light-1280-problems-toggle](screenshots/v322-classic-light-1280-problems-toggle.png) | 折叠后表格占满宽度 |
| [classic-light-1024-problems](screenshots/v322-classic-light-1024-problems.png) | 1024px 默认折叠（表格全宽） |
| [classic-light-1024-problems-toggle](screenshots/v322-classic-light-1024-problems-toggle.png) | 1024px 手动展开 `666 + 290` |
| [classic-light-360-problems](screenshots/v322-classic-light-360-problems.png) | 360px「筛选」入口、表格不溢出 |
| [classic-light-360-problems-drawer](screenshots/v322-classic-light-360-problems-drawer.png) | 筛选抽屉、底部清空 / 应用 |
| [classic-light-1280-contests](screenshots/v322-classic-light-1280-contests.png) | 全宽表格、状态标签、右下分页 |
| [classic-light-360-contests](screenshots/v322-classic-light-360-contests.png) | 360px 比赛表格横向滚动 |
| [classic-light-1280-profile](screenshots/v322-classic-light-1280-profile.png) | 个人中心 220px 侧栏 |
| [classic-light-360-profile](screenshots/v322-classic-light-360-profile.png) | 360px 横向 tabs |
| [classic-light-1280-userhome](screenshots/v322-classic-light-1280-userhome.png) | 用户主页 280px 侧栏、24px 间距 |
| [classic-light-360-userhome](screenshots/v322-classic-light-360-userhome.png) | 360px 顶部摘要 |
| [classic-light-1280-admin-users](screenshots/v322-classic-light-1280-admin-users.png) | 后台 `PageHeader`、筛选条换行、分页 |
| [classic-light-1280-admin-problems](screenshots/v322-classic-light-1280-admin-problems.png) | 11 个列表页统一页头与操作区 |
| [classic-light-1280-admin-problems-sticky](screenshots/v322-classic-light-1280-admin-problems-sticky.png) | 滚动后页头粘性、内容从下方通过 |
| [classic-light-768-admin-problems](screenshots/v322-classic-light-768-admin-problems.png) | 768px 移动后台工具条 + 页头 `top=56` |
| [classic-light-360-admin-users](screenshots/v322-classic-light-360-admin-users.png) | 360px 后台列表与筛选换行 |
| [classic-light-1280-admin-settings](screenshots/v322-classic-light-1280-admin-settings.png) | 设置页 960px 表单 |
| [geek-dark-1280-problems](screenshots/v322-geek-dark-1280-problems.png) | 极客暗色、布局共享 |
| [paper-dark-1280-contests](screenshots/v322-paper-dark-1280-contests.png) | 纸感暗色、比赛表格 |
| [solarized-light-1280-userhome](screenshots/v322-solarized-light-1280-userhome.png) | Solarized 亮色、用户主页 |
| [solarized-dark-1024-problems](screenshots/v322-solarized-dark-1024-problems.png) | Solarized 暗色、1024px 默认折叠 |
| [nord-dark-1280-admin-users](screenshots/v322-nord-dark-1280-admin-users.png) | Nord 暗色、后台列表 |

## 8. 自动化门禁记录

| 命令 | 结果 | 备注 |
| --- | --- | --- |
| `pnpm style:check` | ✅ | 0 error，0 warning，静态内联样式 34/60 |
| `pnpm i18n:check` | ✅ | 2631 个静态键均存在，中英文编译无误 |
| `pnpm test` | ✅ | 23 个测试文件、186 个用例通过 |
| `pnpm typecheck` | ✅ | 通过 |
| `pnpm build` | ✅ | 通过（仅保留既有 chunk size 警告） |
| `cargo fmt --all -- --check` | ✅ | 无后端代码变更 |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | 无后端代码变更 |
| `cargo test --workspace --lib` | ✅ | 185 个后端单测通过 |

## 9. 未执行 / 待人工复核项

1. **全量截图逐张目检**：404 张截图全部生成并通过自动横向溢出与关键尺寸检测；本期人工目检了 §7 的 24 张代表性截图，其余截图未逐张人工目检。
2. **1440px Solarized / Nord**：按计划 1440px 仅抽查经典、极客、纸感；Solarized / Nord 的 1440px 未生成截图。
3. **真实移动设备**：360px 使用 Chrome 设备模拟，未在真实 iOS / Android 设备上验证软键盘、触摸滚动与安全区。
4. **其他浏览器**：仅使用 Chromium 内核验证，未在 Safari / Firefox 上复测。
5. **演示数据稀疏**：本地演示库仅 1 个管理员、3 个比赛、无提交与 Rating；个人主页图表与后台分页以空态 / 少量数据验证布局，未覆盖大数据量分页。
6. **视觉回归基线**：按计划不使用 Playwright / 像素比对；经典主题只通过代表性截图确认“仅布局变化”。
7. **清单外后台页面**：仪表盘、题目数据、重判、判题集群、语言配置、用户详情等页面未迁移 `PageHeader`（不在本期 12 页清单内），仅确认 1280 / 768 下 0 横向溢出。

> 结论：三处布局重排、响应式断点、粘性交互、抽屉焦点与全量横向溢出检测通过；上述未执行项需在发布前由人工补齐或在发布说明中标注为已知限制。
