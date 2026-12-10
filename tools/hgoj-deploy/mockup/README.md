# HGOJ Deploy · UI Mockup

静态可点击原型，用于确认 UI 设计与交互，不包含真实 Docker 逻辑。

## 两种角色

- **主控端（server）**：运行比赛网站、API、PostgreSQL、Redis，可选本机判题；对局域网暴露 8080。
- **判题机（judge）**：只运行判题 worker（judge 镜像），主动连出站到主控端，**不开放任何端口**。
  多台电脑可以各自运行一个判题机客户端，统一加入同一主控端。

## 添加判题机的统一逻辑

主控端和判题机端使用同一个“添加判题机”表单：

1. **运行位置**：本机 / 远程（判题机端固定本机）
2. **名称**
3. **API 地址**（主控端的 http 地址；本机默认 http://127.0.0.1:8080）
4. **令牌**（HGOJ 后台创建）

令牌有两种来源：

- 在 HGOJ 后台 → 判题机 → 令牌 创建，复制 raw token 后粘贴；
- 或点表单里的 **“从后台生成”**：工具用设置中保存的 HGOJ 管理员账号登录 admin API，调用
  `POST /api/v1/admin/judge-tokens` 创建令牌，效果与在后台点“创建”一致。

工具**不自行发令牌**，也不直连数据库；所有令牌/节点操作都走 HGOJ admin API。

- **本机**：直接在本机启动一个 judge 容器；主控端和判题机端都可以用。
- **远程**：主控端登记一台待接入的远程判题机，并显示一次性接入信息；远程电脑用同样表单添加后启动本机 judge 容器。
- **判题机端**：固定为本机，添加后启动本机 judge 容器并连接主控端。
- 主控端“本机判题”列表就是通过“本机”添加的 worker；可单独移除/重启/看日志。

## admin API 用法

设置 → **HGOJ 管理员** 保存账号/密码（系统密钥链），用于：

- 登录：`GET /api/v1/auth/me` 取会话与 CSRF → `POST /api/v1/auth/login`（带 `X-CSRF-Token`），后续请求带会话 Cookie + CSRF；
- 判题机信息：`GET /api/v1/admin/judges/overview`（节点、在线状态、队列）；
- 令牌：`GET /api/v1/admin/judge-tokens`、`POST /api/v1/admin/judge-tokens`、`DELETE /api/v1/admin/judge-tokens/{id}`；
- 节点操作：`POST /api/v1/admin/judges/{node_id}/disconnect`、`/drain`。

如果站点开启了登录验证码，需要先在浏览器完成一次登录，或在站点设置中关闭验证码；工具不绕过验证码。

## 主控端设置流程

1. 首启向导选择“主控端”，设置端口、管理员；向导只启动网站/API/数据库/缓存，不启动判题机。
2. 设置 → HGOJ 管理员：填账号/密码并登录，供 admin API 使用。
3. 本机判题：启动完成后点“添加判题机” → 运行位置“本机” → 填名称/API 地址/令牌；添加后立即启动本机 judge 容器。
4. 远程判题机：点“添加判题机” → 运行位置“远程” → 填名称/API 地址/令牌（粘贴或从后台生成）；添加后显示一次性接入信息。
5. 远程电脑运行判题机包，用同样表单添加；上线后主控端通过 admin API 自动看到节点。
6. 主控端防火墙放行 8080（仅判题机所在网段）；判题机不需要开放端口。

## 判题机设置流程

1. 首启向导选择“判题机”。
2. 点“添加判题机”（固定本机）：填名称、主控端 API 地址、令牌（粘贴或从后台生成，需本机保存管理员凭据）。
3. 设置实例数（1–4）与单机并发（1–8）；每个实例约 2 GB 内存。
4. 启动后自动连接主控端；断线自动重连，状态页显示最后心跳。

> 判题机镜像版本必须与主控端一致，否则列表会显示“版本不一致”。
> 判题机与主控端需时间同步；只放行主控端 8080 入站，判题机全部出站。

## 令牌与安全

- 令牌在 HGOJ 后台创建/撤销；工具通过 admin API 代创建，不自己发令牌。
- 每台判题机建议独立令牌；令牌等同于判题权限，只发给可信机器。
- 主控端管理员密码保存在系统密钥链，只在本机使用。
- 判题机端默认只粘贴令牌；只有可信机器才保存管理员凭据并开启“从后台生成”，避免每台判题机都持有管理员密码。
- 远程接入信息只显示一次；关闭后请到后台重新获取。
- “移除判题机”通过 admin API 撤销令牌并断开；撤销后无法重连。
- 若站点无法使用 admin API（例如验证码无法关闭），可退回共享 `JUDGE_BOOTSTRAP_TOKEN`；此时令牌轮换会影响所有判题机。

## 构建

    python3 build.py

生成自包含的 `index.html`（CSS/JS 全部内联，无外网依赖）。

## 预览参数

- `?theme=light|dark`
- `?role=server|judge`（默认 server）
- `?view=overview|services|judges|logs|backups|settings`
- `?state=stopped|degraded`
- `?workers=3&concurrency=4`
- `?wizard=1|2|3`
- `?doctor=1`、`?qr=1`、`?close=1`、`?minimized=1`
- `?addjudge=1&loc=local|remote`、`?access=1`、`?pending=1`、`?log=judge`

页面顶部黑色胶囊是 **Mockup 控制条**（非产品 UI），可切换角色/运行状态、打开首启向导与诊断、切换主题。

## 交互测试

    node smoke.js
    node smoke-role.js

依赖仓库内的 jsdom（`frontend/node_modules/jsdom`）。

## 说明

- 图标为内联 SVG，无外部字体/CDN。
- 二维码为站点访问二维码示意，不是真实可扫码地址。
- 远程判题机列表在原型里是假数据；真实实现从 admin API 的 `judges/overview` 读取。
- 实际实现使用 Vue 3 + Tauri 2，页面结构与视觉以本原型为准。
