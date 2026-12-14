# HGOJ v3.21.0 实施清单

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 验收矩阵：[LAYOUT_ACCEPTANCE](LAYOUT_ACCEPTANCE.md) ｜ 上一版：[v3.20.0](../v3.20.0/PRD.md)

## Steps

- [x] 1. 补齐 v3.21.0 文档、版本号与验收矩阵
- [x] 2. 公共导航分组与 1320px 内容宽度
- [x] 3. 首页 hero、数据带与内容栅格压缩
- [x] 4. 题目详情 52/48 分栏与比例记忆
- [x] 5. 题目详情结果面板可拖拽高度
- [x] 6. 移动端抽屉、粘性操作与断点回归
- [x] 7. 跨主题人工截图矩阵与可访问性检查
- [x] 8. 发布说明、v3.22.0 占位与交接

---

## 1. 文档、版本号与验收矩阵

- [x] 补全 `docs/releases/v3.21.0/PRD.md`（背景、范围、决策、验收标准）。
- [x] 补全 `docs/releases/v3.21.0/DESIGN.md`（容器、导航、首页、题目详情、结果面板、移动端、可访问性）。
- [x] 按本清单展开 `docs/releases/v3.21.0/TASKS.md`。
- [x] 新增 `docs/releases/v3.21.0/LAYOUT_ACCEPTANCE.md` 人工截图矩阵。
- [x] 版本号统一到 `3.21.0`：
  - `backend/Cargo.toml` 的 `[workspace.package].version`
  - `frontend/package.json` 的 `version`
  - `backend/crates/api/src/openapi.rs` 的 `info(version = ...)`
  - `docs/openapi.json` 的 `info.version`（运行导出脚本）
- [x] 确认无后端契约、无迁移、无 OpenAPI 字段变更。

**验证**：`git diff --stat` 确认只涉及文档与版本号；`./scripts/export-openapi.sh` 重新导出后 `schema.d.ts` 无契约漂移。

**备注**：`backend/Cargo.lock` 随 workspace 版本号同步更新；`docs/openapi.json` 仅 `info.version` 变化。

## 2. 公共导航分组与 1320px 内容宽度

- [x] `frontend/src/styles/tokens.css`：`--content-max-width` 改为 `1320px`。
- [x] `frontend/src/layouts/PublicLayout.vue`：`.nav-inner` 使用 `var(--content-max-width)`。
- [x] 新增 `frontend/src/constants/publicNav.ts`：
  - `PUBLIC_NAV` 4 个主入口（中屏 / 移动端）。
  - `PUBLIC_NAV_FLAT` 7 个扁平入口（大屏）。
  - `isNavGroupActive(group, path)` / `isNavLinkActive(link, path)`。
  - `isNavPathActive(to, path)`。
- [x] `≥1280px` 桌面恢复 7 个扁平入口；`768–1279.98px` 使用 4 个主入口，题库 / 比赛使用 `el-dropdown`，社区 / 提交为普通链接。
- [x] 父项高亮、`aria-haspopup`、`aria-expanded`、`aria-current`。
- [x] 768–1023.98px 压缩导航间距，管理入口图标化，用户昵称按需隐藏。
- [x] 新增 `nav.community` 的 zh-CN / en-US 文案。
- [x] 补充 Escape 关闭下拉并返回焦点；移动端抽屉关闭后焦点回到触发按钮。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm i18n:check
pnpm test
pnpm typecheck
```

**备注**：1280 / 1440 截图显示 7 个扁平入口；1024 / 768 显示 4 个主入口。已验证 1024px 下拉打开、`aria-expanded=true`、Escape 关闭、焦点回到触发项；360px 抽屉打开焦点进入 `role=dialog`，关闭后回到「打开导航菜单」按钮。截图见 `LAYOUT_ACCEPTANCE.md`。

## 3. 首页 hero、数据带与内容栅格压缩

- [x] `HomeView.vue`：hero 右侧 `340px`，`<1280px` `320px`，`<1024px` 单列。
- [x] 无比赛数据时右侧保留「赛事聚焦」占位卡片（`暂无赛事` + `全部比赛`），避免桌面右栏塌陷。
- [x] hero 内边距压缩到 `space-5 / space-6`，窄屏继续压缩。
- [x] 数据带桌面 4 + 1；通过率格 `220px` / `<1280px` `200px`。
- [x] 统计格与通过率格 padding 压缩；`<1024px` 2 列 + 通过率整行；`<768px` 隐藏 `.stat-extra`。
- [x] 内容栅格 `1.9 / 1`，`<1280px` `1.7 / 1`，`<1024px` 单列。
- [x] 确认内容顺序与数据请求不变。
- [x] 检查 360px：hero 按钮换行、统计数字不溢出、公告标题省略号、图表不横向溢出。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：全量截图 + 自动溢出检测 0 横向溢出；360 / 768 / 1280 / 1440 代表性截图已人工查看。

## 4. 题目详情 52/48 分栏与比例记忆

- [x] 新增 `frontend/src/utils/problemLayout.ts`：
  - `SPLIT_RATIO_KEY`、`RESULT_HEIGHT_KEY`。
  - `clampSplitRatio`、`clampResultHeight`。
  - `readStoredNumber`、`writeStoredNumber`。
- [x] `ProblemDetailView.vue`：`leftRatio` 默认 52，初始化读取并 clamp 28–70。
- [x] 拖拽结束写回 `hgoj_problem_split_ratio`。
- [x] 分隔条增加 `role="separator"`、`aria-*`、`tabindex`、方向键 ±2%、Enter / Space 恢复 52%。
- [x] 拖拽改用 Pointer Events，按工作区宽度换算，避免移动端误触。
- [x] `ProblemStatementPanel.vue`：`width` 改为 `--split-left` CSS 变量，`:style` 只绑定变量。
- [x] `<1024px` 堆叠时隐藏分隔条、题面宽度 100%。
- [x] `EditorToolbar.vue`：桌面单行优先，`<768px` 右侧换行，提交按钮可见；1024–1279px 空间不足时隐藏「重置模板」，保留语言 / 字号 / 提交。
- [x] 编辑器高度改为 `min-height` + `clamp`。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：实测默认 52%，方向键 ×2 → 56%，刷新保留 56%，Enter 恢复 52%；向右拖 60px → 56.7% 并写入本地键。见 `LAYOUT_INTERACTION.json`。

## 5. 题目详情结果面板可拖拽高度

- [x] `SubmissionResultDrawer.vue`：默认高度 32%，范围 20–44%。
- [x] 初始化读取 `hgoj_problem_result_height`，拖拽结束 / 键盘调整后写回。
- [x] 顶部拖拽把手：`role="separator"`、`aria-orientation="horizontal"`、`aria-valuemin/max/now`、`tabindex="0"`。
- [x] 上下方向键调整 2%，Enter / Space 恢复 32%。
- [x] 桌面可拖拽；`<1024px` 隐藏把手，高度不超过 50vh。
- [x] 保留 Run / Submit 切换、状态、耗时 / 内存、查看详情、关闭。
- [x] 保留 TestcaseGrid、编译输出、运行输出与 `overflow-y: auto`。
- [x] 检查移动端键盘弹出时面板不遮挡粘性提交栏。

**验证**：

```bash
cd frontend
pnpm style:check
pnpm test
pnpm typecheck
pnpm build
```

**备注**：实测默认 32%，方向键 ×2 → 36%，刷新并重新打开仍为 36%，Enter 恢复 32%；向上拖 45px → 37.3% 并写入本地键。移动端实测高度 28.8%–35.6%（均 < 50vh），把手隐藏，粘性提交栏可见。

## 6. 移动端抽屉、粘性操作与断点回归

- [x] 移动端抽屉复用 `PUBLIC_NAV`，按 4 个主入口分组。
- [x] 抽屉宽度保持 `min(80vw, 320px)`，用户操作区在底部。
- [x] 首页 360px：hero 单列、统计 2 列、内容单列。
- [x] 题目详情 360px：题面 / 编辑器堆叠、结果面板内联、粘性提交栏可见。
- [x] 不新增全屏抽屉或底部导航栏。
- [x] 全站抽查 1320px 下题库 / 比赛列表、个人中心、后台不产生横向溢出。

**验证**：

```bash
cd frontend
pnpm test
pnpm typecheck
pnpm build
```

**备注**：1320px 下 `/problems`、`/contests`、`/ranklist`、`/lists`、`/discussions`、`/users/1` 均 0 横向溢出；`/profile/overview`、`/admin/problems` 未登录跳转 `/login`，列入待人工复核。见 `LAYOUT_SPOTCHECK_1320.json`。

## 7. 跨主题人工截图矩阵与可访问性检查

- [x] 按 `LAYOUT_ACCEPTANCE.md` 执行 5 主题 × 亮 / 暗 × 360 / 768 / 1024 / 1280 的首页与题目详情截图。
- [x] 1440 抽查经典、极客、纸感。
- [x] 检查横向溢出、文字截断、按钮换行、表格 / 图表、粘性栏、焦点环。
- [x] 键盘验证导航父项 / 下拉项、分栏分隔条、结果面板把手。
- [x] 验证移动端抽屉焦点进入与返回。
- [x] 记录未执行项与原因。

**验证**：`LAYOUT_ACCEPTANCE.md` 填写完成；无未解释的失败项。

**备注**：生成 149 张截图、196 条页面指标，横向溢出 0；人工目检 14 张代表性截图。全量截图逐张目检、1440px Solarized / Nord、真实移动设备、Safari / Firefox、登录态个人中心 / 后台列为待人工复核项，已在验收文档 §9 说明。

## 8. 发布说明、v3.22.0 占位与交接

- [x] 新增 `docs/releases/v3.21.0/RELEASE_NOTES.md`。
- [x] 新增 `docs/releases/v3.22.0/PRD.md`、`DESIGN.md`、`TASKS.md` 占位，明确列表 / 个人中心 / 后台范围。
- [x] 更新 `CHANGELOG.md` 与 `docs/releases/README.md`。
- [x] 全部 TASKS 勾选并记录验证结果。
- [x] 汇总未执行的人工验收项与后续动作。

**验证**：文档链接可达；版本总览表状态与版本号一致。

**备注**：`CHANGELOG.md` 新增 `[3.21.0] - 2026-12-14`；`docs/releases/README.md` 状态为「已实现（待发布）」；`AGENTS.md` 当前基线更新到 `v3.21.0`，下一版指向 `v3.22.0`。未执行项：全量 149 张截图逐张目检、1440px Solarized / Nord、真实移动设备、Safari / Firefox、登录态个人中心 / 后台 1320px 抽查。

---

## 约束

- 不新增每主题独立布局分支。
- 不修改已发布迁移；本期无 Schema 变更。
- 所有新增文案 zh-CN / en-US 同步，运行 `pnpm i18n:check`。
- 颜色只允许出现在 `tokens.css` 与 `styles/themes/*.css`。
- 每个阶段完成后勾选并记录验证结果。
- 遇到计划与代码冲突先停下说明，不自行改变已确认决策。
