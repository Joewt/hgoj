# HGOJ Deploy

![HGOJ Deploy 概览](docs/app-overview.png)

独立的 HGOJ v3 内网部署/运维客户端，使用 **Tauri 2 + Vue 3**。它不修改 `backend/`、`frontend/`、`judge/` 或 `deploy/` 中的现有代码；只通过 Docker Compose、HGOJ admin API 与判题 WebSocket 控制面工作。

## 结构

- `crates/core`：配置、Compose 生成、Docker 编排、HGOJ admin API 客户端、备份、体检。
- `crates/cli`：无界面辅助 CLI（`status` / `stop` / `first-run`），用于服务器和 CI 验证。
- `app`：Tauri 2 外壳（原生窗口、托盘、单实例、关闭到托盘、命令）。
- `ui`：Vue 3 + Vite 前端（无 Element Plus，自定义轻量组件）。
- `mockup`：已确认的静态 UI 原型（设计参考，不参与构建）。

## 两种角色

- **主控端**：运行 web / api / PostgreSQL / Redis；可在本机运行 judge 容器。
- **判题机**：只运行 judge 容器，主动连出站到主控端，不开放端口。

主控端和判题机端使用同一个“添加判题机”表单：运行位置、名称、API 地址、令牌。

## 首次启动

1. 向导选择角色；主控端填写端口、管理员账号/邮箱/密码、数据目录。
2. 选择 HGOJ 版本（默认当前/最新；从 GitHub Releases 与 Tags 读取），勾选“启动后自动添加 1 台本机判题”（默认勾选）。
3. 工具准备该版本源码（当前源码命中 tag 时直接复用，否则下载 GitHub tarball 到数据目录），启动 web/api/PG/Redis；等待健康检查通过。
4. 工具通过 HGOJ admin API 创建判题令牌，写入本机 judge 容器并启动，节点上线。

说明：首次启动时 HGOJ 默认开启登录验证码。工具在本地自动登录时会**临时将 `site.captcha_enabled` 设为 false，登录后立即恢复原值**；不会修改代码，也不会长期关闭验证码。若恢复失败，会在 UI/日志中报错。

## 管理员登录

- 初始化不再使用 admin 登录；本机判题使用 bootstrap token。
- 读取节点、创建/撤销令牌等 admin API 操作才需要登录。
- 登录入口在“设置 → HGOJ 管理员”，优先使用“浏览器登录”（HGOJ `device-auth` 流程）：桌面端发起设备码、浏览器确认、自动换回会话；不保存管理员密码，也不受登录验证码影响。
- 账号密码登录保留为备用，登录成功后的会话可用于后续 admin API；未登录时判题机页和令牌区会提示先登录。

## 本机判题与管理员登录解耦

- 首次初始化创建本机判题机时，直接复用服务端 compose 的 `JUDGE_BOOTSTRAP_TOKEN`，不再调用 admin 登录、也不再调用“创建判题令牌”接口。
- 因此验证码、管理员密码、API 登录限流都不会阻塞首次创建和本机判题上线。
- 管理员账号仍会由 HGOJ 在空数据库时创建；后台管理功能（令牌管理、管理员概览等）仍使用管理员登录。
- 后续可选增强：使用 HGOJ 已有的 `/api/v1/device-auth/*` 设备授权流程，在浏览器确认管理员身份后把会话交换回桌面端，彻底避免在客户端保存管理员密码和绕过验证码。

## 登录 429 / 初始化失败

- HGOJ 登录限流为同一 IP + 用户名每分钟 5 次；旧版初始化在登录失败时会每 2 秒重试 20 次，轻松触发 429，并掩盖真正的首个错误。
- v0.1.5+ 遇到 429 会等待 65 秒后只重试一次；遇到 `invalid_credentials` 等认证错误立即停止重试并在日志中显示。
- 若等待后提示管理员密码错误，通常是 `pgdata` 数据卷已存在且密码与本次向导输入不一致：使用原密码，或确认无需保留数据后删除 `hgoj-deploy_pgdata` 卷再初始化。

## 实时日志

- 首次初始化、启动服务、启动本机判题、切换版本时，进度窗口会实时显示 Docker Compose / 版本源码准备的真实输出。
- 日志通过 Tauri 事件 `deploy://task-log` 推送，最多保留 800 行；失败时日志会保留，便于定位构建/拉取/健康检查问题。

## 端口检测

- 首启向导和“设置 → 网络 → 对外端口”会在输入后自动检测端口；被占用时显示红色提示并阻止启动/保存。
- 已运行的本机 HGOJ 服务会识别为当前栈占用，不会把自己误报为冲突。
- 检测覆盖 `0.0.0.0` 与 `127.0.0.1` 绑定；1024 以下端口可能因权限被提示。

## 自定义镜像

- “设置 → 版本”可填写 API / 判题 / Web 三个完整镜像引用，例如：
  `ghcr.io/joewt/hgoj-api:v3.16.3`、`ghcr.io/joewt/hgoj-judge:v3.16.3`、`ghcr.io/joewt/hgoj-web:v3.16.3`。
- 自定义镜像优先于版本对应的 GHCR 引用和 `HGOJ_IMAGE_*` 环境变量。
- 三项都自定义时，服务端不再下载/构建该版本源码；Web 留空时仍从版本源码构建。
- “镜像平台”可选自动 / `linux/amd64` / `linux/arm64`；官方 GHCR 镜像只有 amd64，Apple Silicon 自动使用 `linux/amd64`（需 Rosetta）。
- 修改后先保存设置，再重启或切换版本；切换版本不会自动清空自定义镜像。

## 版本选择

- 首次向导和“设置 → 版本”都可选择 HGOJ 版本；列表优先读取本地源码 tags，并并行读取 GitHub Releases/Tags（需要 `curl` 与网络；离线时仍可用本地 tags）。
- 选中的 tag 会写入 `imageTag`，本机/远程判题机必须使用同一版本。
- 服务端会复用当前源码（HEAD 正好在该 tag）或把 GitHub tag tarball 解压到 `<数据目录>/sources/<tag>`；发布镜像模式仍会从该源码构建 web，api/judge 使用同 tag 的镜像。
- 切换版本会重新生成编排并重启服务；数据库迁移只能向前，**降级可能失败**，建议先创建备份。
- 内网离线环境可预先放置源码快照：`<数据目录>/sources/<tag>/backend/Cargo.toml` 存在即视为已准备。

## 令牌

- 令牌由 HGOJ 后台创建；工具不自己发令牌。
- “添加判题机”可粘贴已有令牌，或点“从后台生成”调用 `POST /api/v1/admin/judge-tokens`（等价于后台创建）。
- 远程接入信息只显示一次；关闭后无法再次查看原始令牌，只能撤销后重新生成。
- 管理员密码与数据库密码保存在数据目录的 `secrets.json`（Unix 0600）；后续可替换为系统密钥链。

## admin API

- 登录：`GET /api/v1/auth/me` 取会话+CSRF → `POST /api/v1/auth/login`（`X-CSRF-Token`）。
- 判题机：`GET /api/v1/admin/judges/overview`。
- 令牌：`GET/POST /api/v1/admin/judge-tokens`、`DELETE /api/v1/admin/judge-tokens/{id}`。
- 节点：`POST /api/v1/admin/judges/{node_id}/disconnect`。

## 开发

    cd tools/hgoj-deploy
    pnpm --dir ui install
    pnpm --dir ui build
    cargo check -p hgoj-deploy-app
    cd app && cargo tauri dev

构建 macOS `.app`：

    cd app && cargo tauri build --bundles app

产物在 `target/release/bundle/macos/HGOJ Deploy.app`。

数据目录默认是系统应用数据目录下的 `HGOJ Deploy`；可用 `HGOJ_DEPLOY_DATA_DIR` 覆盖。

### 镜像来源

- 默认 `imageMode=build`，从 `hgojDir`（自动探测仓库根）构建 web/api/judge。
- 发布镜像模式使用 `ghcr.io/joewt/hgoj-{api,web,judge}:<tag>`；其中 web 目前没有公开 GHCR 产物，需用 `HGOJ_IMAGE_WEB` 指定，或保留 HGOJ 源码走 `build` 模式。
- 可用环境变量覆盖镜像：`HGOJ_IMAGE_API`、`HGOJ_IMAGE_WEB`、`HGOJ_IMAGE_JUDGE`；`HGOJ_IMAGE_MODE=release`。
- 应用从 Finder/桌面启动时不会继承终端 PATH；会自动查找 `/usr/local/bin/docker`、`/opt/homebrew/bin/docker`、`~/.orbstack/bin/docker` 等。若 Docker 在非常规位置，设置 `HGOJ_DOCKER_BIN` 指向 docker 可执行文件。

### 无界面验证

    HGOJ_CAPTCHA_BYPASS=1 HGOJ_IMAGE_MODE=release \
      HGOJ_IMAGE_API=hgoj-demo-api:latest \
      HGOJ_IMAGE_WEB=hgoj-demo-web:latest \
      HGOJ_IMAGE_JUDGE=hgoj-demo-judge:latest \
      HGOJ_ADMIN_PASSWORD=... \
      cargo run -p hgoj-deploy-cli -- first-run --port 28080

`status` 打印配置/Docker/Compose 状态；`stop` 停止服务但保留数据卷。

## 镜像拉取失败排查

- `denied: denied` / `unauthorized`：当前 Docker 被 GHCR 拒绝。先 `docker login ghcr.io`（私有包），或点设置里的“ghcr.hgoj.ac 镜像站”填入自定义镜像；国内网络下 `ghcr.io` 可能被代理/网络阻断。
- `no matching manifest for linux/arm64/v8`：HGOJ 官方 api/judge 镜像目前只发布 `linux/amd64`。Apple Silicon 在“设置 → 版本 → 镜像平台”选 `linux/amd64`（需 Docker Desktop/OrbStack 开启 Rosetta），或部署到 x86_64 服务器。
- `docker-credential-osxkeychain: executable file not found in $PATH`：应用从 Finder 启动时 PATH 缺少 `/usr/local/bin`。新版已为所有 Docker 命令补齐 `/usr/local/bin`、`~/.docker/bin`、OrbStack/Docker Desktop 路径；若仍出现，v0.1.2+ 会自动用临时 Docker config（移除 keychain 凭据助手、保留 contexts/cli-plugins）重试一次；私有镜像仍可能需要重新登录。若仍出现，确认 `which docker-credential-osxkeychain` 可找到。
- `failed to update builder last activity time: ... operation not permitted`：Docker Buildx 无法写 `~/.docker/buildx`，检查目录权限，或从正常桌面会话启动应用。
- 镜像站拉取验证：`docker pull --platform linux/amd64 ghcr.hgoj.ac/joewt/hgoj-api:v3.16.3`。

## 安全边界

- 只发布主控端 `8080`；判题容器不开放端口。
- 判题机可收到测试数据与参赛源码，令牌等同判题权限；只发给可信机器。
- 判题镜像版本需与主控端一致。
- 工具不直连/写 `judge_tokens`，全部走 admin API；首次登录的验证码临时开关是为了本地自动登录。
