# HGOJ v3.11.2 实施清单（TASKS）

> **版本**：`v3.11.2` ｜ PATCH

## 阶段一：搜索缺陷修复

- [x] 新增 `hgoj_db::search::like_pattern`（转义 `\% _`）与单元测试
- [x] 替换题目 / 用户 / 积分流水 / 评论 / 敏感词 / 比赛 / 提交 共 8 处 pattern 构造
- [x] `GET /api/v1/submissions` 的 `username` 改为用户名 / 昵称 `ILIKE` 子串匹配（计数 + 列表两处）
- [x] OpenAPI 补充 `username` 语义说明
- [x] `/status` 占位改为“用户名 / 昵称”，补 `@clear` 刷新（zh / en 文案同步）
- [x] `/admin/users` 搜索框补 `@clear` 刷新
- [x] 管理端用户 / 题目 / 评论 / 积分流水、排行榜、题库列表、提交状态页搜索收敛为单次请求
- [x] 比赛榜单搜索空态改为“没有匹配的选手”，人数随筛选变化（zh / en）

## 阶段二：发布准备

- [x] 版本号 3.11.2（`Cargo.toml` / `package.json` / `openapi.rs`）
- [x] `scripts/export-openapi.sh` 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] `CHANGELOG.md` 归档到 `[3.11.2] - 2026-12-02`
- [x] 编写 `PRD.md` / `DESIGN.md` / `TASKS.md` / `RELEASE_NOTES.md`
- [x] 更新 `docs/releases/README.md` 版本总览与 `AGENTS.md` 当前基线

## 阶段三：验收

- [x] 后端：`cargo fmt` / `cargo clippy -p hgoj-db -p hgoj-api --all-targets -- -D warnings` / `cargo test --workspace`
- [x] 前端：`pnpm i18n:check` / `pnpm typecheck` / `pnpm style:check` / `pnpm build`
- [x] 本地真实浏览器验证 `/status` 模糊搜索、清空刷新、榜单空态与通配符检索
- [ ] 生产部署成功且线上返回 `3.11.2`
- [ ] 演示部署成功且 demo 返回 `3.11.2`