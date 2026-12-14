# HGOJ v3.20.0 实施清单

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 发布说明：[RELEASE_NOTES](RELEASE_NOTES.md) ｜ 上一版：[v3.19.1](../v3.19.1/PRD.md)
> 范围：主题所有权（后端枚举 + 迁移 0020 + 站点默认主题）与前端主题体系（令牌、运行时、编辑器、用户 / 后台界面）；不包含布局重排。

## Steps

- [x] 1. 落盘 v3.20.0 文档、版本号与迁移编号
- [x] 2. 后端主题契约与迁移 0020
- [x] 3. 前端令牌分层与样式门禁调整
- [x] 4. 五套主题的亮/暗令牌与 Element Plus 色阶
- [x] 5. 运行时主题 Store、首屏脚本与本地缓存
- [x] 6. 代码编辑器主题化
- [x] 7. 个人中心独立外观页与顶部明暗保留
- [x] 8. 后台站点设置「外观」页签
- [x] 9. 测试、OpenAPI 导出与全量验证
- [x] 10. 发布说明与 v3.21 布局重排交接

---

## 1. 文档、版本与迁移编号

- [x] 新建 `docs/releases/v3.20.0/PRD.md`
- [x] 新建 `docs/releases/v3.20.0/DESIGN.md`
- [x] 新建 `docs/releases/v3.20.0/TASKS.md`
- [x] `CHANGELOG.md` `[Unreleased]` 登记主题体系
- [x] `docs/releases/README.md` 版本总览表增加 v3.20.0（规划中）
- [x] `backend/Cargo.toml` workspace version → `3.20.0`
- [x] `frontend/package.json` version → `3.20.0`
- [x] `backend/crates/api/src/openapi.rs` info version → `3.20.0`
- [x] 确认新迁移编号从 `0020` 起，且不改动 `0001`–`0019`

## 2. 后端主题契约与迁移 0020

- [x] 新增 `backend/crates/domain/src/theme.rs`（`ThemeId`、`as_str`、`parse`、`Default`、serde lowercase、ToSchema）
- [x] `domain/src/lib.rs` 导出 `ThemeId`
- [x] 新增 `backend/migrations/0020_default_theme.sql`（幂等写入 `site.default_theme = "classic"`）
- [x] `db/src/models.rs`：`SiteSettings.default_theme` + `Default` 实现
- [x] `db/src/settings.rs`：读取解析失败回退 `classic`；`update_site_settings` 增加参数
- [x] `api/src/routes/extras.rs`：`UpdateSiteSettingsRequest` / `AdminSiteSettings` / `from_site_and_state` / `admin_update_settings`
- [x] `api/src/openapi.rs` 注册 `ThemeId` schema
- [x] `db/tests/db_integration.rs` 更新调用并断言默认主题读写
- [x] `api/tests/api_integration.rs` 更新调用；新增 Admin PATCH / 非 Admin / 非法值用例
- [x] 运行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib`

## 3. 前端令牌分层与样式门禁调整

- [x] `styles/tokens.css` 增加 `--font-heading`、`--code-*`、`--meta-theme-color`
- [x] `tokens.css` 暗色块选择器改为 `:is(html.dark, [data-theme-preview].dark)`
- [x] 新增 `styles/themes/` 与 `classic/geek/paper/solarized/nord.css`
- [x] `styles/theme.css` 固定导入顺序
- [x] `styles/base.css` 标题接入 `--font-heading`（classic 不变）
- [x] `scripts/check-style-tokens.mjs` 允许 `styles/themes/*.css` 作为令牌定义文件，并递归收集主题令牌
- [x] `styles/README.md` 更新文件职责、令牌速查、主题开发约定
- [x] 运行 `pnpm style:check`（0 error）

## 4. 五套主题的亮/暗令牌与 Element Plus 色阶

- [x] `classic.css`：仅声明继承基础令牌，不改现有值
- [x] `geek.css`：黑白骨架、语义色保留、全直角、无阴影、等宽字体；EP 主色阶
- [x] `paper.css`：暖白纸底、衬线标题、小圆角、暖阴影；EP 主色阶
- [x] `solarized.css`：官方底色 + 提对比正文/边框；EP 主色阶
- [x] `nord.css`：冷灰蓝 + frost 强调；EP 主色阶
- [x] 每套主题补 `[data-theme-preview]` 作用域
- [x] 新增 `scripts/gen-element-shades.mjs`
- [x] 逐主题检查导航、表格、表单、弹窗、抽屉、消息、标签、空态、骨架屏、Markdown、KaTeX、热力图、图表、榜单高亮
- [x] 运行 `pnpm style:check`

## 5. 运行时主题 Store、首屏脚本与本地缓存

- [x] 新增 `constants/themes.ts`（`THEME_IDS`、`ThemeId`、默认主题、i18n 键、预览元数据）
- [x] `stores/theme.ts`：`themeId`、`explicitTheme`、`siteTheme`、`setTheme`、`followSiteDefault`、`applySiteDefault`
- [x] `applyResolved()` 设置 `data-theme`、`dark`、`color-scheme`、`meta theme-color`
- [x] 广播消息扩展 `{ type: 'theme_changed', mode, theme }`
- [x] `utils/desktop.ts` 扩展 `DesktopSyncMessage`
- [x] 工作台窗口同步应用主题
- [x] `index.html` 内联脚本读取三个缓存键、校验 id、设置根属性与中性暗色背景
- [x] `App.vue` 监听 `auth.site.default_theme`，非显式选择时应用并缓存
- [x] `main.ts` mount 前 `initTheme()`
- [x] 验证首次访问、已有缓存、显式选择、跟随默认、管理员改默认后刷新

## 6. 代码编辑器主题化

- [x] 安装 `@codemirror/language` 与 `@lezer/highlight` 直接依赖（查最新稳定版）
- [x] 新增 `components/codeEditorTheme.ts`
- [x] `CodeEditor.vue` 的 `themeExtension` 改吃 `themeId + isDark`
- [x] 监听主题与明暗变化并 reconfigure
- [x] classic 暗色保留 `oneDark` + surfaceAlign；classic 亮色保留默认高亮
- [x] 6 种语言、提交/自测、错误行、选中、只读人工验证

## 7. 个人中心独立外观页与顶部明暗保留

- [x] 新增 `ThemePanel.vue`
- [x] 新增 `ThemePreviewCard.vue`（亮/暗双预览：导航条 + 卡片 + 按钮 + 代码）
- [x] `ThemeSwitcher.vue` 保持原有亮 / 暗 / 跟随系统三档下拉，不提供主题选择
- [x] 新增 `/profile/appearance` 路由、`profile-appearance` 菜单项与 `AppearanceSection.vue`
- [x] `SettingsSection.vue` 移除外观区块，基本资料不再承载主题设置
- [x] 移动端宽度约束、键盘可操作、`aria-label` / `aria-pressed`
- [x] i18n `appearance` 命名空间（zh-CN / en-US）与 `profile.menu.appearance`
- [x] 更新 `tests/home-and-chrome.test.ts`（三档下拉断言）与个人中心菜单 / 外观页测试

## 8. 后台站点设置「外观」页签

- [x] `AdminSettingsView.vue` 页签顺序加入 `appearance`
- [x] `SettingsForm.default_theme`、`GROUP_FIELDS.appearance`、`saveGroup('appearance')`
- [x] 新增 `views/admin/settings/SiteAppearanceTab.vue`
- [x] 保存成功后更新 `auth.site.default_theme`，未显式选择的管理员立即应用
- [x] 复用 `ThemePreviewCard`，当前默认标记
- [x] i18n `adminSettings.tabs.appearance` / `sections.appearance` / `fields.defaultTheme`
- [x] 更新 `tests/admin-settings.test.ts`：页签 6 → 7、payload、默认标记
- [x] 保留脏标记、`?tab=appearance` 深链、离开确认

## 9. 测试、OpenAPI 导出与全量验证

- [x] 新增 `tests/theme.test.ts`
- [x] 更新 `tests/stores.test.ts`（主题行为）
- [x] 更新 `tests/constants-and-i18n.test.ts`（主题常量 / 元数据）
- [x] `./scripts/export-openapi.sh`
- [x] `cd backend && cargo fmt --all -- --check`
- [x] `cd backend && cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cd backend && cargo test --workspace --lib`
- [x] 后端集成测试（可用 PG18 + Redis7 环境时）
- [x] `cd frontend && pnpm style:check`
- [x] `cd frontend && pnpm i18n:check`
- [x] `cd frontend && pnpm test`
- [x] `cd frontend && pnpm typecheck`
- [x] `cd frontend && pnpm build`
- [ ] 人工矩阵：5 主题 × 亮/暗 × 首页、题库、题目详情、比赛、排名、个人中心、后台（本次已完成令牌矩阵与首页抽查，全页面验收待运行实例）
- [x] 人工对比度与焦点环检查

## 10. 发布说明与 v3.21 布局重排交接

- [x] `docs/releases/v3.20.0/RELEASE_NOTES.md`
- [x] `CHANGELOG.md` 归档 `[3.20.0]`
- [x] `docs/releases/README.md` 状态与发布日期
- [x] `AGENTS.md` 当前基线、文档地图、主题红线
- [x] 为 `v3.21.0` 建立 PRD/DESIGN/TASKS 占位（六处布局重排范围与跨主题回归要求）
- [x] 发布说明注明桌面端需重建
