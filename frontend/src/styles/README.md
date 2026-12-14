# HGOJ 前端设计系统使用约定

本目录维护 HGOJ v3 统一设计令牌与基础样式架构，遵循 **「令牌优先，零硬编码」** 原则，由 `pnpm style:check`（CI 强门禁）保障不回退。

---

## 1. 文件职责

- `tokens.css`：全站基础令牌唯一来源（`:root` 经典亮色 + `:is(html.dark, [data-theme-preview].dark)` 经典暗色、尺度、字体、间距、动效与代码语法基础令牌）。
- `themes/*.css`：5 套主题的差异覆盖（`classic` 刻意留空）。仅允许在这些文件与 `tokens.css` 中出现颜色字面量。
- `element.css`：Element Plus CSS 变量双向桥接（经典主题 5 组语义色预计算色阶）与窄屏弹窗/抽屉兜底。
- `base.css`：全局 reset、标题字体（`--font-heading`）、`:focus-visible` 焦点环、`prefers-reduced-motion`、滚动条与路由过渡。
- `utilities.css`：约 50 个高频稳定工具类（`.stack-*`、`.cluster*`、`.row-between`、`.text-*`、`.scroll-x`、`.accent-*`、`.hover-lift`）。
- `theme.css`：统一入口文件，按 `tokens → themes/* → element → base → utilities` 顺序 `@import`，并提供 `.surface-card`、`.page-container`、`.markdown-body`。

---

## 2. 令牌速查

| 族 | 令牌 | 说明 |
| --- | --- | --- |
| 表面与边框 | `--bg-canvas`, `--bg-surface`, `--bg-subtle`, `--bg-hover`, `--bg-active`, `--bg-nav`, `--bg-nav-solid`, `--border-default`, `--border-strong` | 每套主题可覆盖 |
| 文字与品牌 | `--text-primary`, `--text-secondary`, `--text-tertiary`, `--text-on-brand`, `--brand-primary`, `--brand-hover`, `--focus-ring`, `--favorite` | 禁用 `#fff`/`#000` 直接写在业务组件 |
| 字体 | `--font-sans`, `--font-mono`, `--font-heading` | 纸感覆盖标题为衬线；经典 `--font-heading = --font-sans` |
| 代码 / 语法 | `--code-bg`, `--code-text`, `--code-gutter-*`, `--code-selection`, `--code-active-line`, `--code-keyword/string/comment/number/function/type/operator/punctuation/variable/invalid` | 代码编辑器与主题预览卡片共用 |
| 地址栏 | `--meta-theme-color` | 运行时写入 `meta[name=theme-color]` |
| 题单封面 | `.accent-{blue,emerald,purple,amber,rose,cyan}` | 提供 `--accent` 与 `--accent-bg` |
| 字号 | `--fs-2xs (11)` … `--fs-4xl (28)` | 禁止裸 `font-size: Npx` |
| 字重 / 行高 | `--fw-regular/medium/semibold/bold`, `--lh-tight/normal/relaxed` | — |
| 间距 | `--space-0 (0)` … `--space-12 (48px)` | 4px 网格；主题不得修改间距 |
| 圆角 | `--radius-xs (4)`, `--radius-sm (6)`, `--radius-md (8)`, `--radius-lg (10)`, `--radius-xl (14)`, `--radius-pill (999)` | 极客全部为 `0` |
| 阴影 | `--shadow-xs/sm/md/lg` | 极客全部为 `none` |
| 动效 / 层级 | `--duration-fast/base/slow`, `--ease-standard/emphasized`, `--z-sticky/nav/drawer/modal/toast` | — |

---

## 3. 标准响应式断点

在 CSS `@media` 中仅允许使用以下四档标准阈值（与 `src/constants/breakpoints.ts` 一致）：

- `sm`: `640px` / `max-width: 639.98px`
- `md`: `768px` / `max-width: 767.98px`
- `lg`: `1024px` / `max-width: 1023.98px`
- `xl`: `1280px` / `max-width: 1279.98px`

---

## 4. 豁免规则（`style-allow`）

仅限以下**数据驱动或运行期用户偏好**场景允许通过注释豁免 `pnpm style:check`：

1. 后端下发或用户自定义色值（如算法标签 `tag.color`、赛题气球色、管理端取色器示例 `placeholder`）。
2. 运行期用户可调编辑器字号（如 `CodeEditor` 12–20px 偏好）。

写法（同行或上一行）：
- CSS 中：`/* style-allow: 原因 */`
- Vue 模板中：`<!-- style-allow: 原因 -->`

---

## 5. 主题开发约定

主题选择器必须同时覆盖正式页面、明暗两种模式与主题卡片预览：

```css
:is(html[data-theme='geek']:not(.dark), [data-theme-preview='geek']:not(.dark)) {
  /* 亮色差异令牌 + Element Plus 亮色阶 */
}

:is(html[data-theme='geek'].dark, [data-theme-preview='geek'].dark) {
  /* 暗色差异令牌 + Element Plus 暗色阶 */
}
```

- 禁止只写 `html[data-theme='geek']`：它与 `html.dark` 同特异性，暗色令牌会被亮色覆盖。
- 主题只覆盖差异项；未覆盖的令牌继承 `tokens.css`。
- 颜色字面量只允许出现在 `tokens.css` 与 `styles/themes/*.css`；`check-style-tokens.mjs` 将主题文件视为令牌定义文件。
- 主题不得修改 `--space-*`、`--content-max-width`、栅格或布局尺寸；布局对所有主题共享。
- 新增主题：在 `src/constants/themes.ts` 增加 id 与元数据，新增 `styles/themes/<id>.css` 并在 `theme.css` 按序导入，同时在 zh-CN / en-US `appearance` 命名空间补齐文案。

---

## 6. Element Plus 色阶重算脚本

`element.css` 中的经典主题色阶保持 v3.19.x 值。调整主色或新增主题时，用脚本生成 `light-N` 与 `dark-2` 并粘贴到对应主题文件：

```bash
node scripts/gen-element-shades.mjs \
  --name nord --light '#4c6f99' --dark '#88c0d0' --dark-surface '#3b4252'
```

规则：亮色 `mix(base, #ffffff, N/10)`，`dark-2 = mix(base, #000000, 0.2)`；暗色 `mix(base, 暗色表面, N/10)`，`dark-2 = mix(base, #ffffff, 0.2)`。不引入运行时 `color-mix()`，兼容较老 WKWebView。
