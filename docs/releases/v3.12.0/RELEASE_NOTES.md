# HGOJ v3.12.0 发布说明 — 首页内容优化与导航文案调整

> **版本**：`v3.12.0`（MINOR）｜ **日期**：2026-12-03
> **需求文档**：[PRD](PRD.md) ｜ **技术设计**：[DESIGN](DESIGN.md) ｜ **实施清单**：[TASKS](TASKS.md)

---

## 1. 核心亮点

- **首页内容重构**：由「Hero + 4 个数字 + 公告 + 趋势」升级为三段式仪表盘——Hero + 赛事聚焦、数据概览（新增今日通过率）、最近提交、排名 Top 5（刷题 / 竞赛 Rating 切换）、最新公告、精选题单、近 7 日趋势。
- **新增聚合读接口** `GET /api/v1/stats/home`：一次返回概览、趋势、公告（5 条）、赛事聚焦、最近提交（10 条）、精选题单（3 个），首屏请求由 3 个降为 2 个（聚合 + 刷题排名），且不再传输比赛 `description_md`。
- **赛事聚焦**：后端按「进行中 → 最早未开始 → 最近结束」挑选一场比赛，前端展示状态、题数、评分制、Rated 标记与天/时/分倒计时（30s 刷新）。
- **排名预览**：前三名使用金/银/铜名次色，登录用户显示「我的排名」；Rating 榜首次切 Tab 才请求并复用 `RatingBadge` 段位色。
- **导航文案**：提交状态 → **提交**、排行榜 → **排名**（提交页 / 排名页标题与后台、个人资料交叉引用同步，中英一致）。

## 2. API 变更

| 类型 | 接口 | 说明 |
| --- | --- | --- |
| 新增 | `GET /api/v1/stats/home` | 匿名可读的首页聚合接口；字段 `overview` / `trend` / `announcements` / `spotlight` / `recent_submissions` / `featured_lists`；隐藏题、赛中脱敏、比赛与题单可见性全部复用既有逻辑 |

- 既有接口（`/stats/overview`、`/stats/submissions`、`/announcements`、`/submissions`、`/contests`、`/problem-lists`、`/ranklist/*`）**行为不变**，无破坏性变更。
- `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已通过 `scripts/export-openapi.sh` 重新生成。

## 3. 数据库与兼容性

- **无数据库迁移**（`migrations/` 无新增文件）。
- 可直接从 `v3.11.2` 升级；首页在聚合接口不可用时显示一次重试，Hero 与排名区域仍可用。

## 4. 升级步骤

1. 部署新版 API 与 Web 镜像（CI 发布流程不变）。
2. 打开首页确认：赛事聚焦、概览与通过率、最近提交、排名、公告、精选题单、趋势均按预期渲染。
3. 无需执行迁移命令，无需修改环境变量。

## 5. 验证记录

- **后端**：`cargo fmt --all`；`cargo check -p hgoj-api`；`cargo clippy -p hgoj-api --all-targets -- -D warnings`；`cargo test --workspace`（domain 30 + sandbox 3 + db 29 + api 10 全部通过）。
- **前端**：`pnpm i18n:check`（1500 静态键 / 1784 语言包键）；`pnpm typecheck`；`pnpm style:check`（0 error，静态内联样式 46/60）；`pnpm build` 通过。
- **真实链路**：以 demo 数据库导出数据启动本地 PostgreSQL/Redis，运行新 API（`127.0.0.1:18081`）与 `vite dev`（`5174`），浏览器验证 1440 / 1024 / 768 / 390 四档均无横向溢出；亮 / 暗主题正常；Rating Tab 懒加载正常。
- **安全口径**：临时将题 1 设为隐藏后，聚合接口的 `recent_submissions` 不再返回其提交，恢复后正常。
- 实现后截图：[亮色](demo/live-light.png) ｜ [暗色](demo/live-dark.png) ｜ [Rating Tab](demo/live-rating.png) ｜ [移动端 390](demo/live-mobile.png)（均来自本地演示数据）。

## 6. 已知限制

- 聚合接口为整包成功/失败：单个查询异常时首页数据区统一降级（Hero 与排名独立可用）；后续可加 10s 短缓存与字段级降级。
- 首页不自动轮询，最近提交为进入页面时的快照；实时化（SSE）列入后续迭代。
- 首页「今日通过率」由前端按概览数据计算，不新增响应字段。

## 7. 回滚

- 回滚前端即可恢复旧首页；后端新增路由与 schema 注册可单独移除，旧接口不受影响。
- 无数据迁移，无需数据库回滚。
