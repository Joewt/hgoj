# HGOJ v3.16.1 实施清单（TASKS）

- [x] **T1. 规划文档与版本号同步** — 创建 `docs/releases/v3.16.1/{PRD,DESIGN,TASKS,RELEASE_NOTES}.md`，5 处版本号同步至 `3.16.1`，重生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`
- [x] **T2. 桌面端 Rust 按需下载与卸载核心** — 扩展 `toolchains.rs`（`install_mode` / `estimated_size_mb` / `can_uninstall` / `install_pack_on_demand` / `uninstall_pack`）、`runner.rs`（`missing_pack`）、`commands.rs` / `main.rs` / `permissions/desktop-commands.toml`
- [x] **T3. 打包脚本与发布工作流默认瘦身** — `fetch-toolchains.sh` 默认 `--mode default`（仅内置 `gcc` C/C++，其余 4 语言 `on_demand`），更新基线 `manifest.json` 与 `.github/workflows/desktop-release.yml`
- [x] **T4. 前端工作台与设置页按需下载 UI** — 更新 `desktop.ts`、`zh-CN`/`en-US/workbench.ts`、`WorkbenchView.vue` 内联按需下载提示条与弹窗下载/卸载按钮、`assets/settings.html`
- [x] **T5. 单测与全量 Docker CI 验收** — 补充 Rust 按需下载/卸载单测与 Vitest 按需下载交互单测，运行 `scripts/local-ci.sh`（Docker Linux `arm64` static/backend/frontend/desktop + `amd64` desktop 双架构全通过）并更新 `CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md`
