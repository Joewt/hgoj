# HGOJ Desktop v3.15.0 安装与故障排查指南

> 适用于 **HGOJ Desktop 3.15.0**（macOS / Windows / Linux）。桌面端只是 Web 端的桌面外壳，**判题仍在服务端**。
> 相关文档：[PRD](PRD.md) ｜ [技术设计](DESIGN.md) ｜ [实施清单](TASKS.md)

---

## 1. 系统要求

| 平台 | 最低版本 | 运行时 | 安装包 |
| --- | --- | --- | --- |
| macOS | 12 (Monterey) | 系统自带 WKWebView | `HGOJ_3.15.0_universal.dmg`（arm64 + x64） |
| Windows | 10 1809 (x64) | WebView2 Runtime（Win11 自带；Win10 多数已随 Edge 安装） | `HGOJ_3.15.0_x64-setup.exe` |
| Linux | Ubuntu 22.04 / 同类发行版 | WebKitGTK 4.1 | `HGOJ_3.15.0_amd64.AppImage` / `.deb` |

其他要求：可用网络（访问站点）、屏幕 ≥ 1280×800（最小窗口 960×640）。

---

## 2. 下载与校验

1. 从独立下载页（`https://downloads.hgoj.ac/desktop/`）或 GitHub Release 附件下载对应安装包。
2. 同目录提供 `SHA256SUMS`，校验：

```bash
# macOS / Linux
shasum -a 256 -c SHA256SUMS --ignore-missing
# Windows (PowerShell)
Get-FileHash .\HGOJ_3.15.0_x64-setup.exe -Algorithm SHA256
```

3. macOS 额外确认签名与公证：

```bash
codesign -dv --verbose=2 /Applications/HGOJ.app      # Authority: Developer ID Application: ...
spctl --assess --type execute -vv /Applications/HGOJ.app  # accepted / source=Notarized Developer ID
```

---

## 3. macOS 安装

1. 打开 `.dmg`，把 **HGOJ** 拖入「应用程序」。
2. 首次启动：正常会直接打开（已公证）。
3. 若提示"无法打开，因为 Apple 无法检查"：
   - 系统设置 → 隐私与安全性 → 仍要打开；
   - 或终端执行：`xattr -dr com.apple.quarantine /Applications/HGOJ.app`。
4. 若提示"应用已损坏"：多为下载不完整或解压工具破坏了签名，重新下载并校验 SHA256。

**卸载**：退出应用 → 删除 `/Applications/HGOJ.app` → 可选清理 `~/Library/Application Support/ac.hgoj.desktop` 与 `~/Library/WebKit/ac.hgoj.desktop`。

---

## 4. Windows 安装

1. 运行 `HGOJ_3.15.0_x64-setup.exe`，可"仅为我安装"或"为所有用户安装"。
2. 若系统缺少 **WebView2 Runtime**，安装器会提示并提供下载链接；也可用 `winget install Microsoft.EdgeWebView2Runtime`。
3. SmartScreen 提示"Windows 已保护你的电脑"：已签名版本点"更多信息 → 仍要运行"；若显示"未知发布者"，说明签名缺失，请勿安装并反馈。

**卸载**：设置 → 应用 → HGOJ → 卸载；配置残留位于 `%APPDATA%\ac.hgoj.desktop`。

---

## 5. Linux 安装

```bash
# AppImage
chmod +x HGOJ_3.15.0_amd64.AppImage
./HGOJ_3.15.0_amd64.AppImage

# Debian/Ubuntu
sudo apt install ./hgoj-desktop_3.15.0_amd64.deb
# 缺少运行库时
sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0
```

- 中文显示异常：安装 `fonts-noto-cjk`。
- 输入法（fcitx5/ibus）：确保 `GTK_IM_MODULE` 与桌面会话一致；Wayland 下若候选框错位，可临时用 `GDK_BACKEND=x11` 启动。

---

## 6. 首次启动：连接服务器

1. 启动后进入引导页，默认官方地址；内网/自建可填 `http://10.x.x.x:8080`。
2. 点"检查连接"：必须返回 `{"status":"ok"}` 才能继续（超时 5 秒）。
3. 保存后进入首页；之后可在「设置 → 服务器地址」修改，修改会清空当前登录态。
4. 批量部署：支持环境变量 `HGOJ_UPSTREAM` 覆盖配置文件。

> **登录方式说明**：推荐点击登录页的「使用系统浏览器登录」，系统默认浏览器会打开站点授权页，完整支持 **通行密钥（Passkey）**、**Cloudflare Turnstile** 与账号密码登录；内网或未启用 Turnstile 的站点也可直接在客户端内用账号密码 + 图形验证码登录。如需新增绑定通行密钥，请通过系统浏览器访问个人中心安全页完成。

---

## 7. 升级、降级与回滚

- **升级**：设置 → 检查更新，或托盘菜单；下载完成需手动"重启安装"。升级后需要重新登录（会话不落盘）。
- **自动检查**：启动 10 分钟后一次，之后每 6 小时；内网可在设置里关闭。
- **降级/回滚**：卸载后安装旧版安装包即可；配置格式向后兼容，无需手工清理。
- **通道**：设置页可切换到 `beta`，正式使用建议 `stable`。

---

## 8. 配置与数据位置

| 平台 | 配置 | 日志 | WebView 数据 |
| --- | --- | --- | --- |
| macOS | `~/Library/Application Support/ac.hgoj.desktop/settings.json` | 同目录 `logs/` | `~/Library/WebKit/ac.hgoj.desktop` |
| Windows | `%APPDATA%\ac.hgoj.desktop\settings.json` | 同目录 `logs\` | `%LOCALAPPDATA%\ac.hgoj.desktop` |
| Linux | `~/.config/ac.hgoj.desktop/settings.json` | 同目录 `logs/` | `~/.local/share/ac.hgoj.desktop` |

日志为滚动文件（5 × 2 MB），不含 Cookie / CSRF / 设备授权码 / 源码。

---

## 9. 常见问题

| 现象 | 可能原因 | 处理 |
| --- | --- | --- |
| 启动白屏 | 前端产物缺失 / CSP 过严 | 重装；查看日志中 `dist/index.html` 提示；反馈时附诊断包 |
| 设备授权在浏览器确认后未跳转 | 轮询超时（10 分钟）或本地网络代理干扰 | 重新点击「使用系统浏览器登录」并核对 8 位确认码；检查系统代理设置 |
| 一直停在引导页 | 地址不可达 / 证书错误 | `curl http://<host>:8080/api/v1/health` 自测；自签证书需被系统信任 |
| 登录提示 CSRF 失败 | 代理未带会话或站点重启 | 退出重进；仍失败则清 `settings.json` 中 `upstream` 后重试 |
| 通知不弹 | 系统权限被拒 | macOS 系统设置 → 通知 → HGOJ；Windows 设置 → 通知；之后在设置页重新开启 |
| 上传大文件失败 | 超过 64 MB 或网络中断 | 压缩测试数据；确认服务端 `MAX_UPLOAD_BYTES` |
| 端口被占用 | 极少见（随机端口） | 重启应用；日志会显示重试 3 次失败 |
| 企业代理/校园网 | 需走 HTTP 代理 | 暂不支持应用内代理，可用系统代理；反馈以排期 |
| 中文乱码/方块 | Linux 缺中文字体 | 安装 `fonts-noto-cjk` |
| 输入法候选框位置不对 | Wayland 兼容 | 用 X11 后端启动（`GDK_BACKEND=x11`） |
| 双击 `hgoj://` 无反应 | 协议未注册 | 重装应用；macOS 首次会询问"允许打开" |

---

## 10. 反馈与诊断

- 设置 → 关于 → **复制诊断信息**（脱敏 JSON：版本、平台、upstream、最近 200 行日志）。
- 提 issue 时附：诊断包、复现步骤、期望结果、系统版本。
- 安全相关问题请走私密渠道，不要在公开 issue 中贴 Cookie 或测试数据。
