# Changelog

本项目自 **HGOJ v3** 起遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) 规范，并采用 [语义化版本（SemVer 2.0.0）](https://semver.org/lang/zh-CN/) 管理版本演进。

> **历史版本说明**：早期 Go（Beego）+ MySQL + C 判题核心实现（`v1.0`、`v1.1`、`v2.0.0`）保留在对应历史 Git Tag 与 `v2` 分支中，本变更日志自全面重构的 **v3.0.0** 起正式记录。  
> 各版本完整需求文档（PRD）、技术设计文档与发布说明见 [`docs/releases/`](docs/releases/README.md)。

---

## [Unreleased]

（暂无规划条目）

---

## [3.4.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.4.0/PRD.md`](docs/releases/v3.4.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.4.0/DESIGN.md`](docs/releases/v3.4.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.4.0/RELEASE_NOTES.md`](docs/releases/v3.4.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0007_human_verification.sql`）**：在 `settings` 表幂等写入互斥人机验证策略键 `site.captcha_provider`（依据存量 `site.captcha_enabled` 推导初始值 `"none"` / `"image"`），并保持与既有 SQL 切换脚本的双向兼容。
- **Cloudflare Turnstile 服务端校验模块（`backend/crates/api/src/turnstile.rs`）**：
  - 通过环境变量加载 `TURNSTILE_SITE_KEY`、`TURNSTILE_SECRET_KEY`（回退 `TURNSTILE_SECRET`）、`TURNSTILE_ALLOWED_HOSTNAMES`（回退 `TURNSTILE_HOSTNAMES`）与可选 `TURNSTILE_VERIFY_URL`，密钥在 `Debug` 与日志中脱敏且永不入库/不出站。
  - 调用 Cloudflare Siteverify API（10s 超时，Fail-Closed），严格校验 `success === true`、接口专属 `action`（`login` / `register` / `email_code`）与可选前端 `hostname` 白名单，配套本地 Mock HTTP 单元测试。
- **互斥人机验证策略与认证闭环**：
  - 新增 `CaptchaProvider` 领域枚举（`none` | `image` | `turnstile`），扩展 `SiteSettings`（`captcha_provider`、`turnstile_configured`、`turnstile_site_key`）与 `PATCH /api/v1/admin/settings`（后端未配置密钥时拒绝切换为 `turnstile` 并返回 `400 turnstile_not_configured`）。
  - `POST /api/v1/auth/login`、`POST /api/v1/auth/register`、`POST /api/v1/auth/email-code` 均新增 `turnstile_token` 并接入统一 `verify_human_verification()` 校验；启用任一种人机验证时发送邮箱验证码必须先通过对应验证。
- **前端 Turnstile 组件、页面改造与双语支持**：
  - 新增按需懒加载组件 `frontend/src/components/TurnstileWidget.vue`，显式渲染、自动跟随 HGOJ 亮/暗双主题与中英文切换，支持错误重试与一次性 token 自动重置。
  - 升级 `LoginView.vue`、`RegisterView.vue`（开启邮箱验证且启用 Turnstile 时未通过验证前禁用发送邮箱验证码按钮）与 `AdminSettingsView.vue`（升级为「不启用 / 图形验证码 / Cloudflare Turnstile」三选一互斥单选组及未配置告警），同步 `zh-CN` / `en-US` 语言包及 3 个新错误码映射。
  - 更新 `deploy/docker-compose.{yml,prod.yml,demo-prod.yml}` 与 `deploy/.env.prod.example` 透传 `TURNSTILE_*` 环境变量。

### Changed
- **生产发版冒烟检查适配 Cloudflare WAF 托管质询**：`.github/workflows/deploy-prod.yml` 的 `verify` 步骤在探测 `/` 与 `/problems` 页面路由时，除 HTTP `200` 外将 `403` 且包含 `cf-mitigated: challenge` 响应头识别为预期防护状态。
- **版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步至 `3.4.0`。

---

## [3.3.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.3.0/PRD.md`](docs/releases/v3.3.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.3.0/DESIGN.md`](docs/releases/v3.3.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.3.0/RELEASE_NOTES.md`](docs/releases/v3.3.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0006_email_verification.sql`）**：`users` 新增 `email_verified` / `email_verified_at` 并一次性回填存量用户；`settings` 新增 `site.email_verification_required`（默认 `false`）；新增 `email_send_logs` 脱敏审计日志表与索引。
- **通用可扩展 `mail` 子模块与多通道路由**：
  - 抽象 `EmailProvider` Trait 与 `EmailRouter`（支持精确域名 > 最长通配后缀 > 默认通道路由与可降级错误链式自动切备）。
  - 内置通用异步 **SMTP** 通道（基于纯 Rust `lettre` + `rustls`，支持隐式 TLS 465 / STARTTLS 587 / 明文、`multipart/alternative` 中英文双语模板及 `SMTP_*` 环境变量零 JSON 快捷配置）。
  - 内置阿里云邮件推送 `SingleSendMail` HTTP API（`ACS3-HMAC-SHA256`）通道与本地开发兜底 `console` 日志通道。
- **邮箱验证码闭环与安全防刷**：
  - 新增 `POST /api/v1/auth/email-code` 与 Redis `EmailOtpStore`（6 位 `OsRng` 随机码、加盐 SHA-256 哈希、10 分钟 TTL、5 次试错作废、常数时间比对；60s 冷却 + 邮箱日限 5 次 + IP 每分钟 3 次/每日 20 次三层频控）。
  - 扩展 `POST /api/v1/auth/register`（支持 `email_code`，开启开关时强制校验并写入 `email_verified = true`；校验前先查用户名/邮箱冲突避免误耗有效 OTP）。
  - 新增 `GET /api/v1/admin/email-logs`（仅 Admin，分页筛选脱敏审计日志）并扩展 `SiteSettings`（`email_verification_required`、`mail_configured`）与 `PATCH /api/v1/admin/settings`。
- **前端交互与生产编排支持**：
  - 升级 `RegisterView.vue`（按开关动态展示邮箱验证码输入、60 秒倒计时按钮与图形验证码联动刷新）与 `AdminSettingsView.vue`（新增「注册需验证邮箱」开关与 `mail_configured` 告警提示），同步 `zh-CN` / `en-US` 双语及 5 个新错误码映射。
  - 更新 `deploy/docker-compose.{yml,prod.yml,demo-prod.yml}`、`deploy/.env.prod.example` 与 `deploy/mail.example.json`，完整支持 `SMTP_*`、`MAIL_CONFIG_PATH`、`MAIL_CONFIG_JSON` 与 `ALIYUN_DM_*` 环境变量透传及 `./mail:/etc/hgoj/mail:ro` 挂载。

### Changed
- **存量与教学账号默认已验证**：管理员批量生成比赛账号与 `hgoj-admin` 创建的管理员默认写入 `email_verified = true`。
- **版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 版本号同步至 `3.3.0`。

---

## [3.2.1] - 2026-11-30

> 缺陷修复版本：需求与技术方案沿用 [`v3.2.0`](docs/releases/v3.2.0/PRD.md) 与 [`v3.1.1`](docs/releases/v3.1.1/PRD.md)，按 PATCH 规范仅记录于本变更日志。

### Fixed
- **注册页邮箱输入框无法渲染导致注册接口报错**：`auth.register.emailPlaceholder` 中的未转义 `@`（`alice@example.edu`）被 `vue-i18n` 解析为 linked message 语法并在渲染期抛出 `Invalid linked format`，导致邮箱 `<el-input>` 渲染中断、提交时 `email` 为空；已改为字面量插值 `alice{'@'}example.edu`（`zh-CN` / `en-US` 同步修复）。
- **管理端批量重判页提交预览文案编译报错**：同步修复 `adminRejudge.preview.submissionMeta` 中未转义的 `@`（改为 `{nickname} ({'@'}{username}) · {language} · {time}`）。

### Changed
- **增强 `pnpm i18n:check` 语法编译门禁**：`frontend/scripts/check-i18n-keys.mjs` 在静态键覆盖率检查基础上，新增对 `zh-CN` / `en-US` 全部语言包文案的 `vue-i18n` 编译校验，防止未转义特殊字符（如 `@`）再次引发运行时渲染异常。
- **版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 版本号同步至 `3.2.1`；无数据库迁移、无 API 契约变更。

---

## [3.2.0] - 2026-11-30

> 需求文档：[`docs/releases/v3.2.0/PRD.md`](docs/releases/v3.2.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.2.0/DESIGN.md`](docs/releases/v3.2.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.2.0/RELEASE_NOTES.md`](docs/releases/v3.2.0/RELEASE_NOTES.md)

### Added
- **数据库搜索索引迁移（`0005_selector_search_indexes.sql`）**：为 `contests.title`、`users.nickname`、`users.username` 添加幂等 `pg_trgm` GIN 索引，支撑大数据量远程检索。
- **后端检索参数扩展**：
  - `GET /api/v1/admin/contests` 与 `GET /api/v1/contests` 新增可选 `q` 参数（支持 `#ID`/`CID` 精确匹配与标题模糊匹配，保持 Admin/Teacher 权限隔离）。
  - `GET /api/v1/submissions` 新增可选 `q` 参数（纯数字走主键 `s.id = $id` 快路径避免大表全扫，非数字匹配用户名/昵称/题目标题，保持隐藏题可见性红线）。
- **通用大数据量远程选择器组件**：新增 `composables/useRemoteSelect.ts` 与 `components/selectors/{ProblemSelector,ContestSelector,SubmissionSelector}.vue`，统一支持 `page_size=20` 远程分页、250ms 防抖、递增 `requestSeq` 防竞态、下拉底部「加载更多」、100 条渲染上限提示与 `cacheMap` 已选项回显。
- **重判防呆与预览**：`AdminRejudgeView` 按范围动态切换三类选择器，选中后展示目标详情摘要卡片，整题/整赛重判前增加二次确认框。

### Changed
- **管理端与关联页面升级**：`AdminContestsView`（编排赛题，支持防重与上下调序）、`AdminPlagiarismView`（比赛/题目筛选）、`ProblemListDetailView`（多选搜题 + 保留「批量粘贴 ID」模式）与公开端 `StatusView`（按题号/标题筛选题目）全面替换手工填 ID 输入。
- **i18n 与版本号同步**：同步补齐 `zh-CN` / `en-US` 双语键并通过 `pnpm i18n:check`；`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 版本号同步至 `3.2.0`。

### Fixed
- **教师访问代码查重页首次报 403**：`AdminPlagiarismView` 在 Teacher 角色挂载时改为先预加载自建比赛并默认选中首场（无比赛时显示友好空态），不再无参请求查重接口。

---

## [3.1.2] - 2026-11-30

> 缺陷修复版本：需求与技术方案沿用 [`v3.1.1`](docs/releases/v3.1.1/PRD.md)，按 PATCH 规范仅记录于本变更日志。

### Fixed
- **用户菜单「退出登录」显示为 `nav.logout`**：`nav` 命名空间缺失 `logout` 键导致未翻译文案直接透出；已补齐 `zh-CN`（退出登录）与 `en-US`（Sign out）。

### Added
- **i18n 键覆盖率检查**：新增 `frontend/scripts/check-i18n-keys.mjs`（`pnpm i18n:check`），静态扫描 `t()` / `$t()` / `labelKey` / `keypath` / `extractApiError` 使用的键并与 `zh-CN` 语言包比对；已接入 CI `frontend-and-contract`，防止同类「键名直接显示在页面上」的问题再次流入发布。

---

## [3.1.1] - 2026-11-30

> 需求文档：[`docs/releases/v3.1.1/PRD.md`](docs/releases/v3.1.1/PRD.md) ｜ 技术设计：[`docs/releases/v3.1.1/DESIGN.md`](docs/releases/v3.1.1/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.1.1/RELEASE_NOTES.md`](docs/releases/v3.1.1/RELEASE_NOTES.md)

### Added
- **国际化基础设施**：引入 `vue-i18n@11`（Composition 模式），新增语言注册表 `i18n/registry.ts`、语言状态 `stores/locale.ts`、标题同步 `i18n/title.ts`、日期/数字格式化 `i18n/datetime.ts` 与统一切换控件 `components/LocaleSwitcher.vue`。
- **中英双语语言包**：按业务域拆分 26 个命名空间（`common` / `nav` / `auth` / `home` / `problem` / `problemDetail` / `lists` / `contests` / `contestDetail` / `status` / `submission` / `profile` / `catalog` / `errors` 及 12 个 `admin*` 子域），`en-US` 由 `MessageSchema` 强制与 `zh-CN` 键结构一致。
- **全站页面覆盖**：公开端（首页、题库、题面、题单、比赛/榜单、提交状态、提交详情、个人中心、登录/注册/改密）与全部管理后台页面（题目与数据、分类标签、题单、比赛、用户、公告、查重、重判、判题集群、语言、站点设置）完成文案抽取。
- **Element Plus 与格式化**：`<el-config-provider :locale>` 随语言切换分页、日期选择、空状态等内置文案；时间展示统一为 `formatDateTime` / `formatDate` / `formatNumber` / `formatRelativeTime`。
- **API 错误本地化**：`extractApiError` 按后端 `error.code` 映射 `errors.codes.*`，未命中回退后端 `message`，覆盖 17 个稳定错误码。
- **内置分类英文展示**：`i18n/catalog.ts` + `useCatalogLabels` 对内置题库分区（`slug`）、标签大类与 38 个内置算法标签提供英文名称，管理员重命名后回退原文。
- **文档**：新增 `docs/releases/v3.1.1/PRD.md`、`DESIGN.md`、`TASKS.md`、`RELEASE_NOTES.md` 与 `frontend/src/i18n/CONVENTIONS.md`（新增语言操作手册）。

### Changed
- 语言切换即时生效、刷新保持，首次访问按 `localStorage` → 浏览器语言 → 简体中文优先级自动选择；`<html lang>` 与 `document.title` 随语言同步。
- 题库难度枚举改为 `labelKey`，由 `DifficultyBadge` 统一本地化；题库表格状态/难度列与排序下拉在英文下加宽，避免截断。
- `frontend/package.json`、`backend/Cargo.toml`、`openapi.rs` 版本号同步至 `3.1.1`；无数据库迁移、无 API 契约变更。

---

## [3.1.0] - 2026-11-29

> 需求文档：[`docs/releases/v3.1.0/PRD.md`](docs/releases/v3.1.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.1.0/DESIGN.md`](docs/releases/v3.1.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.1.0/RELEASE_NOTES.md`](docs/releases/v3.1.0/RELEASE_NOTES.md)

### Added
- **数据库迁移 (`0004_problem_taxonomy.sql`)**：
  - 新增题库分区（`problem_banks`，预置 `main` 主题库、`intro` 入门与课程、`contest` 竞赛真题）、两层扁平算法标签（`tags` / `problem_tags`，预置 7 大类 38 个标准标签）以及 `pg_trgm` 标题/来源模糊搜索索引。
  - 为 `problems` 新增 4 级稀疏整数难度（`0` 未评定 / `100` 入门 / `200` 简单 / `300` 中等 / `400` 困难）与 `bank_id` 外键，自动将存量题归入默认分区。
  - 新增统一题单模型（`problem_lists` / `problem_list_items`），统一承载官方精选专题（`official`）、课程题单（`course`）与个人收藏夹/自定义题单（`personal`）。
  - 新增用户做题状态聚合表（`user_problem_status`）并从历史 `submissions` 自动回填，在提交创建、判题完成与管理员重判全链路事务内保持强一致。
- **后端 REST API & OpenAPI (`v3.1.0`)**：
  - 升级 `GET /api/v1/problems` 支持分区、多选难度、多标签（AND/OR）、做题状态、题单、仅看收藏、关键词（题号/标题/来源）与多维排序。
  - 新增 `GET /api/v1/problems/random`、`GET /api/v1/problems/stats`、`GET /api/v1/problem-banks`、`GET /api/v1/tags`。
  - 新增统一题单 CRUD、题单条目增删与排序、快捷星标收藏（`POST/DELETE /api/v1/problems/{id}/favorite`）与题目所属题单查询（`GET /api/v1/problems/{id}/lists`）。
  - 新增管理端分区/标签 CRUD 与批量分类打标接口（`POST /api/v1/admin/problems/batch`，单次最多 200 题）。
- **前端刷题体验与后台管理**：
  - 对标 LeetCode 重构题库首页（`ProblemListView.vue`）：分区 Tabs、精选专题卡片、可折叠分组标签云、多维筛选与排序、URL Query 双向同步、随机一题、防剧透「隐藏标签」开关、收藏星标、右侧个人刷题进度仪表盘与我的题单侧栏。
  - 新增题单广场（`/lists`）与题单详情页（`/lists/:id`，支持章节分组与题序编排），增强题目详情页（难度徽章、分区胶囊、一键收藏、加入题单弹窗与防剧透算法标签）。
  - 升级管理端题目页（多维筛选、分类编辑与多选批量打标），新增分类与标签管理（`/admin/taxonomy`）与专题/课程题单管理（`/admin/problem-lists`）。
- **种子题库升级**：更新 `scripts/seed-problem-bank.py`，支持幂等回填 33 道经典题的分区、4 级难度与算法标签，并初始化 4 套官方精选专题题单。

---

## [3.0.0] - 2026-11-29

> 需求文档：[`docs/releases/v3.0.0/PRD.md`](docs/releases/v3.0.0/PRD.md) ｜ 发布说明：[`docs/releases/v3.0.0/RELEASE_NOTES.md`](docs/releases/v3.0.0/RELEASE_NOTES.md) ｜ 架构与规范：[`docs/v3-spec-api-rbac-ui.md`](docs/v3-spec-api-rbac-ui.md)

HGOJ 第三代绿色重构里程碑版本，全面迁移至 **Rust (`axum` + `sqlx`) + PostgreSQL 18 + Redis 7 + Vue 3 + TypeScript** 技术栈，彻底移除旧版 Go Web、MySQL 与历史安全债务，并引入原生 Linux 沙箱判题与分布式判题控制面。

### Added

#### 架构与核心业务
- **后端 API 服务（`hgoj-api`）**：基于 `axum 0.8` + `sqlx 0.8` + `utoipa` 实现完整 `/api/v1` REST API、自动生成 OpenAPI 文档（Scalar 交互式文档 `/api/docs`）与前端 TypeScript 契约类型。
- **安全认证与 RBAC**：HttpOnly Cookie Session、常数时间 CSRF 校验与同源 Origin 校验、Argon2id 密码哈希、图形验证码、强制改密流程，以及 `Guest / User / Teacher / Admin` 四级权限控制。
- **核心 OJ 闭环**：公开题库浏览与分栏刷题页（CodeMirror 6 + KaTeX Markdown）、多语言代码提交、SSE 实时判题进度与逐测试点结果推送、提交记录与个人主页、系统公告与全站提交趋势统计。

#### 判题引擎、沙箱与集群控制面
- **原生 Linux 沙箱（`hgoj-sandbox`）**：结合 `rlimit`、`seccomp`、`Landlock`、进程隔离与独立编译环境，支持 **C / C++ / Java / Python / Go** 5 种主流语言真机编译与判题，完整覆盖 AC/PE/WA/TLE/MLE/OLE/RE/CE/IE 全部裁决。
- **Special Judge 支持**：支持上传并沙箱编译 HUSTOJ 规范与 Testlib 规范 SPJ 程序，支持 Subtask 分组评测与 OI 部分分（`pass_rate`）。
- **解耦 WebSocket 判题控制面（`JudgeHub` + `hgoj-judge`）**：判题节点零数据库/Redis 凭证，通过动态 Bearer Token 接入 WebSocket 调度，采用测试数据 SHA256 校验的纯 HTTP 本地缓存同步与缓存亲和调度，并配备租约回收与多 API 副本 Redis Pub/Sub 协调。
- **后台判题集群监控面板**：实时展示在线节点状态、负载遥测、运行中任务与队列深度，支持节点 Drain（排空）、断开连接及访问令牌动态签发与吊销。

#### 教学、竞赛与题库运维
- **竞赛与考试模式**：支持公开赛/私有密码赛、ACM 罚时与 OI 部分分榜单、封榜（`freeze_minutes`）、隐藏他人提交（`hide_other_submissions`）、限定允许语言与 CSV 成绩导出，支持 Teacher 独立管理自建比赛。
- **在线自定义输入自测（Custom Runs）**：支持选手在题目页使用自定义样例在线试运行并实时查看标准输出、标准错误与编译信息。
- **SIM 代码查重（Plagiarism）**：自动对 AC 提交进行相似度检测，支持管理员与比赛教师按题目/比赛检索高相似度记录。
- **FPS 1.1 / 1.2 导入导出**：支持 Free Problem Set XML 批量导入题目、测试数据与 SPJ，以及单题导出。
- **批量运维工具**：支持管理员批量生成学生账号、按范围重判（单题/单提交/比赛）、测试数据 Zip Slip 安全校验上传与下载、站点设置与语言开关管理。
- **一键演示栈与经典种子题库**：提供 Docker Compose 一键演示脚本（`scripts/demo-up.sh`）、全量 E2E 自动化验收脚本（`scripts/full-compose-test.sh`）以及含 33 道经典算法题的种子脚本（`scripts/seed-problem-bank.py`）。

### Changed
- **数据库全面迁移至 PostgreSQL 18**：通过 `sqlx` 正式迁移（`0001_init.sql`、`0002_v12_features.sql`、`0003_judge_control_plane.sql`）管理 Schema，使用 `FOR UPDATE SKIP LOCKED` 实现可靠判题任务队列。
- **前端全面重构为 Vue 3 SPA**：采用 Vue 3 + Vite + Element Plus + Pinia，支持亮色/暗色主题切换与响应式布局。

### Breaking Changes
- **不兼容 v1 / v2 旧库与旧账号**：v3 采用全新 PostgreSQL Schema 与 Argon2id 密码体系，不支持从旧版 MySQL/MD5 原地直接升级，需全新部署或通过 FPS XML 迁移题目数据。
- **判题核心替换**：原 HUSTOJ C 版判题核心仅保留于 `oracle/` 目录用于测试环境差分一致性验证，不再参与生产构建与运行。