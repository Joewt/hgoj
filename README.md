# HGOJ v3 (Rust + PostgreSQL 18 + Vue 3)

湖南工学院在线判题系统（HGOJ）第三代版本，基于 Rust + PostgreSQL 18 + Vue 3 全面绿色重构。

- **在线演示**：https://demo.hgoj.ac

## 版本说明与版本管理

- **v1（`v1.0` / `v1.1`）**：早期基于 Go（Beego）+ MySQL + C 判题核心（HUSTOJ）的版本。
- **v2（`v2` / `v2.0.0`）**：Go 版本架构升级与功能迭代（保留于历史 `v2` 分支与标签）。
- **v3.0.0**：全面采用 Rust + PostgreSQL 18 + Redis + Vue 3 重构的新一代版本，内置原生 Linux 沙箱判题引擎、WebSocket 判题控制面与后台集群监控。
- **v3.10.1（当前版本）**：PATCH 修复重置密码后无法直接登录、需登录页面刷新白屏与导航无反馈——会话/CSRF 自愈、路由守卫超时容错、chunk 加载失败整页兜底与启动占位/导航进度条、`index.html` no-cache 与 `/assets` 缺失返回 404；详见 [发布说明](docs/releases/v3.10.1/RELEASE_NOTES.md)。
- **v3.2.0**：[管理端与关联场景可搜索实体选择器](docs/releases/v3.2.0/PRD.md)（题目/比赛/提交大数据量远程分页、重判防呆预览、查重教师引导）。
- **v3.1.2**：PATCH 修复「退出登录」未国际化，新增 `pnpm i18n:check` 键覆盖率检查并接入 CI。[v3.1.1](docs/releases/v3.1.1/PRD.md) 提供全站中英文 i18n 底座（语言注册表、26 个命名空间语言包、Element Plus 与错误码本地化、内置题库分区/算法标签英文展示）。
- **v3.1.0**：题库分类体系（分区 / 4 级难度 / 两层算法标签）、统一题单与个人收藏夹、LeetCode 风格题库与后台批量打标。

> 完整变更日志见 [CHANGELOG.md](CHANGELOG.md)，各版本需求文档（PRD）、技术设计与发布说明见 [版本管理目录（docs/releases/）](docs/releases/README.md)。

## 架构概览

- **后端 API & 判题控制面** (`backend/`): Rust Workspace (`axum` + `sqlx` + `redis` + `utoipa` + WebSocket 判题调度控制面 `JudgeHub` + 原生 Linux 沙箱判题引擎 `hgoj-judge`)
- **前端** (`frontend/`): Vue 3 + Vite + TypeScript + Element Plus + CodeMirror 6 + OpenAPI 类型生成 + 后台判题集群实时监控面板
- **数据库与协调总线**: PostgreSQL 18（持久化事实源）+ Redis 7（多副本 API 协调 Pub/Sub、节点高频遥测与全局分布式限流）
- **部署与一键演示** (`deploy/`, `scripts/`): Docker Compose（`postgres` + `redis` + `api × K` + `judge × M` + `web` Nginx 同源反代；判题机零 DB/Redis 凭证、纯 HTTP 缓存同步测试数据）
- **参考与一致性对比** (`oracle/`): 旧版 HUSTOJ C 判题核心，仅用于测试环境差分验证
- **设计文档与版本档案** (`docs/`):
  - [AI 协作开发指南（AGENTS.md）](AGENTS.md)
  - [版本管理规范与发布索引](docs/releases/README.md)（含 [v3.10.1](docs/releases/v3.10.1/RELEASE_NOTES.md)、[v3.10.0](docs/releases/v3.10.0/PRD.md)、[v3.1.1](docs/releases/v3.1.1/PRD.md) 与 [v3.0.0](docs/releases/v3.0.0/PRD.md)）
  - [国际化开发约定（i18n）](frontend/src/i18n/CONVENTIONS.md)
  - [变更日志 (CHANGELOG)](CHANGELOG.md)
  - [v3 设计规范（API / RBAC / UI）](docs/v3-spec-api-rbac-ui.md)
  - [Greenfield 架构方案](docs/greenfield-rust-postgres-vue-plan.md)
  - [PostgreSQL Schema](docs/postgres-schema.sql)

## 一键 Docker Compose 启动演示

无需在宿主机安装 Rust、Node.js 或 PostgreSQL，仅需 Docker 即可一键拉起完整 4 容器栈（PostgreSQL 18 + Rust API + Linux 多语言沙箱判题节点 + Vue 3 / Nginx 前端）：

```bash
# 一键构建、启动并自动初始化示例题目、公告与演示赛（默认端口 8080）
./scripts/demo-up.sh

# 如 8080 端口被占用，可指定自定义端口：
HGOJ_PORT=18080 ./scripts/demo-up.sh
```

启动成功后可直接访问：

- **前端页面**：`http://localhost:8080`
- **OpenAPI 交互文档**：`http://localhost:8080/api/docs`
- **默认演示管理员**：`admin` / `AdminPassword123`

停止并清理演示栈：

```bash
# 仅停止容器（保留数据卷）
./scripts/demo-down.sh

# 停止并彻底清除演示数据卷
./scripts/demo-down.sh --volumes
```

### 基于运行中的 Docker Compose 执行全量自动化验收

```bash
# 覆盖 Nginx/SPA 网关、15 步全业务 E2E、5 语言真机编译判题、全 Verdict & 沙箱安全加固、HUSTOJ/Testlib SPJ 与 SSE 实时推送
bash scripts/full-compose-test.sh
```

## 本地开发快速启动

```bash
# 1. 启动 PostgreSQL 18
docker compose -f deploy/docker-compose.yml up -d postgres

# 2. 启动后端 API（自动执行 migration）
cd backend && DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:5432/hgoj cargo run -p hgoj-api

# 3. 创建首个管理员账号
cd backend && DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:5432/hgoj cargo run -p hgoj-api --bin hgoj-admin -- create-admin --username admin --email admin@hgoj.local --nickname Admin

# 4. 启动前端开发服务器
cd frontend && pnpm install && pnpm dev
```
