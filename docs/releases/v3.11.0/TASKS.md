# HGOJ v3.11.0 实施清单（TASKS）

> **版本**：`v3.11.0` ｜ **状态**：实施中（E2E 与部署验收待完成）
> **关联文档**：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md) ｜ [RELEASE_NOTES](RELEASE_NOTES.md)

---

## 阶段 0：部署故障复盘

- [x] 复现并定位 4 次部署失败原因：`timeout 180 docker pull hgoj-judge`
- [x] 登上香港中继机检查 `ghcr.hgoj.ac`：Caddy active、`/v2/` 401 1.2s、日志仅有客户端被杀导致的 `broken pipe`
- [x] 量化数据：judge 镜像压缩 519 MB、中继带宽 ≈1.1 MB/s、所需 ≈470 s > 180 s
- [x] 结论：代理无故障，是「体积 × 带宽 × 硬超时」叠加

## 阶段 1：部署链路修复

- [x] `deploy/deploy-prod-remote.sh`：`PULL_TIMEOUT` 180 → 900
- [x] `deploy/deploy-demo-remote.sh`：`PULL_TIMEOUT` 180 → 900

## 阶段 2：前端工具链升级

- [x] `vite 7.3.8 → 8.4.0`、`@vitejs/plugin-vue 6.0.11 → 6.1.1`（rolldown 构建内核）
- [x] `vue-tsc 2.2.12 → 3.3.14`、`typescript 5.9.3 → 6.0.3`（TS 7 因 `vue-tsc` 需要 `typescript/lib/tsc` 而阻塞）
- [x] `vue-router 4.6.5 → 5.6.0`、`pinia 3.0.4 → 4.1.0`
- [x] `markdown-it 14.3.3 → 15.0.3`、`openapi-fetch 0.13.8 → 0.17.0`、`cf rc.6 → rc.7`、`@cloudflare/vite-plugin rc.6 → rc.8`
- [x] `pnpm-workspace.yaml` 接受 pnpm 11 的 `minimumReleaseAgeExclude` 供应链记录
- [x] 验证：`pnpm typecheck` / `pnpm build`（Vite 8）/ `pnpm style:check` / `pnpm i18n:check` 全绿

## 阶段 3：告警收敛

- [x] 确认 `minimatch 9.0.9` 已随 `vue-tsc 3` 移除，lockfile 仅剩 `minimatch 5.1.9`（不在受影响区间）
- [x] `pnpm audit --prod` 无已知漏洞

## 阶段 4：版本与文档

- [x] 版本号 3.10.2 → 3.11.0（`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`）
- [x] 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`（`info.version = 3.11.0`）
- [x] 新增 PRD / DESIGN / TASKS / RELEASE_NOTES
- [x] 更新 `CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md`

## 阶段 5：本地验收

- [x] Compose 栈重建为 v3.11.0（全新数据卷）并跑通 `scripts/full-compose-test.sh`：`✅ ALL FULL-SCALE DOCKER COMPOSE TESTS PASSED (Suites A - G)`
- [x] Rust 判题复验：`rust` id=21 enabled，AC 2 ms / 2852 KB、CE、RE 全部符合预期
- [x] 后端：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib`（30+1+29+10 全过）、`cargo audit`（0 vulnerability）

## 阶段 6：发布与部署

- [ ] 提交并推送 `master`，创建并推送 tag `v3.11.0`
- [ ] GitHub Release
- [ ] `Deploy Production` 成功，线上 `/api/openapi.json` 返回 `3.11.0`
- [ ] `Deploy Demo` 成功（demo 分支合并推送）
