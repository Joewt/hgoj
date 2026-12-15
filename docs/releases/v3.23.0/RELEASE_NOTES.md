# HGOJ v3.23.0 发布说明

> **版本**：`v3.23.0`（MINOR） ｜ **日期**：2026-12-15 ｜ **状态**：已发布
> **需求**：[PRD](PRD.md) ｜ **设计**：[DESIGN](DESIGN.md) ｜ **清单**：[TASKS](TASKS.md) ｜ **验收**：[ACCEPTANCE](ACCEPTANCE.md)

---

## 1. 核心亮点

1. **教学班级与课程作业**：固定邀请码 + 邀请链接、CSV 名单预览与批量建号、班级级学号、协作者、作业分值、个人延期、按时 / 补交矩阵与 CSV 导出。
2. **赛中答疑**：公开 / 私密 Clarifications、赛中提问赛后只读、赛主 / Admin 答复、SSE 实时与轮询降级、站内通知与审计。
3. **虚拟参赛**：已结束比赛随时开局、15 分钟内可加入、多局并行、独立榜单；虚拟提交全链路不计。
4. **Subtask 部分分**：组内最小用例分 × 组分数、依赖拓扑、比赛分值归一化、提交详情与榜单下钻。
5. **测资在线管理与标程**：单文件编辑 / 删除、`If-Match` 目录哈希、行锁 + 原子写入、标程多份、异步造数据与 `.out` 写入；Teacher 建题权下放。
6. **题包导入**：统一预览 → apply，支持 Polygon / Hydro / HGOJ 包 / FPS；HTML 题面转 Markdown、Hydro subtasks 映射、checker 编译失败不启用 SPJ。

## 2. 升级步骤

1. **先升级 API**（或同批滚动升级 API 与**全部**判题节点）。新判题协议不向后兼容：
   - `SubmissionDispatchPayload` 新增 `scoring_mode` / `subtasks`；
   - `SubmissionJudgeOutcome` 新增 `score` / `score_max` / `subtasks`；
   - 新增 `DispatchTestdataRegen` / `TestdataRegenFinished`。
2. 运行迁移 `0021` – `0025`（启动时自动执行，均为增量、幂等）。
3. 确认生产 API 多副本共享同一测资卷，且文件系统支持同设备原子 `rename`。
4. 如需在线测资编辑，确保反向代理允许 `PUT` / `DELETE` 到 `/api/v1/admin/problems/*/testdata/files/*`，且请求体上限 ≥ 32 MiB。
5. 前端重新构建并部署（含新 `schema.d.ts`）。

## 3. Breaking Changes

| 变更 | 影响 | 处理 |
|---|---|---|
| 判题协议新增字段与消息 | 旧判题节点无法解析新任务 | API 与全部判题节点同批升级 |
| `JUDGE_OI_MODE` 行为变更 | 已设置该变量的部署计分模式由比赛 / 题目 payload 接管 | 保留一个版本兼容读取；发布说明建议移除该变量 |
| `PartiallyAccepted` | 新增 `judge_result` 值；所有按 `result == Accepted` 的统计保持“满分才 AC”语义 | 已有查询已复核；新增查询请使用 `score == score_max` 或 `result='accepted'` |
| 虚拟提交排除 | 依赖提交统计的报表需显式排除 `virtual_round_id` | 已按红线逐处落实；新增查询遵循 AGENTS.md 第 12 条 |
| Teacher 题目权限 | Teacher 可创建 / 编辑自己的题目；后台题目菜单对 Teacher 开放 | 仅 `created_by = me`；重判、用户、设置仍仅 Admin |

## 4. 迁移说明

- `0021_subtask_scoring.sql`：新增 `partially_accepted` 枚举值、`problem_subtasks`、`problem_subtask_cases`、`submissions.score/score_max/subtask_scores`。
- `0022_contest_clarifications.sql`：`contest_clarifications` 与两个索引。
- `0023_virtual_contest.sql`：`contest_virtual_rounds`、`contest_virtual_members`、`submissions.virtual_round_id` 与部分索引。
- `0024_class_homework.sql`：班级、成员、协作者、邀请链接、作业、延期、`submissions.homework_id`、`users.owning_class_id`。
- `0025_testdata_model_solutions.sql`：`problem_model_solutions`、`testdata_regen_jobs`、`submissions.testdata_sha256`。

## 5. 已知风险与缓解

1. **判题协议不向后兼容**：发布窗口内先升级 API / 同批升级全部节点；旧任务在队列中会被新节点识别。
2. **`JUDGE_OI_MODE`**：仅当 payload 无计分模式时回退；发布后建议删除该变量。
3. **测资多副本一致性**：文件在共享卷、元数据在 DB；使用行锁、`If-Match`、`.version` sidecar 与原子 rename；并发冲突返回 409。
4. **虚拟提交污染**：题目计数、用户状态、积分、查重、Rating、公开 Status、赛内 Tab、重判均已排除；集成测试锁定五项不变量。
5. **隐藏作业题例外**：仅班级成员可读，公开列表 / 统计 / 随机 / 题单 / 直读均验证非成员不可见。
6. **导入攻击面**：ZIP 条目数 / 解压总量 / 单文件上限、拒绝绝对路径与 `..`、HTML 转 Markdown 后仍走安全渲染。
7. **实测门禁与无补丁告警登记**：`cargo audit` 无 vulnerability 漏洞；1 条 `unmaintained` 警告（`RUSTSEC-2024-0449`，`unsafe-libyaml 0.2.11`，由 Hydro YAML 解析依赖 `serde_yaml_ng 0.10` 传递引入，仅在管理员/教师手动上传题包导入时调用，且入口已受 CSRF、角色权限与 ZIP 大小/条目上限约束；当前 Rust 生态暂无零 unsafe 替代，计划于 **2027-03** 复核替代 crate 或上游迁移）及 6 条 `yanked` 警告（来自 `serde` / `pin-project-lite` 传递依赖）；`pnpm audit --prod --audit-level moderate` 0 漏洞。

## 6. 验收摘要

- 后端：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace --lib`、db / api 集成测试（`--test-threads=1`）通过。
- 前端：`pnpm style:check`、`i18n:check`、`test`、`typecheck`、`build` 通过；`pnpm audit` 无生产依赖漏洞。
- 契约：`./scripts/export-openapi.sh` 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。
- 详细场景见 [ACCEPTANCE.md](ACCEPTANCE.md)。
