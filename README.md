# HGOJ v2 (Rust + PostgreSQL + Vue 3)

湖南工学院在线判题系统（HGOJ）绿色重建版本。

## 架构概览

- **后端 API & 判题核心** (`backend/`): Rust Workspace (`axum` + `sqlx` + `utoipa` + 原生 Linux 沙箱判题引擎 `hgoj-judge`)
- **前端** (`frontend/`): Vue 3 + Vite + TypeScript + Element Plus + CodeMirror 6 + OpenAPI 类型生成
- **数据库**: PostgreSQL 18（业务表 + `FOR UPDATE SKIP LOCKED` 判题队列 + Session）
- **部署与开发编排** (`deploy/`): Docker Compose、Nginx 同源反代、多阶段容器镜像
- **参考与一致性对比** (`oracle/`): 旧版 HUSTOJ C 判题核心，仅用于测试环境差分验证
- **设计文档** (`docs/`):
  - [v2 设计规范（API / RBAC / UI）](docs/v2-spec-api-rbac-ui.md)
  - [Greenfield 架构方案](docs/greenfield-rust-postgres-vue-plan.md)
  - [PostgreSQL Schema](docs/postgres-schema.sql)

## 快速启动（开发）

```bash
# 1. 启动 PostgreSQL 18（以及可选的 Linux 判题容器）
docker compose -f deploy/docker-compose.yml up -d postgres

# 2. 启动后端 API（自动执行 migration）
cd backend && DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:5432/hgoj cargo run -p hgoj-api

# 3. 创建首个管理员账号
cd backend && DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:5432/hgoj cargo run -p hgoj-api --bin hgoj-admin -- create-admin --username admin --email admin@hgoj.local --nickname Admin

# 4. 启动前端开发服务器
cd frontend && pnpm install && pnpm dev
```
