# HGOJ v3.8.0 技术设计文档（DESIGN）：UI 设计系统收敛与全站体验打磨

> **版本**：`v3.8.0`
> **配套文档**：[`PRD.md`](PRD.md) · [`TASKS.md`](TASKS.md)

---

## 0. 影响面总览

| 层 | 是否变更 | 说明 |
| --- | --- | --- |
| 数据库迁移 | 否 | 无新增迁移 |
| 后端 / OpenAPI | 否（仅版本同步） | 不改动任何接口与 Schema 定义；发布归档时按 `docs/releases/README.md §4` 同步 `3.8.0` 版本号并执行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 的 `info.version` 以通过 CI 与 `deploy-prod.yml` 校验 |
| 判题 | 否 | — |
| 前端 | **是** | 令牌、主题、组件、布局、全量样式迁移、样式门禁 |
| CI | **是** | `ci.yml` 新增 `pnpm style:check` |

---

## 1. 样式文件结构

```text
frontend/src/styles/
├── tokens.css      # 新增：全部设计令牌（:root 亮色 + html.dark 暗色），唯一允许出现颜色/尺寸字面量的文件
├── element.css     # 新增：Element Plus CSS 变量桥接 + 少量全局组件校准
├── base.css        # 新增：reset、body、焦点环、滚动条、reduced-motion、路由过渡
├── utilities.css   # 新增：布局/文本/可访问性工具类
├── theme.css       # 保留：仅 @import 以上四个文件 + 既有 .surface-card/.page-container/.markdown-body（改用令牌）
└── README.md       # 新增：设计系统使用约定（令牌速查、命名规则、豁免规则）
```

`main.ts` 导入顺序保持：`element-plus/dist/index.css` → `element-plus/theme-chalk/dark/css-vars.css` → `@/styles/theme.css`（确保 HGOJ 桥接变量覆盖 EP 默认值）。

---

## 2. 设计令牌规格（`tokens.css`）

### 2.1 颜色（新增部分；既有 verdict/diff/medal/cell/rating/level/points 保持不变）

| Token | Light | Dark | 用途 |
| --- | --- | --- | --- |
| `--border-default` | `#e2e8f0` | `#273244`（原 `#1f2937`，提升可辨度） | 卡片/分割线 |
| `--border-strong` | `#cbd5e1` | `#334155` | 输入框、强调分割 |
| `--text-tertiary` | `#94a3b8` | `#64748b` | 占位、禁用、辅助元信息 |
| `--text-on-brand` | `#ffffff` | `#ffffff` | 品牌底色上的文字（替换 `#fff`） |
| `--bg-hover` | `#f1f5f9` | `#1a2333` | 行/菜单 hover |
| `--bg-active` | `#e2e8f0` | `#243042` | 按压/选中 |
| `--focus-ring` | `0 0 0 3px rgba(37,99,235,.35)` | `0 0 0 3px rgba(96,165,250,.45)` | `:focus-visible` |
| `--overlay-mask` | `rgba(15,23,42,.45)` | `rgba(2,6,23,.65)` | 抽屉/弹窗遮罩 |
| `--favorite` | `#f59e0b` | `#fbbf24` | 收藏星标 |
| `--accent-blue` / `-bg` | `#2563eb` / `rgba(37,99,235,.10)` | `#60a5fa` / `rgba(96,165,250,.14)` | 题单封面 |
| `--accent-emerald` / `-bg` | `#16a34a` / `rgba(22,163,74,.10)` | `#4ade80` / `rgba(74,222,128,.14)` | 同上 |
| `--accent-purple` / `-bg` | `#7c3aed` / `rgba(124,58,237,.10)` | `#a78bfa` / `rgba(167,139,250,.14)` | 同上 |
| `--accent-amber` / `-bg` | `#d97706` / `rgba(217,119,6,.10)` | `#fbbf24` / `rgba(251,191,36,.14)` | 同上 |
| `--accent-rose` / `-bg` | `#e11d48` / `rgba(225,29,72,.10)` | `#fb7185` / `rgba(251,113,133,.14)` | 同上 |
| `--accent-cyan` / `-bg` | `#0284c7` / `rgba(2,132,199,.10)` | `#38bdf8` / `rgba(56,189,248,.14)` | 同上 |

> 暗色边框最终值在阶段 8 视觉走查中允许 ±1 级微调，以 `--bg-surface` 上清晰可辨且不喧宾夺主为准。

### 2.2 字号 / 字重 / 行高

| Token | 值 | 迁移映射（现有取值 → 令牌） |
| --- | --- | --- |
| `--fs-2xs` | `11px` | `10.5 / 11 / 11.5` |
| `--fs-xs` | `12px` | `12 / 12.5` |
| `--fs-sm` | `13px` | `13 / 13.5` |
| `--fs-base` | `14px` | `14 / 14.5`（`.markdown-body` 正文由 14.5 → 15，使用 `--fs-md`） |
| `--fs-md` | `15px` | `15` |
| `--fs-lg` | `16px` | `16` |
| `--fs-xl` | `18px` | `18` |
| `--fs-2xl` | `20px` | `20` |
| `--fs-3xl` | `24px` | `22` |
| `--fs-4xl` | `28px` | `26` |

`--fw-regular 400 / --fw-medium 500 / --fw-semibold 600 / --fw-bold 700`；`--lh-tight 1.25 / --lh-normal 1.5 / --lh-relaxed 1.75`。

### 2.3 间距 / 圆角 / 阴影 / 动效 / 层级 / 布局

```css
:root {
  /* 4px 基准间距 */
  --space-0: 0; --space-1: 4px; --space-2: 8px; --space-3: 12px; --space-4: 16px;
  --space-5: 20px; --space-6: 24px; --space-8: 32px; --space-10: 40px; --space-12: 48px;

  /* 圆角：3/4/5 → xs, 6/7 → sm, 8 → md, 10 → lg, 999 → pill */
  --radius-xs: 4px; --radius-sm: 6px; --radius-md: 8px; --radius-lg: 10px; --radius-xl: 14px; --radius-pill: 999px;

  --shadow-xs: 0 1px 2px rgba(15, 23, 42, 0.05);
  --shadow-sm: 0 1px 3px rgba(15, 23, 42, 0.08), 0 1px 2px rgba(15, 23, 42, 0.04);
  --shadow-md: 0 4px 12px rgba(15, 23, 42, 0.08);
  --shadow-lg: 0 12px 32px rgba(15, 23, 42, 0.12);

  --duration-fast: 120ms; --duration-base: 200ms; --duration-slow: 320ms;
  --ease-standard: cubic-bezier(0.2, 0, 0, 1);
  --ease-emphasized: cubic-bezier(0.3, 0, 0, 1.2);

  --z-sticky: 10; --z-nav: 100; --z-drawer: 2000; --z-modal: 2100; --z-toast: 3000; /* 与 EP z-index 基线 2000 协同 */

  --nav-height: 56px; --sidebar-width: 224px; --sidebar-width-collapsed: 64px; --content-max-width: 1240px;
}
html.dark {
  --shadow-xs: 0 1px 2px rgba(0, 0, 0, 0.4);
  --shadow-sm: 0 1px 3px rgba(0, 0, 0, 0.5);
  --shadow-md: 0 6px 16px rgba(0, 0, 0, 0.45);
  --shadow-lg: 0 16px 40px rgba(0, 0, 0, 0.55);
}
```

### 2.4 断点

CSS 自定义属性不能用于 `@media`，因此断点以约定 + TS 常量双轨维护：

```ts
// frontend/src/constants/breakpoints.ts
export const BREAKPOINTS = { sm: 640, md: 768, lg: 1024, xl: 1280 } as const
```

```ts
// frontend/src/composables/useBreakpoint.ts —— 基于 matchMedia，SSR 安全，组件卸载自动解绑
export function useBreakpoint(): { isMobile: Ref<boolean>; isTablet: Ref<boolean>; isDesktop: Ref<boolean> }
// isMobile: < md, isTablet: md..lg, isDesktop: ≥ lg
```

`@media` 只允许使用 `max-width: 639.98px / 767.98px / 1023.98px / 1279.98px` 或对应 `min-width` 四档，`style:check` 校验非标准断点并告警（warning，不阻断）。

---

## 3. Element Plus 桥接（`element.css`）

```css
:root {
  --el-color-primary: var(--brand-primary);
  --el-color-primary-light-3: #6692f1;
  --el-color-primary-light-5: #92b1f5;
  --el-color-primary-light-7: #bed0f9;
  --el-color-primary-light-8: #d3e0fb;
  --el-color-primary-light-9: #e9effd;
  --el-color-primary-dark-2: #1e4fbc;

  --el-color-success: var(--verdict-ac);
  --el-color-warning: var(--verdict-tle);
  --el-color-danger: var(--verdict-wa);
  --el-color-error: var(--verdict-wa);
  --el-color-info: var(--text-secondary);
  /* 同时按相同混合公式预计算 success / warning / danger / info 的 light-3/5/7/8/9 与 dark-2，确保 plain 按钮、tag、alert 亮/暗无色差断层 */

  --el-bg-color: var(--bg-surface);
  --el-bg-color-page: var(--bg-canvas);
  --el-bg-color-overlay: var(--bg-surface);
  --el-fill-color-light: var(--bg-subtle);
  --el-fill-color-lighter: var(--bg-subtle);
  --el-border-color: var(--border-strong);
  --el-border-color-light: var(--border-default);
  --el-border-color-lighter: var(--border-default);
  --el-text-color-primary: var(--text-primary);
  --el-text-color-regular: var(--text-primary);
  --el-text-color-secondary: var(--text-secondary);
  --el-text-color-placeholder: var(--text-tertiary);
  --el-mask-color: var(--overlay-mask);
  --el-border-radius-base: var(--radius-sm);
  --el-border-radius-small: var(--radius-xs);
  --el-border-radius-round: var(--radius-pill);
  --el-font-family: var(--font-sans);
  --el-box-shadow-light: var(--shadow-md);
}
html.dark {
  /* 暗色主色及 success / warning / danger / info 均以对应暗色基色与 --bg-surface #111827 混合预计算 light-3/5/7/8/9 与 dark-2 */
  --el-color-primary-light-3: #2e62b8;
  --el-color-primary-light-5: #264d8e;
  --el-color-primary-light-7: #1e3865;
  --el-color-primary-light-8: #192d50;
  --el-color-primary-light-9: #15233c;
  --el-color-primary-dark-2: #629bf8;
}
```

> `light-N` 与 `dark-2` 为静态色值（EP 在 SCSS 编译期计算，CSS 变量无法自动派生），已按 `mix(color, 白/暗面, N×10%)` 预计算覆盖 `primary / success / warning / danger / info` 五组语义色；若未来调整色板，需同步重算（在 `styles/README.md` 记录计算脚本）。

附加校准：
- `.el-table` 表头使用 `--bg-subtle` 与 `--fs-xs` `--fw-semibold`；`.el-card` 默认去阴影改用 1px 边框；`.el-dialog`/`.el-drawer` 圆角 `--radius-xl`。
- **移动端弹窗/抽屉防溢出兜底**：`.el-dialog { max-width: calc(100vw - 2 * var(--space-4)); }`、`.el-drawer { max-width: 100vw; }`，避免既有写死像素宽的弹窗在 `360px` 视口横向溢出。

---

## 4. 主题机制

### 4.1 首屏防闪烁（`index.html`）

```html
<script>
  (function () {
    try {
      var s = localStorage.getItem('hgoj_theme'); // 'light' | 'dark' | 'system' | null
      var dark = s === 'dark' || ((s === null || s === 'system') && matchMedia('(prefers-color-scheme: dark)').matches);
      var el = document.documentElement;
      if (dark) el.classList.add('dark');
      el.style.colorScheme = dark ? 'dark' : 'light';
    } catch (e) {}
  })();
</script>
```

同时添加 `<meta name="color-scheme" content="light dark">` 与 `<meta name="theme-color">`（由 store 在切换时更新为 `--bg-nav` 对应实色）。内联脚本为技术性代码，无用户文案，不受 i18n 约束。

### 4.2 `stores/theme.ts` 三态改造

```ts
type ThemeMode = 'light' | 'dark' | 'system'
state: mode: Ref<ThemeMode>, isDark: Ref<boolean>   // isDark 为计算后的实际值，对外 API 保持兼容
applyResolved(dark)      // 同步 html.dark、documentElement.style.colorScheme、meta[name="theme-color"]
setMode(mode)            // 持久化 mode 到 localStorage('hgoj_theme') + 应用；system 模式注册 matchMedia change 监听
toggleTheme()            // 保留：在 light/dark 间切换（显式选择后退出 system）
initTheme()              // 读取存储：'light'|'dark' 兼容旧值；null|'system' 保持 mode = 'system'（严禁像旧版那样把计算出的 light/dark 写死进 localStorage！）
```

- 顶栏主题按钮改为 `el-dropdown`：亮色 / 暗色 / 跟随系统（新增 i18n 键 `nav.theme.light|dark|system|label`）。
- `initTheme` 提前到 `main.ts` 挂载前调用（与内联脚本结果一致，避免 `onMounted` 二次切换）。
- **周边暗色联动**：
  - `CodeEditor.vue`：暗色模式下在 `oneDark` 后叠加轻量 `EditorView.theme` 覆盖 `&` 背景与 `.cm-gutters` 背景/边框至 `var(--bg-surface)` / `var(--bg-subtle)` / `var(--border-default)`，消除与暗色卡片的色差断层。
  - `TurnstileWidget.vue`：订阅 `themeStore.isDark`，纳入三态主题切换回归测试。
  - `TrendChart.vue` / `RatingChart.vue`：已完成颜色变量化，本版补齐字号/圆角/动效令牌，并为数据柱/点增加 `@click` 切换 `hoveredIdx` 以支持移动端触屏查看 tooltip。

### 4.3 减少动效、焦点环与路由过渡（`base.css`）

```css
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after { animation-duration: 0.01ms !important; animation-iteration-count: 1 !important; transition-duration: 0.01ms !important; scroll-behavior: auto !important; }
}
:focus-visible { outline: none; box-shadow: var(--focus-ring); border-radius: var(--radius-xs); }
/* 避免 Element Plus 输入框外层 wrapper 与内层原生 input 同时渲染双层焦点环 */
.el-input__inner:focus-visible,
.el-textarea__inner:focus-visible { box-shadow: none; }
.route-fade-enter-active, .route-fade-leave-active { transition: opacity var(--duration-fast) var(--ease-standard); }
.route-fade-enter-from, .route-fade-leave-to { opacity: 0; }
```

- 路由过渡**仅**包裹在 `PublicLayout.vue` 与 `AdminLayout.vue` 内部的 `<router-view v-slot="{ Component }">` 上（不放在 `App.vue` 顶层，避免公开端与后台切换整页闪烁）；同时核查全部路由页面组件均为单根节点，消除 Vue 3 `<transition>` Fragment 告警。

---

## 5. 基础组件（`components/ui/`）

| 组件 | Props / Slots | 说明 |
| --- | --- | --- |
| `PageHeader` | `title`, `subtitle?`, `#actions`, `#breadcrumb`, `#meta` | 标题 `--fs-2xl --fw-bold`；移动端操作区换行 |
| `SectionCard` | `title?`, `padded = true`, `#header-extra`, `#footer` | 统一卡片头/体/脚，替代各页 `.surface-card` 手写结构 |
| `EmptyState` | `variant: 'empty' \| 'no-result' \| 'forbidden' \| 'error'`, `title?`, `description?`, `#icon`, `#actions` | 默认文案来自新命名空间 `ui.empty.*`；`no-result` 默认提供「清空筛选」事件 `@reset`；`error` 提供「重试」事件 `@retry`（接入页面需维护 `loadError: Ref<string \| null>` 与 `hasActiveFilters` 计算属性，确保请求失败与筛选无结果不再误显为「暂无数据」） |
| `SkeletonBlock` | `preset: 'list' \| 'table' \| 'card' \| 'article'`, `rows = 5`, `loading`, 默认插槽 | `loading=false` 时渲染默认插槽；基于 `el-skeleton` 并使用令牌着色 |
| `StatTile` | `label`, `value`, `suffix?`, `tone?: 'default' \| 'success' \| 'warning' \| 'danger' \| 'brand'` | 数值 `tabular-nums --fs-3xl` |

i18n：新增命名空间 `ui`（`zh-CN/ui.ts`、`en-US/ui.ts`），按 `i18n/CONVENTIONS.md` 在 `MessageSchema` 注册，覆盖空状态、重试、清空筛选、打开/关闭菜单、折叠/展开侧栏等文案。

### 5.1 工具类（`utilities.css`，节选）

```css
.stack-1 > * + * { margin-top: var(--space-1); }   /* stack-1..6 */
.cluster { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }  /* cluster-sm/md/lg */
.row-between { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); }
.text-secondary { color: var(--text-secondary); }   .text-tertiary { color: var(--text-tertiary); }
.text-xs { font-size: var(--fs-xs); }  /* text-2xs..4xl */
.fw-semibold { font-weight: var(--fw-semibold); }
.truncate { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.line-clamp-2 { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
.scroll-x { overflow-x: auto; -webkit-overflow-scrolling: touch; }
.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; border: 0; }
.accent-blue { --accent: var(--accent-blue); --accent-bg: var(--accent-blue-bg); }  /* 6 色 */
.hover-lift { transition: box-shadow var(--duration-fast) var(--ease-standard), transform var(--duration-fast) var(--ease-standard); }
.hover-lift:hover { box-shadow: var(--shadow-sm); transform: translateY(-1px); }
```

工具类刻意保持小而稳定（≈ 60 个），不演变为原子化框架；复杂样式仍写在组件 `<style scoped>` 中并使用令牌。

---

## 6. 布局与响应式

### 6.1 `PublicLayout.vue`
- `≥ md`：维持现有横向导航。
- `< md`：隐藏 `.nav-links` 与右侧次要按钮，显示汉堡按钮（`aria-label = t('ui.nav.openMenu')`）；点击打开 `el-drawer`（`direction="rtl"`, `size="80%"`, 最大 320px），内含导航列表、主题三态、`LocaleSwitcher`、后台入口、用户信息与退出。路由变化自动关闭。
- 顶栏高度使用 `--nav-height`，`z-index: var(--z-nav)`。

### 6.2 `AdminLayout.vue`
- 侧栏宽度 `--sidebar-width`；`≥ lg` 新增折叠按钮，折叠后宽度 `--sidebar-width-collapsed` 仅显示图标 + `el-tooltip`，状态存 `localStorage('hgoj_admin_sidebar')`。
- `< lg`：侧栏转为 `el-drawer`（`direction="ltr"`），内容区顶部出现带菜单按钮的轻量顶栏。
- 后台列表页统一结构：`PageHeader` + 筛选工具栏（`.cluster`，移动端纵向堆叠）+ `.scroll-x` 包裹的表格。

### 6.3 表格窄屏策略
- 封装 `useResponsiveColumns(columns, { hideBelow: 'md' })`：在列定义上声明 `priority: 'primary' | 'secondary'`，`isMobile` 时 `v-if` 隐藏 secondary 列（如题库的通过率、标签；状态页的语言、代码长度）。
- 榜单首列冻结按组件实现区分：
  - `RanklistView`（`<el-table>`）：排名与用户列使用 `fixed="left"`；
  - `ContestScoreboardTable`（原生 `<table>`）：排名列 `position: sticky; left: 0`、选手列 `position: sticky; left: <rank-col-width>`，配实底背景（常规 `var(--bg-surface)`、`.is-me` / `.is-highlighted` 对应实底混合色）与 `z-index: var(--z-sticky)`，并处理统计汇总行 `<td colspan="4">` 避免横向滚动时透字。

### 6.4 题目详情页移动端
- `< lg` 上下布局（沿用 `1024px` 阈值，改为标准断点写法）；编辑器最小高度 `360px`；工具栏 `.cluster` 换行；`< md` 时提交按钮区 `position: sticky; bottom: 0` 并带 `--bg-surface` 背景与顶部边框。

---

## 7. 迁移策略

1. **先基础、再拆大文件、后全量迁移**：令牌 → EP 桥接 → base/utilities → 基础组件 → 大文件纯搬迁拆分 → 全站令牌迁移 → 响应式/骨架屏/空态/微交互，避免对 1600 行巨型文件反复大改三遍，且每一步都可构建、可回滚。
2. **机械替换 + 人工复核**：提供一次性迁移辅助脚本 `frontend/scripts/codemod-tokens.mjs`（仅本迭代使用，可不入库或放 `scripts/dev/`）：按 §2.2/§2.3 映射表自动替换 `font-size: Npx`、`border-radius: Npx`；颜色与内联样式需人工处理。
3. **cover_theme 统一**：三个页面的 `.list-card/.study-card/.hero-card.theme-*` 规则删除，模板改为 `:class="\`accent-${item.cover_theme}\`"`，样式使用 `border-top-color: var(--accent)`；未知值回退 `accent-blue`。
4. **数据驱动与运行期配置豁免**：`AdminTaxonomyView` 中标签颜色默认值与 `placeholder`、`DifficultyBadge`/标签胶囊中来自后端的 `tag.color`、`ContestScoreboardTable` 气球色动态绑定、以及 `CodeEditor` 用户可调字号（运行期偏好），均属于数据/用户配置而非设计样式，使用 `style-allow` 注释豁免。
5. **按模块分批提交**：大文件拆分（阶段 4）、公开端/组件/后台迁移（阶段 5a/5b/5c）与体验增强（阶段 6）分开提交，便于回归与回滚。

---

## 8. 样式门禁（`scripts/check-style-tokens.mjs`）

```text
输入：src/**/*.vue（<template> 与 <style>）、src/styles/*.css（排除 tokens.css、element.css 中的 EP 静态色阶区块）
规则：
  E001 颜色字面量      <style> 与 <template>（含 :color="'#...'" 等硬编码属性）中不在 var() 回退值内的 #hex / rgb() / rgba() / hsl() → error
  E002 裸字号          /font-size:\s*\d+(\.\d+)?px/                                                            → error
  E003 裸圆角          border-radius 属性值内任意非零 \d+(\.\d+)?px（覆盖多值简写如 5px 5px 0 0，0/50% 除外）       → error
  W001 非标准断点      @media 宽度不在 639.98/640/767.98/768/1023.98/1024/1279.98/1280                          → warning
  M001 静态内联样式    template 中静态 style="…" 总数 > STYLE_INLINE_MAX（默认 60；不统计数据驱动的动态 :style="..."） → error
豁免：同行或上一行出现 `style-allow` 注释；JS/TS 常量文件（如 contestPresets.ts 气球默认色板）不检查
输出：文件:行:列 规则码 片段；末尾打印汇总；存在 error 时 exit 1
```

CI（`.github/workflows/ci.yml`）在 `pnpm run i18n:check` 后追加：

```yaml
      - name: Style token check
        run: pnpm run style:check
        working-directory: frontend
```

（`working-directory` 按现有 job 写法对齐。）

---

## 9. 大文件拆分方案

### 9.1 `ProblemListView.vue`（1605 行）
```text
views/problems/
├── ProblemListView.vue          # 页面编排、路由查询同步、数据请求（≤ 600 行）
├── ProblemFilterBar.vue         # 搜索、分区、难度、标签、状态筛选
├── ProblemTable.vue             # 题目表格（响应式列）
├── ProblemSidebar.vue           # 统计、每日/随机、推荐题单卡片
└── StudyListCard.vue            # 题单卡片（与 ProblemListsView 复用）
```

### 9.2 `ProblemDetailView.vue`（1282 行）
```text
views/problem-detail/
├── ProblemDetailView.vue        # 分栏布局、拖拽、数据加载（≤ 600 行）
├── ProblemStatementPanel.vue    # 题面、元信息胶囊、样例复制、评论区挂载
├── EditorToolbar.vue            # 语言、模板重置、字号、提交
└── SubmissionResultDrawer.vue   # SSE 结果抽屉
```

> 路由 `router/index.ts` 中的组件路径同步更新；拆分不改动 props 之外的行为，`useSubmissionEvents` 等组合式函数保持原调用方式。`CommentSection.vue` 与 `AdminCommentsView.vue` 本版本仅做令牌迁移，拆分列入后续候选。

---

## 10. 风险与回滚

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| EP 变量桥接导致个别组件对比度异常 | 中 | 阶段 2 完成后即进行 EP 组件全家桶亮/暗走查页（开发期临时路由 `/__ui`，不入生产路由表） |
| 字号映射引起局部排版换行变化 | 低 | 映射以就近取整为主，仅 22→24、26→28 放大；视觉走查重点检查标题区 |
| 大文件拆分引入功能回归 | 中 | 纯搬迁 + `full-compose-test.sh` + 题目提交/SSE/评论手动冒烟 |
| 内联主题脚本与 CSP | 低 | 当前未启用严格 CSP；若后续启用，改用 hash 白名单，记录于 `RELEASE_NOTES.md` |

回滚：本版本无数据与契约变更，回滚仅需重新部署 `v3.7.0` 前端产物。
