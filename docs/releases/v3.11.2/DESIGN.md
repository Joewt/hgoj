# HGOJ v3.11.2 技术设计（DESIGN）— 搜索可用性与健壮性

> **版本**：`v3.11.2` ｜ PATCH ｜ 关联：[PRD](PRD.md) ｜ [TASKS](TASKS.md) ｜ [RELEASE_NOTES](RELEASE_NOTES.md)

---

## 1. 根因

| # | 现象 | 根因 |
| --- | --- | --- |
| 1 | `/status` 搜部分用户名/昵称无结果 | `list_submissions` 中 `username` 走 `u.username = $4::citext` 精确匹配 |
| 2 | 搜 `%` / `_` 命中全部数据 | 8 处关键词直接用 `format!("%{}%", q)` 拼 ILIKE pattern，未转义 LIKE 元字符 |
| 3 | 管理端用户清空搜索不刷新 | 输入框 `clearable` 但未绑定 `@clear` |
| 4 | 搜索产生两次相同请求 | 先 `page = 1` 触发分页 watcher 请求，随后又显式 `fetch()` 一次 |
| 5 | 榜单搜索空态/人数误导 | 空态复用“暂无评测提交”，人数取未过滤的 `total_official_count` |

## 2. 后端改动

### 2.1 统一 LIKE pattern 构造（`hgoj_db::search::like_pattern`）

```rust
pub fn like_pattern(input: &str) -> String {
    let mut pattern = String::with_capacity(input.len() + 2);
    pattern.push('%');
    for ch in input.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}
```

PostgreSQL 的 `LIKE`/`ILIKE` 默认以反斜杠作为转义符，因此调用方无需追加 `ESCAPE` 子句。替换点：

| 模块 | 用途 |
| --- | --- |
| `db/src/problems.rs` | 题库列表 / 随机抽题的关键词（标题、来源） |
| `db/src/users.rs` | 管理端用户搜索（用户名 / 邮箱 / 昵称） |
| `db/src/points.rs` | 积分流水（用户名 / 昵称 / 备注） |
| `db/src/comments.rs` | 评论审核 / 敏感词库关键词 |
| `db/src/contests.rs` | 管理端比赛搜索（ID / 标题） |
| `db/src/submissions.rs` | 提交关键词（`q`）与用户名/昵称筛选 |

### 2.2 提交列表用户名/昵称模糊匹配

```diff
- AND ($4::text IS NULL OR u.username = $4::citext)
+ AND ($4::text IS NULL OR u.username::text ILIKE $4 OR u.nickname ILIKE $4)
```

计数查询与列表查询两处同步修改，绑定值由原始输入改为 `like_pattern(trim(username))`；空串保持不过滤。OpenAPI 为 `username` 补充语义说明，`docs/openapi.json` 与 `schema.d.ts` 由脚本重新生成。

## 3. 前端改动

### 3.1 清空即刷新

`StatusView.vue` 与 `AdminUsersView.vue` 的搜索输入补 `@clear`，占位文案改为“用户名 / 昵称”（新增 `status.filters.usernamePlaceholder`，zh/en 同步）。

### 3.2 搜索只发一次请求

统一改为“页码变化由 watcher 拉取，筛选动作只负责把页码重置为 1”：

```ts
function applySearch() {
  if (page.value === 1) {
    fetchList()
  } else {
    page.value = 1 // 由 watch(page, fetchList) 触发
  }
}
```

覆盖：管理端用户 / 题目 / 评论（队列与全站）/ 积分流水、排行榜练习榜与 Rating 榜、题库列表、提交状态页。

### 3.3 榜单空态与人数

`ContestScoreboardTable.vue` 新增 `hasResultFilter` / `emptyTitle` / `summaryCount`：有关键词或学校筛选时，空态显示 `contestDetail.scoreboard.emptyNoMatch`（没有匹配的选手 / No matching contestants），人数使用筛选后的 `rows.length`；无筛选时保持原“暂无评测提交”与 `total_official_count`。

## 4. 测试与门禁

- `hgoj-db` 新增 `like_pattern` 单元测试：普通文本、`%`、`_`、`\` 转义。
- 后端：`cargo fmt` / `cargo clippy -p hgoj-db -p hgoj-api --all-targets -- -D warnings` / `cargo test --workspace`。
- 前端：`pnpm i18n:check` / `pnpm typecheck` / `pnpm style:check` / `pnpm build`。
- 端到端：本地 Compose 数据的 PG/Redis 上以改动后的 API（18081）配合 `vite dev`（5174）经真实浏览器验证 `/status`、`/admin/users`、比赛榜单与通配符搜索。

## 5. 兼容与回滚

- 无数据库迁移；`username` 语义放宽不影响既有参数类型，回滚只需还原该参数与 pattern 构造。
- 前端改动均为局部函数与模板，回滚无状态。

## 6. 已知限制

- 本机验证环境无法从 Docker Hub 拉取基础镜像（`registry-1.docker.io` Bad Gateway），因此未能在本机重建 `api` / `web` 镜像；线上生效依赖 CI/CD 或可联网环境的镜像重建。