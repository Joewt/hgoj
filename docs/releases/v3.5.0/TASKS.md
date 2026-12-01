# HGOJ v3.5.0 分阶段实施清单（TASKS）

> **版本**：`v3.5.0` ｜ **状态**：开发完成（待合并与实机 Compose 验收）
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 创建 `docs/releases/v3.5.0/PRD.md`、`DESIGN.md`、`TASKS.md`
- [x] 确认封榜不亮牌与传统 OI 统一隐藏反馈，增补全站全局排行榜（刷题总榜/周期榜 + 竞赛 Rating 榜）完整设计
- [x] 在 `docs/releases/README.md` 与 `CHANGELOG.md`（`[Unreleased]`）登记 `v3.5.0` 规划条目
- [x] 审阅确认方案 A（`v3.5.0` 聚焦竞赛排名与全站榜，积分体系留作 `v3.6.0`）并进入编码

## 阶段 1：数据库迁移与领域层纯函数引擎（赛榜 + Rating）
- [x] 新增 `backend/migrations/0008_contest_ranking_rules.sql`
- [x] 扩展 `backend/crates/domain/src/types.rs`：`ScoringRule::Leetcode`
- [x] 新增 `backend/crates/domain/src/contest_rules.rs`（`ContestRuleConfig`、`ContestVisibilityState`、校验与单元测试）
- [x] 新增 `backend/crates/domain/src/scoreboard.rs`（纯函数排名引擎 + 多赛制/封榜/奖牌/打星/破平局单元测试）
- [x] 新增 `backend/crates/domain/src/rating.rs`（纯函数多人 Elo 算法 + 单元测试）
- [x] 验证：`cargo test -p hgoj-domain` 全部通过

## 阶段 2：数据访问层（赛榜 + 全局榜 + Rating 事务重算）与 Redis 缓存
- [x] 更新 `backend/crates/db/src/contests.rs`（规则配置、分值/气球、参赛者覆盖表、接入纯函数引擎与内存过滤）
- [x] 新增 `backend/crates/db/src/ranklist.rs`（全站刷题周期榜、Rating 榜、历史明细与事务时间轴重算）
- [x] 更新 `backend/crates/db/src/models.rs`、`settings.rs`、`users.rs`、`submissions.rs`
- [x] 更新 `backend/crates/api/src/redis_bus.rs`（赛榜/全站榜缓存失效 helper）

## 阶段 3：后端 REST API、防泄密脱敏守卫与 OpenAPI 同步
- [x] 更新 `backend/crates/api/src/routes/contests.rs`（规则配置、分值/气球、筛选导出、解榜/重封、打星/DQ、Rating 结算）
- [x] 新增 `backend/crates/api/src/routes/ranklist.rs`（`/api/v1/ranklist/{practice,rating}`、`/api/v1/users/{id}/rating-history`）
- [x] 更新 `backend/crates/api/src/routes/extras.rs`（个人主页全站排名与 Rating、`ranklist_exclude_staff` 站点开关）
- [x] 更新 `backend/crates/api/src/routes/submissions.rs` 与 `admin.rs`（封榜与传统 OI 脱敏守卫覆盖列表/详情/SSE、重判清缓存）
- [x] 更新 `backend/crates/api/src/routes/mod.rs` 与 `openapi.rs`，同步导出 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`

## 阶段 4：前端后台规则配置、赛题与站点设置改造
- [x] 更新 `frontend/src/styles/theme.css`（奖牌、封榜 `?`、OI 分数色阶、7 级 Rating 段位亮/暗双主题变量）
- [x] 新增 `frontend/src/constants/contestPresets.ts`、`components/RatingBadge.vue`、`components/RatingChart.vue`
- [x] 新增 `frontend/src/components/contest/ContestRuleEditor.vue` 与 `ContestParticipantsDialog.vue`
- [x] 改造 `frontend/src/views/admin/AdminContestsView.vue` 与 `AdminSettingsView.vue`

## 阶段 5：前端专业赛榜、全站全局排行榜与个人主页升级
- [x] 新增 `frontend/src/components/contest/ContestRuleSummaryBar.vue`、`ContestScoreboardTable.vue`、`ScoreboardCellDrawer.vue`
- [x] 改造 `frontend/src/views/ContestDetailView.vue`、`ContestsView.vue`、`StatusView.vue`、`SubmissionDetailView.vue`、`ResultBadge.vue`
- [x] 新增 `frontend/src/views/RanklistView.vue`，在 `router/index.ts` 与 `layouts/PublicLayout.vue` 注册 `/ranklist`
- [x] 改造 `frontend/src/views/UserProfileView.vue`（全站排名、Rating 段位徽章、SVG 走势图与参赛历史表）
- [x] 新增 `ranklist` 双语命名空间并同步补齐 `zh-CN` / `en-US` 全部受影响语言包

## 阶段 6：全量验证、版本同步与发布归档
- [x] 后端全量验证：`cargo clippy --workspace --all-targets -- -D warnings` 零告警、`cargo test --workspace` 全量通过
- [x] 前端全量验证：`pnpm i18n:check`、`vue-tsc --noEmit`、`vite build` 全部通过
- [x] 同步版本号至 `3.5.0`（`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts`）
- [x] 编写 `docs/releases/v3.5.0/RELEASE_NOTES.md`，归档 `CHANGELOG.md`，更新 `docs/releases/README.md` 与 `AGENTS.md`
- [ ] 可选：启动本地 Docker Compose 演示栈运行 `bash scripts/full-compose-test.sh` 做全链路实机 E2E 回归
