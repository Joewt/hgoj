# HGOJ v3.1.1 实施任务清单（TASKS）— 中英文多语言

> **版本**：`v3.1.1` ｜ **需求**：[`PRD.md`](PRD.md) ｜ **设计**：[`DESIGN.md`](DESIGN.md)
> **分支**：`feat/v3.1.1-i18n` → 验收后合并 `demo` 与 `master`
> **实施状态**：全部阶段完成并已在 `https://demo.hgoj.ac` 验收（2026-11-30）。

---

## Stage 0：需求与技术设计（先行）

- [x] **0.1 需求文档**：`docs/releases/v3.1.1/PRD.md`（背景、FR-01~09、NFR、验收标准、范围外、风险）
- [x] **0.2 技术设计**：`docs/releases/v3.1.1/DESIGN.md`（选型、目录、注册表、类型校验、错误本地化、扩展手册）
- [x] **0.3 实施清单**：本文件 `docs/releases/v3.1.1/TASKS.md`
- [x] **0.4 规划登记**：`CHANGELOG.md` 的 `[Unreleased]` 与 `docs/releases/README.md` 版本总览表新增 `v3.1.1` 条目
- [x] **0.5 开发分支**：`git checkout -b feat/v3.1.1-i18n`（基线 `master@ea90460`）

---

## Stage 1：i18n 基础设施

- [x] **1.1 依赖**：`frontend/package.json` 增加 `vue-i18n@^11`（`pnpm add vue-i18n`）
- [x] **1.2 语言注册表**：`frontend/src/i18n/registry.ts`（`SUPPORTED_LOCALES`、`DEFAULT_LOCALE`、`FALLBACK_LOCALE`、`LOCALE_STORAGE_KEY`、`matchLocale`/`isSupportedLocale`）
- [x] **1.3 语言包骨架**：`frontend/src/i18n/locales/zh-CN/` 与 `en-US/` 共 13 个命名空间 + `index.ts`，`zh-CN` 导出 `MessageSchema`，`en-US` 用 `: MessageSchema` 强约束同构
- [x] **1.4 i18n 实例**：`frontend/src/i18n/index.ts`（`createI18n({ legacy:false, fallbackLocale, messages })` + `setI18nLanguage`）
- [x] **1.5 语言状态**：`frontend/src/stores/locale.ts`（`locale` / `elementLocale` / `setLocale` / `initLocale`，同步 `localStorage`、`<html lang>`、`document.title`）
- [x] **1.6 应用接入**：`main.ts`（`app.use(i18n)` + 启动前初始化）、`App.vue`（`<el-config-provider :locale>`）、`router/index.ts`（`meta.titleKey` + `afterEach` 更新标题）
- [x] **1.7 切换控件**：`frontend/src/components/LocaleSwitcher.vue`（地球图标下拉，暗色主题变量、`aria-label`）并接入 `PublicLayout.vue`、`AdminLayout.vue`、`LoginView.vue`、`RegisterView.vue`
- [x] **1.8 格式化与错误**：`frontend/src/i18n/datetime.ts`（`formatDateTime` / `formatDate`）、`api/client.ts::extractApiError` 按 `errors.codes.<code>` 本地化并回退后端 `message`；`errors.ts` 覆盖全部稳定错误码
- [x] **1.9 枚举标签**：`utils/difficulty.ts` 与 `components/DifficultyBadge.vue`、`components/ResultBadge.vue` 改为 i18n 键（中文输出与现网一致）
- [x] **Stage 1 验证**：`pnpm typecheck` 通过；`pnpm build` 通过

---

## Stage 2：公共布局与首页 / 认证

- [x] **2.1** `layouts/PublicLayout.vue`（导航、用户菜单、页脚、主题切换 title）
- [x] **2.2** `layouts/AdminLayout.vue`（侧边栏菜单、顶栏）
- [x] **2.3** `views/HomeView.vue`（Hero、统计、公告、趋势图）
- [x] **2.4** `views/LoginView.vue`、`views/RegisterView.vue`、`views/ChangePasswordView.vue`（表单校验、验证码、提示）
- [x] **2.5** `views/UserProfileView.vue`（个人中心与公开主页）
- [x] **2.6** `components/MarkdownView.vue`、`TestcaseGrid.vue`、`CodeEditor.vue`、`TrendChart.vue`（按需）
- [x] **Stage 2 验证**：`pnpm typecheck` 通过；中英文手动巡检首页与登录/注册

---

## Stage 3：题库、题面与题单

- [x] **3.1** `views/ProblemListView.vue`（分区 Tabs、专题卡片、标签云、多维筛选、排序、随机一题、防剧透、进度卡片、我的题单）
- [x] **3.2** `views/ProblemDetailView.vue`（题面、提交面板、运行结果、自测、加入题单、比赛挂载视图）
- [x] **3.3** `views/ProblemListsView.vue`（题单广场、我的题单、创建/编辑弹窗）
- [x] **3.4** `views/ProblemListDetailView.vue`（章节分组、进度、题目表格、编辑/删除）
- [x] **Stage 3 验证**：`pnpm typecheck` 通过；中英文巡检题库/题面/题单

---

## Stage 4：比赛、提交状态与提交详情

- [x] **4.1** `views/ContestsView.vue`（比赛列表、状态标签、报名/密码）
- [x] **4.2** `views/ContestDetailView.vue`（题目列表、榜单、封榜、导出）
- [x] **4.3** `views/StatusView.vue`（全站提交、筛选、分页）
- [x] **4.4** `views/SubmissionDetailView.vue`（逐点结果、编译器输出、源码查看）
- [x] **4.5** `composables/useSubmissionEvents.ts`（SSE 状态到文案例的映射）
- [x] **Stage 4 验证**：`pnpm typecheck` 通过；中英文巡检比赛/提交

---

## Stage 5：管理后台

- [x] **5.1** `views/admin/AdminProblemsView.vue`（CRUD、筛选、批量打标、测试数据、SPJ、导入导出）
- [x] **5.2** `views/admin/AdminTaxonomyView.vue`（分区/标签 CRUD）
- [x] **5.3** `views/admin/AdminProblemListsView.vue`（官方专题/课程题单编排）
- [x] **5.4** `views/admin/AdminContestsView.vue`
- [x] **5.5** `views/admin/AdminUsersView.vue`
- [x] **5.6** `views/admin/AdminAnnouncementsView.vue`
- [x] **5.7** `views/admin/AdminJudgesView.vue`（节点、令牌、遥测）
- [x] **5.8** `views/admin/AdminPlagiarismView.vue`
- [x] **5.9** `views/admin/AdminRejudgeView.vue`
- [x] **5.10** `views/admin/AdminSettingsView.vue`、`AdminLanguagesView.vue`（编程语言管理）
- [x] **5.11** `views/admin/AdminProblemDataView.vue`
- [x] **Stage 5 验证**：`pnpm typecheck` 通过；中英文巡检全部后台页面

---

## Stage 6：质量门禁、版本同步与文档

- [x] **6.1 中文残留扫描**：对 `frontend/src/{views,components,layouts}` 全量扫描，除 `DESIGN.md` 第 11 节例外清单外无残留
- [x] **6.2 构建验收**：`cd frontend && pnpm typecheck && pnpm build` 零报错；`cd backend && cargo check --workspace` 通过
- [x] **6.3 版本号同步**：`backend/Cargo.toml` = `3.1.1`、`frontend/package.json` = `3.1.1`、`openapi.rs` 版本号 `3.1.1`，重新导出 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] **6.4 文档归档**：`CHANGELOG.md` 新增 `[3.1.1] - 2026-11-30`，编写 `docs/releases/v3.1.1/RELEASE_NOTES.md`，更新 `docs/releases/README.md`、`AGENTS.md`、`README.md`

---

## Stage 7：合并 demo 与线上验收

- [x] **7.1 提交与推送**：`feat/v3.1.1-i18n` 推送到 `origin`，发起 PR（可选）
- [x] **7.2 合并 demo**：合并到 `demo` 分支并推送，触发 `.github/workflows/deploy-demo.yml`
- [x] **7.3 部署监控**：`gh run watch` 确认 Frontend / Backend / Verify 三个 Job 成功
- [x] **7.4 线上验证**：在 `https://demo.hgoj.ac` 实测中英文切换、题库与后台关键页面文案、健康检查 `200`
- [x] **7.5 合并 master**：验收通过后合并回 `master`（保持发布基线可追溯）

---

## 附：关键验证命令

```bash
# 依赖安装（新增 vue-i18n 后）
cd frontend && pnpm install

# 类型与构建
cd frontend && pnpm typecheck && pnpm build

# 后端契约（版本号变更后）
cd backend && cargo check --workspace
./scripts/export-openapi.sh

# 中文残留扫描（人工复核例外清单）
grep -rn '[一-龥]' frontend/src/views frontend/src/components frontend/src/layouts --include='*.vue'
```
---

## 实施备注（2026-11-30）

1. **基础设施**：`vue-i18n@11.4.24`（Composition 模式）；`i18n/registry.ts` 注册表、`stores/locale.ts` 状态、`components/LocaleSwitcher.vue` 控件、`i18n/datetime.ts` 格式化、`i18n/title.ts` 标题同步全部就位；`App.vue` 使用 `<el-config-provider :locale>` 联动 Element Plus。
2. **语言包规模**：26 个命名空间（含 `catalog`）中英双语；`en-US` 由 `MessageSchema` 在 `vue-tsc` 阶段强制与 `zh-CN` 键结构一致。
3. **额外增强（PRD FR-07 的落地）**：新增 `i18n/catalog.ts` + `composables/useCatalogLabels.ts`，对内置题库分区（按 `slug`）、内置标签大类（按中文名）与 38 个内置算法标签（按 `slug`）提供英文展示；管理员重命名/新增的数据自动回退原文，避免翻译覆盖运营数据。
4. **布局微调（仅英文）**：题库表格「状态」列 56 → 84px、「难度」列 88 → 116px，排序下拉 116 → 150px，英文表头/难度徽章不再截断；中文布局与文案不变。
5. **管理端提示**：`AdminProblemDataView` 的 `.in/.out`、`spj.c` 等内联代码通过 `<i18n-t>` 具名插槽保留 `<code>` 等宽样式（已用无头浏览器确认渲染出 6 个 `<code>` 节点）。
6. **本地验收证据**：无头 Chrome 实测「中文 → 英文」即时切换（无刷新）、刷新保持、`<html lang>`/`document.title` 同步；公开端与管理端页面标题、表头、按钮、筛选、空状态均为英文；中文页面文案与改造前一致；控制台无 `[intlify]` 缺失键告警。
7. **发布与线上验收**：`Deploy Demo` run `46359972018` 全绿（前端 Worker、后端镜像、SSH 部署、冒烟）；`https://demo.hgoj.ac` 实测中英即时切换、标题/`lang` 同步，题库分区/标签/难度、榜单与提交状态英文正常，`[intlify]` 无缺失键告警。管理端因演示站验证码限制，已在本地 Compose 全栈环境逐页验收。
8. **合并 master**：功能分支已合并回 `master` 并打 `v3.1.1` 标签。