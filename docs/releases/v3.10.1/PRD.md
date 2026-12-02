# HGOJ v3.10.1 需求文档（PRD）— 认证会话闭环与全站白屏兜底

> **版本**：`v3.10.1`（PATCH 缺陷修复，向下兼容，无数据库迁移、无 API 契约变更）
> **状态**：已发布（2026-12-02）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.10.0 PRD`](../v3.10.0/PRD.md) · [`v3.9.2 PRD`](../v3.9.2/PRD.md)

---

## 1. 背景与痛点

`v3.10.0` 发布后在演示站与本地环境走查发现三类与「登录态」强相关的体验缺陷，均可在浏览器与 `curl` 下稳定复现，且互相叠加：

1. **重置密码后无法直接登录**：`POST /api/v1/auth/password-reset` 会调用 `delete_all_user_sessions` 注销该账号的全部会话，但前端内存仍持有旧 CSRF 令牌，跳转登录页后首次提交返回 `403 csrf_invalid`「缺少有效会话，请刷新页面」。用户主观感受是「重置完密码没有跳到登录页 / 点了没反应」——跳转其实发生了，卡住的是登录本身。
2. **需登录页面刷新白屏**：所有 `/profile/*`、`/admin/*` 共用同一路由守卫，而守卫中的 `await auth.fetchMe()` 既无超时也无 `try/catch`。`openapi-fetch` 在网络层失败时直接 `throw`，异常会让首次导航整体失败、`router-view` 为空，页面变为**无任何提示的纯白**。
3. **发布后刷新白屏**：懒加载路由的 chunk 带内容哈希，发布后旧 HTML 引用的 chunk 已被删除；而 SPA 回退（nginx `try_files ... /index.html`、Cloudflare `notFoundHandling: single-page-application`）会把这些请求以 `200 text/html` 返回，浏览器因 MIME 类型不符拒绝执行模块脚本，路由懒加载失败且无兜底 → 白屏。
4. **导航与操作缺少反馈**：页面组件全懒加载 + 入口包体积较大，弱网下点击导航后旧页面要停留数秒且无任何进度提示；`logout()` 一旦网络异常就整段中断，本地登录态也不清理，表现为「点击按钮毫无反应」。

---

## 2. 版本目标与成功指标

**v3.10.1** 不引入新功能，目标是**把「登录态」相关的失败路径全部收敛为可恢复、可解释的状态**：任何网络异常、会话失效、资源 404 都不应以白屏或静默无响应收场。

| 指标 | 目标 |
| --- | --- |
| 重置密码闭环 | 重置成功后自动重建匿名会话与 CSRF 令牌再跳转登录页；登录页首次提交不再出现 `csrf_invalid` |
| 会话自愈 | 任意接口返回 `csrf_invalid` / `unauthorized` 时静默重建会话，用户无需手动刷新页面 |
| 守卫容错 | `/auth/me` 引导请求 8 秒超时且异常不外抛，网络异常不再中断首次导航 |
| 白屏兜底 | 懒加载 chunk 失败先整页重载一次（60 秒防抖），仍失败渲染整页错误页并提供「重新加载」；`vite:preloadError` 同样兜底 |
| 首屏反馈 | 首次导航期间展示启动占位；路由切换展示顶部进度条，点击导航 1 帧内即可见反馈 |
| 部署层语义 | `index.html` 每次回源校验（`no-cache`）；`/assets/*` 长缓存且缺失返回真实 `404`，不再以 HTML 冒充 JS |
| 兼容性 | 无数据库迁移、无接口/字段变更、无权限模型变更；`v3.10.0` 数据与部署方式完全兼容 |
| 工程门禁 | `pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 全量通过 |

---

## 3. 功能需求清单（FR）

### 3.1 重置密码后的会话与跳转闭环（FR-01）

1. **重置成功后的状态重建（`ForgotPasswordView.vue`）**：重置接口成功返回后，先 `await auth.fetchMe()` 重建匿名会话并刷新 CSRF 令牌，再使用 `router.replace('/login')` 跳转（`replace` 避免用户点「返回」回到已失效的表单）。
2. **导航异常可控**：跳转 Promise 显式 `catch`，避免未捕获的导航失败吞掉成功提示或让页面停在原地。
3. **登录自愈（`stores/auth.ts`）**：`login()` 命中 `csrf_invalid` 时自动重建会话并重试一次，覆盖「多端退出」「他处重置密码」等会话被杀场景。

### 3.2 认证引导与路由守卫容错（FR-02）

1. **超时控制**：`fetchMe()` 使用 8 秒 `AbortSignal` 上限，避免弱网/后端不可达时无限挂起。
2. **异常吞掉并降级**：网络异常、超时、响应为空时保持未登录态并置 `bootstrapFailed`，绝不向路由守卫抛出异常。
3. **并发去重**：同一时刻只有一个 `/auth/me` 请求在飞，避免守卫、会话自愈与页面 `onMounted` 并发重复请求。

### 3.3 全局白屏兜底与 chunk 加载恢复（FR-03）

1. **导航失败兜底**：`router.onError` 统一接管导航失败；识别为 chunk / 动态 import 失败时先整页重载拉取最新资源（同一次会话 60 秒内只自动重载一次，防死循环）。
2. **整页错误页**：仍失败时渲染整页兜底页（标题 + 说明 + 「重新加载」按钮），不再停留在空白页面。
3. **预加载失败兜底**：监听 `vite:preloadError`，同样走「重载一次 → 错误页」策略。
4. **启动占位**：首次导航完成前展示加载占位（含中英文文案），替代浏览器纯白画面。

### 3.4 导航反馈与操作异常兜底（FR-04）

1. **顶部导航进度条**：`beforeEach` 启动、`afterEach` / `onError` 结束，最短可见 160ms 避免闪烁，颜色取 `--brand-primary` 令牌。
2. **退出登录健壮性**：`logout()` 即使接口异常也清理本地 `user` / `csrfToken` 并重建匿名会话，避免「点了没反应」。

### 3.5 部署层缓存与 404 语义（FR-05）

1. **自托管 nginx（`deploy/nginx/nginx.conf`）**：`location = /index.html` 使用 `expires -1`（`Cache-Control: no-cache`）；`location /assets/` 使用 `expires 1y` 且 `try_files $uri =404`。
2. **安全头不退化**：新增 location 不破坏 server 级 `X-Content-Type-Options` / `Referrer-Policy`（采用 `expires` 而非 `add_header`，规避 nginx 的 `add_header` 继承屏蔽）。
3. **Cloudflare 部署（Workers Static Assets）**：保持 `notFoundHandling: single-page-application` 以支持 history 深链接；旧 chunk 由 FR-03 的客户端兜底恢复。

---

## 4. 非功能需求与验收标准（DoD）

- **安全红线不变**：CSRF、RBAC、OpenAPI 单一事实源、i18n 门禁全部保持；不新增对外接口与字段。
- **可访问性与主题**：新增界面元素全部使用设计令牌，亮/暗主题一致；进度条 `aria-hidden`，错误页提供可聚焦按钮。
- **国际化**：新增文案（`ui.boot.loading`、`ui.crash.title`、`ui.crash.desc`、`ui.crash.reload`）同步写入 `zh-CN` / `en-US`。
- [x] 重置密码成功后自动跳转登录页，且可立即用新密码登录成功。
- [x] 未登录状态直接刷新 `/profile/overview` 正确跳转 `/login?redirect=...`，不出现白屏。
- [x] 故意删除某路由 chunk 后访问该路由：先自动重载一次，仍失败展示整页错误页并可手动重新加载。
- [x] 缺失静态资源返回 `404`，`index.html` 响应带 `Cache-Control: no-cache`，带哈希资源带长缓存头。
- [x] `pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 全量通过。
