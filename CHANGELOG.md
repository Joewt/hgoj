# Changelog

本项目自 **HGOJ v3** 起遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) 规范，并采用 [语义化版本（SemVer 2.0.0）](https://semver.org/lang/zh-CN/) 管理版本演进。

> **历史版本说明**：早期 Go（Beego）+ MySQL + C 判题核心实现（`v1.0`、`v1.1`、`v2.0.0`）保留在对应历史 Git Tag 与 `v2` 分支中，本变更日志自全面重构的 **v3.0.0** 起正式记录。  
> 各版本完整需求文档（PRD）、技术设计文档与发布说明见 [`docs/releases/`](docs/releases/README.md)。

---

## [Unreleased]

### Planned
- 后续 TODO 候选：
  - **社区与国际化**：悬赏问答 / 积分商店、后端 `Accept-Language` 服务端文案本地化。
  - **教学跟进**：班级作业手工调分、课程表、赛中裁判指派。
  - **题面图床 / 图库**：图片上传、存储托管（本地持久化卷 / 对象存储）与后台图库管理。
- 工程跟进：TypeScript 7 跟进（待 `vue-tsc` 适配 `typescript/lib/tsc` 变更）；judge 镜像瘦身与 `ghcr.hgoj.ac` pull-through 缓存；桌面端商业签名公证与三平台实机验收。

---

## [3.23.0] - 2026-12-15

> 需求文档：[docs/releases/v3.23.0/PRD.md](docs/releases/v3.23.0/PRD.md) ｜ 技术设计：[docs/releases/v3.23.0/DESIGN.md](docs/releases/v3.23.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.23.0/TASKS.md](docs/releases/v3.23.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.23.0/RELEASE_NOTES.md](docs/releases/v3.23.0/RELEASE_NOTES.md) ｜ 验收矩阵：[docs/releases/v3.23.0/ACCEPTANCE.md](docs/releases/v3.23.0/ACCEPTANCE.md)

### Added

- **班级与课程作业**：`/admin/classes` 教师端与学生端 `/classes`；固定邀请码 + 邀请链接、CSV 名单预览 / 批量建号（`{slug}_{学号}`、一次性凭据、强制改密）、协作者、作业与题目分值、个人延期、按时 / 补交矩阵、UTF-8 BOM CSV 导出。
- **赛中答疑（Clarifications）**：比赛详情新增答疑 Tab、Markdown + 图片、公开 / 私密、赛中提问赛后只读、Admin / 赛主答复、站内通知、SSE `contest_events` 实时通道（私密事件逐订阅者过滤）与轮询降级。
- **虚拟参赛**：已结束比赛可开局、15 分钟内可加入、多局并行、独立公开榜单（`hgoj:vscoreboard:{round_id}`）；局内关闭答疑 / 讨论、锁定题解、隐藏他人提交。
- **Subtask 部分分**：`problem_subtasks` / `problem_subtask_cases`、组内最小用例分 × 组分数、依赖拓扑、按比赛分值归一化、`partially_accepted`、提交详情 / 结果抽屉 / 榜单下钻与后台子任务编辑器。
- **测资在线管理**：单文件 `.in/.out` 编辑 / 删除、`If-Match` 目录哈希 + 行锁 + 原子写入、32 MiB / 256 MiB 上限、`.version` sidecar；标程按 tag 多份与主标程；异步造数据任务（预览后写 `.out`）；Teacher 建题权下放（仅本人 `created_by`）。
- **题包导入**：统一「预览 → apply」导入 Polygon / Hydro / HGOJ 包 / FPS；Polygon HTML 题面转 Markdown、Hydro cases/subtasks 映射与 `std.*` 标程；validator / interactor / 文件 IO 跳过并警告；修复 FPS / 包导入 checker 编译失败仍启用 SPJ 的缺陷。
- 新依赖 `quick-xml 0.42` 与 `serde_yaml_ng 0.10`。

### Changed

- 判题协议新增 `scoring_mode` / `subtasks` / `score` / `score_max` / `subtask_scores`，新增造数据任务消息；`JUDGE_OI_MODE` 仅在没有 payload 计分模式时作为兼容回退。
- `result == Accepted` 的语义保持不变（满分才 AC）；新增 `partially_accepted` 用于展示部分分。
- 虚拟提交从题目计数、`user_problem_status`、积分、查重、Rating、正式 / 练习榜、公开 Status、赛内提交 Tab 与重判中全部排除。
- `TestDataInfoResponse` 新增 `testdata_sha256` / `data_updated_at` / `inferred_subtasks` / `stale_submissions`。

### Migrations

- `0021_subtask_scoring.sql`、`0022_contest_clarifications.sql`、`0023_virtual_contest.sql`、`0024_class_homework.sql`、`0025_testdata_model_solutions.sql`。

### Breaking Changes

- 判题协议不向后兼容：API 与全部判题节点必须同批升级（先升级 API，或同批滚动）。
- 已显式设置 `JUDGE_OI_MODE` 的部署升级后以比赛 / 题目 payload 为准；该环境变量只保留一个版本的回退读取。

### Notes

- 无历史迁移修改；`schema.d.ts` 仅由 `./scripts/export-openapi.sh` 生成。
- 测资多副本依赖共享卷与原子 rename；文件与 DB 元数据以行锁 + 哈希 + `.version` sidecar 保持一致。

---

## [3.22.0] - 2026-12-14

> 需求文档：[docs/releases/v3.22.0/PRD.md](docs/releases/v3.22.0/PRD.md) ｜ 技术设计：[docs/releases/v3.22.0/DESIGN.md](docs/releases/v3.22.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.22.0/TASKS.md](docs/releases/v3.22.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.22.0/RELEASE_NOTES.md](docs/releases/v3.22.0/RELEASE_NOTES.md) ｜ 验收矩阵：[docs/releases/v3.22.0/LAYOUT_ACCEPTANCE.md](docs/releases/v3.22.0/LAYOUT_ACCEPTANCE.md)

### Changed

- **题库列表**：桌面筛选工具条粘在顶部导航下方（`top: var(--nav-height)`）；右侧统计栏可展开 / 折叠并写入 `hgoj_problem_sidebar_collapsed`，`≥1280px` 默认展开、`1024–1279.98px` 默认折叠；`<1024px` 隐藏切换按钮并将统计栏放回表格下方；折叠只改变栅格列定义，不重建表格。
- **题库移动端**：`<768px` 隐藏桌面筛选条，新增「筛选」按钮（带已选条件数量）打开 `el-drawer`；抽屉复用同一套筛选组件与状态，底部固定「清空全部 / 应用筛选」，应用后关闭并回到第 1 页；Escape 关闭并归还焦点。
- **比赛列表**：标题列 `min-width` 220 → 260，分页内边距改用 `--space-*` 令牌；保持全宽表格、列优先级、行内状态标签与右下分页；不加状态 Tabs、不加搜索框。
- **个人中心**：`--center-aside-width` 240 → 220px，内容区变宽；1024 / 768 以下沿用 200px 与单列横向 tabs。
- **用户主页**：`--profile-aside-width` 296 → 280px，栅格间距 32 → 24px；1024 / 768 以下沿用既有响应式规则。
- **管理后台**：`PageHeader` 新增 `sticky`；12 个手写 `.top-bar` 页面与站点设置页统一为 `PageHeader`，11 个列表页页头粘性、`<1024px` 偏移 `--nav-height`；删除各页重复 `.top-bar / .title / .sub` 样式；`.admin-content` 改为 `overflow-x: clip` 以支持 sticky。
- **后台表单与表格**：设置页表单最大宽 880 → 960px；比赛 / 题目分页内边距改令牌；用户管理筛选条改为可换行布局，修复 1280px 下按钮溢出卡片；表格密度保持 Element Plus 默认。

### Added

- `frontend/src/views/problems/ProblemFilterDrawer.vue`（移动端筛选抽屉）。
- `frontend/src/utils/problemLayout.ts` 新增统计栏折叠 helper（`SIDEBAR_COLLAPSED_KEY` / `defaultSidebarCollapsed` / `readSidebarCollapsed` / `writeSidebarCollapsed`）。
- 文案 `problem.sidebar.showStats / hideStats`、`problem.filters.openFilters / drawerTitle / applyFilters` 中英文同步。
- `docs/releases/v3.22.0/LAYOUT_ACCEPTANCE.md` 与代表性截图。

### Notes

- 无数据库迁移、无 Breaking Change、无新增前后端运行时依赖、无 OpenAPI 字段变更。
- 未新增主题、未修改 `styles/themes/*.css` 颜色；经典主题只发生布局变化。
- 5 主题 × 亮 / 暗 × 360 / 768 / 1024 / 1280 + 1440 抽查全部 0 横向溢出；详细记录与未执行项见验收矩阵。

---

## [3.21.0] - 2026-12-14

> 需求文档：[docs/releases/v3.21.0/PRD.md](docs/releases/v3.21.0/PRD.md) ｜ 技术设计：[docs/releases/v3.21.0/DESIGN.md](docs/releases/v3.21.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.21.0/TASKS.md](docs/releases/v3.21.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.21.0/RELEASE_NOTES.md](docs/releases/v3.21.0/RELEASE_NOTES.md) ｜ 验收矩阵：[docs/releases/v3.21.0/LAYOUT_ACCEPTANCE.md](docs/releases/v3.21.0/LAYOUT_ACCEPTANCE.md)

### Changed

- **全局内容宽度**：`--content-max-width` 从 `1240px` 提升到 `1320px`，顶部导航 `.nav-inner` 与 `.page-container` 对齐；题库 / 比赛列表、个人中心、后台同步变宽，本期只做不溢出抽查。
- **顶部导航**：响应式三档——`≥1280px` 恢复 7 个扁平入口（首页 / 题库 / 题单 / 比赛 / 讨论 / 排名 / 提交）；`768–1279.98px` 收为 4 个主入口（题库 / 比赛 / 社区 / 提交），题库展开题库 / 题单，比赛展开比赛 / 排名；`<768px` 抽屉按组展示。新增点击下拉、父项高亮、`aria-haspopup` / `aria-expanded` / `aria-current`，支持 Enter 打开、Escape 关闭并返回触发项；新增 `nav.community` 中英文案。
- **移动端抽屉**：复用 `PUBLIC_NAV` 按 4 个主入口分组，保留语言 / 主题 / 用户操作区；关闭后焦点回到触发按钮。
- **首页**：hero 右侧 340px（`<1280px` 320px），数据带 4 + 1（通过率 220px / 200px），主 / 侧内容 1.9 / 1；`<1024px` 单列，`<768px` 隐藏非关键统计文案；无比赛数据时右侧保留「赛事聚焦」占位卡片（暂无赛事 + 全部比赛）。
- **题目详情**：默认题面 52 / 编辑器 48；分隔条支持拖拽、方向键 ±2%、Enter / Space 恢复 52%，比例写入 `hgoj_problem_split_ratio`；题面宽度改为 `--split-left` CSS 变量；编辑器高度改为 `clamp`；1024–1279.98px 空间不足时隐藏「重置模板」，保留语言、字号、自测与提交。
- **结果面板**：编辑器下方内联面板支持高度拖拽，默认 32%、范围 20–44%，写入 `hgoj_problem_result_height`；把手支持上下方向键 ±2%、Enter / Space 恢复 32%；`<1024px` 隐藏把手且最大 50vh。
- **可访问性**：导航、分栏分隔条、结果面板把手均可键盘操作；移动端抽屉焦点进入 / 返回触发按钮。
- 版本号同步至 `3.21.0`；`docs/openapi.json` 仅版本号变化，无 API 字段变更。

### Added

- `frontend/src/constants/publicNav.ts`、`frontend/src/utils/problemLayout.ts`、`frontend/tests/layout.test.ts`。
- `docs/releases/v3.21.0/LAYOUT_ACCEPTANCE.md`、`LAYOUT_REPORT.json`、`LAYOUT_INTERACTION.json`、`LAYOUT_A11Y.json`、`LAYOUT_SPOTCHECK_1320.json` 与代表性截图。
- `docs/releases/v3.22.0/PRD.md`、`DESIGN.md`、`TASKS.md` 占位。

### Notes

- 无数据库迁移、无 Breaking Change、无新增前后端运行时依赖。
- 5 主题 × 亮 / 暗 × 360 / 768 / 1024 / 1280 共生成 149 张截图、196 条页面指标，横向溢出 0；全量截图逐张人工目检、1440px Solarized / Nord、真实移动设备与 Safari / Firefox 列为发布前复核项。
- 未新增主题、未修改 `styles/themes/*.css` 颜色；经典主题只发生布局变化。
- 桌面端需与 Web 同步重建。

---

## [3.20.0] - 2026-12-13

> 需求文档：[docs/releases/v3.20.0/PRD.md](docs/releases/v3.20.0/PRD.md) ｜ 技术设计：[docs/releases/v3.20.0/DESIGN.md](docs/releases/v3.20.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.20.0/TASKS.md](docs/releases/v3.20.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.20.0/RELEASE_NOTES.md](docs/releases/v3.20.0/RELEASE_NOTES.md)

### Added

- **多主题体系（主题 × 明暗两维）**：`html[data-theme]` 与 `.dark` 正交，首批 5 套主题——经典（classic）、极客（geek）、纸感（paper）、Solarized、Nord，每套都有亮 / 暗令牌；经典主题保持像素级不变。
- **主题令牌分层**：`tokens.css` 新增 `--font-heading`、`--code-*`、`--meta-theme-color`；新增 `styles/themes/*.css` 只覆盖差异项；每套非经典主题覆盖 Element Plus 主色 6 个色阶；新增 `scripts/gen-element-shades.mjs`。
- **运行时与首屏**：Theme Store 支持 `themeId`、显式选择、站点默认缓存与「跟随站点默认」；`index.html` 内联脚本在首屏读取 `hgoj_theme` / `hgoj_theme_id` / `hgoj_site_theme` 并设置根属性；`meta[name=theme-color]` 随主题更新。
- **用户界面**：个人中心新增独立「外观」页（`/profile/appearance`），新增 `ThemePanel` / `ThemePreviewCard`（亮 / 暗双预览：导航条 + 卡片 + 按钮 + 代码）；顶部 `ThemeSwitcher` 保持原有亮 / 暗 / 跟随系统三档，不提供主题选择；「基本资料」页不再包含外观设置；全部新增文案 zh-CN / en-US。
- **后台**：站点设置新增「外观」页签，只设置全站默认主题；`SettingsForm.default_theme`、局部 PATCH `{ default_theme }`、当前默认标记、保存后管理员即时生效；保留脏标记、`?tab=appearance` 深链与离开确认。
- **组件对比度**：Element Plus 实心按钮、复选框 / 单选勾选、开关滑块与分页活跃项改用 `--text-on-brand`，修复极客暗色等浅主色主题下白字白底不可读的问题。
- **代码编辑器**：新增 `components/codeEditorTheme.ts`，用 `--code-*` 令牌构建 HighlightStyle 与 EditorView 主题；经典暗色保留 `oneDark`，其他主题语法色随主题变化。新增直接依赖 `@codemirror/language`、`@lezer/highlight`。
- **后端契约**：新增 `hgoj_domain::ThemeId`、迁移 `0020_default_theme.sql`（`site.default_theme = "classic"`）、`SiteSettings.default_theme` 读写、`PATCH /api/v1/admin/settings` 的 `default_theme` 字段与 OpenAPI 注册；未知值读取回退 classic、写入拒绝。
- **测试**：新增 `frontend/tests/theme.test.ts`、主题常量与外观页签用例；后端新增 `ThemeId` 单测与站点默认主题 API 集成测试。

### Notes

- 无 Breaking Change。用户明暗偏好继续使用 `hgoj_theme`，老用户无感；主题偏好只存本机，不跨设备同步。
- 桌面端需与 Web 同步重建（Tauri 打包前端产物，Web 发布不会自动更新已安装客户端）。
- 布局重排顺延至 `v3.21.0`，本版不改导航结构、首页布局、题目详情分栏、列表、个人中心与后台布局。

---

## [3.19.1] - 2026-12-13

> 需求文档：[docs/releases/v3.19.1/PRD.md](docs/releases/v3.19.1/PRD.md) ｜ 技术设计：[docs/releases/v3.19.1/DESIGN.md](docs/releases/v3.19.1/DESIGN.md) ｜ 实施清单：[docs/releases/v3.19.1/TASKS.md](docs/releases/v3.19.1/TASKS.md) ｜ 发布说明：[docs/releases/v3.19.1/RELEASE_NOTES.md](docs/releases/v3.19.1/RELEASE_NOTES.md)

### Changed

- **后台站点设置分区化（纯前端交互重构）**：`/admin/settings` 由单卡片长表单改为 6 个页签（基础信息 / 注册与安全 / 排行榜 / 头像 / 通行密钥 / 存储与资源），默认基础信息，支持 `?tab=` 深链、切换写回与浏览器前进/后退同步。
- 每个页签独立「保存」，只 PATCH 本组字段；保存成功后只回写该组表单与基线，不覆盖其他页签未保存的编辑。
- 页签存在未保存改动时标题显示圆点（带 `aria-label`），离开路由时弹确认；存储页签通过 `dirty-change` 上报自身脏状态，同样计入圆点与离开确认；不拦截浏览器刷新/关闭。
- `AdminStoragePanel` 新增 `embedded` 形态并嵌入「存储与资源」页签，隐藏重复标题/副标题/卡片外框；存储页签懒渲染，首次打开才加载存储设置。
- 补齐只读运行状态：Turnstile site key、`mail_configured`、`passkey_active`（运行中/未生效）。
- 站点名为空时前端拦截并提示，不再静默交给后端忽略。
- 新增 `frontend/tests/admin-settings.test.ts`（15 个用例）覆盖分组 payload、空名校验、脏标记、深链、存储脏状态与离开确认；zh-CN / en-US 文案与设计令牌同步。

### Notes

- 无数据库迁移、无 API 契约变更；`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs` 版本号同步至 `3.19.1`。
- 拆分保存后每次操作各产生一条 `settings_update` 审计记录（按路由+方法记录，属预期变化）。

---

## [3.19.0] - 2026-12-12

> 需求文档：[docs/releases/v3.19.0/PRD.md](docs/releases/v3.19.0/PRD.md) ｜ 技术设计：[docs/releases/v3.19.0/DESIGN.md](docs/releases/v3.19.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.19.0/TASKS.md](docs/releases/v3.19.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.19.0/RELEASE_NOTES.md](docs/releases/v3.19.0/RELEASE_NOTES.md)

### Added

- **通用资源存储与资源库（模块 A）**：
  - 新增迁移 `0019_asset_storage.sql`：`assets`（内部 BIGSERIAL + 对外唯一 `public_id UUIDv4`）、`asset_variants`、`asset_references`、`storage_migration_jobs`，并为 `users` 增加 `avatar_asset_id` / `avatar_asset_public_id`。
  - 新增 `POST /api/v1/assets`、`GET /api/v1/assets/{public_id}`、`/thumb`、软删除/恢复/彻底删除、后台资源库/引用/用量与批量操作接口；URL 只暴露 public_id，数字 ID/非法 UUID 一律 404。
  - 图片 PNG/JPEG/WebP/GIF ≤5MB、最长边 4096px、EXIF 方向纠正、去元数据重编码、GIF 保留动画、动画 WebP 拒绝、256px WebP 缩略图；附件 PDF/ZIP ≤20MB；SVG/HTML 拒绝。
  - 读取支持 ETag/304、单区间 Range 206、多区间 416、公开长缓存与私有 `no-store`；隐藏题/未发布公告/隐藏比赛按内容可见性鉴权。
  - 保存题目/公告/比赛时同事务同步 `asset_references`；隐藏内容引用 global 资源返回 `asset_public_scope_forbidden`，公开转隐藏重新校验。
  - 引用保护 409、30 天回收站、未绑定 24h 清理、50GB 默认配额、80% 告警、本地 1GB 余量保护。
- **本地 / S3 / 阿里云 OSS 存储内核（模块 B）**：
  - `AssetStorage` trait + `LocalStorage`（临时文件+rename、0640、越界检查）+ `S3Storage`（object_store 0.14、path/virtual、OSS 自动 bucket 子域、`disable_bulk_delete`）。
  - `STORAGE_ENCRYPTION_KEY` AES-256-GCM 加密 S3 凭证（`v1:` 密文）、历史密钥解密与后台轮换；配置热加载与健康检查。
  - 后台存储设置、连接测试、迁移任务（复制并切读、源对象保留、进度/失败/取消）与审计。
- **用户头像（模块 C）**：
  - 上传 ≤2MB、居中裁剪 512×512 WebP、256 缩略图、GIF 首帧；默认先审后显，独立 `/admin/avatars` 审核页、7 天超时退回、通过/驳回/重置与通知。
  - `avatar_url(provider, email, public_id)` 全站解析自定义头像；评论/题解/讨论/个人主页/管理端/通知均返回 `avatar_asset_public_id` 对应 URL；`UserInfo` 新增 `avatar_is_custom`。
- **完整题目包（模块 D）**：ZIP `manifest.json + problem.xml + assets/{old_public_id}/ + testdata/` 导出/导入，256MB；导入生成新 public_id 并重写 Markdown、整体回滚；一次性直传票据（10 分钟、单次、绑定用户/用途、CORS 白名单）。
- **前端**：`MarkdownEditor`、资源库 `/admin/assets`、头像审核 `/admin/avatars`、存储设置/迁移面板、个人中心头像卡片；zh-CN/en-US 文案与设计令牌；新增 Vitest 用例。

### Changed

- 版本号同步至 `3.19.0`（后端 workspace、前端、OpenAPI）；新增 `docker-compose.minio.yml`、`scripts/storage-matrix.sh`，CI 增加 MinIO 存储矩阵。

## [3.18.0] - 2026-12-12

> 需求文档：[docs/releases/v3.18.0/PRD.md](docs/releases/v3.18.0/PRD.md) ｜ 技术设计：[docs/releases/v3.18.0/DESIGN.md](docs/releases/v3.18.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.18.0/TASKS.md](docs/releases/v3.18.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.18.0/RELEASE_NOTES.md](docs/releases/v3.18.0/RELEASE_NOTES.md)

### Added

- **独立题解区与积分打赏（模块 A）**：
  - 新增 `0018_community_and_ux.sql`：`point_reason` 追加 `solution_tip_sent` / `solution_tip_received`，新建 `solutions` / `solution_likes` / `solution_reports` / `solution_tips` 表与 `site.solution_config` 默认配置。
  - 新增题解前台与管理端全套接口（发布/编辑/删除、按语言筛选与综合推荐/最新/最多赞/最多赏 4 种排序、点赞、举报自动折叠、单事务双边积分打赏、公开配置 `GET /api/v1/solutions/config`、管理员审核/精华/置顶/锁题解与风控配置）。
  - 题目详情页非比赛态扩展为「题面 | 题解 | 讨论」3 Tab（支持 `?tab=solutions` 与 `#solution-{id}` 深链），新增个人中心「我的题解」（`/profile/solutions`）与管理后台「题解治理」（`/admin/solutions`）。
  - 积分打赏严格遵守双轨积分账本语义：仅扣/加可用余额 `points_balance`，不改变累计成长值 `lifetime_points`（`delta_lifetime = 0`）；支持单次/单题解/UTC+8 每日上限与 `(tipper_id, idempotency_key)` 幂等防重。
- **站内通知中心（模块 B）**：
  - 新增 `notifications` 表（含 `actor_nickname` / `actor_avatar_url` 快照与 `dedupe_key` 去重索引）与 5 个通知接口（未读数/分页列表/单条已读/批量已读/删除）。
  - 挂载评论回复、题解打赏/精华/审核、积分变动/追回（含竞赛发放合并通知）、账号改密/换绑邮箱等安全事件通知，并支持每日按 `NOTIFICATION_RETENTION_DAYS`（默认 90 天）自动清理。
  - 顶栏新增 `NotificationBell` 未读红点与浮层（60s 可见轮询 + 聚焦刷新），个人中心新增「站内通知」（`/profile/notifications`）。
- **题目多组样例（模块 C）**：
  - `problems` 新增 `samples jsonb` 并幂等回填存量单样例，写入时与 `sample_input` / `sample_output` 自动双写同步（100% 向后兼容）。
  - 题面逐组展示样例与 Markdown 说明（默认展示前 5 组可展开）、支持单组复制与一键填入在线自测；后台题目编辑器支持动态增删/排序最多 20 组样例；桌面工作台与 FPS 导入导出全面适配多组样例。
- **活跃会话与登录设备管理（模块 D）**：
  - `sessions` 新增 `public_id`（对外 UUID 代理标识，绝不泄露真实 session token）、`ip`、`user_agent`、`auth_method`、`client_type`、`device_label`、`last_seen_at`（5 分钟节流更新）。
  - 新增 `GET /api/v1/auth/sessions`、`DELETE /api/v1/auth/sessions/{public_id}`、`POST /api/v1/auth/sessions/revoke-others` 及个人中心安全设置「登录设备与活跃会话」卡片。
- **用户自助换绑邮箱（模块 E）**：
  - 扩展 `POST /api/v1/auth/email-code` 支持 `change_email`，新增 `POST /api/v1/auth/change-email`（当前密码 + 新邮箱验证码双校验、会话轮换并返回新 `csrf_token`、下线其他全部会话、复用 `email_verify:{user_id}` 幂等键防积分套利、向旧邮箱发送安全提醒并写入脱敏审计）。

### Changed

- **前端按需引入与拆包瘦身（模块 F）**：
  - 接入 `unplugin-vue-components`（`32.1.0`）与 `unplugin-auto-import`（`21.1.0`）按需加载 Element Plus，移除全量 `app.use(ElementPlus)` 与 `element-plus/dist/index.css`，将 `katex/dist/katex.min.css` 下沉至 `MarkdownView.vue`。
  - 基于 Vite 8.4 / Rolldown 1.3 `build.rolldownOptions.output.codeSplitting.groups` 拆分 `vue-core` / `element-plus` / `codemirror` / `markdown` 独立 chunk，主入口 JS 从 `1,436.93 kB (gzip 467.04 kB)` 降至 `90.45 kB (gzip 26.90 kB)`，主入口 CSS 从 `423.54 kB` 降至 `28.37 kB`。

### Security

- 严守隐藏题防泄题红线：隐藏题与进行中比赛题（`start_at <= now() <= end_at`）对非管理员禁止浏览、发表、点赞或打赏题解。
- 活跃会话下线严格校验 `public_id + user_id` 归属且禁止撤销当前会话；换绑邮箱校验当前密码 + 新邮箱验证码并强制轮换当前会话、注销其他全部设备会话；所有管理端题解治理与账号安全变更均纳入审计留痕。

---

## [3.17.0] - 2026-12-10

> 需求文档：[docs/releases/v3.17.0/PRD.md](docs/releases/v3.17.0/PRD.md) ｜ 技术设计：[docs/releases/v3.17.0/DESIGN.md](docs/releases/v3.17.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.17.0/TASKS.md](docs/releases/v3.17.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.17.0/RELEASE_NOTES.md](docs/releases/v3.17.0/RELEASE_NOTES.md)

### Added

- **通用日志审计（v3.17.0）**：
  - 新增领域 AuditEvent 模型（category/source/severity/outcome/actor/target/request/details/event_version），与 IO 解耦，供 API 与未来 judge/desktop/system 复用。
  - 新增 `0017_audit_logs.sql`：通用审计表与多维索引；维度值使用 text、不设 CHECK，新增事件类型无需迁移。
  - 新增 `hgoj-db::audit` 持久化模块与 `AuditRecorder` 写入层；写入失败仅告警，不影响业务。
  - 新增管理端审计中间件：自动记录 `/api/v1/admin/` 非 GET 写操作（含成功、参数错误、越权与 CSRF 失败），未登记路由按 resource + method 兜底。
  - 新增登录/账号安全事件：登录成功/失败、注册、登出、改密、重置密码、邮箱验证、通行密钥登录/绑定、设备授权；登录邮箱脱敏。
  - 新增 Admin API：`GET /api/v1/admin/audit-logs`、`/facets`、`/export`、`POST /prune`，支持多维筛选、动态 facets、CSV 导出与按分类/来源清理。
  - 新增 Admin 页面「日志审计」：通用筛选、表格、详情抽屉、CSV 导出、清理对话框；筛选选项由 facets 动态提供，通用“目标 · 操作”标签支持未来动作。
  - 默认保留 180 天；支持 `AUDIT_LOG_RETENTION_DAYS` 与 `AUDIT_LOG_RETENTION_DAYS_<CATEGORY>` 按分类覆盖；每日自动清理。

### Security

- 审计日志仅 Admin 可读；Teacher 操作被记录但不可查看。
- 不记录请求体、密码、验证码、Token、源码、测试数据；登录邮箱脱敏；IP/UA 仅管理员可见。
- 清理接口要求 Admin + CSRF；清理动作本身留痕；CSV 公式注入防护与 5 万行上限。
- 升级 `lettre` 0.11.24 → 0.11.26，修复 RUSTSEC-2026-0665 / 0666 / 0667 / 0668 / 0669（SMTP 命令注入、头部注入、路径遍历与 DoS），`cargo audit` 恢复通过。

## [3.16.3] - 2026-12-08

> 发布说明：[docs/releases/v3.16.3/RELEASE_NOTES.md](docs/releases/v3.16.3/RELEASE_NOTES.md)

### Fixed
- **桌面客户端全平台应用图标与系统托盘图标补全**：
  - 新增 `desktop/scripts/generate-icons.sh`，由官方品牌矢量 Logo（`frontend/public/favicon.svg`）重新生成全套三平台图标，替换原先纯蓝方块占位图：含 Apple HIG 安全留白的完整 10 规格 `icon.icns`（`16`–`1024`px Retina）、Windows 7 分辨率 `icon.ico`（`16/24/32/48/64/128/256`）与全套圆角透明底 PNG（`32x32` / `128x128` / `128x128@2x` / `icon.png` / `tray.png`）。
  - 新增透明底单色 H+AC 对勾剪影 `tray-template.png`（44×44 `@2x`），修复 macOS 菜单栏 `icon_templated` 渲染为实心色块的问题；Windows/Linux 托盘改用全彩品牌图标 `tray.png`。

---

## [3.16.2] - 2026-12-08

> 发布说明：[docs/releases/v3.16.2/RELEASE_NOTES.md](docs/releases/v3.16.2/RELEASE_NOTES.md)

### Fixed
- **桌面工作台内置 PTY 终端与本地 WS 通道修复**：
  - 桌面端新增一次性 30 秒有效 WebSocket 握手票据命令 `wb_issue_ws_ticket` 与 `LocalAuthState::verify_ws_request`（仍强制 `Origin` / `Sec-Fetch-Site` 同源校验，同时兼容原有本地代理 Cookie），解决 macOS WKWebView 在 `ws://127.0.0.1` 升级时不携带 `SameSite=Strict` Cookie 导致 PTY / LSP / DAP 被 403 拒绝的问题，并补充 WS 拒绝与 PTY 启动日志。
  - 修复 `WorkbenchTerminal.vue` 向 `tabs.value.push(...)` 后继续修改原始非响应式对象导致终端输出不刷新、一直停留在「正在连接本地 PTY…」的 Vue 3 响应式问题；改为按连接状态区分展示连接中 / 已就绪 / 连接失败 / 已退出，并增强 `ArrayBuffer` / `Uint8Array` / `Blob` 二进制帧解码与 ANSI/OSC 序列清理。
  - 补齐 `auth::tests::verify_ws_request_accepts_single_use_ticket_and_rejects_replay` 与 Vitest `WorkbenchTerminal` 响应式渲染及票据握手单测。

---

## [3.16.1] - 2026-12-08

> 需求文档：[docs/releases/v3.16.1/PRD.md](docs/releases/v3.16.1/PRD.md) ｜ 技术设计：[docs/releases/v3.16.1/DESIGN.md](docs/releases/v3.16.1/DESIGN.md) ｜ 实施清单：[docs/releases/v3.16.1/TASKS.md](docs/releases/v3.16.1/TASKS.md) ｜ 发布说明：[docs/releases/v3.16.1/RELEASE_NOTES.md](docs/releases/v3.16.1/RELEASE_NOTES.md)

### Changed
- **桌面端工具链改为「默认内置 C/C++ + 其他语言按需下载」**：`desktop/scripts/fetch-toolchains.sh` 与 `.github/workflows/desktop-release.yml` 默认仅打包 `gcc`（C/C++）工具链，Python / Java / Go / Rust 改为 `on_demand` 按需下载（仍保留 `--mode full` 与 `HGOJ_TOOLCHAIN_DIR` 离线机房部署），显著压缩安装包体积。

### Added
- **一键按需下载与卸载**：桌面端新增 `wb_install_toolchain_pack` 与 `wb_uninstall_toolchain_pack` 白名单命令（SHA-256 严格校验 + 暂存解压复验 + 原子切换，默认内置 `gcc` 受保护不可卸载）；工作台切换至未安装按需语言或编译缺失工具链时展示内联下载横幅与预计体积，工具链弹窗与设置页支持按包下载与卸载。

---

## [3.16.0] - 2026-12-08

> 合并发布 **v3.15.0（桌面客户端 + 系统浏览器设备授权）** 与 **v3.16.0（桌面工作台）** 全部能力。  
> 桌面端文档：[v3.15.0 PRD](docs/releases/v3.15.0/PRD.md) · [v3.15.0 安装指南](docs/releases/v3.15.0/INSTALL.md) ｜ 工作台文档：[v3.16.0 PRD](docs/releases/v3.16.0/PRD.md) · [技术设计](docs/releases/v3.16.0/DESIGN.md) · [实施清单](docs/releases/v3.16.0/TASKS.md) · [下载指引](docs/releases/v3.16.0/DOWNLOAD.md) · [发布说明](docs/releases/v3.16.0/RELEASE_NOTES.md)

### Added
- **HGOJ 桌面客户端（Tauri 2，`desktop/hgoj-tauri`）**：复用现有 Vue 3 前端，进程内 `127.0.0.1:0` 回环反代持有上游 `hgoj_sid` 会话（不回流 WebView）；采用一次性引导令牌 `/__desktop_auth` + `HttpOnly; SameSite=Strict` 本地代理 Cookie + Origin 校验，天然兼容 `fetch`、3 条 SSE 流与导出下载；支持首次引导页、独立设置窗口、系统托盘、判题完成/比赛开始系统通知、单实例唤起、`hgoj://` 深链与外壳自动更新检查。
- **系统浏览器设备授权登录（Device Authorization）**：新增 `POST /api/v1/auth/device/{start,approve,token}` 与 `/device-auth` 授权确认页；桌面端登录一键拉起系统默认浏览器完成 Cloudflare Turnstile 与 Passkey 验证，后端以 SHA-256 哈希存储一次性 `device_code` 并在桌面端轮询换取正式会话。
- **独立桌面工作台窗口（公开题 + 比赛题双入口）**：新增 `/workbench/problem/:problemId` 与 `/workbench/contest/:contestId/:label`（`meta.desktopOnly`，Web 端自动重定向回普通题目页）；题目详情页工具栏提供仅桌面端可见的「打开工作台」按钮及 `hgoj://workbench/...` 深链；比赛模式强制经 `/api/v1/contests/{id}/problems/{label}` 加载题面（防隐藏题泄题）、顶部常驻横幅、严格按 `allowed_language_ids` 过滤语言、提交透传 `contest_id` 并尊重 `is_masked` 遮罩。
- **6 语言本地编译/运行/格式化 + LSP + DAP + 内置 PTY 终端**：覆盖 C / C++（三平台统一 GCC 14，支持 `#include <bits/stdc++.h>`）/ Python / Java / Go / Rust，编译参数严格对齐 `language.rs`；新增受本地代理 Cookie 保护的 `/desktop/ws/{pty,lsp,dap}` 回环通道、CodeMirror 断点槽与诊断跳转、过滤寄存器的变量树/调用栈/监视求值面板、多文件标签/自动保存/旧 `localStorage` 草稿一次性迁移、`#include "..."` 提交前预警、超时与内存上限进程组强杀及本地失败一键切换云端运行。
- **分架构打包、设置页工作台偏好与工具链解耦更新**：`.github/workflows/desktop-release.yml` 将 macOS 拆分为独立 `aarch64` 与 `x64`（加 Windows `x64`、Linux `x64` 共 4 架构）；`ToolchainManager` 支持惰性 SHA-256 校验、macOS Xcode CLT 检测引导、`HGOJ_TOOLCHAIN_DIR` 离线目录以及 `toolchains-<arch>.json` 按语言包下载校验与原子切换；设置窗口扩展工作台默认语言、超时/内存上限、LSP 开关、自定义 Shell 与工具链更新管理。
- **独立判题集群编排** `deploy/docker-compose.judge.yml`：仅包含 3 个 `hgoj-judge` worker（合计 9 判题位）与其数据卷，通过 `JUDGE_HUB_URL` / `JUDGE_TOKEN` 接入远端环境。

### Fixed
- **判题机拉取大测试数据超时**：`TestdataCache` 的 HTTP 总超时默认提升至 300s（可用 `JUDGE_HTTP_TIMEOUT_SECS` 调整），补充 15s 连接超时与完整错误链。
- **判题机 `wss://` 控制面连接崩溃**：启动时显式安装 rustls `ring` CryptoProvider，解决同时链接 `ring` 与 `aws-lc-rs` 时的握手前 panic。
- **macOS `/usr/bin/java(c)` 占位桩误判**：未安装 JDK 时不再把系统占位脚本误报为可用 Java 编译器。

### Database
- `0016_device_auth.sql`：新增 `device_auth_requests` 表（`device_code_hash` 唯一索引、`user_code` 索引与部分过期索引），支持幂等执行，无破坏性字段变更。

### Security
- Tauri 2 显式声明应用白名单命令 ACL（`permissions/desktop-commands.toml` + `capabilities/default.json`），仅授权 `http://127.0.0.1:*` 回环窗口调用白名单命令；`/desktop/ws/{pty,lsp,dap}` 在 WebSocket Upgrade 前校验本地代理 Cookie 与 Origin（未授权返回 `403`）；日志脱敏自动擦除 `Cookie` / `Authorization` / `device_code` / `csrf_token`。

---

## [3.14.0] - 2026-12-05

> 需求文档：[docs/releases/v3.14.0/PRD.md](docs/releases/v3.14.0/PRD.md) ｜ 技术设计：[docs/releases/v3.14.0/DESIGN.md](docs/releases/v3.14.0/DESIGN.md) ｜ 实施清单：[docs/releases/v3.14.0/TASKS.md](docs/releases/v3.14.0/TASKS.md) ｜ 发布说明：[docs/releases/v3.14.0/RELEASE_NOTES.md](docs/releases/v3.14.0/RELEASE_NOTES.md)

### Added
- **全局讨论广场**：新增 `global` 评论目标类型与双语讨论频道（综合交流 / 算法求助 / 经验分享 / 站务反馈），`/discussions` 支持频道楼中楼、色标/主题数/今日新增/锁评，复用 `CommentSection` 的 Markdown/KaTeX、剧透折叠、楼中楼、点赞、举报与编辑窗口。
- **全站公开动态流** `GET /api/v1/comments/feed`：来源/排序（近 30 天热门）/关键词（1–50 字符）/分页（≤20），卡片携带 `#comment-{id}` 锚点深链；题目/比赛页支持 `?tab=discussion` 读取、监听与回写。
- **首页「社区热议」**：`GET /api/v1/stats/home` 增加 `comments_enabled` 与 `recent_discussions`，首屏请求数保持不变。
- **用户端「我的评论」** `/profile/comments`：统计 + 可判定资格原因（ok/muted/points/email_unverified/readonly/disabled），「我发布的评论」支持来源/状态筛选、搜索、展开全文、删评原因、窗口内编辑与软删除；「收到的回复」跨站聚合（根评论须已发布）。
- **管理端评论治理**：`/admin/comments` 升级为 5 Tab（队列 / 全站 / 讨论频道 / 敏感词 / 风控），新增 KPI 与去重待办、批量通过/删除（≤100、事务内维护 `reply_count` 与举报）、详情抽屉（`GET /api/v1/admin/comments/{id}`）、编辑/置顶、三目标统一解析；新增讨论频道 CRUD（含隐藏频道、上限 20、slug/accent/name_en 校验）。
- **用户 360 评论 Tab**：`/admin/users/:id` 新增第 6 个「评论」Tab，支持筛选、详情、恢复/删除、快捷禁言/解禁与清理近期评论。
- **作者头像**：`CommentAuthorView` 新增服务端计算的 `avatar_url`（邮箱不出服务端）。

### Changed
- `GET /api/v1/admin/comments` 支持 `only_actionable`、`sort`（最新/点赞/未处理举报），响应新增 `target_title/target_slug/reply_to_nickname/parent_excerpt/edited_at/content_excerpt`；`AdminCommentItem.content_md` 由 `content_excerpt` 替代，完整正文走详情接口。
- 公开动态流、首页热议与「收到的回复」统一 `comment_visibility_predicate`：隐藏题、进行中比赛题、隐藏赛、非公开赛、密码赛、封榜未解榜、隐藏频道、根评论已删除均排除；隐藏频道仅管理端可见。
- 剧透评论在 feed/首页/回复摘要中始终不返回正文，仅保留 `contains_spoiler` 占位信号。

### Database
- `0015_global_discussions.sql`：`comment_target_type` 追加 `global`；新增 `discussion_channels`（名称/英文名/accent CHECK）与 4 个种子频道；新增全局/来源最新索引、热门索引与回复覆盖索引。枚举值不可回滚，升级前需备份。

### Security
- 管理端写接口全部 `require_admin` + `verify_csrf`（教师 403）；`moderation_reason` 仅作者本人可见；公开接口不返回邮箱与客户端 IP；搜索关键词统一 `like_pattern` 转义并限制长度。

## [3.13.0] - 2026-12-03

> 需求文档：[`docs/releases/v3.13.0/PRD.md`](docs/releases/v3.13.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.13.0/DESIGN.md`](docs/releases/v3.13.0/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.13.0/TASKS.md`](docs/releases/v3.13.0/TASKS.md) ｜ 发布说明：[`docs/releases/v3.13.0/RELEASE_NOTES.md`](docs/releases/v3.13.0/RELEASE_NOTES.md)

### Added
- **管理后台运营总览**：新增 `/admin` 仪表盘，聚合核心 KPI（总用户、今日新增、今日提交、今日通过率、可见题目、待判队列）、用户增长、积分经济与等级分布、内容社区待办、判题健康度、近 14 日提交/通过/注册趋势与最近注册用户；后台默认首页由「比赛管理」改为「运营总览」。
- **管理端运营总览接口** `GET /api/v1/admin/overview`：单次返回用户、积分、内容、判题、等级分布、14 日趋势与最近注册用户；全部为现有表只读聚合，无数据库迁移。
- **用户管理 360 视图**：用户列表新增积分余额、累计成长值/等级、通过题数、提交数、创建题单数、禁言状态与最近登录；支持角色、启停、邮箱验证筛选及注册时间/最近登录/积分/成长值/Rating 排序（Rating 明细在详情页）。
- **用户详情页** `/admin/users/:id`：概览（积分/等级/排名/难度进度/语言分布/活跃热力/资料）、题单（含私有题单）、积分流水（可按原因筛选并调整积分）、通行密钥常驻管理、提交记录（含隐藏题）五个标签页。
- **管理端用户详情与题单接口**：`GET /api/v1/admin/users/{id}`、`GET /api/v1/admin/users/{id}/problem-lists`。
- 新增可复用 `UserPasskeysPanel` 与 `AdminTrendChart` 组件；后台导航按「总览 / 题库内容 / 竞赛判题 / 用户社区 / 系统」分组。

### Changed
- 用户管理列表接口 `GET /api/v1/admin/users` 响应扩展（积分、等级、提交/通过/题单统计、禁言等），新增 `active`、`email_verified`、`sort`、`order` 查询参数；`PATCH /api/v1/admin/users/{id}` 响应同步扩展。
- 版本号 3.13.0（`backend/Cargo.toml` / `frontend/package.json` / `backend/crates/api/src/openapi.rs`），重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。

### Database
- 无新增数据库迁移；复用 `users`、`submissions`、`user_problem_status`、`problem_lists`、`point_ledger`、`comments`、`comment_reports`、`judge_nodes` 现有索引。

---
## [3.12.0] - 2026-12-03

> 需求文档：[`docs/releases/v3.12.0/PRD.md`](docs/releases/v3.12.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.12.0/DESIGN.md`](docs/releases/v3.12.0/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.12.0/TASKS.md`](docs/releases/v3.12.0/TASKS.md) ｜ 发布说明：[`docs/releases/v3.12.0/RELEASE_NOTES.md`](docs/releases/v3.12.0/RELEASE_NOTES.md)

### Added
- **首页内容优化**：首页由「欢迎 Hero + 4 个统计数字 + 公告 + 7 日趋势」升级为三段式仪表盘，新增赛事聚焦（进行中 / 即将开始 / 最近结束，含倒计时）、最近提交（10 条，含 `masked` 赛中脱敏态）、排名 Top 5（刷题 / 竞赛 Rating 切换，前三名金银铜）、精选题单（最多 3 个，登录显示已通过进度）与今日通过率。
- **首页聚合读接口** `GET /api/v1/stats/home`：一次返回概览、7 日趋势、公告 5 条、赛事聚焦、最近提交 10 条与精选题单 3 个；首屏请求由 3 个降为 2 个，不再传输比赛 `description_md`。隐藏题过滤、赛中脱敏、比赛与题单可见性均复用既有逻辑。
- 新增首页组件 `components/home/{HomeHero,ContestSpotlight,RecentSubmissions,RankPreview,FeaturedLists}.vue` 与 `composables/useHomeDashboard.ts`。

### Changed
- **导航与页面文案**：提交状态 → **提交**、排行榜 → **排名**；提交页标题改为「提交」、排名页改为「全站排名」，后台「全站排名排除管理员与教师」与个人资料提示同步，中英文案一致。
- 版本号 3.12.0（`backend/Cargo.toml` / `frontend/package.json` / `backend/crates/api/src/openapi.rs`），重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。

---

## [3.11.2] - 2026-12-02

> 需求文档：[`docs/releases/v3.11.2/PRD.md`](docs/releases/v3.11.2/PRD.md) ｜ 技术设计：[`docs/releases/v3.11.2/DESIGN.md`](docs/releases/v3.11.2/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.11.2/TASKS.md`](docs/releases/v3.11.2/TASKS.md) ｜ 发布说明：[`docs/releases/v3.11.2/RELEASE_NOTES.md`](docs/releases/v3.11.2/RELEASE_NOTES.md)

### Fixed
- **提交状态页用户搜索无效**：`/status` 的“用户名”筛选此前只做精确用户名匹配，输入部分用户名（如 `stud`）或昵称（如 `Administrator`）返回空列表；现改为用户名 / 昵称的不区分大小写子串匹配（`GET /api/v1/submissions` 的 `username` 参数同步调整），并补齐该输入框清空后自动刷新列表的行为。
- **搜索关键词未转义 LIKE 通配符**：新增 `hgoj_db::search::like_pattern`，统一转义 ``、`%`、`_`；修复题库搜索 `%` 返回全部题目、用户管理搜索 `_` 返回全部用户等问题（题目/用户/积分流水/评论/敏感词/比赛/提交 8 处）。
- **搜索框清空不刷新**：管理端「用户管理」与提交状态页的搜索框点击清除（✕）后立即按无关键词条件重新加载列表。
- **搜索重复请求**：从第 N 页（N > 1）发起搜索时重复请求两次；现统一为“重置页码 → 分页 watcher 拉取”，覆盖管理端用户/题目/评论/积分流水、排行榜、题库列表与提交状态页。
- **比赛榜单搜索空态与人数**：排行榜搜索或学校筛选无结果时改为“没有匹配的选手”，筛选生效时“正式选手共 N 人”使用筛选后的数量。

---

## [3.11.1] - 2026-12-02

> 需求文档：[`docs/releases/v3.11.1/PRD.md`](docs/releases/v3.11.1/PRD.md) ｜ 技术设计：[`docs/releases/v3.11.1/DESIGN.md`](docs/releases/v3.11.1/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.11.1/TASKS.md`](docs/releases/v3.11.1/TASKS.md) ｜ 发布说明：[`docs/releases/v3.11.1/RELEASE_NOTES.md`](docs/releases/v3.11.1/RELEASE_NOTES.md)

### Fixed
- **镜像拉取超时（v3.11.0 部署失败的根因）**：`PULL_TIMEOUT` 900s → **1800s**。实测 judge 镜像 519 MB 在 900s 整仍未拉完（端到端有效吞吐 ≈0.58 MB/s）；生产机直连国际网络仅 175 KB/s，故继续走 `ghcr.hgoj.ac` 中继并放宽超时。
- **部署 SSH 会话中途断开**：`deploy-prod.yml` / `deploy-demo.yml` 的 `ssh` 增加 `ServerAliveInterval=30` 与 `ServerAliveCountMax=20`；此前演示部署在拉取约 12 分钟后被 Cloudflare Tunnel 对端断开（exit 255）。

### Changed
- 版本号 3.11.1（Cargo / `package.json` / `openapi.rs`），重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`；无代码逻辑变更，功能与 `v3.11.0` 一致。

---

## [3.11.0] - 2026-12-02

> 需求文档：[`docs/releases/v3.11.0/PRD.md`](docs/releases/v3.11.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.11.0/DESIGN.md`](docs/releases/v3.11.0/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.11.0/TASKS.md`](docs/releases/v3.11.0/TASKS.md) ｜ 发布说明：[`docs/releases/v3.11.0/RELEASE_NOTES.md`](docs/releases/v3.11.0/RELEASE_NOTES.md)

### Fixed
- **部署超时（v3.10.2 无法上线的直接原因）**：`deploy/deploy-{prod,demo}-remote.sh` 的 `PULL_TIMEOUT` 由 `180` 提升到 `900`。judge 镜像压缩体积 519 MB、香港自建反代实测出口带宽 ≈1.1 MB/s，原超时最多只能传 ~200 MB，导致连续 4 次部署卡在 `docker pull hgoj-judge` 并以 exit 124 失败。

### Changed
- **前端工具链升级**：`vite 7.3.8 → 8.4.0`（rolldown 构建内核）、`@vitejs/plugin-vue 6.0.11 → 6.1.1`、`vue-tsc 2.2.12 → 3.3.14`、`typescript 5.9.3 → 6.0.3`、`vue-router 4.6.5 → 5.6.0`、`pinia 3.0.4 → 4.1.0`、`markdown-it 14.3.3 → 15.0.3`、`openapi-fetch 0.13.8 → 0.17.0`、`cf 1.0.0-rc.6 → rc.7`、`@cloudflare/vite-plugin 2.0.0-rc.6 → rc.8`、`@types/markdown-it 14.1.2 → 14.2.0`；`pnpm-workspace.yaml` 接受 pnpm 11 的 `minimumReleaseAgeExclude` 供应链记录。
- **TypeScript 取 6.0.3 而非 7.0.2**：`vue-tsc@3` 通过 `typescript/lib/tsc` 加载编译器，TS 7 已移除该 subpath 导出，升级会直接 `ERR_PACKAGE_PATH_NOT_EXPORTED`；待 `vue-tsc` 适配后再跟进。
- 入口 chunk 由 1,359.40 kB（gzip 449.05 kB）降至 1,335.91 kB（gzip 433.70 kB）。

### Security
- `minimatch 9.0.9`（GHSA-g3hv-75wg-m249 / GHSA-c859-jr93-m5j4，仅 dev 链路）随 `vue-tsc 3` 一并移除，lockfile 仅剩不受影响的 `minimatch 5.1.9`；结合 `v3.10.2` 的 `zip 9.9.0` 与 `katex 0.19.1`，Dependabot 7 条 open 告警全部具备清除条件。

---

## [3.10.2] - 2026-12-02

> 需求文档：[`docs/releases/v3.10.2/PRD.md`](docs/releases/v3.10.2/PRD.md) ｜ 技术设计：[`docs/releases/v3.10.2/DESIGN.md`](docs/releases/v3.10.2/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.10.2/TASKS.md`](docs/releases/v3.10.2/TASKS.md) ｜ 发布说明：[`docs/releases/v3.10.2/RELEASE_NOTES.md`](docs/releases/v3.10.2/RELEASE_NOTES.md)

### Added
- **内置 Rust 判题语言（迁移 `0014_rust_language.sql`）**：`languages` 追加 `id = 21 / code = rust / extension = rs / enabled = true / sort_order = 25`（`ON CONFLICT DO NOTHING`，不覆盖管理端启停）；`hgoj-domain` 新增 `LANG_RUST` 规格（`rustc --edition 2021 -O -o Main Main.rs`、`./Main`、`VmPeak` 内存口径、30s 编译上限、`max_procs = 1`）；`hgoj-judge` 自检增加 `/usr/bin/rustc` 探测，未装 rustc 的节点不会声明支持 `language_id = 21`；`deploy/Dockerfile.judge` 安装 Debian `rustc`（路径与编译期 Landlock 放行的 `/usr` 一致）；前端 `CodeEditor.vue` 新增 `@codemirror/lang-rust` 高亮；`sandbox_regression` 增加 Rust A+B 用例；沙箱 ptrace 系统调用白名单（`crates/sandbox/src/syscalls.rs`）在 x86_64 / aarch64 两份列表中补充 `poll` / `ppoll` / `pselect6` / `sched_getaffinity`（Rust std 启动必需，只读且不削弱隔离，seccomp denylist 未改动）。
- **CI 依赖审计门禁**：`backend` job 通过 `taiki-e/install-action` 安装 `cargo-audit` 并执行 `cargo audit`；`frontend-and-contract` job 执行 `pnpm audit --prod --audit-level moderate`（仅运行时依赖）；CI apt 安装列表补 `rustc` 以覆盖沙箱回归。

### Changed
- **后端依赖升到当前稳定主版本**：`sqlx 0.8.6 → 0.9.1`、`redis 0.27.6 → 1.8.3`、`utoipa 5.5.0 → 6.0.0`、`utoipa-scalar 0.3.0 → 0.4.0`、`zip 2.6.1 → 9.9.0`、`reqwest 0.12.28 → 0.13.5`、`rand 0.8.8 → 0.10.4`、`argon2 0.5.3 → 0.6.0`、`tower-http 0.6.11 → 0.7.1`、`tokio-tungstenite 0.26.2 → 0.30.0`、`base64 0.22.1 → 0.23.1`、`sha2 0.10.9 → 0.11.3`；`Cargo.lock` 内 `libsqlite3-sys 0.30.1 → 0.40.0`。
  - 配套代码迁移：`rand` 改为 `rng()` / `random_range` / `Rng`（9 个文件）；`argon2` 改用 `password_hash::phc::PasswordHash` 与内置 `getrandom` 盐（存量 PHC 哈希兼容）；`sqlx 0.9` 对 8 处「静态常量 + 白名单分支」动态 SQL 显式 `AssertSqlSafe` 并逐条审计；`reqwest 0.13` 特性 `rustls-tls → rustls` 并补 `form`。
- **前端 `katex 0.16.47 → 0.19.1`**：修复 GHSA-238p-pmpm-9mq7（原型链污染绕过 trust 限制），`renderToString` 与样式表路径未变，构建与类型检查零改动通过。
- **`scripts/export-openapi.sh`**：优先调用 `frontend/node_modules/.bin/openapi-typescript`，避免 `pnpm exec` 触发 install 状态校验（node_modules 由非默认 store 链接时必现 `ERR_PNPM_UNEXPECTED_STORE`）。
- **`AGENTS.md`**：新增第 9 条红线「依赖安全与版本新鲜度」——引入依赖直接用最新稳定主版本、跨主版本升级须成组验证、审计告警处置规则、判题语言改动边界；同步更新技术栈版本、当前基线、文档地图、迁移列表与审计命令。
- **OpenAPI 产物**：由 utoipa 6 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`，路径（122）与 schema（205）数量不变，差异仅为空 `description` 省略、union 成员顺序与 `info.version`。

### Security
- 关闭 GitHub Dependabot 全部 7 条 open 告警（`zip` ×3、`katex` ×2、`minimatch` ×2 中，运行时依赖已升级到修复版本；`minimatch 9.0.9` 仅存在于 `vue-tsc` 的 devDependency 链路，随前端工具链批次升级，已登记为风险）。
- `cargo audit`：0 vulnerability（`libsqlite3-sys` 的 RUSTSEC-2026-0459 已通过 0.40.0 消除），保留 1 条 `chrono` unmaintained 警告并在发布说明登记。

---

## [3.10.1] - 2026-12-02

> 需求文档：[`docs/releases/v3.10.1/PRD.md`](docs/releases/v3.10.1/PRD.md) ｜ 技术设计：[`docs/releases/v3.10.1/DESIGN.md`](docs/releases/v3.10.1/DESIGN.md) ｜ 实施清单：[`docs/releases/v3.10.1/TASKS.md`](docs/releases/v3.10.1/TASKS.md) ｜ 发布说明：[`docs/releases/v3.10.1/RELEASE_NOTES.md`](docs/releases/v3.10.1/RELEASE_NOTES.md)

### Fixed
- **重置密码后无法直接登录、需登录页面刷新白屏、导航点击无反馈**：
  - `POST /api/v1/auth/password-reset` 会注销该账号的全部会话，但前端仍持有旧 CSRF 令牌，跳转登录页后首次提交会返回 `403 csrf_invalid`「缺少有效会话，请刷新页面」。现改为重置成功后先重建匿名会话与 CSRF 令牌，再用 `router.replace('/login')` 跳转（`ForgotPasswordView.vue`）；`auth.login()` 命中 `csrf_invalid` 时自动重建会话并重试一次；API 客户端新增 `onSessionStale` 钩子，在 400/403 返回 `csrf_invalid`/`unauthorized` 时静默刷新会话（`api/client.ts`、`main.ts`）。
  - 路由守卫中的 `await auth.fetchMe()` 改为 8 秒超时且异常不外抛（`stores/auth.ts`），网络异常或后端不可达时不再中断首次导航导致整站白屏；新增 `bootstrapFailed` 状态供页面提示。
  - 新增 `utils/appFatal.ts`、`utils/navigationProgress.ts`：`router.onError` 对动态 import / chunk 加载失败先整页重载拉取最新资源（60 秒内仅一次），仍失败则渲染整页兜底错误页而非白屏；`vite:preloadError` 同样兜底；`App.vue` 新增首次导航占位与顶部导航进度条，弱网下点击导航即时可见反馈。
  - `auth.logout()` 即使接口网络异常也会清理本地登录态，避免点击「退出登录」毫无反应。
- **部署层静态资源缓存与 404 语义（`deploy/nginx/nginx.conf`）**：`index.html` 增加 `Cache-Control: no-cache`（发布后不再复用旧 HTML），`/assets/` 增加一年长缓存且文件缺失时返回真实 `404`。此前 SPA 回退会把 `index.html` 以 `200 text/html` 返回给已删除的 chunk 请求，浏览器因 MIME 类型不符拒绝执行模块脚本，进而导致刷新白屏。

---

## [3.10.0] - 2026-12-02

> 需求文档：[`docs/releases/v3.10.0/PRD.md`](docs/releases/v3.10.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.10.0/DESIGN.md`](docs/releases/v3.10.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.10.0/RELEASE_NOTES.md`](docs/releases/v3.10.0/RELEASE_NOTES.md)

### Added
- **数据库迁移 `0013_passkeys.sql`**：`users` 表新增唯一不透明句柄 `webauthn_user_id`（不改动存量邮箱数据）；新增 `user_passkeys` 表及索引；幂等写入 `site.passkey_enabled = true`。
- **后端纯 Rust WebAuthn 服务与 Redis 状态存储（`webauthn-rs 0.6.2`，零 OpenSSL）**：
  - 新增 `passkey/{config,store,metadata}.rs`：显式解析 `WEBAUTHN_RP_ID` / `WEBAUTHN_RP_ORIGINS` / `WEBAUTHN_RP_NAME`（未配置静默关闭、非法配置启动 Fail-Fast）；强制签发 Discoverable (`residentKey: required`) 注册选项与非 Conditional UI 弹窗认证选项；基于 Redis `GETDEL`（含内存回退）实现 Challenge 原子单次消费与绑定 Session 的 5 分钟可重试 `bind_ticket`；内置常见 FIDO2 AAGUID 映射并支持从 `authenticatorData` / CBOR `attestationObject` 提取 AAGUID 及 User-Agent 解析。
  - `EmailPurpose` 新增 `add_passkey` 场景与中英文双语模板；`POST /api/v1/auth/email-code` 接入 `add_passkey` 并硬校验 `user.email_verified == true`（无角色豁免）与 `passkey_active == true`；管理员改邮时同步清理旧邮箱 `add_passkey` OTP。
  - 新增 11 个 Passkey 路由：`POST /api/v1/auth/passkeys/{bind-ticket,register/start,register/finish,login/start,login/finish}`、`GET /api/v1/auth/passkeys`、`PATCH/DELETE /api/v1/auth/passkeys/{id}` 及管理端 `GET/DELETE /api/v1/admin/users/{id}/passkeys`、`DELETE /api/v1/admin/users/{id}/passkeys/{passkey_id}`。
  - `SiteSettings` 新增 `passkey_enabled` / `passkey_configured` / `passkey_active`；管理端设置升级为 `AdminSiteSettings`（附加只读 `passkey_rp_id` / `passkey_rp_origins`）并支持启停 `passkey_enabled`（未配置环境变量时返回 `400 passkey_not_configured`）；`AdminUserItem` 新增 `passkey_count`。
- **前端双通道登录、个人中心多设备管理与管理后台运维（`@simplewebauthn/browser 14.0.0`）**：
  - 登录页（`LoginView.vue`）显式区分账密登录与「使用通行密钥登录」，豁免人机验证，适配 Apple 密码 / 1Password / Windows Hello / 硬件密钥，静默处理弹窗取消。
  - 个人中心「账号安全」（`PasskeyManager.vue` / `SecuritySection.vue`，支持 `#passkeys` 定位）新增通行密钥管理：未验证邮箱锁定引导、密码 + `add_passkey` 邮箱验证码两步防误耗绑定、来源/云同步/环境/使用时间展示、重命名与二次确认解绑（单账号上限 10 个）。
  - 管理后台「站点设置」展示环境变量状态、总开关、RP ID 不可变提醒与管理员本人快捷绑定入口；「用户管理」新增通行密钥数量列与 `UserPasskeysDialog.vue`（查看、单删、一键清空）。
  - 同步补齐 `zh-CN` / `en-US` 五组命名空间语言包与 8 个 Passkey 稳定错误码映射，更新 `deploy/.env.prod.example`、`deploy/docker-compose.{yml,prod.yml,demo-prod.yml}` 透传 `WEBAUTHN_RP_*`，并在 `scripts/full-compose-test.sh` 补充 Suite G。

### Changed
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 同步至 `3.10.0`。

---

## [3.9.2] - 2026-12-02

> 需求文档：[`docs/releases/v3.9.2/PRD.md`](docs/releases/v3.9.2/PRD.md) ｜ 技术设计：[`docs/releases/v3.9.2/DESIGN.md`](docs/releases/v3.9.2/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.9.2/RELEASE_NOTES.md`](docs/releases/v3.9.2/RELEASE_NOTES.md)

### Added
- **数据库迁移 `0012_email_verify_points.sql`**：幂等追加 `point_reason` 枚举值 `'email_verified'`，刻意不改动任何历史用户的邮箱或验证状态。
- **个人中心邮箱验证与 `+1` 终生幂等积分激励**：
  - 新增 `POST /api/v1/auth/verify-email`，原子消费 `verify_email` 场景 6 位 OTP，在事务内标记 `email_verified = true` 并通过 `PointReason::EmailVerified` 与 `idempotency_key = "email_verify:{user_id}"` 发放默认 `+1` 可用积分与 `+1` 累计成长值（每账号终生仅可领取一次；`PointsConfig.email_verified_bonus` 可在后台积分管理配置）。
  - 个人中心「账号安全」（`/profile/security`）新增邮箱验证表单（含人机验证、60s 倒计时发码与积分反馈），「概览」与「基本资料」新增未验证提示条与快捷跳转。
- **已验证邮箱自助找回密码**：
  - `EmailPurpose` 重构为 `VerifyEmail | ResetPassword`，分场景中英文双语渲染邮件模板；`POST /api/v1/auth/email-code` 支持登录态 `verify_email` 与仅限已验证激活邮箱的 `reset_password`（未验证邮箱明确返回 `400 email_not_verified`）。
  - 新增 `POST /api/v1/auth/password-reset`（CSRF + IP/邮箱频控 + 密码强度前置校验 + 消费 OTP + 重置密码并注销全部旧会话）。
  - 前端新增 `/forgot-password`（`ForgotPasswordView.vue`）并在登录页增加「忘记密码？」入口。
- **管理员修改用户邮箱**：
  - 扩展 `PATCH /api/v1/admin/users/{id}` 支持可选修改 `email` 与 `email_verified`（跨用户大小写不敏感唯一性冲突返回 `409 email_already_registered`，默认改邮后重置为未验证并清理旧邮箱残留 OTP）。
  - 管理端「用户管理」邮箱列展示「已验证 / 未验证」状态标签，并新增「修改邮箱」弹窗。

### Changed
- **注册流程零阻力化**：`POST /api/v1/auth/register` 与前端 `RegisterView.vue` 移除邮箱验证码步骤，统一走站点当前人机验证策略，自助注册新账号默认 `email_verified = false`。
- **未验证邮箱运行时限制与比赛全量豁免**：
  - 新增 `require_verified_email` 守卫（受 `site.email_verification_required` 控制，`Teacher`/`Admin` 豁免），拦截未验证普通用户的公开题提交、非比赛自测、评论发表/编辑/点赞/举报、修改个人资料、题单管理与收藏（统一返回 `403 email_verification_required`，同步联动 `PointsCapabilities` 与 `CommentListResponse.can_comment`），并在前端评论区、基本资料与公开题编辑器补充引导提示。
  - 比赛核心链路（加入私有赛、赛内提交、`POST /api/v1/runs` 携带有效赛中 `contest_id` 自测）全量豁免；批量生成比赛账号改为默认 `email_verified = false`，避免占位邮箱被用于触发找回密码。
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 同步至 `3.9.2`。

---

## [3.9.1] - 2026-12-02

> 小版本规则调优：沿用 [`v3.6.0`](docs/releases/v3.6.0/PRD.md) 双轨积分架构，按 PATCH 规范记录于本变更日志；无数据库迁移、无 API 契约变更。

### Changed
- **成长等级积分曲线调优（延缓升级、阶梯递增，对标 1 个月 Lv.2 / 4 年 Lv.6）**：
  - 上调 7 级成长等级（`Lv.0` – `Lv.6`）累计成长值门槛并加大高阶档位增量梯度（前后端 `hgoj-domain::growth_level_for` 与 `frontend/src/constants/pointsLevels.ts` 同步更新）：
    - `Lv.0 见习`：`0 – 149`（原 `0 – 9`）
    - `Lv.1 新手`：`150 – 599`（原 `10 – 49`，升级增量 `+150`，约 1 周常规刷题）
    - `Lv.2 进阶`：`600 – 1,999`（原 `50 – 199`，升级增量 `+450`，约 1 个月常规刷题）
    - `Lv.3 熟练`：`2,000 – 5,499`（原 `200 – 499`，升级增量 `+1,400`，约 1 学期）
    - `Lv.4 精英`：`5,500 – 13,999`（原 `500 – 1,199`，升级增量 `+3,500`，约 1 学年）
    - `Lv.5 大师`：`14,000 – 35,999`（原 `1,200 – 2,999`，升级增量 `+8,500`，约 2 年）
    - `Lv.6 传奇`：`>= 36,000`（原 `>= 3,000`，升级增量 `+22,000`，约 4 年）
  - 成长等级由 `users.lifetime_points` 动态实时计算，升级后存量用户自动按新曲线映射，不影响已发放积分账本及社区能力门槛配置（`comment_min_lifetime_points` 等仍由管理员独立配置）。
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 同步至 `3.9.1`。

---

## [3.9.0] - 2026-12-02

> 需求文档：[`docs/releases/v3.9.0/PRD.md`](docs/releases/v3.9.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.9.0/DESIGN.md`](docs/releases/v3.9.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.9.0/RELEASE_NOTES.md`](docs/releases/v3.9.0/RELEASE_NOTES.md)

### Added
- **数据库迁移 `0011_profile_avatar_bio.sql`**：`users` 表新增 `bio varchar(160)`、`settings` 表写入 `site.avatar_provider = "cravatar"` 默认配置、`submissions` 表新增 `(user_id, queued_at)` 复合索引。
- **邮箱哈希头像与个性签名**：
  - 后端新增 `AvatarProvider`（`cravatar` / `gravatar` / `none`）与 SHA-256 `avatar_url` 计算（`d=404`），不暴露邮箱原文；管理端系统设置支持切换头像来源。
  - `PATCH /api/v1/users/me` 支持更新个性签名（≤160 字符），复用评论敏感词库防绕过筛查（`screen_profile_text`）。
  - 前端新增 `UserAvatar.vue` 与本地确定性 5×5 `Identicon.vue`（底层常驻默认图案 + `onload` 淡入无白闪）。
- **提交活跃热力图与公开主页聚合接口**：
  - 新增 `GET /api/v1/users/{id}/activity`（支持 `?year=`、排除隐藏题、`Asia/Shanghai` 分桶、连续提交天数、Redis 10 分钟缓存）。
  - `PublicUserProfile` 新增 `avatar_url`、`bio`、`problem_stats`、`language_stats`；`UserInfo` 新增 `avatar_url`、`bio`。
- **GitHub / LeetCode 风格公开主页（`/users/:id`）**：左栏身份信息（头像、签名、徽章、常用语言）+ 右侧三标签页（概览含 `DifficultyRing` / `ActivityHeatmap` / Rating 小卡 / 最近通过、竞赛 Rating 含段位背景着色的 `RatingChart`、已解题目含搜索与排序）。
- **左侧分组菜单个人中心（`/profile/*`）**：独立子路由（概览 / 我的提交 / 我的题单 / 积分与成长 / 基本资料 / 账号安全），移动端自动切换为顶部吸顶横向标签栏；支持两级页面标题、`StatusView` `?username=` 与 `ProblemListsView` `?tab=personal` 深链。

### Changed
- **修改密码并入个人中心**：原 `/change-password` 保留并重定向至 `/profile/security`，强制改密守卫目标同步更新；删除旧单文件 `UserProfileView.vue` 与 `ChangePasswordView.vue`；顶栏用户下拉菜单接入头像并更新入口。
- **大库个人主页全站排名性能优化**：新增 `get_all_user_global_ranks` + Redis Hash O(1) 缓存 `hgoj:ranklist:global_ranks:{ex}`（单飞锁 + 60s TTL + `invalidate_ranklists` 联动）、`get_user_submission_stats` 改走 `user_problem_status` Index Only Scan、`get_public_user` 并行 `tokio::try_join!`。
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 同步至 `3.9.0`。

---

## [3.8.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.8.0/PRD.md`](docs/releases/v3.8.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.8.0/DESIGN.md`](docs/releases/v3.8.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.8.0/RELEASE_NOTES.md`](docs/releases/v3.8.0/RELEASE_NOTES.md)

### Added
- **完整设计令牌与模块化样式体系（`frontend/src/styles/`）**：
  - 新增 `tokens.css`（亮/暗颜色含暗色边框 `#273244`、`--text-on-brand`、`--favorite`、6 组 `--accent-*`、赛榜高亮色、`--fs-2xs..4xl`、`--fw-*`、`--lh-*`、`--space-0..12`、`--radius-xs..pill`、`--shadow-xs..lg`、`--duration-*` / `--ease-*`、`--z-*`、布局尺寸变量）、`element.css`（完整桥接 Element Plus `primary/success/warning/danger/info` 五组色阶与弹窗/抽屉移动端最大宽度兜底）、`base.css`（统一 `:focus-visible` 焦点环、EP 输入框防双重焦点框、`prefers-reduced-motion`、路由淡入过渡与滚动条）、`utilities.css`（`.tabular-nums` / `.scroll-x` / `.accent-*` / `.hover-lift` 等）及 `styles/README.md` 规范手册。
- **三态主题与首屏防闪烁**：
  - `index.html` 注入同步防白闪脚本与 `color-scheme` / `theme-color` meta；`stores/theme.ts` 升级为 `light / dark / system` 三态（首次访问默认 `system` 且实时响应系统配色切换），`initTheme` 前置至 `main.ts`；新增 `ThemeSwitcher.vue` 替换公开端与管理端旧主题按钮；`CodeEditor.vue` 暗色模式与卡片表面令牌无缝对齐，`TrendChart` / `RatingChart` 补齐移动端点击切换 tooltip。
- **通用 UI 组件与响应式工具**：
  - 新增 `components/ui/{PageHeader,SectionCard,EmptyState,SkeletonBlock,StatTile}.vue`、`constants/breakpoints.ts`、`composables/{useBreakpoint,useResponsiveColumns}.ts`，新增 `ui` 命名空间双语语言包（`zh-CN` / `en-US`）与 `nav.theme.*` 键，并在 `import.meta.env.DEV` 下提供 `/__ui` 组件走查画廊。
- **前端样式静态门禁（`pnpm style:check`）**：
  - 新增 `frontend/scripts/check-style-tokens.mjs`（检测硬编码色值 `E001`、裸 `font-size` `E002`、裸 `border-radius` `E003`、非标断点 `W001` 与静态内联样式数量 `M001 ≤ 60`，支持 `style-allow` 精准豁免），并在 `.github/workflows/ci.yml` 与 `AGENTS.md` 红线中强制生效。

### Changed
- **核心大文件模块化拆分**：
  - 拆分 `ProblemListView.vue`（1605 行 → `views/problems/`，主文件 517 行）与 `ProblemDetailView.vue`（1282 行 → `views/problem-detail/` + `constants/codeTemplates.ts`，主文件 522 行）。
- **全站令牌迁移、响应式与无障碍体验升级**：
  - 全站 44+ Vue 组件完成颜色/字号/圆角/断点令牌化，静态内联样式由 207 处收敛至 48 处（`pnpm style:check` 0 errors / 0 warnings）；`cover_theme` 六色改用 `.accent-*`，收藏星标改用 `--favorite`。
  - `PublicLayout` 新增 `< md` 汉堡按钮与抽屉导航；`AdminLayout` 支持桌面可折叠侧栏（持久化）与 `< lg` 抽屉；`ContestScoreboardTable` 原生表格实现 `position: sticky` 排名与选手列冻结防透字；`RanklistView` 冻结首两列；全站列表与后台表格统一接入 `.scroll-x` 与 `useResponsiveColumns`；题库/题单/比赛/状态/排行/个人主页/评论区接入 `SkeletonBlock` 与 `EmptyState`；`PublicLayout` / `AdminLayout` 启用 `<router-view>` 淡入过渡；全站图标按钮补齐 i18n `aria-label`。
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步至 `3.8.0`（纯前端迭代，后端业务与 API 零变更）。

---

## [3.7.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.7.0/PRD.md`](docs/releases/v3.7.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.7.0/DESIGN.md`](docs/releases/v3.7.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.7.0/RELEASE_NOTES.md`](docs/releases/v3.7.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0010_comments_moderation.sql`）**：新增 `comment_target_type`、`comment_status`、`comment_report_reason`、`comment_report_status`、`sensitive_word_action` 枚举；`users` 新增 `comment_muted_until` / `comment_mute_reason`、`problems` 与 `contests` 新增 `comments_locked`；创建多态评论表 `comments`、`comment_likes`、`comment_reports`、`sensitive_words` 及高频复合索引，并幂等写入 `site.comment_config`。
- **抗绕过内容安全引擎（`hgoj-domain::comments`）**：实现零宽/控制字符剔除、全角转半角、原文字节映射、中文去噪拆字匹配 + 纯 ASCII 单词边界防代码误杀、无 ReDoS 线性敏感词检查（`block` / `review` / `mask`）、跳过 Markdown 代码块的外链与疑似联系方式启发式检测、SHA-256 防刷指纹及完整单元测试。
- **后端评论、多维频控与审核治理接口（`hgoj-db` + `hgoj-api`）**：
  - 新增公开与互动接口：`GET/POST /api/v1/comments`、`GET /api/v1/comments/{id}/replies`、`PATCH/DELETE /api/v1/comments/{id}`、`POST /api/v1/comments/{id}/{like,report,pin}`、`PATCH /api/v1/comments/target-lock`。
  - 落地六层防刷与防泄题守卫：复用 `v3.6.0` 成长值门槛（发评/点赞零积分防刷）、Redis 多维频控（用户冷却/10 分钟/自然日 + 同 IP 10 分钟 + 每日举报上限）、指纹去重、隐藏题隔离、进行中比赛关联公开题自动锁评、赛前/赛中/未解榜比赛锁评、累计举报达阈值自动折叠 `hidden_by_reports`。
  - 新增仅 Admin 可用的审核治理接口：`/api/v1/admin/comments/{config,batch-delete,sensitive-words,mutes}` 与 `/api/v1/admin/comments/{id}/moderate`（删评支持一键联动禁言与扣除 `v3.6.0` 积分/成长值）。
- **前端评论体验与管理后台**：
  - 升级 `MarkdownView.vue` 支持 `commentMode`（禁用外链图片、外链强制安全属性），新增通用 `CommentSection.vue`（两层楼中楼、热门/最新/最早排序、预览、剧透折叠、已 AC 角标、编辑/软删/举报/置顶/锁评）并集成至 `ProblemDetailView.vue` 与 `ContestDetailView.vue`。
  - 后台新增 `/admin/comments`（`AdminCommentsView.vue`）四合一治理中心（审核与举报队列、全站检索与按 IP/用户批量清理、敏感词库批量导入与用户禁言、风控策略与一键 `auto/pre_moderate/readonly` 切换）；完整同步 `zh-CN` / `en-US` 双语语言包与错误码映射。

### Changed
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步至 `3.7.0`。

---

## [3.6.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.6.0/PRD.md`](docs/releases/v3.6.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.6.0/DESIGN.md`](docs/releases/v3.6.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.6.0/RELEASE_NOTES.md`](docs/releases/v3.6.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0009_points_ledger.sql`）**：新增 `point_reason` 枚举、`users.{points_balance,lifetime_points}` 双轨字段（带 `>= 0` 检查约束）、`contests.points_granted_at` 与不可变幂等账本表 `point_ledger`（`idempotency_key UNIQUE` + 3 个查询索引）；幂等写入默认 `site.points_config`。
- **领域层规则与权益引擎（`hgoj-domain`）**：新增 `points.rs`，提供 `PointReason`、`PointsConfig` 合并解析与参数校验、难度分级计分、7 级成长等级计算（Lv.0–Lv.6）、`PointsCapabilities` 未来社区门槛评估（教师/管理员豁免）与 `UTC+8` 自然日切分函数及单元测试。
- **账本事务原语与自动发分/防刷闭环（`hgoj-db` + `hgoj-api`）**：
  - `finish_submission` 在事务内原子判定 `newly_solved`，判题回调（`judge_hub.rs`）容错接入 `award_submission_ac_points`：支持公开题首 AC 分级发分、每日首 AC 打卡、`UTC+8` 每日刷题上限（单用户行锁防并发穿透）及传统 OI 赛中隐藏期静默防侧信道泄密。
  - 新增用户积分接口（`GET /api/v1/points/me`、`GET /api/v1/points/ledger`）与仅 Admin 可用的管理接口（规则读写、全站流水检索、`grant/spend/penalty` 手动调账、SIM 查重题目追回、比赛 DQ 追回、历史首 AC 一次性幂等补发及比赛完赛/金银铜牌积分发放）。
  - 扩展 `UserInfo` 与 `PublicUserProfile`（公开展示 `lifetime_points` 与 `growth_level`，`points_balance` 仅本人与 Admin 可见），排行榜列表新增 `lifetime_points`。
- **前端积分中心、成长徽章与管理后台**：
  - 新增 `GrowthLevelBadge.vue` 与亮/暗双主题 7 级成长色标及积分币色变量；个人主页新增成长等级徽章、双轨统计、升级与今日刷题上限进度条、未来社区权益解锁清单及分页流水表；顶部用户菜单展示成长等级与可用积分；全站排行榜行内轻量透出 `Lv.X` 徽章。
  - 后台新增 `/admin/points`（规则与风控配置、历史首 AC 一键补发、全站流水审计与手动调账），并在「比赛管理」集成一键发放竞赛积分、「代码查重」行尾集成一键追回违规积分；完整同步 `zh-CN` / `en-US` 双语包与错误码本地化。

### Changed
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步至 `3.6.0`。

---

## [3.5.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.5.0/PRD.md`](docs/releases/v3.5.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.5.0/DESIGN.md`](docs/releases/v3.5.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.5.0/RELEASE_NOTES.md`](docs/releases/v3.5.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0008_contest_ranking_rules.sql`）**：扩展 `scoring_rule` 新增 `leetcode`；`contests` 新增 `rule_config`、`unfrozen_at`、`is_rated`、`rating_calculated_at`；`contest_problems` 新增 `score` 与 `balloon_color`；新增 `contest_participants`（打星/DQ）与 `user_rating_history`；`users` 新增 `rating` / `max_rating` / `rated_contest_count` 与排名索引；幂等写入 `site.ranklist_exclude_staff`。
- **领域层纯函数引擎（`hgoj-domain`）**：
  - 新增 `contest_rules.rs`（`ContestRuleConfig` 强类型配置、校验、`ContestVisibilityState` 封榜与传统 OI 隐藏判定）。
  - 新增 `scoreboard.rs`（无 IO 纯函数赛榜引擎，覆盖 ACM/LeetCode/OI `best` & `last`、封榜 `?`、一血、严格并列与末次 AC 破平局、打星/DQ、比例/定额金银铜牌与题目统计汇总）。
  - 新增 `rating.rs`（无 IO 多人 Elo 期望排名 Rating 引擎，含并列中位与零和防膨胀校准）。
- **后端 REST API、防泄密守卫与缓存**：
  - 扩展 `GET /api/v1/contests/{id}/scoreboard` 与 `/scoreboard/export` 支持搜索/学校/仅看正式选手/管理员双视角预览、Redis 3 秒短缓存与升级版 UTF-8 BOM CSV。
  - 新增管理接口：`POST /api/v1/admin/contests/{id}/{unfreeze,refreeze,calculate-rating}` 与 `GET/PUT/DELETE /api/v1/admin/contests/{id}/participants`（含单事务全时间轴 Rating 重算）。
  - 新增全站全局排行榜接口：`GET /api/v1/ranklist/practice`（总榜/日/周/月/年 + 解题数/难度加权双排序，严格过滤隐藏题）、`GET /api/v1/ranklist/rating` 与 `GET /api/v1/users/{id}/rating-history`（Redis 15 秒短缓存），并扩展 `PublicUserProfile` 与 `SiteSettings.ranklist_exclude_staff`。
  - 赛内提交、全站提交、提交详情与 SSE 推送全面接入封榜防旁路与传统 OI 赛中统一脱敏守卫（`is_masked`）。
- **前端规则配置、专业赛榜、全站排行榜与个人主页**：
  - 管理端新增 5 套一键规则预设模板与折叠式细项规则编辑器（`ContestRuleEditor.vue`）、赛题分值/气球色快捷编排、参赛者打星/DQ 管理弹窗（`ContestParticipantsDialog.vue`）、Rated 开关与一键结算 Rating 及站点设置员工排除开关。
  - 公开端重构赛内排行榜（`ContestScoreboardTable.vue`、`ContestRuleSummaryBar.vue`、`ScoreboardCellDrawer.vue`），补齐我的排名置顶定位、搜索/学校/正式选手筛选、自动刷新、气球色标、奖牌徽章、封榜 `?`、汇总行与单元格下钻抽屉。
  - 顶部导航新增全站「排行榜（`/ranklist`）」双 Tab 页面（`RanklistView.vue`），个人主页升级展示全站排名、7 级 Rating 段位徽章与轻量纯 SVG Rating 走势图（`RatingBadge.vue`、`RatingChart.vue`）；完整同步 `zh-CN` / `en-US` 双语包与亮/暗双主题 CSS 变量。

### Changed
- **版本号与契约同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步至 `3.5.0`。

---

## [3.4.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.4.0/PRD.md`](docs/releases/v3.4.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.4.0/DESIGN.md`](docs/releases/v3.4.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.4.0/RELEASE_NOTES.md`](docs/releases/v3.4.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0007_human_verification.sql`）**：在 `settings` 表幂等写入互斥人机验证策略键 `site.captcha_provider`（依据存量 `site.captcha_enabled` 推导初始值 `"none"` / `"image"`），并保持与既有 SQL 切换脚本的双向兼容。
- **Cloudflare Turnstile 服务端校验模块（`backend/crates/api/src/turnstile.rs`）**：
  - 通过环境变量加载 `TURNSTILE_SITE_KEY`、`TURNSTILE_SECRET_KEY`（回退 `TURNSTILE_SECRET`）、`TURNSTILE_ALLOWED_HOSTNAMES`（回退 `TURNSTILE_HOSTNAMES`）与可选 `TURNSTILE_VERIFY_URL`，密钥在 `Debug` 与日志中脱敏且永不入库/不出站。
  - 调用 Cloudflare Siteverify API（10s 超时，Fail-Closed），严格校验 `success === true`、接口专属 `action`（`login` / `register` / `email_code`）与可选前端 `hostname` 白名单，配套本地 Mock HTTP 单元测试。
- **互斥人机验证策略与认证闭环**：
  - 新增 `CaptchaProvider` 领域枚举（`none` | `image` | `turnstile`），扩展 `SiteSettings`（`captcha_provider`、`turnstile_configured`、`turnstile_site_key`）与 `PATCH /api/v1/admin/settings`（后端未配置密钥时拒绝切换为 `turnstile` 并返回 `400 turnstile_not_configured`）。
  - `POST /api/v1/auth/login`、`POST /api/v1/auth/register`、`POST /api/v1/auth/email-code` 均新增 `turnstile_token` 并接入统一 `verify_human_verification()` 校验；启用任一种人机验证时发送邮箱验证码必须先通过对应验证。
- **前端 Turnstile 组件、页面改造与双语支持**：
  - 新增按需懒加载组件 `frontend/src/components/TurnstileWidget.vue`，显式渲染、自动跟随 HGOJ 亮/暗双主题与中英文切换，支持错误重试与一次性 token 自动重置。
  - 升级 `LoginView.vue`、`RegisterView.vue`（开启邮箱验证且启用 Turnstile 时未通过验证前禁用发送邮箱验证码按钮）与 `AdminSettingsView.vue`（升级为「不启用 / 图形验证码 / Cloudflare Turnstile」三选一互斥单选组及未配置告警），同步 `zh-CN` / `en-US` 语言包及 3 个新错误码映射。
  - 更新 `deploy/docker-compose.{yml,prod.yml,demo-prod.yml}` 与 `deploy/.env.prod.example` 透传 `TURNSTILE_*` 环境变量。

### Changed
- **生产发版冒烟检查适配 Cloudflare WAF 托管质询**：`.github/workflows/deploy-prod.yml` 的 `verify` 步骤在探测 `/` 与 `/problems` 页面路由时，除 HTTP `200` 外将 `403` 且包含 `cf-mitigated: challenge` 响应头识别为预期防护状态。
- **版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts` 版本号同步至 `3.4.0`。

---

## [3.3.0] - 2026-12-01

> 需求文档：[`docs/releases/v3.3.0/PRD.md`](docs/releases/v3.3.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.3.0/DESIGN.md`](docs/releases/v3.3.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.3.0/RELEASE_NOTES.md`](docs/releases/v3.3.0/RELEASE_NOTES.md)

### Added
- **数据库迁移（`0006_email_verification.sql`）**：`users` 新增 `email_verified` / `email_verified_at` 并一次性回填存量用户；`settings` 新增 `site.email_verification_required`（默认 `false`）；新增 `email_send_logs` 脱敏审计日志表与索引。
- **通用可扩展 `mail` 子模块与多通道路由**：
  - 抽象 `EmailProvider` Trait 与 `EmailRouter`（支持精确域名 > 最长通配后缀 > 默认通道路由与可降级错误链式自动切备）。
  - 内置通用异步 **SMTP** 通道（基于纯 Rust `lettre` + `rustls`，支持隐式 TLS 465 / STARTTLS 587 / 明文、`multipart/alternative` 中英文双语模板及 `SMTP_*` 环境变量零 JSON 快捷配置）。
  - 内置阿里云邮件推送 `SingleSendMail` HTTP API（`ACS3-HMAC-SHA256`）通道与本地开发兜底 `console` 日志通道。
- **邮箱验证码闭环与安全防刷**：
  - 新增 `POST /api/v1/auth/email-code` 与 Redis `EmailOtpStore`（6 位 `OsRng` 随机码、加盐 SHA-256 哈希、10 分钟 TTL、5 次试错作废、常数时间比对；60s 冷却 + 邮箱日限 5 次 + IP 每分钟 3 次/每日 20 次三层频控）。
  - 扩展 `POST /api/v1/auth/register`（支持 `email_code`，开启开关时强制校验并写入 `email_verified = true`；校验前先查用户名/邮箱冲突避免误耗有效 OTP）。
  - 新增 `GET /api/v1/admin/email-logs`（仅 Admin，分页筛选脱敏审计日志）并扩展 `SiteSettings`（`email_verification_required`、`mail_configured`）与 `PATCH /api/v1/admin/settings`。
- **前端交互与生产编排支持**：
  - 升级 `RegisterView.vue`（按开关动态展示邮箱验证码输入、60 秒倒计时按钮与图形验证码联动刷新）与 `AdminSettingsView.vue`（新增「注册需验证邮箱」开关与 `mail_configured` 告警提示），同步 `zh-CN` / `en-US` 双语及 5 个新错误码映射。
  - 更新 `deploy/docker-compose.{yml,prod.yml,demo-prod.yml}`、`deploy/.env.prod.example` 与 `deploy/mail.example.json`，完整支持 `SMTP_*`、`MAIL_CONFIG_PATH`、`MAIL_CONFIG_JSON` 与 `ALIYUN_DM_*` 环境变量透传及 `./mail:/etc/hgoj/mail:ro` 挂载。

### Changed
- **存量与教学账号默认已验证**：管理员批量生成比赛账号与 `hgoj-admin` 创建的管理员默认写入 `email_verified = true`。
- **版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 版本号同步至 `3.3.0`。

---

## [3.2.1] - 2026-11-30

> 缺陷修复版本：需求与技术方案沿用 [`v3.2.0`](docs/releases/v3.2.0/PRD.md) 与 [`v3.1.1`](docs/releases/v3.1.1/PRD.md)，按 PATCH 规范仅记录于本变更日志。

### Fixed
- **注册页邮箱输入框无法渲染导致注册接口报错**：`auth.register.emailPlaceholder` 中的未转义 `@`（`alice@example.edu`）被 `vue-i18n` 解析为 linked message 语法并在渲染期抛出 `Invalid linked format`，导致邮箱 `<el-input>` 渲染中断、提交时 `email` 为空；已改为字面量插值 `alice{'@'}example.edu`（`zh-CN` / `en-US` 同步修复）。
- **管理端批量重判页提交预览文案编译报错**：同步修复 `adminRejudge.preview.submissionMeta` 中未转义的 `@`（改为 `{nickname} ({'@'}{username}) · {language} · {time}`）。

### Changed
- **增强 `pnpm i18n:check` 语法编译门禁**：`frontend/scripts/check-i18n-keys.mjs` 在静态键覆盖率检查基础上，新增对 `zh-CN` / `en-US` 全部语言包文案的 `vue-i18n` 编译校验，防止未转义特殊字符（如 `@`）再次引发运行时渲染异常。
- **版本号同步**：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 版本号同步至 `3.2.1`；无数据库迁移、无 API 契约变更。

---

## [3.2.0] - 2026-11-30

> 需求文档：[`docs/releases/v3.2.0/PRD.md`](docs/releases/v3.2.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.2.0/DESIGN.md`](docs/releases/v3.2.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.2.0/RELEASE_NOTES.md`](docs/releases/v3.2.0/RELEASE_NOTES.md)

### Added
- **数据库搜索索引迁移（`0005_selector_search_indexes.sql`）**：为 `contests.title`、`users.nickname`、`users.username` 添加幂等 `pg_trgm` GIN 索引，支撑大数据量远程检索。
- **后端检索参数扩展**：
  - `GET /api/v1/admin/contests` 与 `GET /api/v1/contests` 新增可选 `q` 参数（支持 `#ID`/`CID` 精确匹配与标题模糊匹配，保持 Admin/Teacher 权限隔离）。
  - `GET /api/v1/submissions` 新增可选 `q` 参数（纯数字走主键 `s.id = $id` 快路径避免大表全扫，非数字匹配用户名/昵称/题目标题，保持隐藏题可见性红线）。
- **通用大数据量远程选择器组件**：新增 `composables/useRemoteSelect.ts` 与 `components/selectors/{ProblemSelector,ContestSelector,SubmissionSelector}.vue`，统一支持 `page_size=20` 远程分页、250ms 防抖、递增 `requestSeq` 防竞态、下拉底部「加载更多」、100 条渲染上限提示与 `cacheMap` 已选项回显。
- **重判防呆与预览**：`AdminRejudgeView` 按范围动态切换三类选择器，选中后展示目标详情摘要卡片，整题/整赛重判前增加二次确认框。

### Changed
- **管理端与关联页面升级**：`AdminContestsView`（编排赛题，支持防重与上下调序）、`AdminPlagiarismView`（比赛/题目筛选）、`ProblemListDetailView`（多选搜题 + 保留「批量粘贴 ID」模式）与公开端 `StatusView`（按题号/标题筛选题目）全面替换手工填 ID 输入。
- **i18n 与版本号同步**：同步补齐 `zh-CN` / `en-US` 双语键并通过 `pnpm i18n:check`；`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs`、`docs/openapi.json` 版本号同步至 `3.2.0`。

### Fixed
- **教师访问代码查重页首次报 403**：`AdminPlagiarismView` 在 Teacher 角色挂载时改为先预加载自建比赛并默认选中首场（无比赛时显示友好空态），不再无参请求查重接口。

---

## [3.1.2] - 2026-11-30

> 缺陷修复版本：需求与技术方案沿用 [`v3.1.1`](docs/releases/v3.1.1/PRD.md)，按 PATCH 规范仅记录于本变更日志。

### Fixed
- **用户菜单「退出登录」显示为 `nav.logout`**：`nav` 命名空间缺失 `logout` 键导致未翻译文案直接透出；已补齐 `zh-CN`（退出登录）与 `en-US`（Sign out）。

### Added
- **i18n 键覆盖率检查**：新增 `frontend/scripts/check-i18n-keys.mjs`（`pnpm i18n:check`），静态扫描 `t()` / `$t()` / `labelKey` / `keypath` / `extractApiError` 使用的键并与 `zh-CN` 语言包比对；已接入 CI `frontend-and-contract`，防止同类「键名直接显示在页面上」的问题再次流入发布。

---

## [3.1.1] - 2026-11-30

> 需求文档：[`docs/releases/v3.1.1/PRD.md`](docs/releases/v3.1.1/PRD.md) ｜ 技术设计：[`docs/releases/v3.1.1/DESIGN.md`](docs/releases/v3.1.1/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.1.1/RELEASE_NOTES.md`](docs/releases/v3.1.1/RELEASE_NOTES.md)

### Added
- **国际化基础设施**：引入 `vue-i18n@11`（Composition 模式），新增语言注册表 `i18n/registry.ts`、语言状态 `stores/locale.ts`、标题同步 `i18n/title.ts`、日期/数字格式化 `i18n/datetime.ts` 与统一切换控件 `components/LocaleSwitcher.vue`。
- **中英双语语言包**：按业务域拆分 26 个命名空间（`common` / `nav` / `auth` / `home` / `problem` / `problemDetail` / `lists` / `contests` / `contestDetail` / `status` / `submission` / `profile` / `catalog` / `errors` 及 12 个 `admin*` 子域），`en-US` 由 `MessageSchema` 强制与 `zh-CN` 键结构一致。
- **全站页面覆盖**：公开端（首页、题库、题面、题单、比赛/榜单、提交状态、提交详情、个人中心、登录/注册/改密）与全部管理后台页面（题目与数据、分类标签、题单、比赛、用户、公告、查重、重判、判题集群、语言、站点设置）完成文案抽取。
- **Element Plus 与格式化**：`<el-config-provider :locale>` 随语言切换分页、日期选择、空状态等内置文案；时间展示统一为 `formatDateTime` / `formatDate` / `formatNumber` / `formatRelativeTime`。
- **API 错误本地化**：`extractApiError` 按后端 `error.code` 映射 `errors.codes.*`，未命中回退后端 `message`，覆盖 17 个稳定错误码。
- **内置分类英文展示**：`i18n/catalog.ts` + `useCatalogLabels` 对内置题库分区（`slug`）、标签大类与 38 个内置算法标签提供英文名称，管理员重命名后回退原文。
- **文档**：新增 `docs/releases/v3.1.1/PRD.md`、`DESIGN.md`、`TASKS.md`、`RELEASE_NOTES.md` 与 `frontend/src/i18n/CONVENTIONS.md`（新增语言操作手册）。

### Changed
- 语言切换即时生效、刷新保持，首次访问按 `localStorage` → 浏览器语言 → 简体中文优先级自动选择；`<html lang>` 与 `document.title` 随语言同步。
- 题库难度枚举改为 `labelKey`，由 `DifficultyBadge` 统一本地化；题库表格状态/难度列与排序下拉在英文下加宽，避免截断。
- `frontend/package.json`、`backend/Cargo.toml`、`openapi.rs` 版本号同步至 `3.1.1`；无数据库迁移、无 API 契约变更。

---

## [3.1.0] - 2026-11-29

> 需求文档：[`docs/releases/v3.1.0/PRD.md`](docs/releases/v3.1.0/PRD.md) ｜ 技术设计：[`docs/releases/v3.1.0/DESIGN.md`](docs/releases/v3.1.0/DESIGN.md) ｜ 发布说明：[`docs/releases/v3.1.0/RELEASE_NOTES.md`](docs/releases/v3.1.0/RELEASE_NOTES.md)

### Added
- **数据库迁移 (`0004_problem_taxonomy.sql`)**：
  - 新增题库分区（`problem_banks`，预置 `main` 主题库、`intro` 入门与课程、`contest` 竞赛真题）、两层扁平算法标签（`tags` / `problem_tags`，预置 7 大类 38 个标准标签）以及 `pg_trgm` 标题/来源模糊搜索索引。
  - 为 `problems` 新增 4 级稀疏整数难度（`0` 未评定 / `100` 入门 / `200` 简单 / `300` 中等 / `400` 困难）与 `bank_id` 外键，自动将存量题归入默认分区。
  - 新增统一题单模型（`problem_lists` / `problem_list_items`），统一承载官方精选专题（`official`）、课程题单（`course`）与个人收藏夹/自定义题单（`personal`）。
  - 新增用户做题状态聚合表（`user_problem_status`）并从历史 `submissions` 自动回填，在提交创建、判题完成与管理员重判全链路事务内保持强一致。
- **后端 REST API & OpenAPI (`v3.1.0`)**：
  - 升级 `GET /api/v1/problems` 支持分区、多选难度、多标签（AND/OR）、做题状态、题单、仅看收藏、关键词（题号/标题/来源）与多维排序。
  - 新增 `GET /api/v1/problems/random`、`GET /api/v1/problems/stats`、`GET /api/v1/problem-banks`、`GET /api/v1/tags`。
  - 新增统一题单 CRUD、题单条目增删与排序、快捷星标收藏（`POST/DELETE /api/v1/problems/{id}/favorite`）与题目所属题单查询（`GET /api/v1/problems/{id}/lists`）。
  - 新增管理端分区/标签 CRUD 与批量分类打标接口（`POST /api/v1/admin/problems/batch`，单次最多 200 题）。
- **前端刷题体验与后台管理**：
  - 对标 LeetCode 重构题库首页（`ProblemListView.vue`）：分区 Tabs、精选专题卡片、可折叠分组标签云、多维筛选与排序、URL Query 双向同步、随机一题、防剧透「隐藏标签」开关、收藏星标、右侧个人刷题进度仪表盘与我的题单侧栏。
  - 新增题单广场（`/lists`）与题单详情页（`/lists/:id`，支持章节分组与题序编排），增强题目详情页（难度徽章、分区胶囊、一键收藏、加入题单弹窗与防剧透算法标签）。
  - 升级管理端题目页（多维筛选、分类编辑与多选批量打标），新增分类与标签管理（`/admin/taxonomy`）与专题/课程题单管理（`/admin/problem-lists`）。
- **种子题库升级**：更新 `scripts/seed-problem-bank.py`，支持幂等回填 33 道经典题的分区、4 级难度与算法标签，并初始化 4 套官方精选专题题单。

---

## [3.0.0] - 2026-11-29

> 需求文档：[`docs/releases/v3.0.0/PRD.md`](docs/releases/v3.0.0/PRD.md) ｜ 发布说明：[`docs/releases/v3.0.0/RELEASE_NOTES.md`](docs/releases/v3.0.0/RELEASE_NOTES.md) ｜ 架构与规范：[`docs/v3-spec-api-rbac-ui.md`](docs/v3-spec-api-rbac-ui.md)

HGOJ 第三代绿色重构里程碑版本，全面迁移至 **Rust (`axum` + `sqlx`) + PostgreSQL 18 + Redis 7 + Vue 3 + TypeScript** 技术栈，彻底移除旧版 Go Web、MySQL 与历史安全债务，并引入原生 Linux 沙箱判题与分布式判题控制面。

### Added

#### 架构与核心业务
- **后端 API 服务（`hgoj-api`）**：基于 `axum 0.8` + `sqlx 0.8` + `utoipa` 实现完整 `/api/v1` REST API、自动生成 OpenAPI 文档（Scalar 交互式文档 `/api/docs`）与前端 TypeScript 契约类型。
- **安全认证与 RBAC**：HttpOnly Cookie Session、常数时间 CSRF 校验与同源 Origin 校验、Argon2id 密码哈希、图形验证码、强制改密流程，以及 `Guest / User / Teacher / Admin` 四级权限控制。
- **核心 OJ 闭环**：公开题库浏览与分栏刷题页（CodeMirror 6 + KaTeX Markdown）、多语言代码提交、SSE 实时判题进度与逐测试点结果推送、提交记录与个人主页、系统公告与全站提交趋势统计。

#### 判题引擎、沙箱与集群控制面
- **原生 Linux 沙箱（`hgoj-sandbox`）**：结合 `rlimit`、`seccomp`、`Landlock`、进程隔离与独立编译环境，支持 **C / C++ / Java / Python / Go** 5 种主流语言真机编译与判题，完整覆盖 AC/PE/WA/TLE/MLE/OLE/RE/CE/IE 全部裁决。
- **Special Judge 支持**：支持上传并沙箱编译 HUSTOJ 规范与 Testlib 规范 SPJ 程序，支持 Subtask 分组评测与 OI 部分分（`pass_rate`）。
- **解耦 WebSocket 判题控制面（`JudgeHub` + `hgoj-judge`）**：判题节点零数据库/Redis 凭证，通过动态 Bearer Token 接入 WebSocket 调度，采用测试数据 SHA256 校验的纯 HTTP 本地缓存同步与缓存亲和调度，并配备租约回收与多 API 副本 Redis Pub/Sub 协调。
- **后台判题集群监控面板**：实时展示在线节点状态、负载遥测、运行中任务与队列深度，支持节点 Drain（排空）、断开连接及访问令牌动态签发与吊销。

#### 教学、竞赛与题库运维
- **竞赛与考试模式**：支持公开赛/私有密码赛、ACM 罚时与 OI 部分分榜单、封榜（`freeze_minutes`）、隐藏他人提交（`hide_other_submissions`）、限定允许语言与 CSV 成绩导出，支持 Teacher 独立管理自建比赛。
- **在线自定义输入自测（Custom Runs）**：支持选手在题目页使用自定义样例在线试运行并实时查看标准输出、标准错误与编译信息。
- **SIM 代码查重（Plagiarism）**：自动对 AC 提交进行相似度检测，支持管理员与比赛教师按题目/比赛检索高相似度记录。
- **FPS 1.1 / 1.2 导入导出**：支持 Free Problem Set XML 批量导入题目、测试数据与 SPJ，以及单题导出。
- **批量运维工具**：支持管理员批量生成学生账号、按范围重判（单题/单提交/比赛）、测试数据 Zip Slip 安全校验上传与下载、站点设置与语言开关管理。
- **一键演示栈与经典种子题库**：提供 Docker Compose 一键演示脚本（`scripts/demo-up.sh`）、全量 E2E 自动化验收脚本（`scripts/full-compose-test.sh`）以及含 33 道经典算法题的种子脚本（`scripts/seed-problem-bank.py`）。

### Changed
- **数据库全面迁移至 PostgreSQL 18**：通过 `sqlx` 正式迁移（`0001_init.sql`、`0002_v12_features.sql`、`0003_judge_control_plane.sql`）管理 Schema，使用 `FOR UPDATE SKIP LOCKED` 实现可靠判题任务队列。
- **前端全面重构为 Vue 3 SPA**：采用 Vue 3 + Vite + Element Plus + Pinia，支持亮色/暗色主题切换与响应式布局。

### Breaking Changes
- **不兼容 v1 / v2 旧库与旧账号**：v3 采用全新 PostgreSQL Schema 与 Argon2id 密码体系，不支持从旧版 MySQL/MD5 原地直接升级，需全新部署或通过 FPS XML 迁移题目数据。
- **判题核心替换**：原 HUSTOJ C 版判题核心仅保留于 `oracle/` 目录用于测试环境差分一致性验证，不再参与生产构建与运行。