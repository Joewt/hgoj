# HGOJ v3.19.1 实施清单

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 发布说明：[RELEASE_NOTES](RELEASE_NOTES.md) ｜ 版本：[v3.19.0](../v3.19.0/PRD.md)
> 范围：仅前端呈现与交互 + 文档与版本号；后端功能、路由、数据库迁移不变（仅 `openapi.rs` 版本字符串）。

## Steps

- [x] 1. 骨架拆分：`AdminSettingsView.vue` 改为 6 页签容器，父组件独占分组状态与基线快照
- [x] 2. 局部保存内核：按组构造 PATCH payload，成功后只回写该组基线
- [x] 3. 未保存保护：页签标题圆点 + `onBeforeRouteLeave` 确认
- [x] 4. `?tab=` 深链：初始化读取、切换时 replace 写回、监听 query 支持前进/后退
- [x] 5. 存储页签：`AdminStoragePanel` 增加 embedded 形态（隐藏标题/副标题/卡片外框）后嵌入
- [x] 6. 只读状态补显：Turnstile site key、passkey_active、mail_configured
- [x] 7. i18n 双语键（zh-CN/en-US）与设计令牌样式
- [x] 8. 新增 `frontend/tests/admin-settings.test.ts` 覆盖 payload、脏标记、空名校验、深链、离开确认
- [x] 9. 建 `docs/releases/v3.19.1/` 四件套，更新 CHANGELOG、README 版本表、AGENTS.md 基线，同步三处版本号并重导 OpenAPI
- [x] 10. 门禁：`pnpm style:check` / `pnpm i18n:check` / `pnpm test` / `pnpm typecheck` / `pnpm build`，后端 `cargo fmt --check` + `cargo clippy`

---

## 1. 骨架拆分
- [x] `AdminSettingsView.vue`：`el-tabs` 容器 + 6 个 `el-tab-pane`
- [x] 父组件持有 `form` / `baseline` / `saving` / 只读运行状态
- [x] 新增 `views/admin/settings/SiteBasicTab.vue`
- [x] 新增 `views/admin/settings/SiteSecurityTab.vue`
- [x] 新增 `views/admin/settings/SiteRanklistTab.vue`
- [x] 新增 `views/admin/settings/SiteAvatarTab.vue`
- [x] 新增 `views/admin/settings/SitePasskeyTab.vue`
- [x] 子组件只绑字段并 `emit('save')`，不直接调用 API

## 2. 局部保存
- [x] `saveGroup(group)` 按组构造精确 payload
- [x] `saving[group]` 独立 loading
- [x] `applyGroup(data, group)` 只回写该组 `form` 与 `baseline`
- [x] 基础信息保存成功后 `auth.fetchMe()`
- [x] 空站点名前端拦截并提示
- [x] 通行密钥未配置环境变量时不提交 `passkey_enabled`
- [x] 失败统一 `extractApiError` + `ElMessage.error`

## 3. 未保存保护
- [x] `isDirty(group)` 逐字段比较基线
- [x] 页签标题圆点 + `aria-label`
- [x] `onBeforeRouteLeave` 确认；取消阻断、确认放行
- [x] 不引入 `beforeunload`

## 4. `?tab=` 深链
- [x] `normalizeTab()` 非法值回退 `basic`
- [x] `watch(route.query.tab)` 同步 `activeTab`
- [x] `watch(activeTab)` 使用 `router.replace` 写回 query
- [x] `basic` 时删除 `tab`

## 5. 存储面板嵌入
- [x] `AdminStoragePanel` 新增 `embedded` prop（默认 `false`）
- [x] 嵌入时隐藏标题/副标题/卡片外框，保留主密钥状态标签
- [x] 表单、测试连接、轮换密钥、迁移任务与轮询逻辑不变
- [x] 页签 `lazy`，首次打开才请求存储设置

## 6. 只读状态补显
- [x] 注册与安全：Turnstile 已配置展示 site key，未配置保留告警
- [x] 注册与安全：`mail_configured` 状态化展示
- [x] 通行密钥：`passkey_active` 运行状态标签

## 7. i18n 与样式
- [x] `zh-CN/adminSettings.ts` 新增 tabs/sections/status/unsavedDot/leaveConfirm/nameRequired
- [x] `en-US/adminSettings.ts` 同步同构键
- [x] 复用现有 `fields.*` / `captchaModes.*` / `avatarModes.*` / 通行密钥 / storage 键
- [x] 移除旧静态内联样式，全部使用设计令牌
- [x] 圆点、状态框、说明文字不写死色值/字号/圆角

## 8. 测试
- [x] 新建 `frontend/tests/admin-settings.test.ts`（15 个用例）
- [x] payload 精确匹配（basic/security/ranklist/avatar/passkey）
- [x] 空名拦截、无请求
- [x] 脏标记出现与保存后消失
- [x] `?tab=` 初始化、写回、历史同步
- [x] 离开确认取消/确认与无脏改动不弹窗
- [x] 存储页签脏状态：`dirty-change` 上报、圆点、离开确认、凭证非空即脏
- [x] `embedded` 渲染标题差异

## 9. 文档与版本
- [x] `docs/releases/v3.19.1/PRD.md`
- [x] `docs/releases/v3.19.1/DESIGN.md`
- [x] `docs/releases/v3.19.1/TASKS.md`
- [x] `docs/releases/v3.19.1/RELEASE_NOTES.md`
- [x] `CHANGELOG.md` 归档 `[3.19.1]`
- [x] `docs/releases/README.md` 版本总览表
- [x] `AGENTS.md` 当前基线版本与文档地图
- [x] `backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs` 版本 `3.19.1`
- [x] `./scripts/export-openapi.sh` 重导 `docs/openapi.json`（预期仅 `info.version` 变化）

## 10. 门禁
- [x] `pnpm style:check`
- [x] `pnpm i18n:check`
- [x] `pnpm test`
- [x] `pnpm typecheck`
- [x] `pnpm build`
- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo check --workspace`
