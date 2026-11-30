# HGOJ v3.1.1 发布说明 — 全站中英文多语言（i18n）

> **发布日期**：2026-11-30 ｜ **类型**：PATCH（向下兼容体验增强）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **数据库迁移**：无 ｜ **API 契约变更**：无 ｜ **前端依赖新增**：`vue-i18n@^11`

---

## 1. 版本摘要

`v3.1.1` 为 HGOJ 建立**以语言包为中心的国际化底座**，并一次性完成公开端与管理后台的**简体中文 / English 双语覆盖**。用户可在顶部导航、管理后台与登录/注册页随时切换语言，切换即时生效、刷新后保持，首次访问自动跟随浏览器语言；后续新增第三种语言只需新增语言包目录并在注册表登记一行，无需改动任何业务页面。

---

## 2. 核心亮点

1. **全站双语**：首页、题库、题面、题单、比赛/榜单、提交状态、提交详情、个人中心、登录/注册/改密以及全部管理后台页面（含弹窗、表单校验、空状态、表格表头与提示语）均完成中英文覆盖。
2. **切换体验**：`PublicLayout`、`AdminLayout`、登录/注册页提供统一语言切换控件；切换不刷新页面、不丢失表单内容、不重置筛选；`<html lang>`、`document.title`、Element Plus 内置文案同步更新。
3. **智能初始语言**：`localStorage.hgoj_locale`（显式选择）> `navigator.languages`（`zh*` → 简体中文、`en*` → English）> 默认简体中文；未知语言回落默认值且不写入存储。
4. **错误提示本地化**：前端按后端 `ErrorBody.code` 映射本地化文案（登录失效、权限不足、验证码错误、比赛密码、限流、冲突等 17 个稳定错误码），未命中的 code 自动回退后端 `message`，不丢失信息。
5. **可扩展架构**：语言注册表 + 按业务域拆分的语言包命名空间；`en-US` 语言包由 TypeScript `MessageSchema` 强制与 `zh-CN` 键结构一致，新增语言由 `pnpm typecheck` 兜底缺失/多余键。
6. **中文零回归**：中文文案与 `v3.1.0` 逐字一致，仅做抽取与键化；布局、交互、暗色主题、权限与安全逻辑均未改动。

---

## 3. 功能与实现明细

### 3.1 语言基础设施
- `src/i18n/registry.ts`：语言注册表 `SUPPORTED_LOCALES`（`code` / `label` / `short` / Element Plus `elementLocale`）、默认与回退语言、浏览器语言前缀匹配、存储键 `hgoj_locale`。
- `src/i18n/index.ts`：`createI18n({ legacy: false })` 实例与 `setI18nLanguage`。
- `src/stores/locale.ts`：当前语言、`setLocale`、`initLocale`，负责同步 vue-i18n、Element Plus、`<html lang>` 与持久化。
- `src/i18n/title.ts` + `router/index.ts`：路由 `meta.titleKey` 驱动 `document.title`，语言切换后自动刷新。
- `src/i18n/datetime.ts`：`formatDateTime` / `formatDate` / `formatNumber` / `formatRelativeTime` 统一按当前语言格式化。
- `src/components/LocaleSwitcher.vue`：复用现有 CSS 变量的语言切换控件（暗色主题适配、`aria-label` 可访问性）。

### 3.2 语言包
- 按业务域拆分 25 个命名空间：`common`、`nav`、`auth`、`home`、`problem`、`problemDetail`、`lists`、`contests`、`contestDetail`、`status`、`submission`、`profile`、`admin` 及 12 个 `admin*` 子域、`errors`。
- `zh-CN` 为基准语言并导出 `MessageSchema`；`en-US` 以 `const messages: MessageSchema` 强约束，键缺失/多余/类型不一致将在 `pnpm typecheck` 阶段报错。

### 3.3 页面与组件
- 公开端：`PublicLayout`、`HomeView`、`ProblemListView`、`ProblemDetailView`、`ProblemListsView`、`ProblemListDetailView`、`ContestsView`、`ContestDetailView`、`StatusView`、`SubmissionDetailView`、`UserProfileView`、`LoginView`、`RegisterView`、`ChangePasswordView`。
- 管理端：`AdminLayout`、`AdminProblemsView`、`AdminProblemDataView`、`AdminTaxonomyView`、`AdminProblemListsView`、`AdminContestsView`、`AdminPlagiarismView`、`AdminUsersView`、`AdminAnnouncementsView`、`AdminRejudgeView`、`AdminJudgesView`、`AdminLanguagesView`、`AdminSettingsView`。
- 公共组件：`ResultBadge`（裁决名与缩写）、`DifficultyBadge` / `utils/difficulty.ts`（难度改为 `labelKey`）、`TrendChart`。
- 内置分类英文展示：`i18n/catalog.ts` + `composables/useCatalogLabels.ts` 对题库分区、标签大类与 38 个内置算法标签提供英文名称（管理端改名后回退原文）。
- 英文排版适配：题库表格状态列 56 → 84px、难度列 88 → 116px、排序下拉 116 → 150px，避免英文表头与难度徽章被截断；中文布局不变。

### 3.4 错误与格式化
- `extractApiError(err, fallbackKey)`：按 `errors.codes.<code>` 本地化，未命中回退后端 `message`，最后回退 i18n 键；`uploadMultipart` 同步改造。
- 所有面向用户的时间展示统一使用 `formatDateTime` / `formatDate`，移除零散 `toLocaleString`。

---

## 4. 升级与部署指南

### 4.1 前端
```bash
cd frontend
pnpm install          # 新增 vue-i18n@^11
pnpm typecheck
pnpm build
```

### 4.2 后端

本版本**无数据库迁移、无 API 契约变更**，仅同步版本号（`backend/Cargo.toml`、`openapi.rs`、`docs/openapi.json`），可直接使用现有镜像滚动更新。

### 4.3 部署

合并至 `demo` 分支后由 `.github/workflows/deploy-demo.yml` 自动构建并部署 Cloudflare Worker 前端与 Docker Compose 后端，无需人工干预。

---

## 5. 兼容性与 Breaking Changes

- **无 Breaking Change**：路由、API 路径与结构、数据库 Schema、鉴权与 CSRF 行为完全保持 `v3.1.0` 契约。
- **语言状态**：仅存于浏览器 `localStorage`，不写入用户账号，不跨设备同步。
- **用户内容不翻译**：题目题面、公告、比赛描述、题单名称、昵称等由用户/管理员录入的内容按原文展示。
- **已知边界**：后端 `ErrorBody.message` 仍为中文，前端按稳定 `code` 本地化；带动态明细的校验错误保留后端原始描述。服务端 `Accept-Language` 本地化规划于 `v3.2.0`（见 DESIGN 第 8.2 节）。

---

## 6. 验收记录

| 项目 | 结果 |
| --- | :---: |
| `pnpm typecheck`（语言包键结构 + 组件） | ✅ 通过（0 error） |
| `pnpm build`（生产构建） | ✅ 通过 |
| `cargo check --workspace` | ✅ 通过（3.1.1） |
| 中文残留扫描（页面模板/脚本） | ✅ 仅剩 `AdminTaxonomyView` 的 8 个写入数据库的标签大类字典值 |
| 本地中英文巡检（公开端 + 管理端，无头 Chrome + 真实后端） | ✅ 通过（切换即时生效、刷新保持、无 `[intlify]` 缺失键告警） |
| `https://demo.hgoj.ac` 实测（英文） | ✅ `Home / Problems / Lists / Contests / Status`、`All Problems / Problem Set / Getting Started / Contest Archive`、`Simulation / Enumeration`、`Introductory / Easy / Medium / Hard / Unrated` |
| `Deploy Demo` GitHub Actions | ✅ 成功（run `46359972018`：前端 Worker、后端镜像、SSH 部署、端到端冒烟全部通过） |
| `https://demo.hgoj.ac` 线上验证 | ✅ 通过（中英即时切换、标题/`lang` 同步、题库分区/标签/难度、榜单、提交状态；管理端已在本地全栈环境验证） |

> 说明：演示站开启图形验证码，自动化环境无法完成管理员登录，因此**管理后台双语**在本地 Compose 全栈环境（真实 PostgreSQL/Redis/API）完成逐页验收；线上公开端已完成全流程实测。

---

## 7. 回滚方案

本版本不涉及数据库与 API 契约，回滚仅需将 `demo` / `master` 指向上一个提交并重新部署前端即可，无数据修复成本。
