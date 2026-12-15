# HGOJ 版本管理规范与发布索引

本文档定义 **HGOJ v3+** 的版本规划、文档沉淀标准与发布核对流程，确保每个迭代版本都有可追溯的需求文档（PRD）、技术设计文档（DESIGN）、变更记录（CHANGELOG）与升级说明。

---

## 1. 版本总览

| 版本 | 状态 | 发布日期 | 核心主题 | 数据库迁移 | 版本文档 |
| :---: | :---: | :---: | --- | --- | --- |
| **v3.0.0** | 已发布 | 2026-11-29 | Rust + PostgreSQL 18 + Vue 3 绿色重构、原生沙箱与分布式判题控制面、竞赛/自测/查重/FPS 完整闭环 | `0001` – `0003` | [PRD](v3.0.0/PRD.md) · [发布说明](v3.0.0/RELEASE_NOTES.md) |
| **v3.1.0** | 已发布 | 2026-11-29 | 题库分类体系（分区 / 4 级难度 / 两层标签）、统一题单与收藏夹、LeetCode 风格题库与后台批量打标 | `0004` | [PRD](v3.1.0/PRD.md) · [技术设计](v3.1.0/DESIGN.md) · [实施清单](v3.1.0/TASKS.md) · [发布说明](v3.1.0/RELEASE_NOTES.md) |
| **v3.1.1** | 已发布 | 2026-11-30 | 全站中英文多语言（i18n）底座：语言注册表、语言包命名空间、Element Plus 与错误码本地化、内置分类英文名、可扩展新语言 | 无新增 | [PRD](v3.1.1/PRD.md) · [技术设计](v3.1.1/DESIGN.md) · [实施清单](v3.1.1/TASKS.md) · [发布说明](v3.1.1/RELEASE_NOTES.md) |
| **v3.1.2** | 已发布 | 2026-11-30 | PATCH：修复用户菜单「退出登录」未国际化（`nav.logout` 键缺失），新增 `pnpm i18n:check` 键覆盖率检查并接入 CI | 无新增 | [变更日志](../../CHANGELOG.md) |
| **v3.2.0** | 已发布 | 2026-11-30 | 管理端与关联场景可搜索实体选择器（题目/比赛/提交大数据量远程分页、重判防呆预览、查重教师引导） | `0005` | [PRD](v3.2.0/PRD.md) · [技术设计](v3.2.0/DESIGN.md) · [实施清单](v3.2.0/TASKS.md) · [发布说明](v3.2.0/RELEASE_NOTES.md) |
| **v3.2.1** | 已发布 | 2026-11-30 | PATCH：修复 `vue-i18n` 未转义 `@` 导致注册页邮箱输入框渲染失败及重判预览报错，`pnpm i18n:check` 增补文案编译校验 | 无新增 | [变更日志](../../CHANGELOG.md) |
| **v3.3.0** | 已发布 | 2026-12-01 | 邮箱验证与多通道可扩展邮件路由（内置通用 SMTP + 阿里云 DirectMail HTTP + Console 通道，支持按域名路由、失败降级、Redis 三层防刷与脱敏审计） | `0006` | [PRD](v3.3.0/PRD.md) · [技术设计](v3.3.0/DESIGN.md) · [实施清单](v3.3.0/TASKS.md) · [发布说明](v3.3.0/RELEASE_NOTES.md) |
| **v3.4.0** | 已发布 | 2026-12-01 | 登录/注册/发邮箱验证码可选人机验证（关闭 / 图形验证码 / Cloudflare Turnstile 互斥三选一）、Siteverify 服务端强校验与生产冒烟 WAF 托管质询兼容 | `0007` | [PRD](v3.4.0/PRD.md) · [技术设计](v3.4.0/DESIGN.md) · [实施清单](v3.4.0/TASKS.md) · [发布说明](v3.4.0/RELEASE_NOTES.md) |
| **v3.5.0** | 已发布 | 2026-12-01 | 竞赛排名规则引擎、专业赛榜与全站全局排行榜（ACM/LeetCode/IOI/传统 OI 5 套预设与可配规则、封榜 `?` 与手动解榜、打星/DQ 与奖牌线、全站刷题周期榜 + 竞赛 Rating 体系） | `0008` | [PRD](v3.5.0/PRD.md) · [技术设计](v3.5.0/DESIGN.md) · [实施清单](v3.5.0/TASKS.md) · [发布说明](v3.5.0/RELEASE_NOTES.md) |
| **v3.6.0** | 已发布 | 2026-12-01 | 全站双轨积分账本、成长等级与防刷风控底座（可用积分 + 累计成长值双轨、`point_ledger` 幂等账本、难度分级首 AC 与每日上限、竞赛奖励与查重/DQ 追回、未来社区权限门槛预留） | `0009` | [PRD](v3.6.0/PRD.md) · [技术设计](v3.6.0/DESIGN.md) · [实施清单](v3.6.0/TASKS.md) · [发布说明](v3.6.0/RELEASE_NOTES.md) |
| **v3.7.0** | 已发布 | 2026-12-01 | 社区评论区与内容安全治理体系（公开题与比赛赛后楼中楼讨论、复用成长值准入门槛、多维频控/指纹去重反水军、抗绕过敏感词与预审/熔断、赛中自动锁评防泄题、举报折叠与禁言/扣分治理中心） | `0010` | [PRD](v3.7.0/PRD.md) · [技术设计](v3.7.0/DESIGN.md) · [实施清单](v3.7.0/TASKS.md) · [发布说明](v3.7.0/RELEASE_NOTES.md) |
| **v3.8.0** | 已发布 | 2026-12-01 | UI 设计系统收敛与全站体验打磨（完整设计令牌与 Element Plus 桥接、主题三态与首屏防闪烁、全站令牌迁移与 `pnpm style:check` 门禁、移动端响应式导航/侧栏/表格、骨架屏与空状态、核心大文件拆分；纯前端） | 无新增 | [PRD](v3.8.0/PRD.md) · [技术设计](v3.8.0/DESIGN.md) · [实施清单](v3.8.0/TASKS.md) · [发布说明](v3.8.0/RELEASE_NOTES.md) |
| **v3.9.0** | 已发布 | 2026-12-02 | 个人主页与个人中心重构（GitHub 风格公开主页：邮箱头像/签名/难度进度环/提交热力图/Rating 段位曲线；个人中心左侧菜单 + 右侧功能区与独立子路由，修改密码并入；大库排名 Redis Hash O(1) 缓存） | `0011` | [PRD](v3.9.0/PRD.md) · [技术设计](v3.9.0/DESIGN.md) · [实施清单](v3.9.0/TASKS.md) · [发布说明](v3.9.0/RELEASE_NOTES.md) · [Demo](v3.9.0/demo/profile-demo.html) |
| **v3.9.1** | 已发布 | 2026-12-02 | PATCH：调整成长等级积分门槛曲线（`0 / 150 / 600 / 2000 / 5500 / 14000 / 36000`），按 1 个月 Lv.2 / 4 年 Lv.6 延缓高阶升级节奏 | 无新增 | [变更日志](../../CHANGELOG.md) |
| **v3.9.2** | 已发布 | 2026-12-02 | 邮箱验证流程重构（注册免验默认未验证、个人中心补验 `+1` 积分）、管理员修改用户邮箱、未验证邮箱操作限制与比赛豁免、已验证邮箱自助找回密码（不迁移旧用户邮箱） | `0012` | [PRD](v3.9.2/PRD.md) · [技术设计](v3.9.2/DESIGN.md) · [实施清单](v3.9.2/TASKS.md) · [发布说明](v3.9.2/RELEASE_NOTES.md) |
| **v3.10.0** | 已发布 | 2026-12-02 | 通行密钥（Passkey / WebAuthn）登录与多设备管理（环境变量显式区分 RP ID、显式区分账密/通行密钥弹窗登录且豁免人机验证、已验证邮箱+二次邮箱验证码防误耗绑定、多密钥来源自动识别、后台开关与用户密钥运维） | `0013` | [PRD](v3.10.0/PRD.md) · [技术设计](v3.10.0/DESIGN.md) · [实施清单](v3.10.0/TASKS.md) · [发布说明](v3.10.0/RELEASE_NOTES.md) |
| **v3.10.1** | 已发布 | 2026-12-02 | PATCH：重置密码后重建会话与 CSRF（可直接登录，登录页不再报「请刷新页面」）、路由守卫认证引导超时与异常容错、chunk 加载失败整页兜底 + 启动占位/导航进度条、`index.html` no-cache 与 `/assets` 长缓存且缺失返回 404 | 无新增 | [PRD](v3.10.1/PRD.md) · [技术设计](v3.10.1/DESIGN.md) · [实施清单](v3.10.1/TASKS.md) · [发布说明](v3.10.1/RELEASE_NOTES.md) |
| **v3.10.2** | 已发布 | 2026-12-02 | PATCH 安全加固：后端 12 个直接依赖升到当前稳定主版本（`sqlx 0.9` / `redis 1.8` / `utoipa 6` / `zip 9` / `reqwest 0.13` / `rand 0.10` 等）+ 前端 `katex 0.19`，清零 Dependabot 与 RustSec 告警；内置 Rust 判题语言；CI 新增 `cargo audit` 与 `pnpm audit` 门禁；`AGENTS.md` 增加依赖新鲜度红线 | `0014` | [PRD](v3.10.2/PRD.md) · [技术设计](v3.10.2/DESIGN.md) · [实施清单](v3.10.2/TASKS.md) · [发布说明](v3.10.2/RELEASE_NOTES.md) |
| **v3.11.0** | 已发布 | 2026-12-02 | 前端工具链大版本升级（Vite 8/rolldown、vue-tsc 3、TypeScript 6、vue-router 5、Pinia 4、markdown-it 15、openapi-fetch 0.17、cf rc.7）+ 部署拉镜像超时 `PULL_TIMEOUT` 180s→900s（修复 v3.10.2 生产/演示部署失败）；清除最后 2 条 dev 依赖告警 | 无新增 | [PRD](v3.11.0/PRD.md) · [技术设计](v3.11.0/DESIGN.md) · [实施清单](v3.11.0/TASKS.md) · [发布说明](v3.11.0/RELEASE_NOTES.md) |
| **v3.11.1** | 已发布 | 2026-12-02 | PATCH：`PULL_TIMEOUT` 900s→1800s（judge 镜像 519MB 在 0.58MB/s 链路下拉不完）+ 部署 SSH 会话保活（修复演示部署 12 分钟后隧道断开）；功能与 v3.11.0 一致 | 无新增 | [PRD](v3.11.1/PRD.md) · [技术设计](v3.11.1/DESIGN.md) · [实施清单](v3.11.1/TASKS.md) · [发布说明](v3.11.1/RELEASE_NOTES.md) |
| **v3.11.2** | 已发布 | 2026-12-02 | PATCH：提交状态页用户名/昵称模糊搜索、全站搜索 LIKE 通配符转义（`%`/`_`/`\`）、搜索框清空即时刷新、搜索重复请求收敛、比赛榜单空态与人数修正 | 无新增 | [PRD](v3.11.2/PRD.md) · [技术设计](v3.11.2/DESIGN.md) · [实施清单](v3.11.2/TASKS.md) · [发布说明](v3.11.2/RELEASE_NOTES.md) |
| **v3.12.0** | 已发布 | 2026-12-03 | MINOR：首页内容优化（赛事聚焦、最近提交、排名 Top 5、精选题单、今日通过率；三段式布局）+ 新增聚合读接口 `GET /api/v1/stats/home`（首屏请求 3→2）+ 导航文案「提交状态→提交」「排行榜→排名」 | 无新增 | [PRD](v3.12.0/PRD.md) · [技术设计](v3.12.0/DESIGN.md) · [实施清单](v3.12.0/TASKS.md) · [发布说明](v3.12.0/RELEASE_NOTES.md) · [效果图](v3.12.0/demo/home-demo.html) |
| **v3.13.0** | 已发布 | 2026-12-03 | MINOR：管理后台扩充（运营总览仪表盘 + 用户 360 详情/列表富字段 + 后台导航分组；新增 3 个 Admin 只读接口） | 无新增 | [PRD](v3.13.0/PRD.md) · [技术设计](v3.13.0/DESIGN.md) · [实施清单](v3.13.0/TASKS.md) · [发布说明](v3.13.0/RELEASE_NOTES.md) |
| **v3.14.0** | 已发布 | 2026-12-05 | MINOR：全局讨论广场（多频道楼中楼 + 全站最新动态流）、首页「社区热议」聚合卡片、用户端个人中心「我的评论 / 收到的回复」管理、以及管理端评论全生命周期治理升级（KPI/批量处置/详情抽屉/编辑置顶/讨论频道与用户 360 评论 Tab） | `0015` | [PRD](v3.14.0/PRD.md) · [技术设计](v3.14.0/DESIGN.md) · [实施清单](v3.14.0/TASKS.md) · [发布说明](v3.14.0/RELEASE_NOTES.md) · [效果图](v3.14.0/demo/discussions-demo.html) |
| **v3.15.0** | 并入 v3.16.0 | 2026-12-08 | MINOR：桌面客户端（Tauri 2 壳复用 Web 端 + 系统浏览器设备授权 + 本地代理 Cookie 鉴权 + 托盘/判题与比赛通知/深链/自动更新；判题仍在远端） | `0016` | [PRD](v3.15.0/PRD.md) · [技术设计](v3.15.0/DESIGN.md) · [实施清单](v3.15.0/TASKS.md) · [安装指南](v3.15.0/INSTALL.md) · [发布说明](v3.15.0/RELEASE_NOTES.md) |
| **v3.16.0** | 已发布 | 2026-12-08 | MINOR：桌面客户端 + 桌面工作台（公开题/比赛题独立窗口 + 6 语言/5 套工具链全量内置、C/C++ 三平台统一 GCC 14、macOS 分架构独立打包与外壳/工具链解耦更新 + LSP 补全/诊断 + DAP 断点调试 + 内置终端 + 系统浏览器设备授权；判题仍在远端） | `0016` | [PRD](v3.16.0/PRD.md) · [技术设计](v3.16.0/DESIGN.md) · [实施清单](v3.16.0/TASKS.md) · [下载指引](v3.16.0/DOWNLOAD.md) · [发布说明](v3.16.0/RELEASE_NOTES.md) |
| **v3.16.1** | 已发布 | 2026-12-08 | PATCH：桌面端工具链改为默认内置 C/C++（GCC 14）、Python/Java/Go/Rust 按需一键下载与卸载（显著瘦身安装包体积，保留 `--mode full` 与 `HGOJ_TOOLCHAIN_DIR` 离线机房模式） | 无新增 | [PRD](v3.16.1/PRD.md) · [技术设计](v3.16.1/DESIGN.md) · [实施清单](v3.16.1/TASKS.md) · [发布说明](v3.16.1/RELEASE_NOTES.md) |
| **v3.16.2** | 已发布 | 2026-12-08 | PATCH：修复桌面工作台内置终端卡在「正在连接本地 PTY…」问题（新增一次性 WS 握手票据兼容 macOS WKWebView，修复 `WorkbenchTerminal.vue` 响应式更新与失败态展示，覆盖 PTY / LSP / DAP 三通道） | 无新增 | [发布说明](v3.16.2/RELEASE_NOTES.md) |
| **v3.16.3** | 已发布 | 2026-12-08 | PATCH：桌面客户端三平台品牌应用图标与系统托盘图标补全（由 `favicon.svg` 生成完整 10 规格 macOS `icon.icns`、7 分辨率 Windows `icon.ico`、透明底 macOS 菜单栏模板图标 `tray-template.png` 及全套 PNG） | 无新增 | [发布说明](v3.16.3/RELEASE_NOTES.md) |
| **v3.17.0** | 已发布 | 2026-12-10 | MINOR：通用日志审计（AuditEvent + 管理端中间件 + 登录安全事件 + 多维查询/CSV/按分类保留 + Admin 页面；可扩展新来源/分类/动作） | `0017` | [PRD](v3.17.0/PRD.md) · [技术设计](v3.17.0/DESIGN.md) · [实施清单](v3.17.0/TASKS.md) · [发布说明](v3.17.0/RELEASE_NOTES.md) |
| **v3.18.0** | 已发布 | 2026-12-12 | MINOR：社区盘活与全站体验升级（独立题解区与积分打赏、站内通知中心、题目多组样例、活跃会话与设备管理、用户自助换绑邮箱、前端 Element Plus 按需引入与拆包瘦身） | `0018` | [PRD](v3.18.0/PRD.md) · [技术设计](v3.18.0/DESIGN.md) · [实施清单](v3.18.0/TASKS.md) · [发布说明](v3.18.0/RELEASE_NOTES.md) |
| **v3.19.0** | 已发布 | 2026-12-12 | MINOR：通用资源存储、资源库与用户头像（public_id 防枚举、本地/S3/阿里云 OSS 可切换、引用与回收站、头像先审后显、完整题目包与一次性直传票据） | `0019` | [PRD](v3.19.0/PRD.md) · [技术设计](v3.19.0/DESIGN.md) · [实施清单](v3.19.0/TASKS.md) · [发布说明](v3.19.0/RELEASE_NOTES.md) · [存储验收](v3.19.0/STORAGE_ACCEPTANCE.md) |
| **v3.19.1** | 已发布 | 2026-12-13 | PATCH：后台站点设置分区化与分组保存（6 页签、局部 PATCH、脏标记与离开确认、`?tab=` 深链、存储面板嵌入、只读运行状态补显；纯前端，无迁移/无契约变更） | 无新增 | [PRD](v3.19.1/PRD.md) · [技术设计](v3.19.1/DESIGN.md) · [实施清单](v3.19.1/TASKS.md) · [发布说明](v3.19.1/RELEASE_NOTES.md) |
| **v3.20.0** | 已发布 | 2026-12-13 | MINOR：多主题体系（主题 × 明暗两维、经典/极客/纸感/Solarized/Nord 5 套主题、管理员默认主题、个人中心独立外观页与「跟随站点默认」（顶部仅保留明暗三档）、代码编辑器主题化、后台外观页签；布局重排顺延至 v3.21.0） | `0020` | [PRD](v3.20.0/PRD.md) · [技术设计](v3.20.0/DESIGN.md) · [实施清单](v3.20.0/TASKS.md) · [发布说明](v3.20.0/RELEASE_NOTES.md) |
| **v3.21.0** | 已发布 | 2026-12-14 | MINOR：核心页布局重排（1320px 内容宽度、响应式导航——≥1280px 7 扁平 / 768–1279px 4 主入口 / <768px 抽屉分组、首页 hero/数据带/1.9 栅格、题目详情 52/48 可拖拽与比例记忆、结果面板可拖拽高度；列表/个人中心/后台顺延 v3.22.0） | 无新增 | [PRD](v3.21.0/PRD.md) · [技术设计](v3.21.0/DESIGN.md) · [实施清单](v3.21.0/TASKS.md) · [发布说明](v3.21.0/RELEASE_NOTES.md) · [布局验收](v3.21.0/LAYOUT_ACCEPTANCE.md) |
| **v3.22.0** | 已发布 | 2026-12-14 | MINOR：列表、个人中心与后台布局重排（题库粘性筛选 + 可折叠统计栏 + 移动端筛选抽屉、比赛全宽表格列宽、个人中心 220px / 用户主页 280px 侧栏、后台 13 个页面统一 PageHeader 与列表页粘性页头、设置表单 960px；无迁移 / 无契约变更） | 无新增 | [PRD](v3.22.0/PRD.md) · [技术设计](v3.22.0/DESIGN.md) · [实施清单](v3.22.0/TASKS.md) · [发布说明](v3.22.0/RELEASE_NOTES.md) · [布局验收](v3.22.0/LAYOUT_ACCEPTANCE.md) |
| **v3.23.0** | 已发布 | 2026-12-15 | MINOR：教学竞赛闭环与判题进阶（班级 / 课程作业、赛中答疑、虚拟参赛、Subtask 部分分、测资在线管理与标程、Polygon / Hydro 题包导入） | `0021` – `0025` | [PRD](v3.23.0/PRD.md) · [技术设计](v3.23.0/DESIGN.md) · [实施清单](v3.23.0/TASKS.md) · [验收矩阵](v3.23.0/ACCEPTANCE.md) · [发布说明](v3.23.0/RELEASE_NOTES.md) |

> 历史版本 `v1.0`、`v1.1`、`v2.0.0` 为早期 Go + MySQL + C 判题核心实现，保留于对应 Git Tag；自 **v3.0.0** 起采用本规范统一管理。

---

## 2. 版本号与分支约定

1. **语义化版本（SemVer 2.0.0）**：`MAJOR.MINOR.PATCH`
   - `MAJOR`：不兼容的架构或协议级重构（如 `v3.0.0`）。
   - `MINOR`：向下兼容的新特性迭代与 Schema 增量迁移（如 `v3.1.0` 题库分类升级）。
   - `PATCH`：向下兼容的 Bug 修复、安全加固与性能优化（如 `v3.1.1`）。
2. **Git Tag 与分支**：
   - 正式发布均打带注释标签：`v<MAJOR>.<MINOR>.<PATCH>`（例如 `v3.0.0`、`v3.2.1`）。
   - 每个 `MINOR` 版本建议在特性分支开发（如 `feat/v3.1.0-problem-taxonomy`），验收通过后合并回 `master` 并打 Tag。
   - 推送位于 `master` 历史上的 `vX.Y.Z` Tag 后，`.github/workflows/deploy-prod.yml` 会自动校验版本号一致性（`Cargo.toml` / `package.json` / `openapi.rs`），构建固定版本镜像并自动部署生产前后端（Cloudflare Worker `hgoj-web` + `joe-dev-tx-shanghai:/opt/hgoj`）。

---

## 3. 单版本文档目录标准

每个 `MAJOR` / `MINOR` 版本在 `docs/releases/vX.Y.Z/` 下维护独立目录：

```text
docs/releases/vX.Y.Z/
├── PRD.md            # 必填：需求文档（背景、用户场景、功能清单 FR、非功能需求 NFR、权限与验收标准）
├── DESIGN.md         # 推荐：技术设计文档（Schema/Migration、API 契约、前端交互、存量迁移与演进路线）
├── TASKS.md          # 推荐（AI 协作核心）：分阶段实施清单、目标文件路径、验证命令与实时进度勾选
└── RELEASE_NOTES.md  # 发布时必填：发布说明（核心亮点、升级/迁移步骤、Breaking Changes、验收记录）
```

> **AI 协作提示**：项目根目录维护了面向各类 AI 编程助手的统一上下文与架构红线 [`AGENTS.md`](../../AGENTS.md)（以及兼容引用 [`CLAUDE.md`](../../CLAUDE.md)）。每个新版本在开写代码前先落盘 `PRD.md`、`DESIGN.md` 与 `TASKS.md`，并在每完成一个阶段后及时勾选 `TASKS.md`，即可保证跨会话或切换 AI 工具时无缝接力。

> 说明：`PATCH` 版本（如 `v3.1.1`）若仅含缺陷修复，可直接在根目录 [`CHANGELOG.md`](../../CHANGELOG.md) 中记录，无需单独建子目录；若涉及重要安全修复或数据迁移，再补充独立说明。

---

## 4. 版本号同步清单与发布检查项

当一个版本开发完成准备正式发布（例如 `v3.1.0` 合入前）时，必须同步检查并更新以下文件：

- [ ] `backend/Cargo.toml`：`[workspace.package].version`
- [ ] `frontend/package.json`：`"version"`
- [ ] `backend/crates/api/src/openapi.rs`：`#[openapi(info(version = "..."))]`
- [ ] `desktop/Cargo.toml`（`[workspace.package].version`）与 `desktop/hgoj-tauri/tauri.conf.json`：桌面端 5 处版本一致性门禁 `desktop/scripts/prepare-desktop.sh --check-versions`
- [ ] `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`（通过 `scripts/export-openapi.sh` 与 `pnpm gen:api` 重新生成）
- [ ] 根目录 [`CHANGELOG.md`](../../CHANGELOG.md)：将 `[Unreleased]` 下已实现条目归档到对应 `[X.Y.Z] - YYYY-MM-DD` 标题下
- [ ] `docs/releases/vX.Y.Z/TASKS.md`：全部阶段已勾选完成
- [ ] `docs/releases/vX.Y.Z/RELEASE_NOTES.md`：补全发布说明与数据库迁移升级指引
- [ ] `docs/releases/README.md` 与 [`AGENTS.md`](../../AGENTS.md)：更新版本总览表状态、当前基线版本与下一迭代入口
- [ ] 自动化验证通过：`cargo test`、`pnpm build`、`bash scripts/full-compose-test.sh`
