# HGOJ v3.10.1 分阶段实施清单（TASKS）

> **版本**：`v3.10.1` ｜ **状态**：已发布（2026-12-02）
> **建议分支**：`fix/v3.10.1-auth-session-white-screen`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：缺陷定位与规划
- [x] 复现并定位「重置密码后未跳转 / 登录 403」：确认 `password-reset` 会注销全部会话，前端 CSRF 未刷新（`curl` 实测 `403 csrf_invalid`）
- [x] 复现并定位「需登录页面刷新白屏」：确认守卫 `await fetchMe()` 无超时无捕获，`openapi-fetch` 网络异常直接抛错
- [x] 复现并定位「发布后白屏」：确认 SPA 回退把缺失 chunk 以 `200 text/html` 返回，且 `index.html` 无 `Cache-Control`
- [x] 定位「点击无反应」：确认懒加载无进度反馈、`logout()` 异常中断
- [x] 编写 `docs/releases/v3.10.1/{PRD,DESIGN,TASKS}.md` 并在 `CHANGELOG.md` 登记 `[Unreleased] → Fixed` 条目

---

## 阶段 1：认证引导与路由守卫容错
- [x] **1.1 会话工具函数**：`frontend/src/api/client.ts` 新增 `createTimeoutSignal()`、`isCsrfError()`，中间件新增 `onSessionStale`（克隆响应体解析 `error.code`，不消费原响应）
- [x] **1.2 认证 store 加固**：`frontend/src/stores/auth.ts` 的 `fetchMe()` 增加 8 秒超时、异常降级（`bootstrapFailed`）、并发单飞；`login()` 命中 `csrf_invalid` 自动重建会话并重试；`logout()` 异常也清理本地态
- [x] **1.3 守卫改造**：`frontend/src/router/index.ts` 的 `beforeEach` 增加进度条起止与注释说明，认证引导失败不再中断导航
- [x] **1.4 客户端接线**：`frontend/src/main.ts` 注入 `onSessionStale`，并补充 `app.config.errorHandler` 日志兜底

---

## 阶段 2：白屏兜底与导航反馈
- [x] **2.1 兜底工具**：新增 `frontend/src/utils/appFatal.ts`（整页错误状态、`isChunkLoadError()`、`autoReloadOnce()` 60 秒防抖）、`frontend/src/utils/navigationProgress.ts`（最短可见 160ms）
- [x] **2.2 路由兜底**：`router.onError` 接管导航失败，chunk 失败先重载一次，仍失败渲染错误页
- [x] **2.3 预加载兜底**：`main.ts` 监听 `vite:preloadError` 并 `preventDefault()`
- [x] **2.4 全局界面**：`frontend/src/App.vue` 增加启动占位、整页错误页与顶部进度条（全部使用设计令牌）
- [x] **2.5 重置密码闭环**：`ForgotPasswordView.vue` 成功 → 重建会话 → `replace('/login')`，导航失败显式 `catch`

---

## 阶段 3：部署层与国际化
- [x] **3.1 nginx 缓存语义**：`deploy/nginx/nginx.conf` 新增 `location = /index.html`（`expires -1`）与 `location /assets/`（`try_files $uri =404` + `expires 1y`）
- [x] **3.2 安全头不退化**：采用 `expires` 而非 `add_header`，验证 `X-Content-Type-Options` / `Referrer-Policy` 仍存在
- [x] **3.3 国际化**：`locales/{zh-CN,en-US}/ui.ts` 新增 `boot.loading`、`crash.{title,desc,reload}`

---

## 阶段 4：验证与发版收尾
- [x] **4.1 前端门禁**：`pnpm typecheck`、`pnpm i18n:check`（1461 键）、`pnpm style:check`（0 error / 0 warning）、`pnpm build` 全量通过
- [x] **4.2 浏览器实测**：未登录刷新 `/profile/overview` 正确跳转登录页；删除路由 chunk 后显示整页错误页而非白屏；恢复 chunk 后页面正常；nginx 缺失资源返回 `404`、`index.html` 带 `no-cache`
- [x] **4.3 版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 同步至 `3.10.1`
- [x] **4.4 文档归档**：`CHANGELOG.md` 归档至 `[3.10.1] - 2026-12-02`、编写 `RELEASE_NOTES.md`、更新 `docs/releases/README.md` 版本总览与 `AGENTS.md` 当前基线
