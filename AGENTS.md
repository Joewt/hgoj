# AGENTS.md — HGOJ v3 AI 协作开发指南

本文件是 **HGOJ v3（湖南工学院在线判题系统）** 面向 AI 编程助手的统一上下文与工程规范（Single Source of Truth）。任何新会话在修改代码、设计新需求或接手未完成迭代前，请先快速阅读本文档。

---

## 1. 项目概览与当前版本状态

- **技术栈**：Rust Workspace（`axum 0.8` + `sqlx 0.9` + `utoipa 6` + `redis 1.8` + `zip 9`）+ PostgreSQL 18 + Redis 7 + Vue 3（Vite 8/rolldown + TypeScript 6 + Element Plus + Pinia 4 + CodeMirror 6 + `openapi-fetch` 0.17）。判题语言：**C / C++ / Java / Python / Go / Rust**（`backend/crates/domain/src/language.rs` 为唯一定义处）。
- **版本基线**：
  - 早期 `v1.0` / `v1.1` / `v2.0.0` 为旧版 Go（Beego）+ MySQL + C 判题核心，仅保留于历史 Git Tag 与 `oracle/`（测试差分参考），**不要参考或复活旧版设计**。
  - **当前代码基线**：`v3.23.0`（MINOR，教学竞赛闭环与判题进阶：班级 / 课程作业、赛中答疑 Clarifications、虚拟参赛、Subtask 部分分、测资在线管理与标程、Polygon / Hydro 题包导入；迁移 `0021`–`0025`）。继承 `v3.22.0` 列表 / 个人中心 / 后台布局重排、`v3.21.0` 核心页布局、`v3.20.0` 多主题体系与 `v3.19.x` 站点设置 / 资源存储、`v3.18.0` 社区盘活与 `v3.17.0` 通用日志审计，判题仍在远端。
  - **后续版本 TODO 候选**：悬赏问答/积分商店、后端 `Accept-Language` 服务端文案本地化、教学班级手工调分与课程表；**TypeScript 7 跟进**（待 `vue-tsc` 适配 `typescript/lib/tsc`）；judge 镜像瘦身与 `ghcr.hgoj.ac` pull-through 缓存（见 `docs/releases/v3.11.0/DESIGN.md` §1.3）；桌面端商业签名公证与真机三平台验收矩阵。

---

## 2. 文档阅读地图（改代码前按需加载）

> 采用渐进式阅读，先查索引，再只读与当前任务相关的版本文档，避免浪费上下文。

1. **版本总览与发版流程**：[`docs/releases/README.md`](docs/releases/README.md)
2. **变更历史**：[`CHANGELOG.md`](CHANGELOG.md)
3. **v3 底层基线规范（API / RBAC / 安全 / UI 风格）**：[`docs/v3-spec-api-rbac-ui.md`](docs/v3-spec-api-rbac-ui.md)
4. **已发布基线需求（理解系统已有全部能力）**：[`docs/releases/v3.0.0/PRD.md`](docs/releases/v3.0.0/PRD.md)
5. **当前版本需求、技术设计与任务进度**：
   - 列表 / 个人中心 / 后台布局重排（当前基线 `v3.22.0`）：[`PRD`](docs/releases/v3.22.0/PRD.md) · [`DESIGN`](docs/releases/v3.22.0/DESIGN.md) · [`TASKS`](docs/releases/v3.22.0/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.22.0/RELEASE_NOTES.md) · [`LAYOUT_ACCEPTANCE`](docs/releases/v3.22.0/LAYOUT_ACCEPTANCE.md)
   - 核心页布局重排（`v3.21.0`）：[`PRD`](docs/releases/v3.21.0/PRD.md) · [`DESIGN`](docs/releases/v3.21.0/DESIGN.md) · [`TASKS`](docs/releases/v3.21.0/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.21.0/RELEASE_NOTES.md) · [`LAYOUT_ACCEPTANCE`](docs/releases/v3.21.0/LAYOUT_ACCEPTANCE.md)
   - 多主题体系（`v3.20.0`）：[`PRD`](docs/releases/v3.20.0/PRD.md) · [`DESIGN`](docs/releases/v3.20.0/DESIGN.md) · [`TASKS`](docs/releases/v3.20.0/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.20.0/RELEASE_NOTES.md)
   - 站点设置分区化与分组保存（`v3.19.1`）：[`PRD`](docs/releases/v3.19.1/PRD.md) · [`DESIGN`](docs/releases/v3.19.1/DESIGN.md) · [`TASKS`](docs/releases/v3.19.1/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.19.1/RELEASE_NOTES.md)
   - 通用资源存储、资源库与用户头像（`v3.19.0`）：[`PRD`](docs/releases/v3.19.0/PRD.md) · [`DESIGN`](docs/releases/v3.19.0/DESIGN.md) · [`TASKS`](docs/releases/v3.19.0/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.19.0/RELEASE_NOTES.md) · [`STORAGE_ACCEPTANCE`](docs/releases/v3.19.0/STORAGE_ACCEPTANCE.md)
   - 社区盘活与全站体验升级（`v3.18.0`）：[`PRD`](docs/releases/v3.18.0/PRD.md) · [`DESIGN`](docs/releases/v3.18.0/DESIGN.md) · [`TASKS`](docs/releases/v3.18.0/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.18.0/RELEASE_NOTES.md)
   - 通用日志审计（`v3.17.0`）：[`PRD`](docs/releases/v3.17.0/PRD.md) · [`DESIGN`](docs/releases/v3.17.0/DESIGN.md) · [`TASKS`](docs/releases/v3.17.0/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.17.0/RELEASE_NOTES.md)
   - 桌面客户端三平台品牌图标补全（`v3.16.3`）：[`RELEASE_NOTES`](docs/releases/v3.16.3/RELEASE_NOTES.md)
   - 桌面工作台 PTY 与本地 WS 修复（`v3.16.2`）：[`RELEASE_NOTES`](docs/releases/v3.16.2/RELEASE_NOTES.md)
   - 工具链按需下载优化（`v3.16.1`）：[`PRD`](docs/releases/v3.16.1/PRD.md) · [`DESIGN`](docs/releases/v3.16.1/DESIGN.md) · [`TASKS`](docs/releases/v3.16.1/TASKS.md) · [`RELEASE_NOTES`](docs/releases/v3.16.1/RELEASE_NOTES.md)
   - 桌面工作台（`v3.16.0`）：[`PRD`](docs/releases/v3.16.0/PRD.md) · [`DESIGN`](docs/releases/v3.16.0/DESIGN.md) · [`TASKS`](docs/releases/v3.16.0/TASKS.md) · [`DOWNLOAD`](docs/releases/v3.16.0/DOWNLOAD.md) · [`RELEASE_NOTES`](docs/releases/v3.16.0/RELEASE_NOTES.md)
   - 桌面客户端与设备授权（并入 `v3.16.0`）：[`PRD`](docs/releases/v3.15.0/PRD.md) · [`DESIGN`](docs/releases/v3.15.0/DESIGN.md) · [`TASKS`](docs/releases/v3.15.0/TASKS.md) · [`INSTALL`](docs/releases/v3.15.0/INSTALL.md) · [`desktop/`](desktop/README.md)
   - 上一版（全局讨论与双端评论管理 `v3.14.0`）：[`PRD`](docs/releases/v3.14.0/PRD.md) · [`DESIGN`](docs/releases/v3.14.0/DESIGN.md) · [`RELEASE_NOTES`](docs/releases/v3.14.0/RELEASE_NOTES.md)
   - 依赖安全升级与 Rust 判题：[`docs/releases/v3.10.2/PRD.md`](docs/releases/v3.10.2/PRD.md)
   - 前端设计系统规范：[`frontend/src/styles/README.md`](frontend/src/styles/README.md)
   - 国际化开发约定：[`frontend/src/i18n/CONVENTIONS.md`](frontend/src/i18n/CONVENTIONS.md)

---

## 3. 代码库关键路径地图

```text
backend/
├── Cargo.toml                            # Workspace 版本号 [workspace.package].version
├── migrations/                           # sqlx 自动迁移（禁止修改已发布脚本，新迁移从 0021 起递增）
│   ├── 0001_init.sql                     # 核心表（users/sessions/languages/problems/contests/submissions...）
│   ├── 0002_v12_features.sql             # SPJ 类型、考试模式、custom_runs、submission_similarities
│   ├── 0003_judge_control_plane.sql      # judge_tokens、judge_nodes、testdata_sha256、fencing token
│   ├── 0004_problem_taxonomy.sql         # problem_banks、tags、problem_tags、problem_lists、user_problem_status
│   ├── 0005_selector_search_indexes.sql  # contests.title 与 users.{username,nickname} pg_trgm GIN 搜索索引
│   ├── 0006_email_verification.sql       # users.email_verified 回填、site.email_verification_required、email_send_logs
│   ├── 0007_human_verification.sql       # site.captcha_provider 互斥策略（none / image / turnstile）
│   ├── 0008_contest_ranking_rules.sql    # 竞赛 rule_config、leetcode 赛制、分值/气球、打星/DQ、全站 Rating 与历史
│   ├── 0009_points_ledger.sql            # 双轨积分 users.{points_balance,lifetime_points}、point_ledger 幂等账本与默认配置
│   ├── 0010_comments_moderation.sql      # 多态楼中楼评论、点赞、举报、敏感词库、用户禁言与风控配置
│   ├── 0011_profile_avatar_bio.sql       # users.bio 个性签名、site.avatar_provider=cravatar、submissions(user_id,queued_at) 索引
│   ├── 0012_email_verify_points.sql      # point_reason 追加 'email_verified'（不改动存量用户邮箱数据）
│   ├── 0013_passkeys.sql                 # users.webauthn_user_id、user_passkeys 表、site.passkey_enabled（不改动存量邮箱）
│   ├── 0014_rust_language.sql            # languages 追加 Rust（id=21，默认启用），不改动已有语言行
│   ├── 0015_global_discussions.sql       # global 评论目标、discussion_channels 与动态流索引
│   ├── 0016_device_auth.sql              # 桌面客户端系统浏览器设备授权 device_auth_requests 表
│   ├── 0017_audit_logs.sql               # 通用日志审计 audit_logs（动态维度 + details JSON + 多维索引）
│   ├── 0018_community_and_ux.sql         # 独立题解与打赏、站内通知、题目多组样例、活跃会话元数据
│   ├── 0019_asset_storage.sql            # v3.19.0 通用资源存储、资源引用与迁移任务
│   └── 0020_default_theme.sql            # v3.20.0 站点默认主题（site.default_theme = "classic"）
└── crates/
    ├── domain/src/                       # 共享枚举、AppError、分页结构、判题协议（无 IO）
    ├── db/src/                           # sqlx Model 与查询（models.rs/problems.rs/submissions.rs/contests.rs...）
    ├── sandbox/src/                      # Linux 沙箱（rlimit/seccomp/landlock/compile）
    ├── judge/src/                        # 判题守护进程（纯 WS/HTTP 与 API 通信，禁止直连 DB/Redis）
    └── api/src/
        ├── routes/mod.rs                 # 全部 HTTP 路由总入口
        ├── routes/{problems,submissions,contests,admin,auth,extras,fps,judges,runs,audit,notifications,solutions}.rs
        ├── auth_extract.rs               # Session 加载、CSRF 校验、require_user/teacher/admin
        ├── audit/                        # 通用审计事件、AuditRecorder、动作注册表与中间件
        ├── openapi.rs                    # utoipa OpenAPI 注册中心（含 API 版本号）
        ├── judge_hub.rs                  # WebSocket 判题调度控制面
        └── redis_bus.rs                  # Redis Pub/Sub、跨副本 SSE 扇出、遥测与限流

frontend/
├── package.json                          # 前端版本号与脚本
└── src/
    ├── api/client.ts                     # openapi-fetch 封装、CSRF 头自动注入、常用类型别名
    ├── api/schema.d.ts                   # ⚠️ 自动生成，禁止手动编辑！运行 scripts/export-openapi.sh 更新
    ├── router/index.ts                   # 公开与 /admin 路由及角色守卫（meta.titleKey 驱动标题）
    ├── i18n/                             # 语言注册表、28 个命名空间语言包、标题/日期工具、CONVENTIONS.md
    ├── stores/{auth,theme,locale,notifications}.ts # Pinia 登录态、主题×明暗、当前语言与站内通知
    ├── styles/theme.css                  # CSS 入口：tokens → themes/* → element → base → utilities
    ├── styles/tokens.css                 # 基础令牌（唯一基础源）+ 经典亮/暗值
    ├── styles/themes/*.css               # 5 套主题差异覆盖（classic/geek/paper/solarized/nord）
    ├── constants/themes.ts               # THEME_IDS / ThemeId / 元数据 / 本地存储键
    ├── constants/publicNav.ts            # 公共导航：大屏 7 扁平 / 中屏 4 分组与 active 判定
    ├── utils/problemLayout.ts            # 题目分栏 / 结果面板比例 clamp 与持久化
    ├── components/ThemePanel.vue         # 外观面板（导航栏与个人中心共用）
    ├── components/ThemePreviewCard.vue   # 主题卡片（亮/暗双预览，data-theme-preview）
    ├── components/codeEditorTheme.ts     # CodeMirror 令牌驱动语法高亮
    ├── components/                       # MarkdownView、CodeEditor、ResultBadge、TestcaseGrid 等
    └── views/                            # 公开页（ProblemListView、ProblemDetailView...）与 views/admin/

scripts/
├── export-openapi.sh                     # 导出 docs/openapi.json 并自动生成 frontend/src/api/schema.d.ts
├── seed-problem-bank.py                  # 33 道经典算法题幂等种子导入脚本
├── demo-up.sh / demo-down.sh             # 一键 Docker Compose 演示环境启停
└── full-compose-test.sh                  # 基于 Compose 的全量 E2E 自动化验收
```

---

## 4. 不可破坏的架构与安全红线（Guardrails）

1. **防隐藏题泄题红线**：
   - 所有公开读接口（题库列表、分区/标签计数、题单、统计、随机抽题、提交列表）面对非 `Admin` 用户时，**必须强制过滤 `problems.is_visible = true`**。
   - 受控例外一：正在进行中的比赛通过 `/api/v1/contests/{cid}/problems/{label}` 访问挂载的隐藏赛题。
   - 受控例外二（v3.23.0）：`is_visible=false` 的作业题仅对**该作业所属班级的成员**开放；非成员在题库列表、分区计数、题单、随机题、提交列表与题面直读路径必须 404 / 不可见。实现只能通过 `homework_problems → class_homeworks → class_members` 的窄查询，不得扩大为任意用户可读。
2. **RBAC 与 CSRF 红线**：
   - 所有状态变更接口（`POST / PUT / PATCH / DELETE`）必须按 `auth_extract.rs` 规范校验 `verify_csrf(&ctx, &headers)`，并严格校验角色（`Teacher` 仅可操作 `created_by / owner_id == me` 的比赛与课程资源，不可越权管理全站题目/用户/设置）。
   - 源码与 CE/RE 详情访问严格保持本人 / 自建赛 Teacher / Admin 权限隔离。
3. **OpenAPI 契约单一事实源**：
   - 任何新增或修改的 HTTP 接口、查询参数或响应结构，必须同步补充 `#[utoipa::path]` / `#[derive(ToSchema)]` 并在 `backend/crates/api/src/openapi.rs` 注册。
   - 变更后运行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`，**严禁手改 `schema.d.ts`**。
4. **判题控制面解耦红线**：
   - `hgoj-judge` 严禁引入 PostgreSQL 或 Redis 依赖与凭证；所有数据拉取、任务派发与结果回报均通过 `hgoj-api` 内部协议完成。
5. **数据库迁移红线**：
   - **禁止修改**已提交生效的历史迁移文件（`0001`–`0003`）；所有 Schema 变更必须通过递增编号的新迁移文件实现，且尽可能保持幂等（`IF NOT EXISTS` / `ON CONFLICT DO NOTHING`）。
   - 未来可能插档或扩展的有序分级字段（如题目难度）优先使用稀疏整数（`smallint`）而非写死的 PostgreSQL `ENUM`。
6. **聚合状态强一致红线**：
   - 修改提交创建（`create_submission`）、判题完成（`finish_submission`）或管理员重判（`rejudge_by_scope`）逻辑时，必须确保 `problems.submission_count / accepted_count` 与 `user_problem_status`（v3.1.0+）在事务内同步一致，特别注意重判导致 AC 降级为 WA 时的重算。
7. **亮/暗双主题与样式令牌一致性（v3.8.0+，v3.20.0+ 扩展为多主题）**：
   - 前端新增页面与组件必须优先使用 `frontend/src/styles/tokens.css` 与 `frontend/src/styles/themes/*.css` 中的设计令牌（颜色 `--bg-surface`、`--border-default`、`--text-primary`、`--text-on-brand` 等，字号 `--fs-*`，圆角 `--radius-*`，间距 `--space-*`，动效 `--duration-*` / `--ease-*`），禁止写死色值、裸字号/圆角或大量静态内联 `style="..."`；数据驱动的极少数例外需按 `frontend/src/styles/README.md` 添加 `style-allow` 注释说明原因。
   - 提交前必须运行 `pnpm style:check`（已接入 CI，零 error 且静态内联样式不超过门禁阈值），确保亮/暗三态主题与全站视觉一致性不退化。
8. **国际化（i18n）红线（v3.1.1+）**：
   - 所有面向用户的文案（模板文本、表头、按钮、`placeholder`、`title`、`ElMessage`/`ElMessageBox`、校验提示等）必须通过 `useI18n()` 的 `t()` 获取，**禁止硬编码中文或英文**；技术性例外仅限 `frontend/src/i18n/CONVENTIONS.md` 第 5 节清单。
   - 新增文案必须同时写入 `zh-CN` 与 `en-US` 同名命名空间；`en-US` 由 `MessageSchema` 在 `pnpm typecheck` 阶段强制校验键结构。
   - 新增语言只允许「复制语言包目录 + 在 `i18n/registry.ts` 登记一条 + 在 `i18n/index.ts` 注册」，**不得改动业务组件**；后端返回的 `ErrorBody.code` 由 `errors.codes.*` 映射本地化。
   - 语言包中的字面 `@` 必须转义为 `{'@'}`（避免触发 `vue-i18n` linked message 语法报错）；提交前必须运行 `pnpm i18n:check`（已接入 CI）：静态扫描 `t()` / `labelKey` / `extractApiError` 使用的键并对 `zh-CN` / `en-US` 全部文案执行 `vue-i18n` 编译校验，杜绝键名外露与运行时编译异常。

9. **依赖安全与版本新鲜度红线（v3.10.2+）**：
   - 引入或升级依赖前，先查 crates.io / npm 上的当前稳定版本；**原则上直接采用最新稳定主版本**，不得为省事继续锁定已被新主版本取代的旧版本；跨主版本升级必须成组验证（`cargo check --workspace` + `cargo clippy -- -D warnings` + `cargo test --workspace` + `pnpm build`）。
   - `cargo audit` 与 `pnpm audit --prod --audit-level moderate` 已接入 CI：出现 `vulnerability` 级别告警必须当版修复；确因无补丁（如 unmaintained 告警）无法修复的，须在当版 `RELEASE_NOTES.md` 登记风险、影响面与复核时间。
   - 判题语言的新增/变更只允许改 `backend/crates/domain/src/language.rs`、对应迁移与判题镜像依赖，禁止在 `hgoj-judge` 内硬编码语言分支。
10. **测试覆盖与门禁红线（v3.13.0+）**：
    - 后端变更必须随改随补单元测试（`cargo test --workspace --lib`），涉及接口、权限、防隐藏题泄题或 DB 事务逻辑的变更须同步覆盖 `backend/crates/db/tests/db_integration.rs` 或 `backend/crates/api/tests/api_integration.rs`；提交前必须通过 `cargo fmt --all -- --check` 与 `cargo clippy --workspace --all-targets -- -D warnings`。
    - 前端工具、Store、Composable、路由守卫、Worker 与核心组件变更必须补齐 `frontend/tests/*.test.ts` 用例并通过 `pnpm test`（已接入 CI）；测试文件一律放在 `frontend/tests/` 下，**禁止放入 `frontend/src/`**（避免触发 `style:check` 与 `i18n:check` 误报）。
11. **审计日志红线（v3.17.0+）**：
    - 所有 `/api/v1/admin/` 写接口必须落入 `audit_logs`；新增后台路由需在 `backend/crates/api/src/audit/registry.rs` 补充动作规格，未登记时由 resource + method 兜底。
    - 禁止记录请求体、密码、验证码、Token、源码、测试数据；登录只记录脱敏 identifier。
    - 审计日志仅 Admin 可读；新增事件来源/分类优先复用 `AuditEvent` 与 `AuditRecorder`，不为单一来源另建表。
12. **虚拟提交隔离红线（v3.23.0+）**：
    - 虚拟赛场次提交必须全链路不计：不增加 `problems.submission_count / accepted_count`，不写 `user_problem_status`，不触发积分 / 查重 / Rating，不进入正式榜单、练习榜、公开 Status、赛内提交 Tab 与原赛重判；虚拟局使用独立榜单缓存 `hgoj:vscoreboard:{round_id}`。
    - 所有涉及提交的统计与榜单查询必须显式写 `virtual_round_id IS NULL`（或按虚拟场次限定）；新增查询同样适用，并用集成测试锁定五项不变量。
    - 虚拟局不向后兼容旧判题协议；API 与全部判题节点必须同批升级（见 `docs/releases/v3.23.0/RELEASE_NOTES.md`）。

13. **测资在线编辑红线（v3.23.0+）**：
    - 测资文件只允许题目目录顶层的 `.in` / `.out` 普通文件；拒绝路径分隔符、`NUL`、`..`、符号链接与子目录。
    - 单文件 ≤ 32 MiB、单题总量 ≤ 256 MiB；写入必须先取得 `problems` 行锁、校验 `If-Match` 目录哈希（不匹配 409），再以 UUID 临时文件 + fsync + rename 原子替换。
    - 目录哈希以共享卷上的 `.version` sidecar 为权威；DB 哈希仅作缓存，内部下载发现不一致时以 sidecar 为准并回写。
    - 测资变更只提示受影响提交数，不自动重判。

14. **多主题红线（v3.20.0+）**：
    - 主题 id 唯一定义：后端 `backend/crates/domain/src/theme.rs` 的 `ThemeId` 与前端 `frontend/src/constants/themes.ts` 的 `THEME_IDS` 必须一致（`classic | geek | paper | solarized | nord`），新增主题两处同步。
    - 主题色值只允许出现在 `frontend/src/styles/tokens.css` 与 `frontend/src/styles/themes/*.css`；业务组件、Vue 模板与 TS 中禁止写死颜色，`pnpm style:check` 为强门禁。
    - 主题选择器必须使用 `:is(html[data-theme='x']:not(.dark), [data-theme-preview='x']:not(.dark))` 与 `:is(html[data-theme='x'].dark, [data-theme-preview='x'].dark)`；禁止只写 `html[data-theme='x']`。
    - 主题只允许改变颜色、字体、圆角、阴影与动效；不得修改间距、栅格、布局尺寸或增加每主题布局分支（布局重排按 `v3.21.0` / `v3.22.0` 分批，统一共享布局）。
    - 经典主题必须保持像素级不变：`themes/classic.css` 只允许注释，不得新增覆盖值。
    - 用户主题偏好仅存 `localStorage`；站点默认主题经 `GET /api/v1/site` 下发，写接口仅 Admin + CSRF；不得新增未授权的公开写接口。

---

## 5. AI 开发与版本管理工作流

### 5.1 接手已有规划版本（如 `v3.1.0`）
1. 阅读目标版本的 `docs/releases/vX.Y.Z/PRD.md`、`DESIGN.md` 与 `TASKS.md`。
2. 按 `TASKS.md` 中的阶段顺序推进；每完成一个阶段并验证通过后，立即在 `TASKS.md` 中勾选 `[x]` 并记录必要备注（便于跨会话断点续作）。
3. 全部阶段完成后，按 [`docs/releases/README.md`](docs/releases/README.md) 第 4 节检查清单同步版本号、更新 `CHANGELOG.md`、编写 `RELEASE_NOTES.md` 并更新版本总览表。

### 5.2 开启新需求 / 新版本（如未来 `v3.2.0`）
1. 先在 `docs/releases/vX.Y.Z/` 创建 `PRD.md`（需求与验收标准）、`DESIGN.md`（Schema/API/UI 设计）与 `TASKS.md`（可执行分步清单）。
2. 在 `CHANGELOG.md` 的 `[Unreleased]` 与 `docs/releases/README.md` 版本总览表中登记规划条目，经确认后再进入编码。

---

## 6. 常用开发与验收命令

```bash
# 一键本地 Docker Linux CI（与 GitHub Actions 同款：static/backend含audit与Linux沙箱回归/PG18+Redis7集成/frontend含pnpm audit/desktop全6语言E2E）
# 支持 --arch native（默认）| arm64 | amd64（生产/CI 同款 x86_64）| both（双架构全验）
bash scripts/local-ci.sh
bash scripts/local-ci.sh --arch amd64 backend desktop
bash scripts/local-ci.sh --arch both backend

# 后端编译与单元测试
cd backend && cargo check --workspace
cd backend && cargo clippy --workspace --all-targets -- -D warnings
cd backend && cargo test --workspace --lib

# 后端 PostgreSQL 18 + Redis 7 集成测试（CI 同款，需 --test-threads=1）
cd backend && CI_REQUIRE_INTEGRATION=1 \
  TEST_DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:55432/hgoj_test \
  TEST_REDIS_URL=redis://127.0.0.1:56379 \
  cargo test -p hgoj-db --test db_integration -- --test-threads=1
cd backend && CI_REQUIRE_INTEGRATION=1 \
  TEST_DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:55432/hgoj_test \
  TEST_REDIS_URL=redis://127.0.0.1:56379 \
  cargo test -p hgoj-api --test api_integration -- --test-threads=1

# 依赖安全审计（CI 同款门禁，需先 cargo install cargo-audit）
cd backend && cargo audit
cd frontend && pnpm audit --prod --audit-level moderate

# 导出 OpenAPI 并自动同步生成前端 TypeScript 类型
./scripts/export-openapi.sh

# 前端样式门禁、国际化校验、单测/覆盖率、类型检查与生产构建
cd frontend && pnpm style:check
cd frontend && pnpm i18n:check
cd frontend && pnpm test
cd frontend && pnpm test:coverage
cd frontend && pnpm typecheck
cd frontend && pnpm build

# 一键启动 Docker Compose 演示环境（含 PG18 + Redis + API + Judge + Web）
./scripts/demo-up.sh

# 导入/幂等回填 33 道经典种子题库
API_URL=http://127.0.0.1:8080 python3 scripts/seed-problem-bank.py

# 全量自动化端到端验收（需 Compose 运行中）
bash scripts/full-compose-test.sh
```
