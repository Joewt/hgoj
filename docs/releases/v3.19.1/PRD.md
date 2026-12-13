# HGOJ v3.19.1 PRD：站点设置分区化与分组保存

> **版本**：`v3.19.1`（PATCH） ｜ **日期**：2026-12-13 ｜ **状态**：已实现
> **关联文档**：[技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md) ｜ [发布说明](RELEASE_NOTES.md)

---

## 1. 背景与目标

`v3.19.0` 上线后，后台「站点设置」页把 7 个站点级设置与通行密钥运行环境信息堆在一张 600px 宽的卡片里，底部一个「保存配置」按钮一次性 PATCH 全量字段；`AdminStoragePanel` 作为页面下方另一张独立卡片，自带保存按钮。由此产生四个问题：

1. **信息密度高、层级混乱**：站点基础信息、注册安全、排行榜、头像、通行密钥与 20+ 存储字段混在同一滚动流中，运维定位成本高。
2. **保存粒度粗**：任何一个字段改动都会提交全量字段，误改一处需整页回滚；存储设置与站点设置又各自维护一套保存状态。
3. **改动易丢失**：切走页面或路由会静默丢失未保存修改（全站仅个人资料设置做了离开确认）。
4. **无法深链定位**：刷新或分享后总是回到页面顶部，无法直达「存储与资源」等页签。

本版仅重构**前端呈现与交互**，目标：

- 站点设置拆为 **6 个页签**（基础信息 / 注册与安全 / 排行榜 / 头像 / 通行密钥 / 存储与资源）。
- 每个页签**独立保存**，只提交该组字段，失败不影响其他页签。
- 页签内保留未保存改动，标题显示圆点；离开路由时弹确认。
- 支持 `?tab=` 深链，刷新、分享与浏览器前进/后退均能回到同一页签。
- 补齐 Turnstile site key、`passkey_active`、`mail_configured` 等只读运行状态展示。
- 存储面板以嵌入形态进入「存储与资源」页签，去掉重复的标题与卡片外框。

本版**不改后端功能、路由与数据库**，仅同步 `openapi.rs` 的版本字符串。

## 2. 范围

### 本版包含
- `AdminSettingsView.vue` 改造为 6 页签容器，父组件独占表单状态、基线快照、只读状态与保存逻辑。
- 新增 5 个页签子组件：`SiteBasicTab`、`SiteSecurityTab`、`SiteRanklistTab`、`SiteAvatarTab`、`SitePasskeyTab`。
- 每组独立 PATCH payload；成功后只回写该组字段与基线，避免覆盖其他页签未保存编辑。
- 页签标题脏标记圆点 + `onBeforeRouteLeave` 离开确认。
- `?tab=` 深链读取、切换回写与历史导航监听。
- `AdminStoragePanel` 新增 `embedded` 形态。
- 只读状态补显：Turnstile site key、`passkey_active`、`mail_configured`。
- zh-CN / en-US 双语新增键与设计令牌样式。
- 新增 `frontend/tests/admin-settings.test.ts`。

### 明确不做
- 不新增任何站点设置项，不做主题/维护模式扩展。
- 不引入 `beforeunload` 拦截浏览器刷新/关闭，仅路由内导航确认。
- 每页签只保留一个「保存」按钮，不做撤销/重置。
- 存储页签的「测试连接 / 轮换密钥 / 迁移任务」位置与确认弹窗维持现状。
- 不改后端路由、DB、迁移与 `schema.d.ts`（无契约变更）。
- 不重构存储面板内部的字段布局与轮询逻辑。

## 3. 功能需求

### FR-1 六个页签与字段分组
| # | 页签 | 字段 | 保存 payload |
| :-: | --- | --- | --- |
| 1 | `basic` 基础信息 | 站点名 | `{ name }` |
| 2 | `security` 注册与安全 | 开放注册、人机验证方式、邮箱验证限制 | `{ registration_enabled, captcha_provider, email_verification_required }` |
| 3 | `ranklist` 排行榜 | 排名排除管理员与教师 | `{ ranklist_exclude_staff }` |
| 4 | `avatar` 头像 | 头像来源 | `{ avatar_provider }` |
| 5 | `passkey` 通行密钥 | 通行密钥开关 + 运行环境只读信息 | `{ passkey_enabled }`（未配置环境变量时不提交） |
| 6 | `storage` 存储与资源 | `AdminStoragePanel` 全部内容 | 沿用其自身 `PUT /api/v1/admin/storage` |

- `captcha_provider` 与 `captcha_enabled` 同时出现且冲突时后端返回 400，前端只发 `captcha_provider`。
- 站点名为空时前端拦截并提示，不发起 PATCH（后端对空名静默忽略）。

### FR-2 局部保存
- 每页签独立 `saving` 状态，成功后用响应体回填该组字段与基线。
- 基础信息保存成功后调用 `auth.fetchMe()`，刷新 `auth.site.name` 驱动的品牌名与文档标题。
- 失败统一 `extractApiError` + `ElMessage.error`。
- 只读运行状态（Turnstile / 邮件 / 通行密钥）随任一保存响应刷新。

### FR-3 未保存保护
- 页签标题在存在未保存改动时显示圆点，并提供 `aria-label` 文案，不只依赖颜色。
- 任一站点设置组存在脏改动时，`onBeforeRouteLeave` 弹确认；确认放行，取消阻断。
- 切页签不丢失改动、不打断连续编辑。

### FR-4 页签深链
- 初始化读取 `?tab=`，非法值回退 `basic`。
- 切换页签 `router.replace` 写回 query，`basic` 时删除 `tab` 保持 URL 干净。
- 监听 `route.query.tab`，浏览器前进/后退与手改地址栏即时生效。

### FR-5 存储面板嵌入
- `AdminStoragePanel` 支持 `embedded`：隐藏标题/副标题/卡片外框，仅保留主密钥状态标签、表单、操作栏、用量与迁移任务。
- 页签懒渲染：首次打开「存储与资源」才发起 `GET /api/v1/admin/storage`。

### FR-6 只读状态补显
- 注册与安全页签：Turnstile 已配置时展示 site key（`mono` 样式），未配置保留 warning alert；邮箱验证旁展示 `mail_configured` 状态。
- 通行密钥页签：保留 RP ID / Origins 描述表，新增「运行中/未生效」标签。

## 4. 非功能需求

| 维度 | 要求 |
| --- | --- |
| 兼容性 | 桌面宽屏与 360px 窄屏可用；页签可横向滚动 |
| 可访问性 | 脏标记圆点带 `aria-label`；按钮与开关保留原生语义 |
| 国际化 | 所有新增文案 zh-CN / en-US 同步；复用现有 `fields.*` 键，不重命名 |
| 样式 | 只用 `tokens.css` 设计令牌，不写死色值/字号/圆角；移除旧静态内联样式 |
| 性能 | 页签懒渲染，避免一次性挂载存储面板与其请求 |
| 审计 | 拆分后每次保存各产生一条 `settings_update` 审计，不新增去重逻辑 |

## 5. 权限与验收

- 仅 Admin 可访问 `/admin/settings`（沿用现有路由守卫与后端 RBAC）。
- 验收标准：
  1. 6 个页签按序渲染，默认基础信息。
  2. 各组保存 payload 精确匹配，不含其他组字段。
  3. 空站点名被拦截且无请求。
  4. 脏改动显示圆点，保存成功后消失。
  5. `?tab=storage` 直达存储页签；切换后 query 同步，`basic` 不带 `tab`。
  6. 有脏改动离开路由触发确认，确认/取消行为正确。
  7. 嵌入存储面板不渲染标题/副标题。
