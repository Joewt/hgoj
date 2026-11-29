# HGOJ v3.1.0 发布说明（Release Notes）

> **发布日期**：2026-11-29  
> **版本标签**：`v3.1.0`  
> **配套文档**：[`PRD.md`](PRD.md) · [`DESIGN.md`](DESIGN.md) · [`TASKS.md`](TASKS.md) ｜ **全局变更日志**：[`CHANGELOG.md`](../../../CHANGELOG.md)

---

## 1. 版本亮点

**HGOJ v3.1.0** 围绕高校日常刷题、课程实验与竞赛集训场景，完成了题库分类底座与 LeetCode 风格刷题体验的全面升级：

1. **正交四维分类模型与 4 级稀疏整数难度**：
   - 难度体系支持 **未评定 (`0`) / 入门 (`100`) / 简单 (`200`) / 中等 (`300`) / 困难 (`400`)**，预留无迁移插档空间并兼容 FPS 导入默认未评定兜底。
   - 彻底解耦 **题库分区（`problem_banks`）**、**两层扁平算法标签（`tags` / `problem_tags`）**、**统一题单（`problem_lists`）** 与 **原题来源（`source`）**。
2. **LeetCode 风格题库首页（`/problems`）**：
   - 顶部题库分区 Tab（主题库 / 入门与课程 / 竞赛真题）+ 精选专题题单卡片 + 按大类分组的可折叠标签云（带实时公开题数，支持 AND/OR 匹配）。
   - 多维筛选与排序（难度、做题状态、仅看收藏、题号/难度/通过率/提交数排序、URL Query 双向同步）、**随机一题**、**防剧透「隐藏标签」开关**，以及右侧 **个人刷题进度仪表盘** 与「我的收藏与题单」快捷入口。
3. **统一题单与个人收藏夹（`/lists`、`/lists/:id`）**：
   - 一套底层抽象同时承载 **官方精选专题（`official`）**、**课程题单（`course`）** 与 **个人收藏夹/自定义题单（`personal`）**；支持星标一键收藏、章节分组（`section_title`）、题序调整与题目详情页「加入题单」弹窗。
4. **高性能状态聚合与强一致性**：
   - 新增 `user_problem_status` 聚合表与 `pg_trgm` 模糊检索索引，在提交入队、判题完成与管理员重判（含 AC 降级为 WA）全链路事务内同步维护，确保状态筛选与进度统计毫秒级一致。
5. **管理后台效率升级**：
   - 题目管理支持多维筛选、单题编辑分区/难度/标签以及 **多选批量分类与打标**（单次最多 200 题）；新增 **分类与标签管理（`/admin/taxonomy`）** 与 **专题与课程题单管理（`/admin/problem-lists`）**。

---

## 2. 数据库迁移与升级指引

本版本向下兼容 `v3.0.0`，启动新版本 `hgoj-api` 时将通过 `sqlx` 自动执行幂等迁移：

- **`backend/migrations/0004_problem_taxonomy.sql`**：
  - 启用 `pg_trgm` 扩展，创建 `problem_banks`（预置 3 个分区）、`tags`（预置 7 大类 38 个标签）、`problem_tags`、`problem_lists`、`problem_list_items`、`user_problem_status`。
  - 扩展 `problems.difficulty` 与 `problems.bank_id`，自动将历史题目归入默认 `main` 主题库，并将历史 `submissions` 聚合回填至 `user_problem_status`。

### 存量 33 道经典种子题一键回填

对于已部署的 `v3.0.0` 实例，升级镜像并启动后，重新执行幂等种子脚本即可自动为现有 33 道经典题补齐分区、4 级难度、算法标签并创建 4 套官方精选专题题单：

```bash
API_URL=http://127.0.0.1:8080 python3 scripts/seed-problem-bank.py
```

---

## 3. 工程验收状态

- `cargo test --workspace`：后端 5 个 crate 编译与全部单元测试通过（含难度解析与编码测试）。
- OpenAPI 契约：`docs/openapi.json`（version `3.1.0`）与 `frontend/src/api/schema.d.ts` 已同步生成。
- 前端构建：`vue-tsc --noEmit` 与 `vite build` 零报错通过。
- 种子映射校验：`scripts/seed-problem-bank.py` 全部 33 道题与 4 套精选专题映射 100% 校验一致。
