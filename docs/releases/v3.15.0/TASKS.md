# HGOJ v3.15.0 实施清单（TASKS）

> 目标：把 [desktop/](../../../desktop/README.md) 原型提升为可分发、可自动更新的正式桌面客户端，并完成**系统浏览器设备授权**闭环。
> 边界：**判题协议零变更、业务页面零重写**；后端仅新增 `0016` 迁移与 3 个设备授权接口，前端仅新增 `/device-auth` 与最小桌面态配合。
> 用法：每完成一项把 `[ ]` 改 `[x]`，并在行尾补 `（验证命令 → 结果）`；跨会话续作时先读本文件与 [PRD](PRD.md)。

**图例**：P0–P7 为阶段；每项含「文件 / 验收 / 依赖 / 估时（人日）」。

---

## Phase 0 文档与评审

- [x] **T0.1 PRD**（`docs/releases/v3.15.0/PRD.md`）— 13 条 FR、设备授权、权限矩阵、NFR、14 条 AC、8 条 E2E 用例
- [x] **T0.2 DESIGN**（`DESIGN.md`）— 回环代理、本地代理 Cookie 鉴权、设备授权 `0016` 迁移与 API、桌面集成、分发与威胁模型
- [x] **T0.3 TASKS**（本文件）— 分阶段原子任务与验证命令
- [x] **T0.4 安装指南**（`INSTALL.md`）— 三平台安装/升级/卸载/排障
- [x] **T0.5 发布说明草稿**（`RELEASE_NOTES.md`）— 亮点与验收记录占位
- [x] **T0.6 原型验证** — Tauri 壳与 GPUI 对照均跑通 登录→题库→题面→提交→SSE 判题（[desktop/README.md](../../../desktop/README.md)）
- [x] **T0.7 需求交叉审阅与关键决策拍板** — 确认设备授权前移至 v3.15.0、采用本地 `HttpOnly` 代理 Cookie 鉴权、移除评论回复通知

---

## Phase 1 后端设备授权与 OpenAPI 同步（约 2.5 人日）

- [x] **T1.1 数据库迁移 `0016_device_auth.sql`**（0.5）
  - 文件：`backend/migrations/0016_device_auth.sql`、`backend/crates/db/src/device_auth.rs`
  - 内容：建 `device_auth_requests` 表（`device_code_hash`、`user_code`、状态机、过期索引），实现创建/查询/审批/原子单次消费/过期清理
  - 验收：`CI_REQUIRE_INTEGRATION=1 cargo test -p hgoj-db --test db_integration -- --test-threads=1` 在 PG18 实测 6/6 全绿（含 `0016` 迁移与 `device_auth_lifecycle_single_use_and_expiration`）
- [x] **T1.2 设备授权 3 接口与限流**（1.5）
  - 文件：`backend/crates/api/src/routes/device_auth.rs`、`routes/mod.rs`、`openapi.rs`
  - 内容：`POST /api/v1/auth/device/{start,approve,token}`，含 IP/轮询限流、`approve` 强制登录 + `verify_csrf`、`token` 签发独立新会话 Cookie + `csrf_token`
  - 验收：`cargo test --workspace --lib` 全绿；`CI_REQUIRE_INTEGRATION=1 cargo test -p hgoj-api --test api_integration -- --test-threads=1` 在 PG18 + Redis 7 实测 6/6 全绿（含 `device_auth_end_to_end_csrf_single_use_and_expiry`）
- [x] **T1.3 OpenAPI 导出与前端 schema 刷新**（0.5）
  - 命令：`./scripts/export-openapi.sh`
  - 验收：`docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已同步更新且 `cargo clippy --workspace --all-targets -- -D warnings` 零告警
- 阶段 DoD：后端 `fmt` / `clippy` / 单元与集成测试全绿

---

## Phase 2 桌面工程化落库（约 2 人日）

- [x] **T2.1 workspace 收敛**（0.5）
  - 文件：`desktop/Cargo.toml`
  - 内容：默认成员收敛为 `hgoj-client`、`hgoj-tauri`（`hgoj-gpui`、`hgoj-debug` 移入 `exclude`）
  - 验收：`cargo metadata --no-deps --format-version 1 | grep -c hgoj-gpui` → `0`
- [x] **T2.2 5 处版本一致性脚本**（0.5）
  - 文件：`desktop/scripts/prepare-desktop.sh`（新增）
  - 内容：断言 5 处版本一致；前端构建与产物同步至 `desktop/hgoj-tauri/dist`
  - 验收：`bash desktop/scripts/prepare-desktop.sh --skip-build` → `Version gate passed: 3.14.0`
- [x] **T2.3 桌面 CI**（1.0）
  - 文件：`.github/workflows/desktop-ci.yml`
  - 内容：三平台矩阵（macOS / Windows / Linux）+ 版本门禁 + `fmt` / `clippy` / `test` / `build`
  - 验收：已落库，待首个 PR 触发三平台实跑
- 阶段 DoD：`bash desktop/scripts/prepare-desktop.sh && cd desktop && cargo build -p hgoj-tauri` 通过；CI 绿

---

## Phase 3 代理加固与本地鉴权（约 5 人日）

- [x] **T3.1 一次性引导 URL 与本地代理 Cookie 鉴权**（1.5）— `auth.rs`、`server.rs`、`main.rs`（`cargo test -p hgoj-tauri` 单测 + `tests/proxy.rs` 通过）
- [x] **T3.2 上游与路径校验**（0.5）— `settings.rs`、`proxy.rs`（拒绝非法协议与路径穿越，读取 `/api/openapi.json` 站点版本）
- [x] **T3.3 CSP 与窗口安全**（0.5）— `tauri.conf.json`、`capabilities/default.json`（已收紧 CSP、关闭 `dangerousDisableAssetCspModification`）
- [x] **T3.4 错误包装**（0.5）— `proxy.rs`、`server.rs`（统一 `{"error":{"code","message"}}` 结构化错误与缺失 dist 兜底）
- [x] **T3.5 上传、下载与 SSE 健壮性**（1.5）— `proxy.rs`、`main.rs`（64 MB 上限、`on_new_window` 导出下载落盘、`.disable_drag_drop_handler()`、SSE 流式与重连）
- [x] **T3.6 日志与脱敏**（0.5）— `logging.rs`（5×2 MB 滚动文件 + 敏感凭据脱敏单测通过）
- 阶段 DoD：安全清单（DESIGN §9）全勾；`proxy.rs` 集成测试绿

---

## Phase 4 桌面集成（约 7.5 人日）

- [x] **T4.1 托盘**（1.5）— `main.rs`（完整托盘菜单 + 判题/比赛通知二级开关 + 左键显隐 + macOS 模板图标 `icon_templated`）
- [x] **T4.2 单实例 + 深链**（1.5）— `deep_link.rs`、`desktop.rs`、`server.rs`（5 类深链白名单单测全绿 + 本机锁与 `/__desktop_ipc/activate` 唤醒）
- [x] **T4.3 主窗口、初始化脚本与外链拦截**（1.0）— `main.rs`、`commands.rs`（只读 `__HGOJ_DESKTOP__`、`on_navigation`/`on_new_window`、`open_external_url` 校验）
- [x] **T4.4 窗口状态与缩放**（0.5）— `main.rs`、`settings.rs`、`commands.rs`（位置/尺寸/最大化持久化 + 0.5–2.0 缩放）
- [x] **T4.5 判题通知**（1.5）— `desktop.rs`、`proxy.rs`（SSE 订阅 + 补拉提交详情处理 `is_masked` + 256 去重与 1 分钟 5 条节流单测通过）
- [x] **T4.6 比赛提醒**（0.5）— `desktop.rs`（拉取 `/api/v1/contests?page=1&page_size=50` 本地按 `start_at` 过滤，10m/start 幂等提醒）
- [x] **T4.7 引导页与设置页**（1.5）— `assets/{onboarding,settings}.html`、`commands.rs`（健康检查、热切服清会话、诊断导出、打开日志、更新检查）
- [x] **T4.8 开机自启**（0.5）— `desktop.rs`（macOS LaunchAgent `--minimized` / Linux XDG / Windows Registry Run）
- 阶段 DoD：AC-4/5/6 + E2E-02/05/07 通过（macOS 先行）

---

## Phase 5 前端设备授权与桌面态配合（约 2.5 人日）

- [x] **T5.1 桌面标记工具与设备授权确认页**（1.0）— `utils/desktop.ts`、`env.d.ts`、`views/DeviceAuthView.vue`、`router/index.ts`、`stores/auth.ts`
- [x] **T5.2 登录页、个人中心 Passkey 与 Turnstile 桌面态配合**（1.0）— `LoginView.vue`、`PasskeyManager.vue`、`RegisterView.vue`、`ForgotPasswordView.vue`、`SecuritySection.vue`
- [x] **T5.3 i18n、样式与单测**（0.5）— `zh-CN`/`en-US` `{auth,profile,nav,errors}.ts` + `frontend/tests/{desktop-mode,device-auth}.test.ts`（`style:check` 0 err、`i18n:check` 2001 键全绿、`vue-tsc` 0 err、Vitest 16 文件 116 用例全绿、`vite build` 成功）

---

## Phase 6 打包、签名与分发（约 5 人日）

- [ ] **T6.1 图标与品牌资源**（0.5）`tauri icon` 生成 ICNS/ICO/PNG；托盘模板图；安装包横幅
- [ ] **T6.2 macOS 签名与公证**（1.5）Developer ID + `notarytool` + `stapler`；`spctl --assess` 通过；`codesign -dv` 校验
- [ ] **T6.3 Windows 安装包与签名**（1.0）NSIS + sha256 时间戳；SmartScreen 表现记录；卸载残留检查
- [ ] **T6.4 Linux 产物**（0.5）AppImage + deb；Ubuntu 22.04/24.04 验证字体与输入法
- [ ] **T6.5 独立分发存储与自动更新链路**（1.0）配置独立分发域（R2 `downloads.hgoj.ac` / Releases）、`latest.json`、公钥内置、stable/beta 通道
- [x] **T6.6 发布工作流与下载说明**（0.5）— `.github/workflows/desktop-release.yml` 已落库（含三平台构建与 `SHA256SUMS` 生成，签名/公证 secrets 待配置）
- 阶段 DoD：AC-10/AC-11 通过；三平台包可从零安装并升级一次

---

## Phase 7 测试与验收（约 4 人日）

- [x] **T7.1 代理集成测试**（1.0）`hgoj-tauri/tests/proxy.rs`：12 步全流程集成断言全部通过（引导令牌、本地 Cookie 剥离、Origin 拒绝、路径穿越、SSE、提交捕获、导出下载、版本探测、静态缓存、热切服清会话）
- [x] **T7.2 冒烟脚本**（0.5）`desktop/scripts/smoke-desktop.sh` 已落库（健康检查 + OpenAPI 版本 + 设备授权 `start`/`token(202)` + `hgoj-client` 冒烟）
- [ ] **T7.3 三平台手工矩阵**（1.0）13 场景 × 3 平台，结果记入 `RELEASE_NOTES.md`
- [ ] **T7.4 NFR 实测**（0.5）冷启动、内存、包体积，记录实测值
- [ ] **T7.5 退化路径**（0.5）站点不可达、错误地址、断网重连、设备授权超时/取消、更新失败
- [ ] **T7.6 契约与全栈验收**（0.5）`scripts/export-openapi.sh` 无未提交 diff；`full-compose-test.sh` 通过
- 阶段 DoD：AC-1…AC-14 全绿；E2E-01…E2E-08 全绿

---

## 发版前必查（沿用 `docs/releases/README.md` §4）

- [ ] **5 处版本号一致**：`backend/Cargo.toml` / `backend/crates/api/src/openapi.rs` / `frontend/package.json` / `desktop/Cargo.toml` / `desktop/hgoj-tauri/tauri.conf.json`
- [ ] `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 已随 `0016` 设备授权接口更新
- [ ] `CHANGELOG.md` 把 `[Unreleased]` 归档到 `[3.15.0] - YYYY-MM-DD`
- [ ] `docs/releases/v3.15.0/RELEASE_NOTES.md` 补全实测数据与已知限制
- [ ] `docs/releases/README.md` 状态改"已发布"并补发布说明链接
- [ ] `AGENTS.md` 当前基线版本改为 v3.15.0，下一迭代入口更新
- [ ] 桌面产物上传至独立分发存储（dmg / exe / AppImage / deb / `latest.json` / `SHA256SUMS`）
- [ ] 安全审计：`cargo audit`（含后端与桌面依赖）、`pnpm audit --prod --audit-level moderate`
- [ ] 至少一次"旧版 → 新版"真实升级验证

---

## 回滚预案

| 场景 | 动作 |
| --- | --- |
| 代理鉴权或设备授权缺陷 | 立即下线下载页与 `latest.json` 指回上一版；热修后发 PATCH |
| 首屏白屏（前端产物问题） | 回退 dist 重新打包，版本号 +1 PATCH |
| 升级后崩溃 | 清单回退 + 手动下载页兜底；收集诊断包 |
| 公证/签名问题 | 重签并发布同版本 `+build` 包，不改变功能版本号 |

---

## 工作量汇总

| 阶段 | 估时（人日） | 关键产出 |
| --- | --- | --- |
| P0 文档与评审 | 0.5 | 五份文档 + 原型 + 审阅拍板 |
| P1 后端设备授权 | 2.5 | `0016` 迁移 + 3 接口 + 集成测试 + OpenAPI |
| P2 桌面工程化 | 2.0 | workspace、5 处版本门禁、CI |
| P3 代理加固 | 5.0 | 本地 Cookie 鉴权 / CSP / 上传下载 / SSE / 日志 |
| P4 桌面集成 | 7.5 | 托盘 / 通知 / 深链 / 设置 / 自启 |
| P5 前端配合 | 2.5 | `/device-auth` + 桌面态登录/Passkey/Turnstile + 单测 |
| P6 打包分发 | 5.0 | 三平台包 + 签名 + 独立分发存储 + 更新 |
| P7 测试验收 | 4.0 | 集成测试 + 矩阵 + 实测 |
| **合计** | **29** | |
