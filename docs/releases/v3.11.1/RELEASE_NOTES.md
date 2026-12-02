# HGOJ v3.11.1 发布说明（Release Notes）

> **版本**：`v3.11.1` ｜ **发布日期**：2026-12-02 ｜ **类型**：PATCH（部署链路修复）  
> **关联文档**：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md) ｜ [TASKS](TASKS.md)

---

## 1. 修复内容

1. **镜像拉取超时再放宽**：`PULL_TIMEOUT` 900s → **1800s**。`v3.11.0` 部署时 judge 镜像（519 MB）在 900s 整仍未拉完（端到端 ≈0.58 MB/s），本版留出约 2 倍余量。
2. **部署 SSH 会话保活**：生产/演示部署的 `ssh` 增加 `ServerAliveInterval=30` / `ServerAliveCountMax=20`。此前演示部署在拉取约 12 分钟后被 Cloudflare Tunnel 对端断开（exit 255）。
3. **版本号 3.11.1**：无代码逻辑变更，前端/后端功能与 `v3.11.0` 完全一致。

## 2. 升级与迁移

- 无数据库迁移；无 API 契约变更（`docs/openapi.json` 仅 `info.version`）。
- 生产/演示均无需人工预拉镜像；部署脚本按 tag 自动使用新超时。

## 3. 验证记录

```text
上游数据：judge 镜像 519 MB；900s 超时（0.58 MB/s 端到端）
生产机直连国际 175 KB/s -> 直连方案不可行，继续走 ghcr.hgoj.ac 中继
本版：1800s + SSH keepalive
```

> 部署结果：见下方补充（生产 / 演示）。
