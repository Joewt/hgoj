# HGOJ 前端设计系统使用约定

本目录维护 HGOJ v3 统一设计令牌与基础样式架构，遵循 **「令牌优先，零硬编码」** 原则，由 `pnpm style:check`（CI 强门禁）保障不回退。

---

## 1. 文件职责

- `tokens.css`：全站唯一允许定义设计色值与尺度字面量的文件（`:root` 亮色 + `html.dark` 暗色）。
- `element.css`：Element Plus CSS 变量双向桥接（含 5 组语义色预计算色阶）与窄屏弹窗/抽屉兜底。
- `base.css`：全局 reset、`:focus-visible` 焦点环、`prefers-reduced-motion`、滚动条与路由过渡。
- `utilities.css`：约 50 个高频稳定工具类（`.stack-*`、`.cluster*`、`.row-between`、`.text-*`、`.scroll-x`、`.accent-*`、`.hover-lift`）。
- `theme.css`：统一入口文件，按序 `@import` 以上样式并提供 `.surface-card`、`.page-container`、`.markdown-body`。

---

## 2. 令牌速查

| 族 | 令牌 | 说明 |
| --- | --- | --- |
| 表面与边框 | `--bg-canvas`, `--bg-surface`, `--bg-subtle`, `--bg-hover`, `--bg-active`, `--border-default`, `--border-strong` | 暗色 `--border-default` 为 `#273244` |
| 文字与品牌 | `--text-primary`, `--text-secondary`, `--text-tertiary`, `--text-on-brand`, `--brand-primary`, `--brand-hover`, `--favorite` | 禁用 `#fff`/`#000` |
| 题单封面 | `.accent-{blue,emerald,purple,amber,rose,cyan}` | 提供 `--accent` 与 `--accent-bg` |
| 字号 | `--fs-2xs (11)` … `--fs-4xl (28)` | 禁止裸 `font-size: Npx` |
| 字重 / 行高 | `--fw-regular/medium/semibold/bold`, `--lh-tight/normal/relaxed` | — |
| 间距 | `--space-0 (0)` … `--space-12 (48px)` | 4px 网格 |
| 圆角 | `--radius-xs (4)`, `--radius-sm (6)`, `--radius-md (8)`, `--radius-lg (10)`, `--radius-xl (14)`, `--radius-pill (999)` | 禁止非零裸 `border-radius: Npx` |
| 阴影 | `--shadow-xs/sm/md/lg` | 暗色下自动加深 |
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

## 5. Element Plus 色阶重算脚本

若未来调整主色或语义色，可用 Node 一行重算 `element.css` 中的 `light-N` 与 `dark-2` 色阶：

```bash
node -e '
const mix = (a, b, w) => "#" + [0,2,4].map(i => Math.round(parseInt(a.slice(i+1,i+3),16)*(1-w)+parseInt(b.slice(i+1,i+3),16)*w).toString(16).padStart(2,"0")).join("");
for (const [name, lightBase, darkBase] of [
  ["primary", "#2563eb", "#3b82f6"],
  ["success", "#16a34a", "#4ade80"],
  ["warning", "#d97706", "#fbbf24"],
  ["danger", "#dc2626", "#f87171"],
  ["info", "#64748b", "#94a3b8"],
]) {
  console.log("LIGHT", name, [3,5,7,8,9].map(n => `light-${n}: ${mix(lightBase, "#ffffff", n/10)}`), "dark-2:", mix(lightBase, "#000000", 0.2));
  console.log("DARK ", name, [3,5,7,8,9].map(n => `light-${n}: ${mix(darkBase, "#111827", n/10)}`), "dark-2:", mix(darkBase, "#ffffff", 0.2));
}
'
```
