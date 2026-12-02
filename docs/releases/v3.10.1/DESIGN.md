# HGOJ v3.10.1 技术设计（DESIGN）— 认证会话闭环与全站白屏兜底

> **版本**：`v3.10.1`（已发布，2026-12-02）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.10.0 DESIGN`](../v3.10.0/DESIGN.md) · [`v3.9.2 DESIGN`](../v3.9.2/DESIGN.md)

---

## 1. 缺陷定位与实测证据

本版本不新增 Schema 与接口，全部改动集中在**前端失败路径**与**部署层缓存语义**。三处根因均以命令行实测确认，避免仅凭代码推断：

| 编号 | 现象 | 根因 | 实测证据 |
| --- | --- | --- | --- |
| D1 | 重置密码后登录页首次提交报 `csrf_invalid` | `password-reset` 注销全部会话，前端仍持旧 CSRF；`login()` 发现 token 非空即不再重建 | 删除 `sessions` 中该用户会话后，用旧 cookie + 旧 CSRF 调 `POST /api/v1/auth/login` → `403 {"code":"csrf_invalid","message":"缺少有效会话，请刷新页面"}`；随后 `GET /api/v1/auth/me` 才下发新会话 |
| D2 | 需登录页面刷新白屏 | 守卫 `await fetchMe()` 无超时/无捕获，`openapi-fetch` 网络异常直接抛出 → 首次导航失败 | `openapi-fetch` 内部为 `response = await fetch(...)`，网络拒绝会向上抛；`fetchMe()` 无 `try/catch` |
| D3 | 发布后刷新白屏 | 旧 HTML 引用已删除 chunk，SPA 回退还把 `index.html` 当 JS 返回 | `curl /assets/ForgotPasswordView-OLDHASH123.js` → `200 text/html`（内容为 index.html）；`curl -I /` 无 `Cache-Control` |
| D4 | 点击按钮像「没反应」 | 懒加载 + 无进度反馈；`logout()` 异常中断本地清理 | 入口包 `1.36 MB`（`449 KB` gzip），路由切换无任何可见状态 |

---

## 2. 会话生命周期与 CSRF 自愈（FR-01 / FR-02）

```text
[重置密码闭环]
POST /api/v1/auth/password-reset
  └─ 校验会话 + CSRF + OTP + 密码强度
  └─ update_password + delete_all_user_sessions(user_id)      # 已有逻辑，保持不变
  └─ 200 { ok: true }
前端：
  await auth.fetchMe()          # GET /auth/me -> ensure_session 新建匿名会话 + 下发新 cookie/CSRF
  await router.replace('/login')# replace 避免返回到已失效表单；显式 catch 导航失败

[会话自愈]
任意写接口 400/403 且 error.code ∈ {csrf_invalid, unauthorized}
  └─ api/client.ts onResponse 克隆响应体解析 code（不消费原响应）
  └─ onSessionStale -> auth.fetchMe()（并发去重）-> 刷新 csrfToken
  └─ 用户重试即成成功；login() 额外自动重试一次
```

**设计要点**：

1. `fetchMe()` 使用 `AbortSignal.timeout(8_000)`（不支持时降级为 `AbortController` + `setTimeout`），并保证 `initialized = true` 一定被置位，避免守卫被永久阻塞。
2. `fetchMe()` 内部 `inflightFetchMe` 单飞：守卫、`onSessionStale`、页面 `onMounted` 三方并发时只发一次 `/auth/me`。
3. 新增 `bootstrapFailed` 状态用于页面提示「服务暂时不可用」，但不改变既有守卫重定向策略（受保护路由仍回落到 `/login?redirect=...`，登录后可回到原页面）。

---

## 3. 错误分层与兜底策略（FR-03 / FR-04）

| 错误来源 | 触发位置 | 处理策略 |
| --- | --- | --- |
| 网络异常 / 超时 | `fetchMe()` | 内部吞掉，`bootstrapFailed = true`，导航继续 |
| 会话 / CSRF 失效 | API 中间件 | 静默重建会话（单飞），不打断当前交互 |
| 懒加载 chunk 失败 | `router.onError` | 整页重载一次（60 秒防抖）→ 仍失败渲染整页错误页 |
| 资源预加载失败 | `vite:preloadError` | 同上（`preventDefault` 后重载） |
| 其他导航失败 | `router.onError` | 直接渲染整页错误页 |
| 组件渲染异常 | `app.config.errorHandler` | 记录日志（不接管页面，避免误伤局部错误） |

**App.vue 渲染状态机**：

```text
fatalError = true            -> 整页错误页（标题/说明/重新加载）
else booted = false          -> 启动占位（spinner + ui.boot.loading）
else                         -> <router-view />
叠加层：navigationPending = true -> 顶部 2px 进度条（--brand-primary，最短 160ms）
```

**重载防抖**：`sessionStorage['hgoj:auto-reload-at']` 记录最近一次自动重载时间戳，60 秒窗口内不再自动重载，避免资源确实损坏时无限刷新；此时错误页的「重新加载」按钮仍可手动触发。

---

## 4. 部署层缓存与 404 语义（FR-05）

```nginx
# 入口 HTML 每次回源校验，避免发布后复用旧 HTML 引用已删除 chunk
location = /index.html {
    root /usr/share/nginx/html;
    expires -1;            # Cache-Control: no-cache（不使用 add_header，避免屏蔽 server 级安全头）
}

# 带内容哈希的资源长缓存；缺失时返回真实 404，绝不回退 index.html
location /assets/ {
    root /usr/share/nginx/html;
    try_files $uri =404;
    expires 1y;
}

location / {
    root /usr/share/nginx/html;
    try_files $uri $uri/ /index.html;
}
```

选择 `expires` 而非 `add_header` 的原因：nginx 的 `add_header` 在同一层级出现时会**屏蔽**继承自 `server` 的 `add_header`，导致 `X-Content-Type-Options` / `Referrer-Policy` 在新 location 中丢失；`expires` 不参与该继承规则。

Cloudflare Workers Static Assets 保持 `notFoundHandling: 'single-page-application'`（history 深链接必需），旧 chunk 由客户端 `router.onError` 兜底恢复；不引入 `_headers` 文件，避免依赖未在本仓库验证过的静态资源配置能力。

---

## 5. 代码变更清单

| 文件 | 变更 |
| --- | --- |
| `frontend/src/utils/appFatal.ts`（新增） | 整页错误状态、chunk 错误识别、`sessionStorage` 防抖重载 |
| `frontend/src/utils/navigationProgress.ts`（新增） | 导航进度状态（最短可见 160ms） |
| `frontend/src/api/client.ts` | 新增 `onSessionStale` 钩子、`createTimeoutSignal()`、`isCsrfError()` |
| `frontend/src/stores/auth.ts` | `fetchMe()` 超时 + 异常降级 + 单飞；`login()` CSRF 自愈重试；`logout()` 异常清理；新增 `bootstrapFailed` |
| `frontend/src/router/index.ts` | 守卫容错、进度条起止、`router.onError` 兜底 |
| `frontend/src/App.vue` | 启动占位、整页错误页、顶部进度条 |
| `frontend/src/main.ts` | 注入 `onSessionStale`、`vite:preloadError` 兜底、`errorHandler` 日志 |
| `frontend/src/views/ForgotPasswordView.vue` | 重置成功后重建会话再 `replace('/login')` |
| `frontend/src/i18n/locales/{zh-CN,en-US}/ui.ts` | 新增 `boot.loading` 与 `crash.*` 四组文案 |
| `deploy/nginx/nginx.conf` | `index.html` no-cache、`/assets/` 长缓存 + 缺失 404 |

---

## 6. 兼容性、回滚与已知限制

- **数据兼容**：无迁移、无字段变更；回滚只需回退镜像/Worker 版本。
- **契约兼容**：无新增/修改接口，`docs/openapi.json` 仅 `info.version` 变化。
- **行为变化（预期）**：`/auth/me` 失败后不再阻塞导航而是按未登录处理；缺资源请求由 `200 text/html` 变为 `404`（这正是修复目标）。
- **已知限制**：入口包仍包含 Element Plus 全量组件（`449 KB` gzip），本版本仅通过进度条与启动占位改善**感知**性能；按需引入与 `manualChunks` 拆分留待后续性能迭代。
