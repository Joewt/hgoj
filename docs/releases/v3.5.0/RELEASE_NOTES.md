# HGOJ v3.5.0 发布说明（Release Notes）

> **发布日期**：2026-12-01
> **版本类型**：MINOR（向下兼容的竞赛排名规则引擎、专业赛榜与全站全局排行榜升级）
> **配套文档**：[`PRD.md`](PRD.md) · [`DESIGN.md`](DESIGN.md) · [`TASKS.md`](TASKS.md)

---

## 核心亮点

### 1. 多赛制与可配置竞赛规则引擎
- **三大基础赛制**：在原有 `ACM` 与 `OI` 基础上新增 **`LeetCode` 积分计时赛制**（按单题自定义权重计分，完赛时间 = 最后一次 AC 用时 + 已 AC 题错次罚时之和）。
- **5 套一键预设模板**：管理端新建/编辑比赛提供 **ICPC/ACM 标准赛**、**LeetCode 周赛**、**IOI 实时部分分**、**传统 OI/CSP 考试** 与 **教学练习/零罚时** 5 套预设，选用后仍可展开高级面板细调：
  - 单次错误罚时（0–120 分钟）、罚时模型（累计 / 末次 AC + 罚时 / 无罚时）、计时精度（分钟截断 / 精确到秒 `HH:MM:SS`）；
  - 不计罚时的豁免裁决（默认 `CE` / `IE`，可自由勾选 `PE`、`RE` 等）；
  - 平局打破规则（严格共享并列排名 `1, 1, 3` 或 ICPC 末次 AC 时间破平局）；
  - OI 取分策略（最高分 `best` / 末次有效提交 `last`）与赛中统一隐藏测试反馈及榜单；
  - 金/银/铜奖牌线（按有效人数比例或固定名额，边界并列共享奖牌，封榜期间公开榜不提前亮牌）。
- **赛题权重与气球颜色**：编排赛题支持配置每题分值与 `#RRGGBB` 气球颜色，提供「一键填充 LeetCode 3/4/5/6」与「一键分配经典气球色」。

### 2. 完整封榜闭环、打星/DQ 与防旁路泄密
- **封榜 `?` 与手动解榜**：封榜后提交与评测中提交以 `?` 展示待揭晓次数；支持 `freeze_after_end`（赛后持续封榜直到现场一键手动解榜）及管理员「实时榜 / 封榜预览」双视角切换。
- **打星（`*`）与取消成绩（`DQ`）**：新增可选覆盖表 `contest_participants`（普通选手仍零门槛免报名），管理员/创建教师可在榜单行内或后台弹窗快速标记打星（不占正式名次与奖牌）与取消成绩（公开榜隐藏）。
- **防旁路泄密守卫**：封榜期间赛内与全站提交列表自动对他人封榜后提交结果脱敏；传统 OI 赛中隐藏反馈开启时，赛内提交、全站提交、提交详情与 SSE 推送统一隐藏测试点与裁决，赛后自动揭晓。

### 3. 专业赛榜交互与全站全局排行榜（`/ranklist`）
- **专业赛内排行榜**：新增规则摘要横幅与规则详情弹窗、「我的排名」置顶高亮条与一键定位、选手搜索、学校/学院筛选、仅看正式选手、自动刷新间隔、气球表头、题目通过率统计汇总行、点击单元格查看提交记录抽屉，以及包含奖牌/状态/精确时间的升级版 UTF-8 BOM CSV 导出。
- **全站刷题排行榜**：顶部导航新增「排行榜（`/ranklist`）」，支持 **总榜 / 今日 / 本周 / 本月 / 本年** 切换与 **按解题数 / 按难度加权分** 双排序，展示四级难度分布胶囊与通过率，严格过滤 `problems.is_visible = true` 与 `users.is_active = true`。
- **全站竞赛 Rating 体系**：支持管理员将正式比赛标记为 `is_rated`，赛后解榜一键触发单事务全时间轴 Elo 重算（7 级段位色标），并联动个人主页展示全站排名、段位徽章与轻量纯 SVG 竞赛 Rating 走势图及逐场历史。
- **性能与配置**：赛内榜单接入 Redis 3 秒短缓存、全站排行榜接入 15 秒短缓存（均支持写操作主动失效）；后台站点设置新增 `ranklist_exclude_staff` 开关。

---

## 升级与数据库迁移指引

1. 本版本新增幂等数据库迁移 [`backend/migrations/0008_contest_ranking_rules.sql`](../../../backend/migrations/0008_contest_ranking_rules.sql)，`hgoj-api` 启动时将自动在 PostgreSQL 咨询锁保护下执行：
   - 扩展 `scoring_rule` 枚举新增 `leetcode`；
   - `contests` 新增 `rule_config`、`unfrozen_at`、`is_rated`、`rating_calculated_at`；
   - `contest_problems` 新增 `score`（默认 `100`）、`balloon_color`；
   - 新增 `contest_participants` 与 `user_rating_history` 表；
   - `users` 新增 `rating`（默认 `1500`）、`max_rating`（默认 `1500`）、`rated_contest_count`（默认 `0`）；
   - 新增榜单复合索引并在 `settings` 表幂等写入 `site.ranklist_exclude_staff = false`。
2. **Breaking Changes**：无。所有存量比赛与既有 API 调用保持 100% 向下兼容。

---

## 验证记录
- **后端**：`cargo clippy --workspace --all-targets -- -D warnings` 零告警；`cargo test --workspace` 全量 44 项单元测试通过（含 `contest_rules`、`scoreboard`、`rating` 纯函数规则与边界测试）。
- **契约与前端**：OpenAPI `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已同步至 `3.5.0`；`node frontend/scripts/check-i18n-keys.mjs`（972 静态键、1178 双语键编译无误）、`vue-tsc --noEmit`、`vite build` 全部通过。
