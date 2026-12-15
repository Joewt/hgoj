# HGOJ Deploy

独立的 HGOJ v3 内网部署与运维桌面客户端，使用 **纯 Rust + GPUI** 构建（单二进制、原生 GPU 渲染、无 WebView / 无 sidecar）。

它不修改 `backend/`、`frontend/`、`deploy/` 中的现有代码；仅通过 Docker Compose、HGOJ admin API 与判题 WebSocket 控制面管理比赛服务。

---

## 目录结构

```text
tools/hgoj-deploy/
├── Cargo.toml                  # Rust workspace（core + app）
├── assets/icons/               # 多平台应用图标（.icns / .ico / .png）
├── scripts/build-macos.sh      # 打包 macOS dist/HGOJ Deploy.app 并 ad-hoc 签名
├── vendor/                     # 本地 vendored gpui / gpui-macros 0.3.0
└── crates/
    ├── core/                   # 配置、Docker Compose 编排、HGOJ admin API、备份、体检、服务层
    └── app/                    # GPUI 桌面应用（bin: hgoj-deploy）
        └── src/
            ├── main.rs         # 窗口、菜单栏、Dock 菜单、关闭保护与退出清理
            ├── app.rs          # AppRoot 状态机、异步流程、定时刷新与快捷键
            ├── bus.rs          # Tokio 后台服务线程与 UI 事件桥
            ├── icons.rs        # 45 个内置矢量 SVG 图标
            ├── input.rs        # 支持滚动裁剪、焦点高亮、密码显隐与 Tab 切换的文本输入组件
            ├── i18n.rs         # 中英双语、错误码与任务事件本地化
            ├── ui.rs           # 浅色/深色/跟随系统三态主题与设计令牌
            └── views/          # 模块化视图（wizard/overview/services/judges/logs/backups/settings/overlays）
```

---

## 核心能力

- **两种角色**：
  - **主控端**：运行 web / api / PostgreSQL 18 / Redis 7 / RustFS（默认 S3 对象存储并自动建桶与写入后台加密配置），可选本机 judge 容器（首启通过 bootstrap token 自动上线，不依赖 admin 登录）。
  - **判题机**：仅运行 judge 容器，主动出站连接主控端，不开放入站端口。
- **三步首启向导**：角色选择与环境体检、端口实时检测、数据目录选择、管理员密码自动生成/显隐/复制、完整 HGOJ 版本列表浏览、自定义镜像 / `ghcr.hgoj.ac` 镜像站 / 镜像平台（Apple Silicon 自动 `linux/amd64`）、实时终端日志进度。
- **概览控制台**：状态卡（内网地址复制、一键打开比赛系统、实时运行时长）、4 项关键指标卡、快捷启停/重启/立即备份/添加判题机、可点击直达日志的服务状态条、最近事件流与可关闭安全提示。
- **服务、环境变量与本机判题**：核心服务状态/健康度/镜像端口表格、单服务重启、直达服务日志、**按服务精确编辑与修复环境变量（Env）**（支持生效值检查、常用变量快填、单项覆盖/恢复默认、剪贴板 `.env` 粘贴导入与导出、一键重建目标容器生效）；本机判题并发 `-`/`+` 调节（1–8）、单容器重启与移除。
- **判题机与节点治理**：本机判题、已登记远程判题（版本不一致提醒、详情与一次性接入信息弹窗）、HGOJ admin API 在线节点心跳/负载监控与**强制断开节点**；判题机角色支持实例数/并发调整与一键重连。
- **实时终端日志**：深色终端视图，服务筛选、关键词搜索、级别筛选、自动跟随/暂停与未读条数提示（「跳到最新」）、复制当前视图、导出 `.log` 文件、清空。
- **数据库备份与恢复**：一键创建 PostgreSQL 快照、列表定位到系统文件管理器、一键恢复或选择外部 `.sql` 文件恢复、安全删除备份。
- **设置与高级运维**：网络端口检测与跨平台防火墙放行命令复制、管理员登录（优先**浏览器设备授权**，备用密码登录与验证码自动绕过/恢复）、判题令牌创建与撤销、服务环境变量管理、版本切换与自定义镜像、**`config.json` 与脱敏 `docker-compose.yml` 实时预览**、重跑初始化向导/切换角色、**清除全部数据并重置**（删除容器/卷与本地配置后回到首启引导）。
- **桌面体验**：浅色 / 深色 / 跟随系统三态主题与中英双语即时切换并持久化；快捷键（`⌘/Ctrl+1–6` 切换页面、`⌘/Ctrl+,` 打开设置、`⌘/Ctrl+R` 刷新、`Esc` 关闭弹窗）；macOS 原生菜单栏与 Dock 菜单；任务执行中关闭保护；关闭窗口隐藏后台保持比赛服务在线。

---

## 本地开发与构建

```bash
cd tools/hgoj-deploy

# 格式、静态检查与单元测试
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 直接运行开发版
cargo run -p hgoj-deploy-app --bin hgoj-deploy

# 构建 macOS .app（产物位于 dist/HGOJ Deploy.app）
bash scripts/build-macos.sh
```

数据目录默认位于系统应用数据目录下的 `HGOJ Deploy`（可通过环境变量 `HGOJ_DEPLOY_DATA_DIR` 覆盖）。仅拉取发布镜像（`ImageMode::Release`），不依赖本地 HGOJ 源码构建。
