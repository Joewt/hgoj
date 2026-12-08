# HGOJ v3.16.2 发布说明

- **发布日期**：2026-12-08
- **版本类型**：PATCH（桌面工作台热修复；零后端接口变更、零数据库迁移）

## 核心修复

1. **macOS WKWebView 本地 WebSocket 握手鉴权兼容（PTY / LSP / DAP）**
   - 新增 Tauri 白名单命令 `wb_issue_ws_ticket` 与 `LocalAuthState::verify_ws_request`，签发 30 秒有效、用后即废的一次性 WS 握手票据，仍强制 `Origin` 与 `Sec-Fetch-Site` 同源校验，同时向后兼容原有 `hgoj_desktop_auth` Cookie 鉴权。
   - 修复 macOS WKWebView 在 `ws://127.0.0.1` 升级握手时不携带 `SameSite=Strict` Cookie 导致内置 PTY 终端、LSP 与 DAP 通道被 403 拒绝的问题，并在桌面日志中记录 WS 拒绝与 PTY 启动信息。
2. **内置终端响应式更新与失败态显示修复**
   - 修复 `WorkbenchTerminal.vue` 向 `tabs.value.push(...)` 后直接修改原始非响应式对象导致 PTY 输出无法触发界面刷新的问题，彻底消除「一直停留在正在连接本地 PTY…」现象。
   - 改为按连接状态明确区分「连接中 / PTY 已就绪 / 连接失败 / 会话已退出」，兼容 `ArrayBuffer` / `Uint8Array` / `Blob` 二进制帧解码并改进 ANSI/OSC 转义清理。

## 验证情况

- 新增 Rust 单测 `auth::tests::verify_ws_request_accepts_single_use_ticket_and_rejects_replay` 与 Vitest `WorkbenchTerminal` 票据握手 + 响应式渲染单测。
- 通过本地 Docker Linux CI（`static`、`backend`、`frontend`、`desktop` 全 6 语言 E2E）与 macOS 真机工作台终端实测。
