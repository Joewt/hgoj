# HGOJ v3.23.0 实施清单

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 验收矩阵：[ACCEPTANCE](ACCEPTANCE.md) ｜ 上一版：[v3.22.0](../v3.22.0/TASKS.md)

## Steps

- [x] 0. 建立 v3.23.0 规格文档与版本登记（PRD / DESIGN / TASKS / CHANGELOG）
- [x] 1. 迁移 0021 + Subtask 计分（判题协议、runner、榜单、提交详情）
- [x] 2. 迁移 0022 + 赛中答疑（表、接口、SSE、通知、审计）
- [x] 3. 迁移 0023 + 虚拟参赛（共享开局、榜单、全链路隔离）
- [x] 4. 迁移 0024 + 班级/课程作业（建号、名单、作业、矩阵、导出）
- [x] 5. 迁移 0025 + 测资在线化（单文件编辑、标程、重造任务、Teacher 建题权）
- [x] 6. 题包导入（统一导入器 + Polygon / Hydro + FPS 修复）
- [x] 7. 门禁、验收与发版

---

## 0. 文档与版本登记

- [x] 创建 `docs/releases/v3.23.0/PRD.md`、`DESIGN.md`、`TASKS.md`、`ACCEPTANCE.md`。
- [x] `CHANGELOG.md` 的 `[Unreleased]` 登记本版规划条目。
- [x] `docs/releases/README.md` 版本总览表登记 `v3.23.0`。
- [x] 版本号在发版阶段统一到 `3.23.0`（后端 / 前端 / OpenAPI / 桌面端 5 处）。

## 1. 迁移 0021 + Subtask 计分

- [x] 新增 `backend/migrations/0021_subtask_scoring.sql`（枚举值、`problem_subtasks`、`problem_subtask_cases`、`submissions` 三列）。
- [x] `domain/judge_protocol.rs`：payload 增加 `scoring_mode` / `subtasks`，outcome 增加 `score` / `score_max` / `subtasks`；新增 `SubtaskSpec`、`SubtaskResult`。
- [x] `domain/types.rs`：`JudgeCaseDetail` 增加 `subtask / points / max_points`；`JudgeResult::PartiallyAccepted`。
- [x] `domain/scoreboard.rs`：OI 计分优先真实得分、回退 `pass_rate`。
- [x] `judge/runner.rs`：`score_subtasks` 替换 `aggregate_pass_rate`，依赖拓扑、组内最小分、早退条件。
- [x] `judge/testdata.rs`：优先 payload case 映射，前缀推断保留兼容。
- [x] `db/submissions.rs`：claim 组装子任务配置与比赛规则；finish 持久化新字段并以 `score == score_max` 判定 solved；rejudge 重置新字段与重算。
- [x] `db/problems.rs`：子任务 CRUD + 校验（分数和 > 0、依赖无环、用例全覆盖）。
- [x] `api/admin.rs`：`GET/PUT /admin/problems/{id}/subtasks`；测资响应带推断分组。
- [x] 前端：`TestcaseGrid`、`SubmissionDetailView`、`SubmissionResultDrawer`、`AdminProblemDataView`、榜单下钻；i18n 中英同步。
- [x] 测试：domain 拓扑 / 归一化；judge 组失败 / 依赖 / 部分分 / SPJ 0.6；db 部分分与重判降级；api 保存校验。

## 2. 迁移 0022 + 赛中答疑

- [x] 新增 `backend/migrations/0022_contest_clarifications.sql`。
- [x] `redis_bus.rs`：`contest_events` 通道、`contest_tx`、`publish_contest_event`。
- [x] `domain`：新增 `ContestEvent`。
- [x] SSE `GET /contests/{id}/clarifications/events`，按订阅者过滤私密事件。
- [x] `routes/clarifications.rs`：列表 / 提问 / 答复 / 改私密 / 撤回；限流与赛中校验。
- [x] `notifications` 答复通知与 `audit/registry.rs` 动作登记。
- [x] 前端：`ContestClarifications.vue`、`useContestClarifications.ts`、详情页 Tab、题面提问入口、errors 文案。
- [x] 测试：可见性矩阵、时间窗、限流、跨赛题目、SSE 不泄露。

## 3. 迁移 0023 + 虚拟参赛

- [x] 新增 `backend/migrations/0023_virtual_contest.sql`。
- [x] `ContestEffectiveWindow` 与 `evaluate` 窗口覆盖，改造全部时间判定点。
- [x] 隔离 11 处查询（提交创建 / 完成、积分与查重、正式榜、Rating、练习榜、查重、重判、公开 Status、赛内提交 Tab、AC 积分早退）。
- [x] 接口：开局 / 加入 / 局列表 / 局榜单（独立缓存键）。
- [x] 提交支持 `virtual_round_id` 与优先级 25，跳原赛窗口。
- [x] 虚拟局内拒绝题解与讨论写入，前端隐藏 Tab。
- [x] 前端：列表开局入口、详情虚拟角标与倒计时、题目详情带 id 提交；i18n。
- [x] 测试：虚拟提交五项不变量、共享开局、加入截止、多局并行。

## 4. 迁移 0024 + 班级/课程作业

- [x] 新增 `backend/migrations/0024_class_homework.sql`。
- [x] 班级路由与所有权判定（`owner_id = me` 或协作者）。
- [x] 建号：CSV 预览 + apply、命名空间用户名、一次性凭据、`owning_class_id`。
- [x] 入班：邀请码 / 邀请链接；移除成员、重置码、生成 / 吊销链接。
- [x] 作业 CRUD、题目分值排序、个人延期。
- [x] 提交带 `homework_id`：成员校验、按时 / 补交、`allow_late`。
- [x] 隐藏作业题受控读路径 + 非成员 404 + 公开读路径逐项验证；更新 `AGENTS.md`。
- [x] 矩阵与 CSV 导出（班级总表、作业明细，UTF-8 BOM 流式）。
- [x] 前端：`/admin/classes`、`/classes`、`/classes/:id`、导航入口、i18n `classes` / `homework`。
- [x] 测试：权限、按时 / 补交 / 延期 / 作业前 AC / 部分分、导出转义、建号冲突。

## 5. 迁移 0025 + 测资在线化与标程

- [x] 新增 `backend/migrations/0025_testdata_model_solutions.sql`。
- [x] 题目 CRUD 与测资 / SPJ / 子任务 / 标程 / 单文件 / 造数据 / 导入下放 `require_teacher_or_admin` + 所有权。
- [x] `GET/PUT/DELETE /admin/problems/{id}/testdata/files/{name}`：路径与符号链接拒绝、大小上限、`If-Match` 409。
- [x] 行锁写入算法 + `spawn_blocking`；`TestDataInfoResponse` 增加哈希与更新时间；内部下载以 `.version` sidecar 为准。
- [x] 标程 CRUD；重造任务表、`DispatchHint`、判题新消息、输出上限、apply 写 `.out`。
- [x] 前端：文件表操作、CodeMirror 纯文本模式、冲突重载、标程编辑与预览、旧数据重判提示；i18n。
- [x] 测试：穿越 / 符号链接 / 超大 / `If-Match` / 并发 / 哈希；任务回收；Teacher 仅操作自己的题。

## 6. 题包导入

- [x] 抽取 ZIP 安全读取共享模块；`NormalizedImport`；`persist_imported_problem`。
- [x] 修复 FPS 编译失败仍置 SPJ、包导入不编译 SPJ、元数据更新被忽略。
- [x] `import/preview` 与 `import/apply`（token 暂存、逐题事务与 staging、失败回滚）。
- [x] Polygon 解析（problem.xml、tests、checkers、solutions、files、HTML→Markdown）。
- [x] Hydro 解析（problem.yaml、problem_zh.md、testdata/config.yaml、additional_file、`.ans→.out`、subtasks 分值、标程）。
- [x] 新依赖 `quick-xml` 与维护中的 YAML crate（最新稳定版）；仓库提供 `testlib.h`。
- [x] 测试固件与断言：警告、题面转换、SPJ 失败不置标志、分值落库、zip-slip / 损坏包。

## 7. 门禁、验收与发版

- [x] `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib`。
- [x] db / api 集成测试（`--test-threads=1`）。
- [x] `pnpm style:check`、`i18n:check`、`test`、`typecheck`、`build`。
- [x] `./scripts/export-openapi.sh`；`cargo audit`、`pnpm audit`。
- [x] 补全 `ACCEPTANCE.md` 六个端到端场景记录。
- [x] 版本号同步 5 处；`CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md` 更新；编写 `RELEASE_NOTES.md`。
