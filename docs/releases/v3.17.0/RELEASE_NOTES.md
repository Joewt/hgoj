# HGOJ v3.17.0 发布说明：通用日志审计

> 发布日期：2026-12-10 ｜ 类型：MINOR ｜ 数据库迁移：0017 ｜ 桌面端：无功能变更，版本号随发布同步至 3.17.0（5-way 版本一致性门禁）

## 1. 核心亮点

本版为 HGOJ 增加了一套**通用、可扩展的日志审计能力**，而不是只写死后台操作日志：

- **统一事件模型**：hgoj-domain 新增 AuditEvent 及分类/来源/严重级别/结果/行为者/目标/请求上下文模型，未来 judge/desktop/system 可复用。
- **后台操作自动留痕**：/api/v1/admin/ 下非 GET 写操作由中间件自动记录；成功、参数错误、越权、CSRF 失败都可见。
- **登录与账号安全审计**：登录成功/失败、注册、登出、改密、重置密码、邮箱验证、通行密钥登录/绑定、设备授权。
- **多维检索**：来源、分类、动作、操作、严重级别、结果、操作者类型、操作者、目标、关键词、时间范围。
- **CSV 导出**：按筛选导出，UTF-8 BOM、英文表头、公式注入防护、5 万行上限。
- **保留策略**：默认 180 天；支持 AUDIT_LOG_RETENTION_DAYS_<CATEGORY> 按分类覆盖；每日自动清理。
- **可扩展标签**：前端由 facets 动态提供选项，通用“目标 · 操作”标签；未知 action/维度值原样回退，新增事件类型不需要改页面结构。
- **可扩展写入**：AuditRecorder 是唯一写入入口；未来增加 sink 或内部事件接入端点不需要改生产者。

## 2. 数据库迁移

- 新增 backend/migrations/0017_audit_logs.sql：
  - audit_logs 表（event_version/source/category/action/operation/severity/outcome/actor/target/request/details/created_at）。
  - created_at、category、action、actor、outcome、source、severity、target 索引。
  - 不设 CHECK/ENUM，新增维度值无需迁移。
- 迁移由 sqlx 在 API 启动时自动执行；不修改任何已发布迁移。

## 3. 环境变量

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| AUDIT_LOG_RETENTION_DAYS | 180 | 全局自动保留天数；0 关闭；1..3650 |
| AUDIT_LOG_RETENTION_DAYS_<CATEGORY> | 无 | 按分类覆盖，如 AUDIT_LOG_RETENTION_DAYS_AUTH=365、AUDIT_LOG_RETENTION_DAYS_SECURITY=730；0 表示该分类不自动清理 |

## 4. 升级步骤

1. 正常部署 v3.17.0 镜像；API 启动时自动执行 0017。
2. 可选：在环境变量中设置 AUDIT_LOG_RETENTION_DAYS 与分类覆盖。
3. 管理员登录后，侧栏「系统 → 日志审计」查看；历史操作不会补录，从本版上线后开始记录。
4. 无 Breaking Changes；现有 API、权限与数据不受影响。

## 5. 安全说明

- 审计日志仅 Admin 可读；Teacher 操作被记录但不可查看。
- 不记录请求体、密码、验证码、Token、源码、测试数据。
- 登录邮箱脱敏；IP/UA 仅管理员可见。
- 清理接口要求 Admin + CSRF；清理动作本身被审计。
- 审计写入失败只告警，不影响业务响应。
- CSV 公式注入防护与行数上限。
- 升级 `lettre` 0.11.24 → 0.11.26，修复 RUSTSEC-2026-0665 / 0666 / 0667 / 0668 / 0669；`cargo audit` 恢复通过（仅保留 chrono unmaintained 允许告警）。

## 6. 验证记录

- 后端：cargo check、cargo clippy --workspace --all-targets -- -D warnings、cargo test --workspace --lib 通过。
- DB 集成：7 个用例通过（含 audit_logs_support_filters_facets_and_retention）。
- API 集成：7 个用例通过（含 audit_logs_admin_auth_rbac_export_and_prune）。
- 前端：pnpm style:check、pnpm i18n:check、pnpm test（18 文件 / 130 用例）、pnpm typecheck、pnpm build 通过。
- OpenAPI：docs/openapi.json 与 frontend/src/api/schema.d.ts 已重新生成。
- 全量 Compose 回归：临时 Compose 栈执行 `bash scripts/full-compose-test.sh` 通过 Suite A–H；另在栈上实测审计列表/facets/CSV 导出可用（45 条审计记录、admin/auth 分类、problem_create 9 条、成功登录 5 条）。验证后栈与数据卷已清理。

## 7. 已知限制（本版非目标）

- 不采集应用运行日志（tracing/容器日志）。
- 不完整审计敏感只读访问（测试数据下载、源码查看、榜单导出）。
- 不记录字段级 before/after diff 或请求体。
- 不提供审计签名/WORM、外部 SIEM/OTLP 投递、告警。
- 暂不提供教师维度审计视图与 judge/desktop/system 事件接入端点。
