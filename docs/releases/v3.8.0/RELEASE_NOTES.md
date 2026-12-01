# HGOJ v3.8.0 发布说明（Release Notes）

> **版本**：`v3.8.0` ｜ **发布日期**：2026-12-01 ｜ **类型**：MINOR（纯前端 UI 设计系统收敛与全站体验打磨）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

`v3.8.0` 是面向 **UI 视觉一致性、亮/暗三态主题、移动端响应式、基础组件复用、可维护性与静态门禁** 的纯前端打磨版本（无数据库迁移，无后端接口逻辑变更）：

1. **完整设计令牌与 Element Plus 深度桥接**：
   - 样式架构收敛为 `frontend/src/styles/{tokens,element,base,utilities,theme}.css` 与规范文档 [`frontend/src/styles/README.md`](../../../frontend/src/styles/README.md)。
   - 补齐亮/暗双主题全套颜色、字号（`--fs-2xs..4xl`）、字重、行高、间距、圆角、阴影、动效时长/缓动、层级与布局尺寸变量，并将 Element Plus `primary / success / warning / danger / info` 五组色阶及弹窗/抽屉移动端最大宽度统一桥接至设计令牌。
2. **三态主题（亮色 / 暗色 / 跟随系统）与首屏防白闪**：
   - `index.html` 注入同步防闪烁脚本与 `color-scheme` / `theme-color` 元信息；`stores/theme.ts` 升级为 `light | dark | system` 三态（首次访问默认 `system` 且实时响应操作系统深浅色切换），并在 `main.ts` 挂载前初始化。
   - 新增 `ThemeSwitcher.vue` 替换公开端与管理后台旧主题切换按钮；`CodeEditor.vue` 暗色模式与表面令牌对齐；`TrendChart` / `RatingChart` 支持移动端点击切换数据提示。
3. **通用基础 UI 组件与核心大文件模块化拆分**：
   - 新增 `components/ui/{PageHeader,SectionCard,EmptyState,SkeletonBlock,StatTile}.vue`、`constants/breakpoints.ts`、`composables/{useBreakpoint,useResponsiveColumns}.ts`，补充 `ui` 命名空间与 `nav.theme.*` 中英文语言包，并提供 DEV 专属 `/__ui` 组件走查画廊。
   - 拆分两大巨型视图：`ProblemListView.vue`（1605 行 → `views/problems/`，主文件 **517 行**）与 `ProblemDetailView.vue`（1282 行 → `views/problem-detail/` + `constants/codeTemplates.ts`，主文件 **522 行**）。
4. **全站响应式、加载/空状态、微交互与无障碍**：
   - `PublicLayout` 新增 `< 767.98px` 汉堡菜单抽屉；`AdminLayout` 支持桌面侧栏折叠（持久化）与 `< 1023.98px` 移动抽屉；`ProblemDetailView` 新增移动端底部粘性提交栏。
   - `ContestScoreboardTable` 原生表格实现 `position: sticky` 冻结排名与选手列并保持实底防透字；`RanklistView` 冻结首两列；公开端与管理端全部数据表接入 `.scroll-x` 与 `useResponsiveColumns`。
   - 题库、题单、比赛列表、提交状态、排行榜、个人主页、评论区接入 `SkeletonBlock` 与 `EmptyState`（区分空数据 / 筛选无结果 / 请求失败重试）；全站启用 `:focus-visible` 焦点环（含 EP 输入框防双框）、`prefers-reduced-motion`、`router-view` 淡入过渡（全部 31 个路由视图单根节点核验通过）及图标按钮 i18n `aria-label`（缺失数 0）。
5. **前端样式静态门禁接入 CI**：
   - 新增 `frontend/scripts/check-style-tokens.mjs` 与 `pnpm style:check`，并接入 `.github/workflows/ci.yml` 与 `AGENTS.md` 红线，防止硬编码色值、裸字号/圆角与内联样式回潮。

---

## 2. 静态审计前后对比

| 审计指标 | v3.7.0 基线 | v3.8.0 结果 | 门禁目标 |
| --- | :---: | :---: | :---: |
| 硬编码色值（`E001`，不含 `tokens.css` 与 `style-allow`） | 36 | **0** | `0` |
| 裸 `font-size`（`E002`） | 15 种字号散落 | **0** | `0` |
| 裸 `border-radius`（`E003`） | 8 种圆角散落 | **0** | `0` |
| 非标准 `@media` 断点（`W001`） | 6 处各异 | **0**（统一 `767.98px` / `1023.98px`） | `0` |
| 模板静态内联 `style="..."`（`M001`） | 207 | **48** | `≤ 60` |
| `ProblemListView.vue` 主文件行数 | 1605 行 | **517 行**（拆分为 5 个模块） | `≤ 600 行` |
| `ProblemDetailView.vue` 主文件行数 | 1282 行 | **522 行**（拆分为 5 个模块 + 模板常量） | `≤ 600 行` |
| 图标按钮缺失 `aria-label` | 13 | **0** | `0` |
| 路由视图多根节点（Fragment） | 未核查 | **0 / 31** | `0` |

---

## 3. 升级与迁移说明

- **数据库迁移**：无新增迁移（沿用 `0001` – `0010`）。
- **API 契约**：无接口路径或字段变更；仅将 `backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步为 `3.8.0`，以满足 CI 与 `deploy-prod.yml` 版本一致性门禁。
- **Breaking Changes**：无。旧用户本地缓存的 `hgoj_theme`（`light` / `dark`）自动平滑兼容新三态主题，首次访问用户默认跟随操作系统配色（`system`）。

---

## 4. 验证记录

- `cd frontend && pnpm style:check`：通过（`0 errors, 0 warning(s), 48/60 static inline styles`）
- `cd frontend && pnpm i18n:check`：通过（`1233` 个静态键全部覆盖于 `1495` 个语言包键中，`zh-CN` / `en-US` 编译无误）
- `cd frontend && pnpm typecheck`（`vue-tsc --noEmit`）：通过（0 errors）
- `cd frontend && pnpm build`（`vite build`）：通过
- `cd backend && cargo check --workspace`：通过
- OpenAPI 导出与前端 `schema.d.ts` 同步：通过（版本 `3.8.0`）
- `HGOJ_PORT=18080 ./scripts/demo-up.sh` + `bash scripts/full-compose-test.sh`：通过（Suites A–F 全量通过：Nginx 入口/SPA/OpenAPI、CSRF/Origin、15 步全链路冒烟、C/C++/Java/Python/Go 实判、PE/TLE/MLE/OLE/RE 与沙箱/Landlock 防护、HUSTOJ SPJ 与 testlib、Nginx SSE 流式推送）
- 浏览器实机走查（桌面 `1280×800` 亮/暗主题 + 移动 `375×812`）：核心公开页与管理端全部渲染正常、移动端零页面级横向溢出；并即时修复 5 项走查细节（登录/注册页重复悬浮语言按钮、暗色 `el-tag--plain` 语义标签对比度、移动抽屉堆叠按钮左侧缩进、管理后台侧栏 `sticky` 固定视口高度、系统设置页开关与说明换行间距）。
