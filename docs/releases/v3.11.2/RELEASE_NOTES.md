# HGOJ v3.11.2 发布说明（Release Notes）

> **版本**：`v3.11.2` ｜ **发布日期**：2026-12-02 ｜ **类型**：PATCH（搜索缺陷修复）  
> **关联文档**：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md) ｜ [TASKS](TASKS.md)

---

## 1. 修复内容

1. **提交状态页搜不到用户**：`/status` 的“用户名”筛选原先只做精确用户名匹配（`u.username = $4::citext`），输入部分用户名或昵称返回空列表。现改为用户名 / 昵称的不区分大小写子串匹配，`GET /api/v1/submissions` 的 `username` 参数同步放宽并在 OpenAPI 中标注。
2. **搜索 `%` / `_` 命中全部数据**：关键词 pattern 统一通过 `hgoj_db::search::like_pattern` 转义 `\`、`%`、`_`，题目、用户、积分流水、评论、敏感词、比赛与提交检索均按字面量匹配。
3. **清空搜索不刷新**：`/admin/users` 与 `/status` 的搜索框在执行清除（✕）后立即按无关键词条件重新加载。
4. **搜索重复请求**：从第 N 页（N > 1）发起搜索时改为“重置页码 → 由分页 watcher 拉取”，管理端用户 / 题目 / 评论 / 积分流水、排行榜、题库列表与提交状态页各只发一次请求。
5. **榜单空态文案与人数**：比赛实时排行榜搜索或学校筛选无结果时展示“没有匹配的选手”，筛选生效时“正式选手共 N 人”改为筛选后的数量。

无数据库迁移；无破坏性 API 变更（仅 `username` 匹配语义放宽）。

## 2. 升级与迁移

- 直接覆盖升级，无需迁移脚本或人工数据修复。
- 若前端/后端分开部署，建议同版本一起发布：旧后端会把 `username` 当精确匹配，导致新前端的部分用户名搜索仍为空；旧前端不受新后端影响。
- `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已随版本重新生成。

## 3. 验证记录

```text
cargo fmt --all                                          OK
cargo clippy -p hgoj-db -p hgoj-api --all-targets -D warnings   OK
cargo test --workspace                                   40 passed / 0 failed
pnpm i18n:check                                          1462 静态键 / 1744 语言包键 通过
pnpm typecheck                                           OK
pnpm style:check                                         0 error / 46-60 静态内联样式
pnpm build                                               OK
```

本地浏览器（真实 Chrome，经 `vite dev` 代理到改动后的 API，数据来自本地 Compose 的 PG/Redis）：

| 场景 | 结果 |
| --- | --- |
| `/status` 输入 `stud` | 2 条（Student 2） |
| `/status` 输入 `Administrator`（昵称） | 8 条（admin） |
| `/status` 输入 `ZZZ-NOPE` | 0 条 |
| `/status` 点击 ✕ 清空 | 自动恢复全部 29 条（第 1 页 20 条） |
| 题库 API 搜索 `%` / `_` | 0 条（修复前分别返回 9 条） |
| 比赛榜单搜索无结果 | 显示“没有匹配的选手” |

## 4. 已知限制

- 本机验证环境无法访问 Docker Hub（`registry-1.docker.io` Bad Gateway），未能重建本地 Compose 镜像；`/status` 与搜索修复的线上生效依赖 CI/CD 部署（`Deploy Production` / `Deploy Demo`）或可联网环境执行 `docker compose up -d --build api web`。