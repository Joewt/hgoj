# HGOJ v3.11.1 技术设计（DESIGN）— 拉镜像超时与会话稳定性

> **版本**：`v3.11.1` ｜ PATCH ｜ 关联：[PRD](PRD.md) ｜ [TASKS](TASKS.md) ｜ [RELEASE_NOTES](RELEASE_NOTES.md)

---

## 1. 实测数据

| 观测 | 数值 |
| --- | --- |
| judge 镜像压缩体积 | 519 MB |
| api 镜像拉取（v3.11.0） | 11:48:32 → 11:52:36，约 244s |
| judge 镜像拉取（v3.11.0，900s 超时） | 11:52:36 → 12:07:36，**整 900s 仍未完成** |
| 端到端有效吞吐 | 519 MB / 900s ≈ **0.58 MB/s**（低于香港中继单机实测 1.1 MB/s，受限下游上海→香港回程） |
| 生产机直连国际 | 175 KB/s（更差，排除直连方案） |
| 演示部署失败点 | SSH 会话在 ~12 分钟时被对端断开（exit 255） |

## 2. 改动

```diff
# deploy/deploy-{prod,demo}-remote.sh
- PULL_TIMEOUT="${PULL_TIMEOUT:-900}"
+ PULL_TIMEOUT="${PULL_TIMEOUT:-1800}"
```

```diff
# .github/workflows/deploy-prod.yml (SSH_OPTS) / deploy-demo.yml (ssh)
  -o ConnectTimeout=25
+ -o ServerAliveInterval=30
+ -o ServerAliveCountMax=20
```

## 3. 余量与风险

- 1800s 对 519 MB 意味着最低 0.29 MB/s 仍可成功；按当前 ~0.58 MB/s 预计 15 分钟左右完成，人工观察点设在 20 分钟。
- 更长的 SSH 连接需要 keepalive（已加）；GitHub Actions 单 job 上限 360 分钟，不受影响。
- 未解决：中继带宽与“大单层”结构问题。根治方案（pull-through 缓存 / 镜像瘦身 / 升带宽）仍在 `v3.11.0` 设计文档 §1.3 的后续清单里。
- 回滚：把两处超时改回 900、去除 keepalive 即可，无状态。
