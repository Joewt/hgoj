# HGOJ v3.16.3 发布说明

- **发布日期**：2026-12-08
- **版本类型**：PATCH（桌面客户端图标补全；零后端接口变更、零数据库迁移）

## 核心修复

1. **三平台官方品牌应用图标替换**
   - 新增可复现图标生成脚本 `desktop/scripts/generate-icons.sh`，基于官方矢量 Logo（`frontend/public/favicon.svg`）重新生成全套桌面端图标，彻底替换原先纯蓝方块占位图：
     - **macOS**：完整 10 规格 Retina `icon.icns`（`16`–`1024`px，含 Apple HIG 标准 Dock 安全留白与柔和阴影）；
     - **Windows**：7 分辨率多帧 `icon.ico`（`16 / 24 / 32 / 48 / 64 / 128 / 256`px）；
     - **Linux / 通用**：全套圆角透明底 PNG（`32x32.png`、`128x128.png`、`128x128@2x.png`、`icon.png`、`tray.png`），并在 `tauri.conf.json` 中补全 `128x128@2x.png`。
2. **系统托盘与 macOS 菜单栏模板图标修复**
   - 新增 44×44 `@2x` 透明底单色 H+AC 对勾剪影 `tray-template.png`，macOS 菜单栏改为通过 `include_image!("icons/tray-template.png")` 以模板图标渲染，自动适配亮/暗菜单栏，不再显示实心色块；Windows / Linux 托盘使用全彩品牌图标 `tray.png`。

## 验证情况

- 通过 macOS 本机编译实测与本地 Docker Linux CI（`static`、`backend`、`frontend`、`desktop` 全 6 语言 E2E）。
