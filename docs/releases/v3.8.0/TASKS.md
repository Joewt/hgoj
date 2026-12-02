# HGOJ v3.8.0 分阶段实施清单（TASKS）

> **版本**：`v3.8.0` ｜ **状态**：已发布（2026-12-01）
> **建议分支**：`feat/v3.8.0-ui-design-system`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 创建 `docs/releases/v3.8.0/PRD.md`、`DESIGN.md`、`TASKS.md`（含 2026-12-01 静态审计基线数据与 10 项审查完善）
- [x] 在 `docs/releases/README.md` 与 `CHANGELOG.md`（`[Unreleased]`）登记 `v3.8.0` 规划条目
- [x] 审阅确认：令牌数值（尤其暗色边框、字号映射 22→24/26→28）、主题三态默认 `system`、移动端范围（公开端完整适配 / 后台平板可用）、大文件拆分范围、静态内联样式阈值 60

## 阶段 1：设计令牌与样式文件结构
- [x] 新增 `frontend/src/styles/tokens.css`：迁入现有全部颜色令牌并补齐 DESIGN §2 的颜色/字号/字重/行高/间距/圆角/阴影/动效/层级/布局令牌（亮/暗）
- [x] 新增 `styles/base.css`（reset、焦点环含 EP 输入框防双重焦点框重置、reduced-motion、路由过渡、滚动条）与 `styles/utilities.css`（DESIGN §5.1）
- [x] 改造 `styles/theme.css` 为聚合入口并将 `.surface-card` / `.page-container` / `.markdown-body` 改用令牌
- [x] 新增 `constants/breakpoints.ts` 与 `composables/useBreakpoint.ts`
- [x] 新增 `styles/README.md` 设计系统使用约定（令牌速查、断点、豁免规则、EP 色阶计算脚本）
- [x] 验证：`cd frontend && pnpm typecheck && pnpm build`

## 阶段 2：Element Plus 桥接与主题机制
- [x] 新增 `styles/element.css`（DESIGN §3：补齐 `primary / success / warning / danger / info` 五组色阶及 `.el-dialog` / `.el-drawer` 窄屏最大宽度兜底），确认 `main.ts` 样式导入顺序
- [x] `index.html` 注入防闪烁内联脚本与 `color-scheme` / `theme-color` meta
- [x] `stores/theme.ts` 改造为 `light / dark / system` 三态（`saved === null` 时保持 `system` 不写死 `light`/`dark`，兼容旧值，`system` 监听系统变化；每次生效同步更新 `colorScheme` 与 `meta[name="theme-color"]`），`initTheme` 提前至 `main.ts`
- [x] `PublicLayout` / `AdminLayout` 主题按钮改为三态下拉（`ThemeSwitcher.vue`）；新增 `nav.theme.*` 键（`zh-CN` / `en-US`）
- [x] `CodeEditor.vue` 暗色模式叠加 `EditorView.theme` 对齐 `--bg-surface` / `--bg-subtle` / `--border-default`
- [x] `TrendChart` / `RatingChart` 补齐字号/圆角/动效令牌并增加移动端 `@click` 切换 tooltip
- [x] 开发期临时 `/__ui` 走查页（`UiGalleryView.vue`：EP 组件全家桶 + 令牌色板，亮/暗对照；仅 `import.meta.env.DEV` 注册）
- [x] 验证：`pnpm i18n:check && pnpm typecheck && pnpm build` 通过

## 阶段 3：基础 UI 组件
- [x] 新增 `components/ui/{PageHeader,SectionCard,EmptyState,SkeletonBlock,StatTile}.vue`（DESIGN §5）
- [x] 新增 `ui` i18n 命名空间（`zh-CN/ui.ts`、`en-US/ui.ts`）并在 `MessageSchema` / `i18n/index.ts` 注册
- [x] 新增 `composables/useResponsiveColumns.ts`
- [x] 验证：`pnpm typecheck && pnpm i18n:check` 通过

## 阶段 4：大文件拆分（纯结构重构，样式迁移前置）
- [x] `ProblemListView.vue` 按 DESIGN §9.1 拆分（`views/problems/`，主文件 517 行 ≤ 600 行）
- [x] `ProblemDetailView.vue` 按 DESIGN §9.2 拆分（`views/problem-detail/` + `constants/codeTemplates.ts`，主文件 522 行 ≤ 600 行），同步 `router/index.ts`
- [x] 验证：`pnpm typecheck && pnpm build` 通过

## 阶段 5：全站令牌迁移与视觉统一
- [x] 编写一次性迁移辅助脚本（字号/圆角映射替换），执行后人工复核
- [x] **5a 公开端**：`HomeView`、`views/problems/*`、`views/problem-detail/*`、`ProblemListsView`、`ProblemListDetailView`、`ContestsView`、`ContestDetailView`、`RanklistView`、`StatusView`、`SubmissionDetailView`、`UserProfileView`、`Login/Register/ChangePasswordView`、`layouts/PublicLayout`
- [x] **5b 组件**：`components/**`（含 `comments/CommentSection`、`contest/*`、`selectors/*`、各 Badge、`TestcaseGrid`、`CodeEditor`）
- [x] **5c 后台**：`layouts/AdminLayout` 与 `views/admin/*` 全部 14 个页面
- [x] `cover_theme` 六色统一为 `.accent-*`（`ProblemListsView`、`StudyListCard`、`ProblemListDetailView`），收藏星标改用 `--favorite`（消除 `:color="'#f59e0b'"`），`#fff` 改用 `--text-on-brand`
- [x] 公开列表与后台表格统一接入 `PageHeader` 与 `.scroll-x` 容器
- [x] 模板静态内联 `style="..."` 收敛至 ≤ 60（实测 48/60）
- [x] 验证：静态指标达标（硬编码颜色 0 / 裸字号 0 / 裸圆角 0 / 静态内联样式 48）、`pnpm build` 通过

## 阶段 6：响应式、加载/空状态与微交互
- [x] `PublicLayout` 移动端汉堡按钮 + 抽屉菜单（DESIGN §6.1）
- [x] `AdminLayout` 桌面可折叠侧栏（持久化）+ `< lg` 抽屉（DESIGN §6.2）
- [x] 题库、状态、比赛列表、排行榜、后台列表接入 `.scroll-x` 与 `useResponsiveColumns`；`RanklistView` 首列 `fixed="left"`，`ContestScoreboardTable` 原生 `<table>` 通过 `position: sticky` 冻结排名+用户列并处理汇总行与高亮行实底防透字
- [x] 题目详情页移动端编辑器高度、工具栏换行与底部粘性提交区
- [x] 存量 6 处 `@media` 统一为标准断点（`767.98px` / `1023.98px`）
- [x] 题库、题单、比赛列表、状态页、排行榜、个人主页、评论区首屏接入 `SkeletonBlock`；全部列表页维护 `loadError` / `hasActiveFilters` 并接入 `EmptyState`（真实区分空数据 / 无结果 / 加载失败可重试）
- [x] `ResultBadge` 脉冲改用动效令牌；可点击卡片 `hover-lift`；`PublicLayout` 与 `AdminLayout` `<router-view>` 接入淡入过渡并核查全部 31 个路由视图单根节点；全局 `:focus-visible` 防双框处理完成
- [x] 所有图标按钮补充 i18n `aria-label`（静态审计 0 缺失）
- [x] 手工多视口走查：桌面 `1280×800` 与移动 `375×812` 四档交互与零横向溢出核验通过（公开端/管理端抽屉、折叠侧栏、移动粘性提交栏）

## 阶段 7：样式门禁与 CI
- [x] 新增 `frontend/scripts/check-style-tokens.mjs`（规则 E001 含模板颜色属性 / E002 / E003 含多值圆角 / W001 / M001 仅计静态 `style="..."` 与 `style-allow` 豁免）
- [x] `package.json` 新增 `"style:check"` 脚本；`.github/workflows/ci.yml` 在 `i18n:check` 后接入
- [x] 为数据驱动颜色（`AdminTaxonomyView` 默认值）与运行期配置添加 `style-allow` 注释
- [x] `AGENTS.md` 红线第 7 条补充「令牌优先 + `pnpm style:check`」，第 6 节常用命令补充 `pnpm style:check` / `pnpm i18n:check`
- [x] 验证：`pnpm style:check` 零 error、零 warning（`48/60`）

## 阶段 8：视觉走查、全量验证与发布归档
- [x] 核心 12 页 × 亮/暗 × 桌面/移动 浏览器走查（实机修复 5 项走查发现：登录/注册页重复语言按钮、暗色 `plain` 标签对比度、移动抽屉按钮左侧对齐、管理端侧栏 `sticky` 固定视口高、系统设置开关提示换行）
- [x] `cd frontend && pnpm style:check && pnpm i18n:check && pnpm typecheck && pnpm build`
- [x] `cd backend && cargo check --workspace`（确认无影响）
- [x] `./scripts/demo-up.sh` 后 `bash scripts/full-compose-test.sh` 通过（Suites A–F 全量通过 + 33 题种子导入验证）
- [x] 版本号同步至 `3.8.0`：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`，并导出刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`（满足 CI 与 `deploy-prod.yml` 一致性校验）
- [x] 归档 `CHANGELOG.md` `[3.8.0]`，编写 `RELEASE_NOTES.md`（含审计指标前后对比），更新 `docs/releases/README.md` 与 `AGENTS.md` 版本基线
