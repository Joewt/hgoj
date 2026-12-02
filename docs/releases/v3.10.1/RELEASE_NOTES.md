# HGOJ v3.10.1 发布说明（Release Notes）

> **版本**：`v3.10.1` ｜ **发布日期**：2026-12-02 ｜ **类型**：PATCH 缺陷修复（认证会话闭环与全站白屏兜底，向下兼容）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

`v3.10.1` 修复 `v3.10.0` 发布后暴露的三类登录态缺陷，核心是**把失败路径全部收敛为可恢复、可解释的状态**，不再以白屏或静默无响应收场：

1. **重置密码后可直接登录**：重置成功先重建匿名会话与 CSRF 令牌再跳转登录页（`router.replace`）；`login()` 命中 `csrf_invalid` 自动重建会话并重试一次；API 客户端新增会话自愈钩子，任意接口返回 `csrf_invalid` / `unauthorized` 时静默刷新，用户无需手动刷新页面。
2. **需登录页面刷新不再白屏**：路由守卫的 `/auth/me` 引导请求增加 8 秒超时与异常降级（`bootstrapFailed`），网络异常不再中断首次导航；并发请求单飞，避免重复拉取。
3. **发布后旧 chunk 失效不再白屏**：`router.onError` 识别 chunk 加载失败先整页重载拉取最新资源（60 秒防抖），仍失败渲染整页错误页并提供「重新加载」；`vite:preloadError` 同样兜底。
4. **首屏与导航有反馈**：首次导航期间展示启动占位，路由切换展示顶部 2px 进度条（最短 160ms），弱网下点击导航即时可见。
5. **部署层缓存语义修正**：`index.html` 改为 `Cache-Control: no-cache`；`/assets/*` 改为一年长缓存且缺失返回真实 `404`，不再用 `index.html` 冒充 JS 触发 MIME 错误。

---

## 2. 升级与迁移说明

- **数据库迁移**：无。本版本不新增/修改任何表结构与配置项。
- **API 契约**：无新增/修改接口与字段，`docs/openapi.json` 仅 `info.version` 由 `3.10.0` 变为 `3.10.1`。
- **部署要求**：
  - **Cloudflare 前端**：需重新执行 `pnpm run cf:build` + `cf deploy`（或触发 `deploy-prod` / `deploy-demo` workflow），否则线上仍是旧前端。
  - **自托管前端镜像**：需重建 `Dockerfile.frontend` 镜像以应用新的 `deploy/nginx/nginx.conf` 缓存头；仅更新前端产物不会改变 nginx 行为。
  - **后端**：仅版本号变化，可滚动更新，无停机要求。
- **Breaking Changes**：无。唯一可感知的行为变化是「缺失静态资源从 `200 text/html` 变为 `404`」，这正是修复目标。

---

## 3. 验证记录

**会话与重置密码链路（命令行实测，演示环境）**

```text
# 模拟 password-reset 的 delete_all_user_sessions 后，用旧 cookie + 旧 CSRF 登录
POST /api/v1/auth/login  ->  403 {"code":"csrf_invalid","message":"缺少有效会话，请刷新页面"}
# 随后 GET /api/v1/auth/me 下发新 set-cookie 与 new csrf_token
```

**部署层缓存语义（nginx 实测）**

```text
GET /assets/ForgotPasswordView-OLDHASH123.js  ->  404            （修复前为 200 text/html）
GET /                                        ->  Cache-Control: no-cache
GET /assets/ForgotPasswordView-<hash>.js      ->  Cache-Control: max-age=31536000
GET /forgot-password, /profile/overview      ->  200 text/html   （SPA 深链接仍正常）
```

**浏览器走查（Chrome 实机）**

- 未登录直接刷新 `/profile/overview` → 正确跳转 `/login?redirect=/profile/overview`，无白屏。
- 故意删除 `ProblemListView-*.js` 后访问 `/problems` → 自动重载一次，仍失败展示「页面加载失败 / 重新加载」整页兜底页；恢复文件后页面正常。
- 亮色/暗色主题下启动占位、进度条与错误页配色一致。

**工程门禁**

- 前端：`pnpm typecheck`、`pnpm i18n:check`（1461 静态键、双语编译无误）、`pnpm style:check`（0 error / 0 warning，静态内联样式 46/60）、`pnpm build` 全部通过。
- 后端：`cargo test --workspace` 全量通过（70 passed / 0 failed）；本版本后端仅版本号变更，无逻辑改动。
- 契约：`./scripts/export-openapi.sh` 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`，除 `info.version` 外无差异。

---

## 4. 已知限制与后续计划

- 入口包仍包含 Element Plus 全量组件（`1.36 MB` / `449 KB` gzip），本版本只改善**感知**性能；按需引入（`unplugin-vue-components`）与 `manualChunks` 拆分建议作为独立性能迭代推进。
- Cloudflare Workers Static Assets 的 `notFoundHandling` 仍为 `single-page-application`（history 深链接必需），旧 chunk 依赖客户端兜底恢复，服务端不额外区分资源 404。
