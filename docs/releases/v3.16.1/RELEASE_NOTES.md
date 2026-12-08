# HGOJ v3.16.1 发布说明：桌面端默认内置 C/C++，其他语言按需下载

> **发布日期**：2026-12-08  
> **版本类型**：PATCH（桌面端工具链分发策略与交互优化；**零后端 API / 数据库迁移变更**）

---

## 核心变更

1. **安装包大幅瘦身（默认内置 C/C++，其余 4 语言按需下载）**
   - [fetch-toolchains.sh](../../../desktop/scripts/fetch-toolchains.sh) 与 [desktop-release.yml](../../../.github/workflows/desktop-release.yml) 默认采用 `--mode default`：仅内置 C/C++（`gcc` 14 + `clangd` + `clang-format` + Win/Linux `gdb`），安装包压缩体积由 ~1.1 GB 降至 **~250–350 MB**；同时保留 `--mode full` 供无外网机房构建离线全量包。
   - Python（~65 MB）、Java（~165 MB）、Go（~95 MB）、Rust（~240 MB）标记为 `on_demand` 按需下载包；宿主机 `PATH` 已安装对应编译器时自动复用，否则提示一键下载。
2. **工作台与设置页一键按需下载 / 卸载**
   - 新增 Tauri 白名单命令 `wb_install_toolchain_pack` 与 `wb_uninstall_toolchain_pack`：从 `toolchains-<arch>.json`（支持 `https://`、`http://` 与 `file://` 内网镜像）拉取归档、严格校验 SHA-256、暂存解压并复验完整性后原子切换 `current`；已下载的按需包可一键卸载释放磁盘空间（默认内置的 `gcc` 包受保护不可卸载）。
   - 工作台切换至未安装的按需语言或本地编译缺失编译器时，内联提示「按需下载（约 XX MB）」与「改用云端运行」，下载完成后自动刷新工具链状态。

## 验收记录
- 5 处版本号一致为 `3.16.1`（`backend/Cargo.toml`、`openapi.rs`、`frontend/package.json`、`desktop/Cargo.toml`、`tauri.conf.json`）。
- 全量 Docker Linux CI（[scripts/local-ci.sh](../../../scripts/local-ci.sh)）：`static`、`backend`（含 `cargo audit` 与 Linux `sandbox_regression`）、`frontend`（含 `pnpm audit`、124 项 Vitest 用例）、`desktop`（含按需下载/卸载单测与全 6 语言 E2E）全部通过。
