# HGOJ v3.19.1 发布说明

> **版本**：`v3.19.1`（PATCH） ｜ **日期**：2026-12-13
> **需求**：[PRD](PRD.md) ｜ **设计**：[DESIGN](DESIGN.md) ｜ **实施清单**：[TASKS](TASKS.md)

---

## 1. 核心亮点

### 站点设置分区化
- `/admin/settings` 由单卡片长表单改为 **6 个页签**：基础信息、注册与安全、排行榜、头像、通行密钥、存储与资源，默认基础信息。
- 每页签只承载语义相关字段，窄屏页签可横向滚动；说明文案与字段提示保留。

### 分组保存
- 每个页签独立「保存」，只 PATCH 本组字段：
  - 基础信息 `{ name }`
  - 注册与安全 `{ registration_enabled, captcha_provider, email_verification_required }`
  - 排行榜 `{ ranklist_exclude_staff }`
  - 头像 `{ avatar_provider }`
  - 通行密钥 `{ passkey_enabled }`（环境变量未配置时不提交）
- 保存成功后只回写该组字段与基线，不覆盖其他页签未保存的编辑；基础信息保存后刷新全站品牌名与浏览器标题。
- 站点名为空时前端拦截并提示，不再出现「看起来保存成功但后端忽略」的错觉。

### 未保存保护与深链
- 页签有未保存改动时标题显示圆点（带 `aria-label`，不只靠颜色）；切页签保留改动。
- 「存储与资源」面板通过 `dirty-change` 上报自身脏状态，同样计入圆点与离开确认（新填写的 Access/Secret Key 非空即视为脏）。
- 离开路由时弹确认，取消留在当前页；不拦截浏览器刷新/关闭。
- 支持 `?tab=basic|security|ranklist|avatar|passkey|storage`，刷新、分享与浏览器前进/后退均可回到同一页签；基础信息不携带 `tab`，保持 URL 干净。

### 存储页签整合
- `AdminStoragePanel` 新增紧凑嵌入形态：隐藏重复标题/副标题/卡片外框，保留主密钥状态、表单、测试连接、密钥轮换、迁移任务与用量。
- 存储页签懒渲染，首次打开才请求 `GET /api/v1/admin/storage`。

### 只读运行状态
- 注册与安全：Turnstile 已配置时展示 site key（`mono`），并显示 `mail_configured` 状态。
- 通行密钥：新增 `passkey_active`「运行中 / 未生效」标签，保留 RP ID / Origins 描述表。

### 质量
- 新增 `frontend/tests/admin-settings.test.ts`（15 个用例）覆盖 6 页签渲染、分组 payload、空名校验、脏标记、深链同步、存储脏状态、离开确认与嵌入形态。
- zh-CN / en-US 文案同步；全部样式使用设计令牌。

## 2. 升级步骤

1. 本版为纯前端静态资源更新，**无数据库迁移、无新增环境变量**。
2. 按常规流程构建并替换 Web 静态资源（或镜像）即可；后端 `openapi.rs` 仅版本字符串变化。
3. 回滚仅需回退前端静态资源；后端与数据库无需回退。
4. 发布后建议以 Admin 打开 `/admin/settings?tab=storage` 验证深链与存储面板加载。

## 3. Breaking Changes

- 无破坏性 API 变更；`PATCH /api/v1/admin/settings` 契约与后端行为不变。
- 无迁移、无 `schema.d.ts` 类型变化。
- 行为变化：
  - 保存从「整页一次」变为「每组一次」，每次保存各产生一条 `settings_update` 审计（按路由+方法记录，属预期）。
  - 存储设置改为首次打开「存储与资源」页签时加载，迁移任务轮询随之延后。
  - 站点名称为空不再提交请求。

## 4. 验收记录

- 前端：`pnpm style:check`、`pnpm i18n:check`、`pnpm test`、`pnpm typecheck`、`pnpm build` 全部通过。
- 后端：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo check --workspace` 全部通过。
- OpenAPI：`./scripts/export-openapi.sh` 重导，`docs/openapi.json` 仅 `info.version` 变为 `3.19.1`。
- 手工验收建议：桌面宽屏与 360px 窄屏各检查 6 页签、分组保存、脏标记、离开确认与 `?tab=` 前进/后退。
