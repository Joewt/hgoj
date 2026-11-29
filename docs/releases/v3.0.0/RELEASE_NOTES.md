# HGOJ v3.0.0 发布说明（Release Notes）

> **发布日期**：2026-11-29  
> **版本标签**：`v3.0.0`  
> **配套需求文档**：[`PRD.md`](PRD.md) ｜ **全局变更日志**：[`CHANGELOG.md`](../../../CHANGELOG.md)

---

## 1. 版本亮点

**HGOJ v3.0.0** 是湖南工学院在线判题系统的第三代全新绿色重构版本，基于 **Rust + PostgreSQL 18 + Redis 7 + Vue 3** 构建，完成了从“传统单机 Beego/MySQL/C 判题”到“现代化分布式安全判题平台”的跨越：

1. **全栈现代化重构**：`axum 0.8` + `sqlx 0.8` + `utoipa` OpenAPI 驱动契约 + Vue 3 / TypeScript / Element Plus / CodeMirror 6，支持亮/暗双主题与实时 SSE 推送。
2. **原生 Linux 沙箱判题引擎**：内置 `rlimit` + `seccomp` + `Landlock` 隔离，原生支持 **C / C++ / Java / Python / Go** 5 语言判题、HUSTOJ/Testlib SPJ、Subtask 与 OI 部分分。
3. **解耦 WebSocket 判题控制面**：判题节点零数据库凭证，通过 Bearer Token 接入、HTTP + SHA256 本地测试数据缓存与亲和调度，配合 Redis 7 实现多 API 副本扩展与后台集群实时监控。
4. **教学与竞赛全闭环**：支持 ACM/OI 赛制、考试防作弊模式（封榜/隐藏他人提交/限语言）、在线自定义输入自测、SIM 代码查重、FPS 1.1/1.2 XML 导入导出与批量账号生成。
5. **开箱即用演示栈**：提供一键 Docker Compose 启动、33 道经典算法种子题库与全量端到端自动化验收脚本。

---

## 2. 数据库迁移清单

本版本包含以下 PostgreSQL 18 迁移脚本（由 `hgoj-api` 启动时通过 `sqlx` 自动执行）：

| 迁移文件 | 主要内容 |
| --- | --- |
| `backend/migrations/0001_init.sql` | 基础表：`users`、`sessions`、`languages`、`problems`、`contests`、`contest_problems`、`submissions`、`submission_sources`、`announcements`、`settings` |
| `backend/migrations/0002_v12_features.sql` | `problems.spj_type`、竞赛考试模式字段、`custom_runs`（自定义自测）、`submission_similarities`（SIM 代码查重） |
| `backend/migrations/0003_judge_control_plane.sql` | `judge_tokens`、`judge_nodes`、`problems.testdata_sha256` 及 `submissions`/`custom_runs` 调度 Fencing Token |

---

## 3. 不兼容变更（Breaking Changes）

- **全新数据库与账号体系**：v3.0.0 不支持从旧版 `v1` / `v2`（MySQL + 非标准 MD5）原地升级数据库。请全新部署 v3.0.0，历史题目可通过 **FPS 1.1 / 1.2 XML** 导入。
- **判题架构变化**：旧版 C 判题核心已移至 `oracle/` 仅作测试差分验证，生产环境统一部署 `hgoj-judge` 节点并通过后台签发 Token 接入。

---

## 4. 部署与验收验证

```bash
# 1. 一键拉起完整演示环境（PostgreSQL 18 + Redis 7 + API + Judge + Web）
./scripts/demo-up.sh

# 2. 导入 33 道经典算法种子题（可选）
API_URL=http://127.0.0.1:8080 python3 scripts/seed-problem-bank.py

# 3. 执行全量自动化端到端验收（网关、业务、5 语言真机判题、沙箱安全、SPJ、SSE）
bash scripts/full-compose-test.sh
```
