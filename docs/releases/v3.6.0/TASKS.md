# HGOJ v3.6.0 分阶段实施清单（TASKS）

> **版本**：`v3.6.0` ｜ **状态**：已发布（2026-12-01）
> **建议分支**：`feat/v3.6.0-points-ledger`
> **需求文档**：[`PRD.md`](PRD.md) ｜ **技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)

---

## 阶段 0：版本规划与文档审阅
- [x] 创建 `docs/releases/v3.6.0/PRD.md`、`DESIGN.md`、`TASKS.md`
- [x] 在 `docs/releases/README.md` 与 `CHANGELOG.md`（`[Unreleased]`）登记 `v3.6.0` 规划条目
- [x] 审阅确认默认分值、每日上限、追回策略，并移除冗余邮箱二次校验门槛（统一由注册期 `site.email_verification_required` 控制）

## 阶段 1：数据库迁移与领域层纯规则引擎
- [x] 新增 `backend/migrations/0009_points_ledger.sql`：
  - 创建 `point_reason` 枚举
  - `users` 新增 `points_balance`、`lifetime_points`（带 `>= 0` 检查约束）
  - `contests` 新增 `points_granted_at`
  - 创建 `point_ledger` 不可变幂等账本表（`idempotency_key UNIQUE` + 3 个高频查询索引）
  - 幂等写入 `settings` 键 `site.points_config`
- [x] 新增 `backend/crates/domain/src/points.rs` 并在 `lib.rs` 导出：
  - 定义 `PointReason`、`PointsConfig`、`GrowthLevelInfo`、`PointsCapabilities`
  - 实现默认值、JSON 合并解析、`validate()`、`points_for_difficulty()`、`growth_level_for()`、`evaluate_capabilities()` 与 `UTC+8` 业务日边界辅助函数
  - 编写完整单元测试（覆盖等级边界、能力门控、配置校验与自然日切分）
- [x] 验证：`cd backend && cargo test -p hgoj-domain`

## 阶段 2：数据访问层账本原语与判题发分接入
- [x] 更新 `backend/crates/db/src/models.rs`、`users.rs`、`contests.rs`、`ranklist.rs`：
  - `UserRow` 新增 `points_balance`、`lifetime_points`
  - `ContestRow` 新增 `points_granted_at`
  - `PracticeRanklistItem` & `RatingRanklistItem` 补充 `lifetime_points`
- [x] 更新 `backend/crates/db/src/submissions.rs`：
  - `finish_submission` 在事务内检测并返回 `FinishedSubmissionMeta.newly_solved: bool`
- [x] 新增 `backend/crates/db/src/points.rs` 并在 `lib.rs` 导出：
  - `get_points_config` / `update_points_config`
  - `apply_ledger_entry_tx`（行锁 `users FOR UPDATE` + 幂等插入 + 余额/成长值同步更新）
  - `award_submission_ac_points`（公开题首 AC + 每日上限 + 每日首 AC 打卡 + 传统 OI 隐藏期静默防泄密）
  - `grant_contest_points`（正式非打星非 DQ 且有效得分选手的完赛与金银铜牌幂等发分）
  - `clawback_problem_ac_points`、`clawback_contest_points`、`admin_adjust_user_points`、`backfill_historical_ac_points`
  - `get_user_points_summary`、`list_user_point_ledger`、`admin_list_point_ledger`
- [x] 更新 `backend/crates/api/src/judge_hub.rs`：
  - `finish_submission` 成功后容错调用 `award_submission_ac_points`（异常仅 `warn!` 不阻塞判题主链路）
- [x] 验证：`cd backend && cargo check --workspace`

## 阶段 3：后端 REST API 与 OpenAPI 契约同步
- [x] 新增 `backend/crates/api/src/routes/points.rs`：
  - 本人接口：`GET /api/v1/points/me`、`GET /api/v1/points/ledger`
  - 管理接口（全部 `require_admin` + `verify_csrf`）：`GET/PATCH /api/v1/admin/points/config`、`GET /api/v1/admin/points/ledger`、`POST /api/v1/admin/points/adjust`、`POST /api/v1/admin/points/clawback/{problem,contest}`、`POST /api/v1/admin/points/backfill`、`POST /api/v1/admin/contests/{id}/grant-points`
- [x] 更新 `backend/crates/api/src/routes/auth.rs` 与 `extras.rs`：
  - `UserInfo` 补充 `points_balance`、`lifetime_points`
  - `PublicUserProfile` 补充 `lifetime_points`、`growth_level` 及仅本人/Admin 可见的 `points_balance`
- [x] 更新 `backend/crates/api/src/routes/mod.rs` 与 `openapi.rs` 注册全部新路由、Schema 与版本号 `3.6.0`
- [x] 导出 `docs/openapi.json` 并生成 `frontend/src/api/schema.d.ts`
- [x] 验证：`cd backend && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`（48/48 通过，0 告警）

## 阶段 4：前端积分管理后台与查重/比赛联动
- [x] 更新 `frontend/src/styles/theme.css`：新增积分币色与 7 级成长等级亮/暗双主题变量
- [x] 新增 `frontend/src/constants/pointsLevels.ts` 与 `frontend/src/components/GrowthLevelBadge.vue`
- [x] 更新 `frontend/src/api/client.ts` 导出新增积分类型别名
- [x] 新增 `frontend/src/views/admin/AdminPointsView.vue`（规则与风控配置 Tab、历史补发卡片、全站流水审计与手动调账弹窗）
- [x] 更新 `frontend/src/router/index.ts` 与 `frontend/src/layouts/AdminLayout.vue` 注册 `/admin/points`（仅 Admin）
- [x] 更新 `frontend/src/views/admin/AdminContestsView.vue`（仅 Admin 显示「发放积分 / 补发积分」按钮）
- [x] 更新 `frontend/src/views/admin/AdminPlagiarismView.vue`（仅 Admin 行尾新增「追回积分」快捷按钮与弹窗）

## 阶段 5：前端个人积分中心、排行榜徽章与双语国际化
- [x] 改造 `frontend/src/views/UserProfileView.vue`：
  - 顶部展示成长等级徽章、累计成长值及本人/Admin 可见的可用积分
  - 新增「我的积分与成长权益」卡片（升级进度、今日刷题上限进度、每日首 AC 打卡、未来社区权益解锁进度与分页个人流水明细表）
- [x] 更新 `frontend/src/layouts/PublicLayout.vue`（用户菜单轻量展示成长等级与可用积分）
- [x] 更新 `frontend/src/views/RanklistView.vue`（选手行旁轻量展示 `Lv.X` 成长等级徽章）
- [x] 新增 `frontend/src/i18n/locales/{zh-CN,en-US}/{points,adminPoints}.ts` 并注册，同步更新 `admin`、`adminContests`、`adminPlagiarism`、`errors`

## 阶段 6：全量验证、版本同步与发布归档
- [x] 后端验证：`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（48/48 通过）
- [x] 前端验证：`node scripts/check-i18n-keys.mjs`（1068 静态键 / 1287 语言包键编译无误）、`vue-tsc --noEmit`、`vite build` 全部通过
- [x] 同步版本号至 `3.6.0`（`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts`）
- [x] 编写 `docs/releases/v3.6.0/RELEASE_NOTES.md`，归档 `CHANGELOG.md`，更新 `docs/releases/README.md` 与 `AGENTS.md`
