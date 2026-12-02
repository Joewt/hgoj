# HGOJ v3.11.0 需求文档（PRD）— 前端工具链升级与部署超时修复

> **版本**：`v3.11.0`（MINOR：依赖主版本升级 + 部署链路修复，无数据库迁移、无 API 契约变更）
> **状态**：已发布（2026-12-02）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.10.2 PRD`](../v3.10.2/PRD.md) · [`v3.10.1 PRD`](../v3.10.1/PRD.md)

---

## 1. 背景与痛点

1. **部署链路被镜像体积击穿**：`v3.10.2` 的代码、tag、Release 均已发布，但生产与演示部署连续 4 次失败在同一处——`timeout 180 docker pull hgoj-judge`。根因链为：judge 镜像新增 `rustc` 后压缩体积达 **519 MB**（单层 apt 层 1.25 GB 未压缩）＋ 香港自建反代 `ghcr.hgoj.ac` 实测出口带宽约 **1.1 MB/s** ＋ 部署脚本 `PULL_TIMEOUT=180`，三者相乘导致永远拉不完；且 docker 只在整层下载完成时缓存，重试只能从零开始。
2. **前端工具链整体落后一个主版本**：`vite 7.3.8`（现 8.4.x，已切换到 rolldown 构建）、`vue-tsc 2.2.12`（现 3.3.x）、`vue-router 4.6.5`（现 5.6.0）、`pinia 3.0.4`（现 4.1.0）、`markdown-it 14.3.3`（现 15.0.3）、`openapi-fetch 0.13.8`（现 0.17.0）、`cf 1.0.0-rc.6`（现 rc.7）。
3. **残留 Dev 依赖告警**：`vue-tsc 2` 依赖链里的 `minimatch 9.0.9` 命中 GHSA-g3hv-75wg-m249 / GHSA-c859-jr93-m5j4，虽仅 dev 链路，但持续在 Dependabot 里占 2 条 open。

---

## 2. 版本目标与成功指标

| 指标 | 目标 |
| --- | --- |
| 部署可靠性 | `PULL_TIMEOUT` 180s → 900s，519 MB 的 judge 镜像在 ~1.1 MB/s 链路上有足够时间拉完；生产与演示均可一键部署 |
| 工具链新鲜度 | 前端构建/类型检查链路全部升到当前稳定主版本（TypeScript 受 `vue-tsc` 限制取 6.0.3） |
| 构建可用性 | `pnpm typecheck` / `pnpm build`（Vite 8 + rolldown）/ `style:check` / `i18n:check` 全绿，产物无回归 |
| 告警清零 | `minimatch 9.0.9` 随 `vue-tsc 3` 移除；结合 `v3.10.2` 的 `zip 9` / `katex 0.19`，Dependabot 运行时与 dev 告警归零 |
| 兼容性 | 无数据库迁移、无接口/字段/权限变更；`v3.10.2` 可直接升级 |

---

## 3. 功能需求清单（FR）

### 3.1 部署链路修复（FR-01）

1. `deploy/deploy-prod-remote.sh` 与 `deploy/deploy-demo-remote.sh` 的 `PULL_TIMEOUT` 默认值由 `180` 提升到 `900`。
2. 保持原有回退链（`ghcr.hgoj.ac` → `ghcr.nju.edu.cn`）与流式反代配置不变；只放宽超时，不改变安全策略。

### 3.2 前端工具链升级（FR-02）

| 依赖 | 旧 → 新 | 说明 |
| --- | --- | --- |
| `vite` | 7.3.8 → 8.4.0 | 构建内核切换为 rolldown；`@vitejs/plugin-vue` 同步 6.1.1 |
| `vue-tsc` | 2.2.12 → 3.3.14 | 类型检查器主版本升级 |
| `typescript` | 5.9.3 → 6.0.3 | **TS 7 不可用**：`vue-tsc` 需要 `typescript/lib/tsc`，TS 7 已移除该 subpath export |
| `vue-router` | 4.6.5 → 5.6.0 | 路由 API 向后兼容，零改动通过类型检查 |
| `pinia` | 3.0.4 → 4.1.0 | 状态管理主版本升级 |
| `markdown-it` | 14.3.3 → 15.0.3 | Markdown 渲染，题目/评论渲染回归通过 |
| `openapi-fetch` | 0.13.8 → 0.17.0 | 类型化 API 客户端；`schema.d.ts` 重新生成 |
| `cf` / `@cloudflare/vite-plugin` | rc.6 → rc.7 / rc.8 | Cloudflare 构建链路 |
| `@types/markdown-it` | 14.1.2 → 14.2.0 | 类型对齐 |

### 3.3 遗留告警清理（FR-03）

1. `vue-tsc 3` 依赖的 `@vue/language-core` 不再引入 `minimatch 9.0.9`，lockfile 仅剩 `minimatch 5.1.9`（不在任何受影响区间）。
2. 结合 `v3.10.2` 已完成的 `zip 9.9.0`、`katex 0.19.1`，Dependabot 的 7 条 open 告警全部具备清除条件（待平台重新扫描确认）。

### 3.4 版本与文档（FR-04）

1. 版本号 3.10.2 → **3.11.0**（`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`），重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。
2. 新增本目录四件套，更新 `CHANGELOG.md`、`docs/releases/README.md` 与 `AGENTS.md`（技术栈改为 Vite 8 + TypeScript 6，基线改为 v3.11.0）。

---

## 4. 非功能需求（NFR）

| 类别 | 要求 |
| --- | --- |
| 兼容性 | 无 API 契约变更（`docs/openapi.json` 仅 `info.version` 变化）；无数据库迁移 |
| 产物质量 | Vite 8 产物正常：入口 chunk 1.34 MB（gzip 434 kB），与 3.10.2 的 1.36 MB 持平略降 |
| 可维护性 | `pnpm-workspace.yaml` 记录 pnpm 11 的 `minimumReleaseAgeExclude`，供应链策略保持一致 |
| 部署 | 生产/演示服务器无需人工预拉镜像；900s 覆盖 ~520 MB @ 1.1 MB/s 的最坏情况 |

---

## 5. 验收标准

1. `pnpm typecheck`、`pnpm build`、`pnpm style:check`、`pnpm i18n:check`、`pnpm audit --prod` 全绿。
2. `cargo check/clippy/test` 全绿（后端仅版本号变化）。
3. `./scripts/export-openapi.sh` 可重复执行且产物稳定，`info.version = 3.11.0`。
4. Compose 栈用新前端镜像可正常启动，E2E（Suites A–G）通过。
5. tag 推送后 `Deploy Production` 与 `Deploy Demo` 均成功（`PULL_TIMEOUT=900` 生效），线上 `/api/openapi.json` 返回 `3.11.0`。
