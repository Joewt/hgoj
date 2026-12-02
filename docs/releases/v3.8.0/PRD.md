# HGOJ v3.8.0 需求文档（PRD）：UI 设计系统收敛与全站体验打磨

> **版本**：`v3.8.0`（MINOR，向下兼容，纯前端迭代）
> **状态**：已发布（2026-12-01）
> **前置基线**：`v3.7.0`（社区评论区与内容安全治理体系）
> **配套文档**：[`DESIGN.md`](DESIGN.md) · [`TASKS.md`](TASKS.md)

---

## 1. 背景与目标

HGOJ v3 自 `v3.0.0` 起确立了「现代极简」视觉基线（[`v3-spec-api-rbac-ui.md` §4](../../v3-spec-api-rbac-ui.md)）：Slate 中性色画布 + 1px 细边框 + 判题结果语义色 + 亮/暗双主题。经过 `v3.1.0`–`v3.7.0` 七个功能迭代，页面数量与复杂度快速增长，**颜色已全部变量化，但字号、间距、圆角、阴影、断点仍由各页面自由书写**，出现明显的视觉漂移与维护成本。

2026-12-01 对 `frontend/src` 的静态审计结果：

| 指标 | 现状 | 问题 |
| --- | --- | --- |
| `.vue` 中变量体系外的硬编码颜色 | **36 处** | 题单封面色（`theme-blue` 等 6 色 × 3 个页面）、收藏星标 `#f59e0b`、`#fff` 等，暗色模式不跟随 |
| 字号取值 | **15 种**（含 `10.5/11.5/12.5/13.5/14.5px` 半像素） | 层级不清，难以统一调整 |
| 圆角取值 | **8 种**（`3/4/5/6/7/8/10/999px`） | 卡片、按钮、胶囊风格不统一 |
| 内联 `style="..."` | **207 处** | 无法被主题/令牌统一控制 |
| 间距 / 阴影 / 动效 / 层级令牌 | **无** | 各页面自写 |
| `@media` 响应式规则 | **全站 6 处**；顶栏与后台侧栏无移动端适配 | 学生手机看题/看榜体验差，导航溢出 |
| 骨架屏 / 空状态组件 | **0 处**（仅 39 处 `v-loading` 遮罩） | 加载闪烁、空列表观感简陋 |
| Element Plus 主色 | 未桥接，仍为默认 `#409eff`；暗色背景为 EP 默认 `#141414` | 与品牌色 `#2563eb`、画布 `#111827` 不一致，按钮/表格/弹窗"两套皮肤" |
| 主题初始化 | `App.vue` `onMounted` 时才切换 `html.dark` | 暗色用户首屏白闪（FOUC）；不跟随系统主题实时变化 |
| 暗色边框对比度 | `--border-default #1f2937` vs `--bg-surface #111827` | 卡片边界几乎不可见 |
| 超大单文件 | `ProblemListView` 1605 行、`ProblemDetailView` 1282 行、`CommentSection` 1111 行、`AdminCommentsView` 1106 行 | 样式难以复用与维护 |

**v3.8.0 核心目标**：
1. **建立完整设计令牌（Design Tokens）体系**：在颜色之外补齐字号、字重、行高、间距、圆角、阴影、动效、层级与断点，并与 Element Plus CSS 变量双向桥接，实现「一处改，全站变」。
2. **清零视觉漂移并建立防回退门禁**：全站迁移至令牌，新增 `pnpm style:check` 静态检查并接入 CI（与 `pnpm i18n:check` 同等地位）。
3. **补齐移动端与体验短板**：响应式顶栏/后台侧栏、表格窄屏策略、骨架屏与空状态、主题无闪烁与系统跟随、可访问性焦点环与减少动效偏好。

**非目标（本版本不做）**：品牌 Logo/VI 重设计与首页 Hero 改版、引入 Tailwind/UnoCSS 等新样式框架、更换 Element Plus、任何后端/数据库/API 变更。

---

## 2. 设计原则

1. **令牌优先，零硬编码**：业务组件只能消费 CSS 变量（`var(--*)`）与工具类；颜色、字号、圆角、阴影字面量只允许出现在 `styles/tokens.css`（以及受白名单保护的数据驱动场景，如管理员自定义标签色）。
2. **视觉连续而非推倒重来**：保持 `v3.0.0` 既有的 Slate + Blue 极简风格与判题语义色不变，本版本以「收敛、校准、补齐」为主，用户感知应为"更精致"而非"换了个站"。
3. **Element Plus 同源**：EP 组件的主色、背景、边框、文字、圆角由 HGOJ 令牌驱动，消除双皮肤。
4. **移动端可用（Mobile Usable）**：公开端所有页面在 `≥ 360px` 宽度下无横向页面溢出、导航可达、核心信息可读；后台以「平板可用、手机可应急」为标准。
5. **i18n 红线不变**：新增的任何文案（菜单按钮 `aria-label`、空状态、主题「跟随系统」等）必须同时写入 `zh-CN` / `en-US`。

---

## 3. 功能清单（FR）

### FR-1：设计令牌体系（Design Tokens）
- 新增 `frontend/src/styles/tokens.css`，从 `theme.css` 拆出并扩展以下令牌族（亮/暗双值）：
  - **颜色**：保留现有全部语义色；新增 `--border-strong`、`--text-tertiary`、`--text-on-brand`、`--bg-hover`、`--focus-ring`、`--favorite`、`--overlay-mask`，以及题单封面强调色板 `--accent-{blue,emerald,purple,amber,rose,cyan}` 与对应 `-bg`。
  - **字号**：10 档 `--fs-2xs … --fs-4xl`；**字重** `--fw-regular/medium/semibold/bold`；**行高** `--lh-tight/normal/relaxed`。
  - **间距**：4px 基准 `--space-0 … --space-12`。
  - **圆角**：`--radius-xs/sm/md/lg/xl/pill`。
  - **阴影**：`--shadow-xs/sm/md/lg`（暗色下以描边 + 深色阴影组合呈现）。
  - **动效**：`--duration-fast/base/slow`、`--ease-standard/emphasized`。
  - **层级**：`--z-sticky/nav/drawer/modal/toast`。
  - **布局**：`--nav-height`、`--sidebar-width`、`--sidebar-width-collapsed`、`--content-max-width`。
- 断点统一为 `sm 640 / md 768 / lg 1024 / xl 1280`，在 CSS 注释与 `constants/breakpoints.ts` 同步登记，并提供 `useBreakpoint()` 组合式函数。
- 暗色模式边框对比度校准：`--border-default` 与 `--bg-surface` 视觉可辨（目标对比度 ≥ 1.5:1），新增 `--border-strong` 用于输入框与强调分割。

### FR-2：Element Plus 主题桥接
- 将 `--el-color-primary` 及 `success / warning / danger / info` 语义色的 `light-3/5/7/8/9`、`dark-2` 色阶在亮/暗模式下统一对齐 HGOJ 品牌色（亮 `#2563eb` / 暗 `#3b82f6`）与判题语义色（`success ↔ verdict-ac`、`warning ↔ verdict-tle`、`danger ↔ verdict-wa`、`info ↔ text-secondary`）。
- 将 `--el-bg-color`、`--el-bg-color-page`、`--el-bg-color-overlay`、`--el-border-color*`、`--el-text-color-*`、`--el-fill-color*`、`--el-border-radius-*`、`--el-font-family`、`--el-mask-color` 映射到 HGOJ 令牌。
- 全局兜底 `.el-dialog` / `.el-drawer` 窄屏最大宽度，防止全站固定像素宽弹窗在移动端溢出。
- 验收：按钮（含 `plain` 变体）、链接、分页、开关、标签、警告条、表格、对话框、抽屉、下拉、消息提示在亮/暗主题下与 HGOJ 画布无色差断层。

### FR-3：主题体验升级
- **首屏无闪烁**：在 `index.html` `<head>` 注入同步内联脚本，在 CSS 加载前根据 `localStorage` / `prefers-color-scheme` 设置 `html.dark` 与 `color-scheme`。
- **三态主题**：`light` / `dark` / `system`（默认 `system`，全新用户首次访问保持 `system` 而不再向 `localStorage` 写死 `light`/`dark`），`system` 模式下实时监听系统主题切换；每次主题生效时同步更新 `documentElement.style.colorScheme`（使原生日期/取色控件与滚动条跟随暗色）及 `<meta name="theme-color">`；顶栏切换入口改为下拉（亮色 / 暗色 / 跟随系统），兼容旧存储值 `light`/`dark`。
- **周边组件联动**：`CodeEditor` 暗色模式在 `oneDark` 基础上叠加背景/行号槽覆盖以对齐 `--bg-surface` / `--bg-subtle`；`TurnstileWidget` 纳入三态主题回归；`TrendChart` / `RatingChart` 补齐字号、圆角、动效令牌并增加移动端点击查看 tooltip。
- 尊重 `prefers-reduced-motion`：全局禁用非必要过渡与脉冲动效。

### FR-4：基础 UI 组件库补齐
新增 `frontend/src/components/ui/`：
- `PageHeader.vue`：标题 + 副标题 + 右侧操作区 + 可选面包屑，统一各页顶部结构。
- `EmptyState.vue`：图标 + 标题 + 描述 + 操作插槽，内置默认 i18n 文案（无数据 / 无搜索结果 / 无权限 / 加载失败可重试）。
- `SkeletonBlock.vue` / `TableSkeleton.vue`：基于 `el-skeleton` 封装，提供列表、表格、卡片、题面四种预设。
- `SectionCard.vue`：基于 `.surface-card` 的带标题卡片（header / body / footer 插槽）。
- `StatTile.vue`：数值统计块（等宽数字、标签、趋势色），用于首页、个人主页、后台概览。
- 通用工具类（`styles/utilities.css`）：`.stack-*`、`.cluster-*`、`.text-*`、`.truncate`、`.line-clamp-2`、`.sr-only`、`.scroll-x` 等，用于替换高频内联样式。

### FR-5：全站令牌迁移与视觉统一
- 全部 `views/`、`layouts/`、`components/` 迁移到令牌：
  - 硬编码颜色：**36 → 0**（白名单：管理员自定义标签色输入示例与色值数据）。
  - 字号：仅允许 `var(--fs-*)`；圆角：仅允许 `var(--radius-*)` 或 `0`/`50%`。
  - 内联 `style="..."`：**207 → ≤ 60**（仅保留数据驱动的动态样式，如进度条宽度、动态颜色）。
- 题单封面 `cover_theme` 六色统一为 `.accent-{name}` 类 + `--accent` 变量，三个页面共用，暗色模式自动提亮。
- 统一页面骨架：公开页使用 `.page-container` + `PageHeader`，后台页使用统一工具栏（筛选区 / 操作区）布局。

### FR-6：响应式与移动端适配
- **公开端顶栏**：`< md` 折叠为汉堡按钮 + 抽屉菜单（导航项、主题、语言、后台入口、用户菜单）；品牌区与用户头像保留。
- **后台布局**：`≥ lg` 侧栏可手动折叠为图标栏（状态持久化）；`< lg` 侧栏改为抽屉，顶部出现菜单按钮。
- **表格与弹窗策略**：题库、状态、排行榜、比赛列表、后台列表统一包裹 `.scroll-x` 横向滚动容器，并在 `< md` 隐藏次要列（通过响应式列配置）；`RanklistView`（`<el-table>`）使用 `fixed="left"`、`ContestScoreboardTable`（原生 `<table>`）使用 CSS `position: sticky` 冻结首列（排名 + 用户）；全站弹窗与抽屉通过全局 `max-width` 防止窄屏溢出。
- **题目详情页**：沿用 `< 1024px` 上下布局，补充移动端编辑器高度、工具栏换行与提交按钮固定底部。
- 验收视口：`360×740`、`768×1024`、`1280×800`、`1920×1080` 四档无页面级横向溢出。

### FR-7：加载、空状态与微交互
- 题库列表、题单、比赛列表、状态页、排行榜、个人主页、评论区首屏加载使用骨架屏替代整页 `v-loading` 遮罩（表单提交等局部操作保留 loading）。
- 所有列表/表格空数据与失败态使用 `EmptyState`，核心列表页补齐 `loadError` 与 `hasActiveFilters` 状态以真实区分「暂无数据」「无匹配结果（可清空筛选）」与「加载失败（可重试）」。
- 判题中状态（`queued`/`judging`）既有 `ResultBadge` 呼吸脉冲动效改用动效令牌，并在减少动效偏好下停用。
- 统一 `:focus-visible` 焦点环（`--focus-ring`，排除 Element Plus 内部 `.el-input__inner` / `.el-textarea__inner` 避免双重焦点框），保证键盘可达；可点击卡片具备 hover 抬升（`--shadow-sm`）与按压反馈。
- `PublicLayout` 与 `AdminLayout` 的 `<router-view>` 使用轻量淡入过渡（`--duration-fast`），并保证全部路由视图为单根节点。

### FR-8：样式门禁（防回退）
- 新增 `frontend/scripts/check-style-tokens.mjs` 与 `pnpm style:check`：
  - 扫描 `src/**/*.vue` 与 `src/styles/*.css`（`tokens.css` 与 `element.css` 预计算色阶区除外），报告变量体系外的 `#hex` / `rgb()` / `rgba()` / `hsl()` 颜色（含模板硬编码颜色属性如 `:color="'#f59e0b'"`）、裸 `font-size: Npx`、裸 `border-radius` 内任意非零 `Npx`（含多值简写如 `5px 5px 0 0`）。
  - 支持行级豁免注释 `/* style-allow: 原因 */` 与模板 `<!-- style-allow -->`（覆盖数据驱动标签色、运行期用户可调代码字号等）。
  - 输出模板**静态**内联 `style="..."` 计数（不计数据驱动的动态 `:style="..."`），超过阈值（默认 60）时失败。
- 接入 `.github/workflows/ci.yml`（位于 `i18n:check` 之后、`build` 之前）。

### FR-9：大文件拆分（样式迁移前置重构）
- 在全站令牌迁移前先完成纯结构拆分，避免对巨型文件重复大改：
  - `ProblemListView.vue` 拆分为筛选栏、侧栏统计/题单卡片、题目表格等子组件（目标主文件 ≤ 600 行）。
  - `ProblemDetailView.vue` 拆分题面面板、编辑器工具栏、结果抽屉（目标主文件 ≤ 600 行）。
- 拆分为纯重构，**不改变交互与接口调用**。

---

## 4. 非功能需求（NFR）

1. **零后端功能影响**：不新增迁移、不改任何后端业务逻辑、接口路径或 Schema 定义；仅在发布归档时按 `docs/releases/README.md §4` 同步三端版本号至 `3.8.0` 并执行 `./scripts/export-openapi.sh`（刷新 `docs/openapi.json` 的 `info.version`）以通过 CI 与 `deploy-prod.yml` 版本一致性校验。
2. **性能**：生产构建 CSS 体积增幅 ≤ 15%；首屏不新增阻塞请求（内联主题脚本 < 1 KB）；不引入新运行时依赖。
3. **无障碍**：正文与次要文字对比度亮/暗模式均 ≥ 4.5:1，判题徽章维持 ≥ 4.5:1；所有图标按钮具备 `aria-label`（走 i18n）。
4. **兼容性**：最新两个大版本的 Chrome / Edge / Safari / Firefox，iOS Safari 16+，Android Chrome。
5. **可维护性**：令牌命名与用法写入 `frontend/src/styles/README.md`（设计系统使用约定），并在 `AGENTS.md` 红线第 7 条补充"令牌优先 + `pnpm style:check`"要求。

---

## 5. 验收标准

1. `pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 全部通过，CI 已接入样式门禁。
2. 静态指标：硬编码颜色 0 处（白名单除外）；字号与圆角 100% 令牌化；内联 `style=` ≤ 60。
3. Element Plus 主色与 HGOJ 品牌色一致；亮/暗模式下 EP 组件背景、边框与画布无色差断层。
4. 暗色模式用户刷新任意页面无白屏闪烁；「跟随系统」模式下切换系统主题实时生效；旧 `hgoj_theme` 存储值兼容。
5. 四档验收视口下公开端全部页面无页面级横向溢出，顶栏汉堡菜单与后台侧栏抽屉可用。
6. 主要列表页首屏加载显示骨架屏，空数据显示 `EmptyState`；开启系统「减少动效」后无脉冲/过渡动画。
7. `ProblemListView.vue`、`ProblemDetailView.vue` 主文件 ≤ 600 行，功能回归无差异。
8. 视觉回归：对核心 12 个页面（首页、题库、题目详情、题单、题单详情、比赛列表、比赛详情/榜单、排行榜、状态、提交详情、个人主页、后台题目管理）× 亮/暗 × 桌面/移动 进行截图走查并归档至 `RELEASE_NOTES.md` 验收记录。
9. `bash scripts/full-compose-test.sh` 端到端验收通过（确认纯前端改动未破坏功能）。
