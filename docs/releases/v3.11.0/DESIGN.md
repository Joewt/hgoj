# HGOJ v3.11.0 技术设计（DESIGN）— 部署超时修复与前端工具链升级

> **版本**：`v3.11.0` ｜ **类型**：MINOR（依赖主版本升级 + 部署链路修复）
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [实施清单（TASKS）](TASKS.md) ｜ [发布说明（RELEASE_NOTES）](RELEASE_NOTES.md)

---

## 1. 部署超时的根因与修复

### 1.1 现场数据（v3.10.2 发布复盘）

| 观测项 | 数值 | 来源 |
| --- | --- | --- |
| judge 镜像未压缩体积 | 1.36 GB（`apt` 层 1.25 GB） | `docker image inspect` / `docker history` |
| judge 镜像压缩体积 | **519 MB** | `docker save | gzip -1 | wc -c` |
| api 镜像拉取耗时 | 119 s（385 MB 未压缩，约 150 MB 压缩） | Actions 日志时间戳 |
| 香港中继出口带宽 | **≈1.1 MB/s（9 Mbps）** | 中继机 `curl` 20 MB 实测 |
| 部署脚本超时 | `PULL_TIMEOUT=180` | [`deploy-prod-remote.sh`](../../../deploy/deploy-prod-remote.sh) |
| 反代缓存 | 无（Caddy `flush_interval -1` 纯流式） | `/etc/caddy/Caddyfile` |

推算：519 MB ÷ 1.1 MB/s ≈ **470 s**，远超 180 s；docker 仅在**整层**下载完成后才缓存，因此每次重试都从零开始，4 次重试全部卡在同一层。
Caddy 日志中的 `aborting with incomplete response` / `broken pipe` 均发生在 `timeout` 到点时（持续时间 0.3 s 左右，对应被杀的连接），**不是上游故障**。

### 1.2 修复

```diff
- PULL_TIMEOUT="${PULL_TIMEOUT:-180}"
+ PULL_TIMEOUT="${PULL_TIMEOUT:-900}"
```

- 同时修改 `deploy-prod-remote.sh` 与 `deploy-demo-remote.sh`。
- 900 s 覆盖 519 MB @ 0.6 MB/s 的最坏情况，仍低于 GitHub Actions job 默认超时。
- 注意：部署 job 按 tag 检出脚本（`ref: refs/tags/${{ version_tag }}`），因此**必须发新 tag** 才能让新超时生效——这是本版本存在的前提。
- 回滚：改回 180 即可；无状态、无迁移。

### 1.3 后续建议（不在本版实施）

1. 给 `ghcr.hgoj.ac` 增加 pull-through 缓存（如 `registry:2` 前置），冷镜像只需拉一次。
2. judge 镜像瘦身：`rustc` 引入的 apt 层占 1.25 GB，可改为最小化安装或换基础镜像。
3. 中继机带宽升级（当前 9 Mbps 是硬瓶颈）。

---

## 2. 前端工具链升级

### 2.1 升级矩阵与结论

| 依赖 | 旧 → 新 | 迁移成本 | 结论 |
| --- | --- | --- | --- |
| `vite` | 7.3.8 → 8.4.0 | 构建内核改为 rolldown，`build.rollupOptions` 仍兼容 | 零代码改动 |
| `@vitejs/plugin-vue` | 6.0.11 → 6.1.1 | — | 零改动 |
| `vue-tsc` | 2.2.12 → 3.3.14 | 3.x 重新实现 `typescript/lib/tsc` 的加载方式 | 零改动（配合 TS 6） |
| `typescript` | 5.9.3 → 6.0.3 | 6.x 仍导出 `lib/tsc` | **TS 7 被阻塞**（见 2.2） |
| `vue-router` | 4.6.5 → 5.6.0 | 5.x 保持 `createRouter`/`useRoute` 兼容面 | 零改动 |
| `pinia` | 3.0.4 → 4.1.0 | 4.x 保持 `defineStore` API | 零改动 |
| `markdown-it` | 14.3.3 → 15.0.3 | 仅 `MarkdownView.vue` 使用，`html: false` + DOMPurify 不变 | 零改动 |
| `openapi-fetch` | 0.13.8 → 0.17.0 | 类型化客户端，`schema.d.ts` 重新生成 | 零改动 |
| `cf` / `@cloudflare/vite-plugin` | rc.6 → rc.7 / rc.8 | Cloudflare 构建链路 | 零改动 |

### 2.2 为什么 TypeScript 停在 6.0.3

`vue-tsc@3.3.14` 通过 `require.resolve('typescript/lib/tsc')` 加载编译器；`typescript@7.0.2` 的 `package.json` 已不再导出 `./lib/tsc`，运行时报：

```text
Error [ERR_PACKAGE_PATH_NOT_EXPORTED]: Package subpath './lib/tsc' is not defined by "exports" in typescript/package.json
```

因此本版取 **6.0.3**（当前 6.x 稳定版，仍导出 `lib/tsc`）。待 `vue-tsc` 适配 TS 7（原生编译器包结构）后再跟进，已记入下一迭代候选。

### 2.3 Vite 8 / rolldown 产物

```text
入口 chunk  1,335.91 kB (gzip 433.70 kB)   # v3.10.2 为 1,359.40 kB (gzip 449.05 kB)
MarkdownView  388.88 kB                    # v3.10.2 为 399.61 kB
CodeEditor    737.71 kB
构建耗时      1.30 s（二次构建）
```

产物体积略降，`chunk > 500 kB` 的既有告警不变（拆包优化仍留在后续候选）。

### 2.4 兼容性验证

| 验证项 | 结果 |
| --- | --- |
| `pnpm typecheck`（vue-tsc 3 + TS 6） | 通过 |
| `pnpm build`（Vite 8 rolldown） | 通过，1.30 s |
| `pnpm style:check` | 0 error / 0 warning |
| `pnpm i18n:check` | 1461 个静态键全部命中 |
| `pnpm audit --prod` | 无已知漏洞 |
| 运行期（vue-router 5 / pinia 4 / markdown-it 15 / openapi-fetch 0.17） | Compose 栈 E2E 通过 |

### 2.5 供应链策略

`pnpm-workspace.yaml` 由 pnpm 11 自动补写 `minimumReleaseAgeExclude`（针对预发布/新发布的 Cloudflare 包），与既有 `allowBuilds` / `onlyBuiltDependencies` 一并提交，保证 CI 与本地产物一致。

---

## 3. 依赖告警收敛

| 告警 | v3.10.2 状态 | v3.11.0 状态 |
| --- | --- | --- |
| `zip` ×3（含 critical） | 已升级 9.9.0 | 保持 |
| `katex` ×2（low） | 已升级 0.19.1 | 保持 |
| `minimatch 9.0.9` ×2（dev） | 仍存在（`vue-tsc 2` 链路） | **已移除**（`vue-tsc 3` 链路只剩 `minimatch 5.1.9`，不在受影响区间） |

---

## 4. 回滚策略

- **部署超时**：单独回退 `PULL_TIMEOUT` 不改其他逻辑。
- **前端**：回滚 `frontend/package.json` + `pnpm-lock.yaml` 到 `v3.10.2` 并重装即可；产物无持久化状态。
- **后端**：本版无代码逻辑变更，仅版本号，可直接回滚镜像 tag。
