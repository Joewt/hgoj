# HGOJ v3.23.0 验收矩阵

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 实施清单：[TASKS](TASKS.md)

本矩阵覆盖六个能力域。每项需在合并前由自动化测试或人工验收留痕；未执行项必须写明原因。

## 1. Subtask 部分分与依赖

| 场景 | 期望 | 验证方式 |
|---|---|---|
| 组内一题 WA、一题 AC | 组得分 = 组内最小用例分 × 组分数 | judge 单测 / 回归 |
| 无依赖、两组各 30 / 70 分 | 总分 = 两组得分之和，`score_max = 100` | judge 单测 |
| `sub2` 依赖 `sub1`，`sub1` 未满分 | `sub2` 不执行，计 0 | judge 单测 |
| SPJ 返回 0.6 | 该用例计 0.6，参与组内最小分 | judge 回归 |
| `0 < score < score_max` | `result = partially_accepted`，不计 `accepted_count`、不置 solved | db 集成 |
| 重判从满分降为部分分 | `accepted_count` 与 `user_problem_status` 正确降级 | db 集成 |
| 比赛 OI 榜 | 得分按 `contest_problems.score` 比例归一化 | domain / api 单测 |
| 保存配置有环 / 有未归属 `.in` | 返回校验错误，不落库 | api 集成 |
| `.version` / 旧提交 | `judge_detail` 无新字段仍可反序列化 | domain 单测 |

## 2. 答疑私密与广播

| 场景 | 期望 |
|---|---|
| 赛中公开提问 | 所有有赛访问权用户可见，SSE 广播 |
| 赛中私密提问 | 仅提问者与管理团队可见，SSE 逐订阅者过滤 |
| 赛后列表 | 只读；提问 / 撤回返回 `clarification_closed` |
| 他人私密条目 | 列表不含，直接访问 404 / 无权 |
| 管理者答复 | 写通知、落审计、SSE 更新 |
| 限流 | 第 6 次 / 60 秒返回 429 |
| 跨赛题目 | 拒绝 |
| 未登录订阅 SSE | 401 |

## 3. 虚拟赛隔离

| 不变量 | 期望 |
|---|---|
| `problems.submission_count / accepted_count` | 虚拟提交前后不变 |
| `user_problem_status` | 不变 |
| 积分账本 / AC 积分 | 无新记录 |
| Rating 重放 / 正式榜单 / 练习榜 | 不变 |
| 公开 Status / 赛内提交 Tab | 不含虚拟提交 |
| 查重候选与结果 | 不含虚拟提交 |
| 比赛重判 / 题目重判 | 跳过虚拟提交 |
| 共享开局 | 他人可在 15 分钟内加入同一局，结束时刻一致 |
| 加入截止 | 超过 15 分钟拒绝 |
| 多局并行 | 各自榜单互不串联 |
| 局内环境 | 答疑 / 讨论关闭；题解锁定；他人提交隐藏 |

## 4. 班级作业与导出

| 场景 | 期望 |
|---|---|
| 非成员访问隐藏作业题 | 404（题库列表 / 题单 / 随机题 / 提交列表均不可见） |
| 成员访问隐藏作业题 | 可读、可提交 |
| 协作者 | 与创建者等价，操作落审计 |
| 按时提交 | 计入按时得分 |
| 超时且 `allow_late=false` | 拒绝 |
| 超时且允许补交 | 标「补交」，总表单独成列，不计总分 |
| 个人延期 | 延期内的提交不标补交 |
| 作业开始前已 AC | 不计入作业完成 |
| 部分分题 | 按得分折算作业分 |
| CSV 导出 | UTF-8 BOM、列稳定、逗号 / 引号 / 换行正确转义、缺考学生有行 |
| 建号 | 命名空间冲突 / 重复学号被拒；凭据仅返回一次 |

## 5. 测资单文件与造数据

| 场景 | 期望 |
|---|---|
| 路径穿越 / NUL / 子目录 | 400 |
| 符号链接 / 非普通文件 | 400 |
| 单文件 > 32 MiB / 总量 > 256 MiB | 413 / 400 |
| `If-Match` 不匹配 | 409，不覆盖 |
| 并发写同一文件 | 一把行锁串行化，后者 409 |
| 写入成功 | 文件内容、目录哈希、DB 元数据一致 |
| 标程编译失败 | 不覆盖原 `.out`，返回错误 |
| 造数据完成前 | 只预览，不写 `.out` |
| apply 后 | `.out` 与哈希更新，受影响提交数可查询 |
| 测资变更 | 返回「N 条提交基于旧数据」，不自动重判 |
| Teacher 操作他人题目 | 403 |
| Teacher 操作自己的题目 | 允许 |

## 6. Polygon / Hydro 导入

| 场景 | 期望 |
|---|---|
| 最小 Polygon 包 | 题面、样例、限制、测资、checker、标程落库 |
| Polygon HTML 题面 | 转 Markdown，公式保留 LaTeX |
| 含 validator / interactor / 文件 IO | 跳过并列出警告，不阻断 |
| checker 编译失败 | 不置 `is_special_judge`，返回警告 |
| Hydro 包 | `problem.yaml` / 中文题面 / 测资 / subtasks 分值 / 标程正确映射 |
| `.ans` 文件 | 转为 `.out` |
| 损坏 XML / YAML | 预览报错，不落库 |
| zip-slip / 压缩炸弹 / 超大文件 | 拒绝并报告 |
| apply 中途失败 | 该题回滚，已成功题保留，结果页列明 |
| 重复 stem | 拒绝 |

## 7. 门禁记录

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 通过 |
| `cargo test --workspace --lib` | 通过 |
| db 集成测试（10 项，`--test-threads=1`） | 通过 |
| api 集成测试（20 项，`--test-threads=1`） | 通过 |
| `pnpm style:check` / `i18n:check` / `test` / `typecheck` / `build` | 通过 |
| `./scripts/export-openapi.sh` | 通过，`docs/openapi.json` 与 `schema.d.ts` 已更新 |
| `cargo audit` | 通过（0 vulnerability；1 条 `RUSTSEC-2024-0449` `unsafe-libyaml` unmaintained 已在 `RELEASE_NOTES.md` 登记风险/影响面/2027-03 复核时间，另有 6 条传递依赖 yanked 警告） |
| `pnpm audit --prod --audit-level moderate` | 通过，0 漏洞 |
