# HGOJ v3.16.1 技术设计（DESIGN）：默认 C/C++ + 其他语言按需下载

## 1. 工具链元数据模型扩展

### `desktop/hgoj-tauri/resources/toolchains/manifest.json` & `toolchains.rs`
- `PackManifest` 增加 `install_mode: "bundled" | "on_demand"`（默认 `gcc` 为 `bundled`，`python`/`java`/`go`/`rust` 为 `on_demand`）与 `estimated_size_mb`。
- `PackStatus` 增加字段：
  - `install_mode: String`（`"bundled"` | `"on_demand"`）
  - `estimated_size_mb: u32`
  - `can_uninstall: bool`（仅 `install_mode == "on_demand"` 且已下载至可写目录 `writable_root/<pack>/current` 时为 `true`）
- `LocalCompileResult`（`runner.rs`）增加 `missing_pack: Option<String>`：当 `resolved.compiler.is_none()` 时回传对应包名（如 `"python"` / `"java"` / `"go"` / `"rust"`），供前端内联渲染一键下载按钮。

## 2. 新增 Tauri 白名单命令

1. `wb_install_toolchain_pack(pack: String, manifest_url: Option<String>) -> Result<String, String>`
   - 调用 `ToolchainManager::install_pack_on_demand(&pack, &resolved_manifest_url)`：拉取 `toolchains-<arch>.json`（支持 `https://`、`http://` 与 `file://` 本地镜像），定位对应包后复用 `install_pack_from_archive` 完成 SHA-256 校验、暂存解压、包内 manifest 复验与原子切换。
2. `wb_uninstall_toolchain_pack(pack: String) -> Result<String, String>`
   - 拒绝卸载 `"gcc"`（默认内置 C/C++ 包）；清理 `<writable_root>/<pack>` 目录释放空间。

两项命令同步注册于 `desktop/hgoj-tauri/src/main.rs` 与 `desktop/hgoj-tauri/permissions/desktop-commands.toml`。

## 3. 打包脚本与发布流水线变更

- `desktop/scripts/fetch-toolchains.sh` 新增 `--mode default|full`（默认 `default`）：
  - `default`：仅将 `gcc` 纳入安装包内置扫描，其余 4 包在 `manifest.json` 中记录 `install_mode: "on_demand"` 及推荐体积与源码链接。
  - `full`：保留全量 5 包扫描能力，供机房离线包构建使用。
- `.github/workflows/desktop-release.yml` 默认以 `--mode default` 打包（仅内置 C/C++），`workflow_dispatch` 提供 `toolchain_bundle_mode`（`default` / `full`）开关。

## 4. 前端与设置页交互

- `WorkbenchView.vue`：
  - 初始化及切换语言后检查当前语言对应包状态；若为 `on_demand` 且本地不可用（未下载且无可用系统编译器），在编辑器上方或自测面板展示按需下载横幅，提供「立即下载工具链（约 XX MB）」与「改用云端运行」。
  - 工具链弹窗展示「默认内置 / 按需下载」标签、预计体积、一键「按需下载」按钮与已下载包的「卸载」按钮。
- `desktop/hgoj-tauri/assets/settings.html`：同步展示安装模式、按需下载与卸载操作。
