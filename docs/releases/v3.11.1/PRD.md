# HGOJ v3.11.1 需求文档（PRD）— 拉镜像超时与部署会话稳定性修复

> **版本**：`v3.11.1`（PATCH：仅部署链路与版本号，无代码逻辑、无迁移、无契约变更）
> **状态**：已发布（2026-12-02）
> **配套文档**：[`DESIGN.md`](DESIGN.md) ｜ [`TASKS.md`](TASKS.md) ｜ [`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.11.0 PRD`](../v3.11.0/PRD.md)

---

## 1. 背景

`v3.11.0` 已把 `PULL_TIMEOUT` 提到 900s，但生产与演示部署仍然失败：

1. **生产**：`hgoj-judge:v3.11.0` 从 `ghcr.hgoj.ac` 拉取在 **900s 整**超时（11:52:36 → 12:07:36），回退 `ghcr.nju.edu.cn` 后仍失败，最终 exit 1。按 519 MB 压缩体积计算，端到端有效吞吐仅 ≈0.58 MB/s。
2. **演示**：同一镜像拉取过程中，Cloudflare Tunnel 的 SSH 会话在约 12 分钟时被对端断开（`Connection to *** closed by remote host` / `Broken pipe`，exit 255），任务失败。
3. **旁证**：生产服务器直连国际网络实测仅 **175 KB/s**（25s 只下 4.3 MB），远低于经香港中继的 ≈1.1 MB/s，因此「绕过中继直连 GHCR」不可行。

## 2. 目标

| 指标 | 目标 |
| --- | --- |
| 拉取窗口 | `PULL_TIMEOUT` 900s → **1800s**，覆盖 519 MB @ 0.29 MB/s 的最坏情况 |
| 会话稳定性 | 部署 SSH 增加 `ServerAliveInterval=30` + `ServerAliveCountMax=20`，避免长拉取期间隧道空闲断开 |
| 兼容性 | 无迁移、无 API 变更；`v3.11.0` 可直接升级 |

## 3. 功能需求

- **FR-01**：`deploy/deploy-{prod,demo}-remote.sh` 的 `PULL_TIMEOUT` 默认值改为 `1800`。
- **FR-02**：`deploy-prod.yml` 的 `SSH_OPTS` 与 `deploy-demo.yml` 的 `ssh` 调用增加 keepalive 参数。
- **FR-03**：版本号 3.11.1，重新生成 OpenAPI 产物；更新 CHANGELOG / 版本总览 / AGENTS 基线。

## 4. 验收

1. `Deploy Production` 的 `docker pull hgoj-judge:v3.11.1` 在 1800s 内完成，`/api/openapi.json` 返回 `3.11.1`。
2. `Deploy Demo` 的 SSH 会话不再中途断开，demo API 返回 `3.11.1`。
3. 前端与后端功能与 `v3.11.0` 完全一致（仅版本号变化）。
