# HGOJ v3.11.0 发布说明（Release Notes）

> **版本**：`v3.11.0` ｜ **发布日期**：2026-12-02 ｜ **类型**：MINOR（前端工具链主版本升级 + 部署链路修复）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

1. **修复部署超时（v3.10.2 未能上线的直接原因）**：`PULL_TIMEOUT` 由 180 s 提升到 900 s。judge 镜像压缩体积 519 MB、香港自建反代实测出口带宽 ≈1.1 MB/s，180 s 只够传 ~200 MB；900 s 覆盖最坏情况，生产与演示均可一键部署。
2. **前端工具链整体升级一个主版本**：`vite 8.4.0`（rolldown 内核）、`vue-tsc 3.3.14`、`vue-router 5.6.0`、`pinia 4.1.0`、`markdown-it 15.0.3`、`openapi-fetch 0.17.0`、`cf 1.0.0-rc.7`、`@vitejs/plugin-vue 6.1.1`、`@cloudflare/vite-plugin 2.0.0-rc.8`。
3. **TypeScript 升到 6.0.3（不是 7）**：`vue-tsc@3` 依赖 `typescript/lib/tsc` 子路径，TypeScript 7 已移除该导出，升级到 7 会直接运行时报错；6.0.3 是当前可用的最高稳定版本。
4. **Dependabot 最后 2 条 dev 告警清除**：`vue-tsc 3` 链路不再引入 `minimatch 9.0.9`，lockfile 仅剩不受影响的 `5.1.9`；配合 v3.10.2 的 `zip 9.9.0` 与 `katex 0.19.1`，7 条告警全部具备清除条件。
5. **产物体积略降**：入口 chunk 1,335.91 kB（gzip 433.70 kB），v3.10.2 为 1,359.40 kB（gzip 449.05 kB）。

---

## 2. 升级与迁移说明

- **数据库迁移**：无。
- **API 契约**：无变更，`docs/openapi.json` 仅 `info.version` 变为 `3.11.0`。
- **后端**：仅版本号变化，可滚动更新。
- **前端**：必须重新构建（Vite 8 / rolldown 产物）；Cloudflare 与自托管镜像均需更新。
- **部署脚本**：`PULL_TIMEOUT=900` 随 tag 生效；若服务器侧存在 `PULL_TIMEOUT` 环境变量覆盖，需要同步调整。
- **Node 版本要求**：Vite 8 要求 `node ^20.19 || >=22.12`；CI 与 `Dockerfile.frontend` 使用 node 22（实测 22.23.2），满足要求。

---

## 3. Breaking Changes

**无接口/字段/权限变更**。需注意两点：

1. 前端构建内核换成 rolldown（Vite 8）。若后续需要自定义拆包，配置项应使用 `build.rolldownOptions`（`build.rollupOptions` 仍兼容）。
2. TypeScript 停在 6.0.3，暂不支持 TS 7（`vue-tsc` 未适配），升级 TS 7 需等 `vue-tsc` 更新。

---

## 4. 验证记录

```text
# 前端
pnpm typecheck                     -> 通过（vue-tsc 3.3.14 + typescript 6.0.3）
pnpm build                         -> 通过，Vite 8/rolldown，1.30s
pnpm style:check                   -> 0 error / 0 warning
pnpm i18n:check                    -> 1461 键全部命中
pnpm audit --prod                  -> No known vulnerabilities found

# 契约
./scripts/export-openapi.sh        -> info.version=3.11.0

# 镜像/部署数据
judge 镜像压缩体积                  -> 519 MB
中继出口带宽                        -> ≈1.1 MB/s（20 MB 实测）
519 MB / 1.1 MB/s                  -> ≈470s < 900s（新超时）
```

**Compose 全量 E2E（全新数据卷，Vite 8 前端产物 + v3.11.0 后端）**

```text
Suite A: Nginx 前门 / SPA 资源 / OpenAPI / 跨源 POST 403      -> PASS
Suite B: 15 步 API 冒烟（CSRF、ZIP 上传、四种 verdict、RBAC、自测、FPS、考试模式、SIM 查重） -> PASS
Suite C: C / C++ / Java / Python / Go 实机判题                -> 全部 accepted
Suite D: PE/TLE/MLE/OLE/RE + 沙箱攻防                          -> PASS
Suite E: HUSTOJ spj.cc 与 testfiles tpj.cc                     -> PASS
Suite F: SSE 流式事件                                          -> PASS
Suite G: Passkey 守卫                                          -> PASS
✅ ALL FULL-SCALE DOCKER COMPOSE TESTS PASSED (Suites A - G)

Rust: accepted (2 ms, 2852 KB) / compile_error / runtime_error  -> PASS
后端: fmt + clippy -D warnings + test(30+1+29+10) + cargo audit  -> PASS
```

---

## 5. 风险与后续

| 项 | 状态 | 说明 |
| --- | --- | --- |
| 中继带宽 9 Mbps | 未解决 | 本版仅放宽超时；根治需加 pull-through 缓存或升带宽 |
| judge 镜像 519 MB | 未解决 | `rustc` 的 apt 层占 1.25 GB 未压缩，可后续瘦身 |
| TypeScript 7 | 阻塞 | 等 `vue-tsc` 支持 |
| `chrono` unmaintained | 接受 | 无补丁，继续在 `cargo audit` 中以 warning 呈现 |
