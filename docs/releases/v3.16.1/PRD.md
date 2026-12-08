# HGOJ v3.16.1 需求文档（PRD）：桌面端工具链改为「默认 C/C++ + 其他语言按需下载」

> **版本类型**：PATCH（桌面端分发与工具链安装策略优化；**零后端 API / 数据库迁移变更**）  
> **发布目标**：解决 `v3.16.0` 全量内置 5 套工具链导致安装包体积过大（~1.1 GB）的问题。将桌面端调整为 **默认仅内置 C/C++（GCC 14）工具链**，Python / Java / Go / Rust 改为**按需一键下载**，在保证 C/C++ 开箱即用的同时将安装包体积压缩至 ~250–350 MB。

---

## 1. 核心需求（FR）

- **FR-1 默认内置 C/C++**：安装包仅随壳打包 `gcc` 工具链包（C11 / C++17 / GCC 14 / `clangd` / `clang-format` / Win&Linux `gdb` / macOS `lldb-libstdcxx.py`），安装后直接支持 C/C++ 本地编译、运行、补全、格式化与断点调试。
- **FR-2 其他语言按需下载**：Python、Java、Go、Rust 标记为 `on_demand` 按需下载包；未安装时若宿主机 PATH 已有可用版本可自动复用，否则在工作台与设置页给出清晰提示与预计下载体积。
- **FR-3 一键按需下载与卸载**：
  - 用户在工作台切换至未安装的按需语言，或本地运行命中缺失工具链时，顶部/自测面板内联提示并支持一键触发「按需下载」（拉取 `toolchains-<arch>.json` → 流式下载归档 → 严格 SHA-256 校验 → 暂存解压完整性复验 → `current` 目录原子切换）或一键降级「云端运行」。
  - 工具链管理弹窗与桌面设置页区分「默认内置」与「按需下载（约 XX MB）」标识，支持单包「按需下载」「更新」「修复」与已下载按需包的「卸载」（释放磁盘空间；默认内置的 `gcc` 包不可卸载）。
- **FR-4 离线机房兼容**：保留 `HGOJ_TOOLCHAIN_DIR` 离线目录与 `fetch-toolchains.sh --mode full` 全量打包参数，满足无外网机房统一预装需求。

## 2. 验收标准（AC）

- **AC-1**：`fetch-toolchains.sh` 默认模式（`--mode default`）仅扫描/打包 `gcc` 包，并把 `python` / `java` / `go` / `rust` 标记为 `on_demand`。
- **AC-2**：`ToolchainManager::overview()` 返回 `install_mode`（`bundled` / `on_demand`）、`estimated_size_mb` 与 `on_demand_downloadable`，且 `install_pack_on_demand` + `uninstall_pack` 具备完整 Rust 单元测试（含 SHA-256 校验失败拒绝、卸载 `gcc` 拒绝）。
- **AC-3**：工作台切换到未安装的按需语言（如 Python/Java/Go/Rust）时展示内联下载提示，点击「按需下载」调用 `wb_install_toolchain_pack` 并自动刷新状态；仍可一键切换云端运行。
- **AC-4**：前后端与桌面端 Docker CI（`scripts/local-ci.sh`）全绿，5 处版本号一致为 `3.16.1`。
