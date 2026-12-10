# HGOJ v3.17.0 PRD：通用日志审计

> 版本：**v3.17.0（MINOR）** ｜ 日期：2026-12-10 ｜ 状态：已发布

## 1. 背景

HGOJ 已具备题目、比赛、判题、用户、积分、评论、公告、站点设置与判题集群等后台能力，但缺少统一的操作留痕：

- 管理员/教师的关键写操作没有集中记录，出现误操作或越权时难以追溯。
- 登录失败、账号禁用、密码重置、通行密钥变更等安全事件没有可检索的审计流。
- 既有 email_send_logs、point_ledger 只覆盖单一业务，无法复用到未来 judge / desktop / system 事件。

本版建设一套**通用审计事件模型 + 可扩展采集/写入/查询/保留机制**，既满足当前后台操作与账号安全审计，也为未来新增事件来源预留稳定边界。

## 2. 目标

1. 自动记录后台管理写操作（成功与失败），包含操作者、动作、目标、结果、状态码、IP、UA、耗时。
2. 记录登录成功/失败、注册、登出、修改密码、重置密码、邮箱验证、通行密钥登录/绑定、设备授权。
3. 管理员可按多维条件筛选、分页、导出 CSV，并按分类/来源清理过期日志。
4. 默认保留 180 天，支持按分类配置覆盖。
5. 新增 category/source/severity/outcome/actor_kind/action 不需要数据库迁移。
6. 不记录请求体、密码、验证码、Token、源码、测试数据。

## 3. 用户与权限

| 角色 | 能力 |
| --- | --- |
| Admin | 查看、筛选、导出、清理审计日志 |
| Teacher | 后台写操作会被记录；不可查看审计日志 |
| User | 无审计读取权限；自身登录/账号安全事件会被记录 |
| 未来 judge/desktop/system | 通过同一 AuditEvent 模型与 AuditRecorder 接入（本版不开放接入端点） |

## 4. 功能需求

### FR-1 通用事件模型

- 领域层定义 AuditCategory、AuditOutcome、AuditSeverity、AuditSource、AuditActorKind、AuditActor、AuditTarget、AuditRequestContext、AuditEvent。
- event_version 默认 1；details 为自由 JSON；occurred_at 记录事件时间。
- 事件模型不依赖 HTTP/SQL，未来 judge/desktop 可复用。

### FR-2 后台操作审计

- 覆盖 /api/v1/admin/ 下所有非 GET 写操作，以及 audit export GET。
- 使用 MatchedPath + 动作注册表生成语义化 action/operation/target_type。
- 未登记路由按 resource + method 自动兜底，不允许“隐形”后台写操作。
- 记录成功、参数错误、越权、CSRF 失败；401/403 映射 denied，2xx 映射 success，其他失败映射 failure。
- 成功删除/敏感操作使用 warning 级别。

### FR-3 登录与账号安全事件

- auth_login：成功/失败；失败记录 invalid_credentials、account_disabled、rate_limited、captcha_invalid、csrf_invalid 等原因。
- auth_logout、auth_register、auth_password_change、auth_password_reset、auth_email_verify、auth_passkey_login、auth_passkey_register、auth_device_approve。
- 登录 identifier 中邮箱使用脱敏；禁止记录密码/验证码/Token。

### FR-4 查询与详情

- GET /api/v1/admin/audit-logs：分页，支持 source、category、action、operation、severity、outcome、actor_kind、actor、target_type、target_id、target_label、from、to、q。
- GET /api/v1/admin/audit-logs/facets：返回动态维度计数与保留策略视图。
- 页面提供详情抽屉，展示事件版本、来源、分类、严重级别、结果、操作者快照、目标、method/route/path、IP、UA、耗时、request_id、details JSON。

### FR-5 导出

- GET /api/v1/admin/audit-logs/export：按当前筛选导出 CSV。
- UTF-8 BOM、英文稳定表头、Content-Disposition 附件名。
- 最多 5 万行，超限截断并返回 x-audit-export-truncated: 1。
- CSV 公式注入防护。

### FR-6 保留与清理

- 环境变量 AUDIT_LOG_RETENTION_DAYS 默认 180；0 关闭自动清理；上限 3650。
- AUDIT_LOG_RETENTION_DAYS_<CATEGORY> 支持按分类覆盖，如 AUDIT_LOG_RETENTION_DAYS_AUTH=365。
- 每日任务发现实际分类并按策略清理。
- POST /api/v1/admin/audit-logs/prune：Admin + CSRF，按 before_days、可选 category/source 清理，返回 deleted；清理动作本身被记录。

### FR-7 可扩展性

- 数据表不使用 CHECK/ENUM 限制维度值；应用层枚举新增值不需要迁移。
- 前端筛选选项由 facets 动态提供，未知值原样回退。
- 动作标签使用 target_type + operation 通用映射，新增 action 无需改页面结构。
- AuditRecorder 作为唯一写入入口，未来可增加 sink 或内部事件接入端点。

## 5. 非功能需求

- **安全**：仅 Admin 可读；CSRF 保护清理接口；不记录敏感请求体；CSV 注入防护；IP/UA 仅管理员可见。
- **可靠性**：审计写入失败只告警，不影响业务响应；多副本保留任务幂等。
- **性能**：后台写请求增加一次会话读取与一次 INSERT；列表查询走索引；导出上限 5 万行。
- **可维护性**：领域模型、DB 持久化、Recorder、路由/中间件分层；动作注册表集中维护。
- **兼容性**：不修改已发布迁移；0017 为唯一 Schema 变更；无 Breaking API。

## 6. 验收标准

1. Admin 创建公告后可在审计列表按 actor/action 查到 success 记录。
2. 普通用户尝试后台删除返回 403，并产生 denied + 403 审计记录。
3. Teacher 访问审计列表返回 403。
4. 错误密码登录产生 auth_login denied + invalid_credentials，且 identifier 脱敏。
5. 筛选、分页、facets 正常；未知维度值不会导致反序列化或页面崩溃。
6. CSV 导出包含 BOM、英文表头、筛选结果与公式注入防护。
7. 清理接口缺少 CSRF 返回 403；带 CSRF 可删除旧记录，清理动作被审计。
8. 每日保留任务按全局默认 + 分类覆盖执行；0 可关闭。
9. 单测、DB 集成、API 集成、clippy、fmt 通过；前端 style/i18n/test/typecheck/build 通过。
10. v3.17.0 版本号、OpenAPI、CHANGELOG、版本总览、AGENTS 基线与发布说明同步完成。

## 7. 非目标

- 应用运行日志（tracing/容器日志）集中采集。
- 敏感只读访问（测试数据下载、源码查看、榜单导出）的完整审计。
- 字段级 before/after diff 与请求体回放。
- 审计签名、WORM、外部 SIEM/OTLP 实时投递、告警。
- judge/desktop/system 事件接入端点。
- 教师维度的审计查看页面。
