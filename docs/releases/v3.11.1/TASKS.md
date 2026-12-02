# HGOJ v3.11.1 实施清单（TASKS）

> **版本**：`v3.11.1` ｜ PATCH

- [x] `PULL_TIMEOUT` 900 → 1800（prod / demo 两个远端脚本）
- [x] `deploy-prod.yml` SSH_OPTS 与 `deploy-demo.yml` ssh 增加 `ServerAliveInterval=30` / `ServerAliveCountMax=20`
- [x] 版本号 3.11.1（Cargo / package.json / openapi.rs），重新生成 OpenAPI 产物
- [x] 更新 CHANGELOG、版本总览、AGENTS 基线
- [ ] 生产部署成功且线上返回 3.11.1
- [ ] 演示部署成功且 demo 返回 3.11.1
