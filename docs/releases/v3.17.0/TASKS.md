# HGOJ v3.17.0 实施清单：通用日志审计

> 目标：通用 AuditEvent + AuditRecorder + 管理端/登录事件采集 + 查询/导出/清理 + Admin 页面 + 发版文档。
> 约定：每完成一个阶段勾选并记录关键验证；跨会话可据此续作。

## 阶段 1：领域模型与数据层

- [x] 新增 hgoj-domain/src/audit.rs：AuditCategory/Outcome/Severity/Source/ActorKind、AuditActor/Target/RequestContext/Event、构造器与单测。
- [x] 注册 domain 模块与 re-export。
- [x] 新增 backend/migrations/0017_audit_logs.sql：通用审计表、索引、无 CHECK 约束、幂等创建。
- [x] 新增 hgoj-db/src/audit.rs：insert/list/facets/list_categories/prune、like_pattern 转义、导出用 max_page_size。
- [x] 注册 db 模块；DB 集成测试覆盖筛选/facets/分类发现/按分类清理。
- 验证：cargo test --workspace --lib；db_integration audit_logs_support_filters_facets_and_retention。

## 阶段 2：AuditRecorder 与管理端采集

- [x] 新增 api/src/audit/recorder.rs：AuditRecorder，best-effort 写入，失败仅 warn。
- [x] AppState 新增 audit: Arc<AuditRecorder>，构造签名不变。
- [x] 新增 api/src/audit/registry.rs：AuditActionSpec、ADMIN_ACTIONS、resolve 兜底、单测。
- [x] 新增 api/src/audit/middleware.rs：MatchedPath、should_audit、路径参数、actor、outcome/severity、request_id、details。
- [x] routes/mod.rs 挂载 middleware::from_fn_with_state。
- 验证：cargo check --workspace；cargo clippy --workspace --all-targets -- -D warnings。

## 阶段 3：登录/账号安全事件

- [x] audit/mod.rs：AuditedActor、actor_from_user、sanitize_text、request_context、severity_for、auth_result_summary、record_auth_result、record_auth_success。
- [x] auth.rs：包装 login/register/logout/change_password；显式记录 verify_email/confirm_password_reset；登录 identifier 脱敏。
- [x] passkeys.rs：包装 finish_passkey_login；显式记录 finish_passkey_register。
- [x] device_auth.rs：显式记录 approve_device_auth。
- [x] 避免在 await 前持有 &Response（owned summary）。
- 验证：API 集成登录失败/成功用例。

## 阶段 4：查询/导出/清理与保留任务

- [x] routes/audit.rs：列表、facets、CSV 导出、清理接口；RBAC/CSRF/校验/公式注入防护。
- [x] audit/retention.rs：全局默认 + 分类覆盖、解析与单测、prune_all_categories。
- [x] main.rs：每日保留任务（按实际分类）。
- [x] openapi.rs：4 个路径、schema、测试路径断言、版本 3.17.0。
- 验证：API 集成 audit_logs_admin_auth_rbac_export_and_prune。

## 阶段 5：前端

- [x] 新增 views/admin/AdminAuditLogsView.vue、components/AuditLogDetailDrawer.vue、auditLogUtils.ts。
- [x] 路由 /admin/audit-logs、AdminLayout system 分组导航、Tickets 图标。
- [x] adminAudit.ts zh-CN/en-US；注册命名空间；admin.menu.auditLogs。
- [x] 单测：query 构造、通用标签、未知回退、i18n 映射、页面渲染、重置刷新、路由 RBAC。
- [x] 前端门禁：style:check、i18n:check、test、typecheck、build。
- 验证：18 个测试文件 / 130 个用例通过；构建成功。

## 阶段 6：契约、文档与发版

- [x] 运行 ./scripts/export-openapi.sh，刷新 docs/openapi.json 与 frontend/src/api/schema.d.ts。
- [x] backend/Cargo.toml、frontend/package.json、openapi.rs 版本号同步 3.17.0。
- [x] 新增 docs/releases/v3.17.0/PRD.md、DESIGN.md、TASKS.md、RELEASE_NOTES.md。
- [x] CHANGELOG.md 增加 [3.17.0] - 2026-12-10。
- [x] docs/releases/README.md 版本总览表新增 v3.17.0。
- [x] AGENTS.md 更新当前基线、文档地图与审计红线。
- [x] deploy 环境变量示例补充 AUDIT_LOG_RETENTION_DAYS。
- [x] 最终回归：cargo fmt/clippy/test、DB/API 集成（7+7 用例）、pnpm style/i18n/test/typecheck/build 全部通过。
- [x] bash scripts/full-compose-test.sh：在临时 Compose 栈执行通过 Suite A–H（含多语言判题、沙箱、SPJ、SSE、Passkey、Admin Overview）；另实测审计列表/facets/CSV 可用；栈已清理。
- [x] 核对 TASKS、RELEASE_NOTES、三处版本一致。
