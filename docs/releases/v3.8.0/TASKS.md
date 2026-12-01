# HGOJ v3.8.0 分阶段实施清单（TASKS）

> **版本**：`v3.8.0` ｜ **状态**：规划中（待审阅）
> **建议分支**：`feat/v3.8.0-ui-design-system`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 创建 `docs/releases/v3.8.0/PRD.md`、`DESIGN.md`、`TASKS.md`（含 2026-12-01 静态审计基线数据与 10 项审查完善）
- [x] 在 `docs/releases/README.md` 与 `CHANGELOG.md`（`[Unreleased]`）登记 `v3.8.0` 规划条目
- [ ] 审阅确认：令牌数值（尤其暗色边框、字号映射 22→24/26→28）、主题三态默认 `system`、移动端范围（公开端完整适配 / 后台平板可用）、大文件拆分范围、静态内联样式阈值 60

## 阶段 1：设计令牌与样式文件结构
- [ ] 新增 `frontend/src/styles/tokens.css`：迁入现有全部颜色令牌并补齐 DESIGN §2 的颜色/字号/字重/行高/间距/圆角/阴影/动效/层级/布局令牌（亮/暗）
- [ ] 新增 `styles/base.css`（reset、焦点环含 EP 输入框防双重焦点框重置、reduced-motion、路由过渡、滚动条）与 `styles/utilities.css`（DESIGN §5.1）
- [ ] 改造 `styles/theme.css` 为聚合入口并将 `.surface-card` / `.page-container` / `.markdown-body` 改用令牌
- [ ] 新增 `constants/breakpoints.ts` 与 `composables/useBreakpoint.ts`
- [ ] 新增 `styles/README.md` 设计系统使用约定（令牌速查、断点、豁免规则、EP 色阶计算脚本）
- [ ] 验证：`cd frontend && pnpm typecheck && pnpm build`（页面视觉应无明显变化）

## 阶段 2：Element Plus 桥接与主题机制
- [ ] 新增 `styles/element.css`（DESIGN §3：补齐 `primary / success / warning / danger / info` 五组色阶及 `.el-dialog` / `.el-drawer` 窄屏最大宽度兜底），确认 `main.ts` 样式导入顺序
- [ ] `index.html` 注入防闪烁内联脚本与 `color-scheme` / `theme-color` meta
- [ ] `stores/theme.ts` 改造为 `light / dark / system` 三态（`saved === null` 时保持 `system` 不写死 `light`/`dark`，兼容旧值，`system` 监听系统变化；每次生效同步更新 `colorScheme` 与 `meta[name="theme-color"]`），`initTheme` 提前至 `main.ts`
- [ ] `PublicLayout` / `AdminLayout` 主题按钮改为三态下拉；新增 `nav.theme.*` 键（`zh-CN` / `en-US`）
- [ ] `CodeEditor.vue` 暗色模式叠加 `EditorView.theme` 对齐 `--bg-surface` / `--bg-subtle` / `--border-default`
- [ ] `TrendChart` / `RatingChart` 补齐字号/圆角/动效令牌并增加移动端 `@click` 切换 tooltip
- [ ] 开发期临时 `/__ui` 走查页（EP 组件全家桶 + 令牌色板，亮/暗对照；仅 `import.meta.env.DEV` 注册）
- [ ] 验证：暗色刷新无白闪；EP 按钮（含 `plain`）/分页/开关/标签/警告条/表格/弹窗主色与背景一致；`TurnstileWidget` 跟随三态主题；`pnpm i18n:check`

## 阶段 3：基础 UI 组件
- [ ] 新增 `components/ui/{PageHeader,SectionCard,EmptyState,SkeletonBlock,StatTile}.vue`（DESIGN §5）
- [ ] 新增 `ui` i18n 命名空间（`zh-CN/ui.ts`、`en-US/ui.ts`）并在 `MessageSchema` / `i18n/index.ts` 注册
- [ ] 新增 `composables/useResponsiveColumns.ts`
- [ ] 验证：`pnpm typecheck && pnpm i18n:check`，`/__ui` 中组件亮/暗展示正常

## 阶段 4：大文件拆分（纯结构重构，样式迁移前置）
- [ ] `ProblemListView.vue` 按 DESIGN §9.1 拆分（主文件 ≤ 600 行，`StudyListCard` 与 `ProblemListsView` 复用）
- [ ] `ProblemDetailView.vue` 按 DESIGN §9.2 拆分（主文件 ≤ 600 行），同步 `router/index.ts`
- [ ] 验证：题库筛选/分页/路由查询同步、题目提交 + SSE 结果抽屉、评论区、分栏拖拽手动冒烟通过；`pnpm typecheck && pnpm build`

## 阶段 5：全站令牌迁移与视觉统一
- [ ] 编写一次性迁移辅助脚本（字号/圆角映射替换），执行后人工复核
- [ ] **5a 公开端**：`HomeView`、`views/problems/*`、`views/problem-detail/*`、`ProblemListsView`、`ProblemListDetailView`、`ContestsView`、`ContestDetailView`、`RanklistView`、`StatusView`、`SubmissionDetailView`、`UserProfileView`、`Login/Register/ChangePasswordView`、`layouts/PublicLayout`
- [ ] **5b 组件**：`components/**`（含 `comments/CommentSection`、`contest/*`、`selectors/*`、各 Badge、`TestcaseGrid`、`CodeEditor`）
- [ ] **5c 后台**：`layouts/AdminLayout` 与 `views/admin/*` 全部 14 个页面
- [ ] `cover_theme` 六色统一为 `.accent-*`（`ProblemListsView`、`StudyListCard`、`ProblemListDetailView`），收藏星标改用 `--favorite`（消除 `:color="'#f59e0b'"`），`#fff` 改用 `--text-on-brand`
- [ ] 各页顶部统一 `PageHeader`，后台列表统一「PageHeader + 筛选工具栏 + `.scroll-x` 表格」结构
- [ ] 模板静态内联 `style="..."` 收敛至 ≤ 60（数据驱动动态 `:style` 除外）
- [ ] 验证：静态指标达标（硬编码颜色 0 / 字号与圆角 100% 令牌化）、`pnpm build`

## 阶段 6：响应式、加载/空状态与微交互
- [ ] `PublicLayout` 移动端汉堡按钮 + 抽屉菜单（DESIGN §6.1）
- [ ] `AdminLayout` 桌面可折叠侧栏（持久化）+ `< lg` 抽屉（DESIGN §6.2）
- [ ] 题库、状态、比赛列表、排行榜、后台列表接入 `.scroll-x` 与 `useResponsiveColumns`；`RanklistView` 首列 `fixed="left"`，`ContestScoreboardTable` 原生 `<table>` 通过 `position: sticky` 冻结排名+用户列并处理汇总行与高亮行实底防透字
- [ ] 题目详情页移动端编辑器高度、工具栏换行与底部粘性提交区
- [ ] 存量 6 处 `@media` 统一为标准断点
- [ ] 题库、题单、比赛列表、状态页、排行榜、个人主页、评论区首屏接入 `SkeletonBlock`；全部列表页维护 `loadError` / `hasActiveFilters` 并接入 `EmptyState`（真实区分空数据 / 无结果 / 加载失败可重试）
- [ ] `ResultBadge` 脉冲改用动效令牌；可点击卡片 `hover-lift`；`PublicLayout` 与 `AdminLayout` `<router-view>` 接入淡入过渡并核查全部路由视图单根节点；全局 `:focus-visible` 走查无双框
- [ ] 所有图标按钮补充 i18n `aria-label`
- [ ] 验证：360 / 768 / 1280 / 1920 四档视口（含弹窗打开状态）无页面级横向溢出；系统「减少动效」下无动画

## 阶段 7：样式门禁与 CI
- [ ] 新增 `frontend/scripts/check-style-tokens.mjs`（规则 E001 含模板颜色属性 / E002 / E003 含多值圆角 / W001 / M001 仅计静态 `style="..."` 与 `style-allow` 豁免）
- [ ] `package.json` 新增 `"style:check"` 脚本；`.github/workflows/ci.yml` 在 `i18n:check` 后接入
- [ ] 为数据驱动颜色（标签色、`AdminTaxonomyView` 默认值）与运行期字号配置添加 `style-allow` 注释
- [ ] `AGENTS.md` 红线第 7 条补充「令牌优先 + `pnpm style:check`」，第 6 节常用命令补充 `pnpm style:check`
- [ ] 验证：`pnpm style:check` 零 error

## 阶段 8：视觉走查、全量验证与发布归档
- [ ] 核心 12 页 × 亮/暗 × 桌面/移动 截图走查，微调暗色边框等令牌并记录
- [ ] `cd frontend && pnpm style:check && pnpm i18n:check && pnpm typecheck && pnpm build`
- [ ] `cd backend && cargo check --workspace`（确认无影响）
- [ ] `./scripts/demo-up.sh` 后 `bash scripts/full-compose-test.sh` 通过
- [ ] 版本号同步至 `3.8.0`：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`，并运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json`（满足 CI 与 `deploy-prod.yml` 一致性校验）
- [ ] 归档 `CHANGELOG.md` `[3.8.0]`，编写 `RELEASE_NOTES.md`（含审计指标前后对比与走查记录），更新 `docs/releases/README.md` 与 `AGENTS.md` 版本基线
