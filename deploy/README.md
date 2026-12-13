# HGOJ 生产部署（腾讯云上海 + Cloudflare）

当前生产环境：

| 项目 | 值 |
| --- | --- |
| 后端服务器 | 腾讯云上海 `joe-dev-tx-shanghai`（Ubuntu 26.04，2 vCPU / 2 GB RAM / 49 GB SSD，公网 IP 见服务器资产表，**不写入仓库**） |
| API 中转 | 香港服务器 `joe-dev`（Caddy 承载 `https://api.hgoj.ac` 并反代到 `joe-dev-tx-shanghai:8080`，含 SSE `flush_interval -1` 与 Origin 改写） |
| 前端 | Cloudflare Worker `hgoj-web`（`hgoj.ac` / `www.hgoj.ac`，静态资源 + `/api/*` 反代到 `https://api.hgoj.ac`） |
| 后端部署 | `/opt/hgoj`（生产）与 `/opt/hgoj-demo`（Demo）只跑 `api + judge`；PostgreSQL 18 / Redis 7 / RustFS 由共享底座 `/opt/hgoj-infra`（project `hgoj-infra`）提供 |
| 镜像与发版 | 推送 `master` 上的语义化版本 Tag（如 `v3.2.1`）自动触发 `.github/workflows/deploy-prod.yml`，前后端同步部署；生产镜像严格固定为版本号 Tag |

## 1. 架构与流量

```text
浏览器 ──HTTPS──> Cloudflare Worker (hgoj-web, hgoj.ac / www.hgoj.ac)
                    │  静态资源：Workers Static Assets
                    │  /api/*：代理到 API_UPSTREAM (https://api.hgoj.ac)
                    ▼
               香港中转 joe-dev (Caddy, api.hgoj.ac)
                    │  reverse_proxy -> 腾讯云上海 :8080
                    ▼
              http://<shanghai-ip>:8080 (hgoj-api, /opt/hgoj)
                    │
        ┌───────────┴────────────┐
        ▼                        ▼
 /opt/hgoj-infra            hgoj-judge
 PostgreSQL 18 /            (WebSocket 控制面,
 Redis 7 / RustFS           无 DB/Redis 凭证)
 （生产 + Demo 共用）
```

API 与判题机通过内网 `ws://api:8080/api/v1/internal/judge/ws` 通信；判题机只从 API 拉取测试数据。

## 2. 共享基础设施底座（`/opt/hgoj-infra`）

生产与 Demo 部署在同一台 2 vCPU / 2 GB 的机器上，PostgreSQL / Redis / RustFS 已抽出为独立的 Compose project `hgoj-infra`，常驻 `/opt/hgoj-infra`，由人工维护。生产与 Demo 的 CI 只部署各自的 `api + judge`，**不会同步、重启或删除底座**。

| 组件 | 共享容器 | 生产租户 | Demo 租户 |
| --- | --- | --- | --- |
| PostgreSQL 18 | `hgoj-infra-postgres-1` | 角色/库 `hgoj`（原生产超级用户） | 角色/库 `hgoj_demo`（非超级用户，`CONNECTION LIMIT`） |
| Redis 7 | `hgoj-infra-redis-1` | DB 0，Pub/Sub 频道 `hgoj:*` | DB 1，Pub/Sub 频道 `hgoj:db1:*`（由 DB 号自动派生） |
| RustFS | `hgoj-infra-rustfs-1` | 桶 `hgoj-prod-assets` | 桶 `hgoj-demo-assets` |

- 只有 `api` 服务接入外部网络 `hgoj-infra`；`judge` 不接触数据库与 Redis。
- Redis Pub/Sub 是全局频道、不受 `SELECT` 分库影响，因此 `REDIS_URL` 里的 DB 号会自动转成频道前缀；需要自定义时设置 `REDIS_CHANNEL_NAMESPACE`。
- S3 控制台：`https://s3.hgoj.ac/rustfs/console/`（Cloudflare Tunnel 回源控制台端口 `127.0.0.1:19001`；19000 只提供 S3 API）。`demo-s3.hgoj.ac` 保留为同一控制台的别名，登录后用桶区分生产/Demo；应用自身的 S3 endpoint 始终走内网 `http://infra-rustfs:9000`，不经过公网。
- CI 部署脚本只调用 `infra-remote.sh check` 与 `ensure-bucket`，底座升级/备份由人工执行。

### 2.1 从旧架构无损迁移（一次性）

旧环境下 PostgreSQL / Redis / RustFS 分别在各环境自己的 project 里（`hgoj_pgdata`、`hgoj_redisdata`、`hgoj-demo_rustfs_data`）。迁移脚本会先停写、全量备份、复制卷，再拉起共享底座，**旧卷原样保留**用于回滚。

```bash
# 1) 上传底座文件
scp deploy/docker-compose.infra.yml deploy/infra-remote.sh deploy/infra-migrate.sh \
  joe-dev-tx-shanghai:/opt/hgoj-infra/

# 2) 同步去掉 postgres/redis/rustfs 的新 compose
scp deploy/docker-compose.prod.yml      joe-dev-tx-shanghai:/opt/hgoj/
scp deploy/docker-compose.demo-prod.yml joe-dev-tx-shanghai:/opt/hgoj-demo/

# 3) 在服务器执行（自动：停写 → pg_dumpall/pg_dump → 复制三个卷 → 起 hgoj-infra
#    → 建 hgoj_demo 并恢复 dump → 改写两个 .env → 拉起两个应用栈 → 健康检查）
ssh joe-dev-tx-shanghai 'bash /opt/hgoj-infra/infra-migrate.sh'
```

说明：

- 备份与旧 `.env` 副本在 `/opt/hgoj-infra/backup/pre-migrate-<时间戳>/`；
- 生产默认被切到 `STORAGE_BACKEND=s3`（新上传写 RustFS，旧的本地资源仍可读）；想保持本地写入用 `KEEP_LOCAL_STORAGE=1`，之后可在后台「存储与资源」执行一次迁移任务；
- 迁移完成后观察 1–2 天，再删除旧卷释放空间：
  `docker volume rm hgoj_pgdata hgoj_redisdata hgoj-demo_pgdata hgoj-demo_rustfs_data`
- 回滚：停掉两个应用栈，把备份目录里的 `*.env.before` 覆盖回去，用 `git show <旧版本 tag>:deploy/docker-compose.prod.yml` 取回旧 compose 启动；旧卷数据未改动。

### 2.2 日常运维与备份

```bash
cd /opt/hgoj-infra
bash infra-remote.sh check                 # PG / Redis / RustFS 健康检查
bash infra-remote.sh backup manual         # pg_dumpall + Redis RDB -> ./backup（保留最近 15 份）
bash infra-remote.sh ensure-db <role> <db> # 密码从 stdin 读取，幂等
bash infra-remote.sh ensure-bucket <bucket>
```

建议每天定时备份（示例，按需加到 crontab）：

```cron
20 4 * * * cd /opt/hgoj-infra && bash infra-remote.sh backup daily >> backup/backup.log 2>&1
```

RustFS 桶需与数据库、`STORAGE_ENCRYPTION_KEY` 一起备份；桶本身可在控制台或用 `mc mirror` 同步到对象存储。

### 2.3 Cloudflare / DNS（手动）

- `s3.hgoj.ac`：在现有 Tunnel（与 `demo-s3.hgoj.ac` 相同）上新增 Public Hostname，service 指向 **`http://127.0.0.1:19001`**（控制台端口，不是 19000）；DNS 由 Tunnel 自动创建 CNAME。
- 已有的 `demo-s3.hgoj.ac` 需要把 Tunnel service 从 `http://127.0.0.1:19000` 改成 `http://127.0.0.1:19001`，否则访问到的是 S3 API，返回 `AccessDenied: Signature is required`。
- 若不想新增域名，也可继续只用 `demo-s3.hgoj.ac`，它迁移后指向同一个共享控制台，只是名字带 demo。
- 应用资源读取始终经 API 代理，不依赖公网 S3 域名；如未来需要 presigned 直链，再单独评估是否暴露 S3 API 端口。
- 不需要修改 Worker；前端仍只访问 `hgoj.ac` / `demo.hgoj.ac` 与对应 API。

## 3. 版本 Tag 自动发布流水线

`.github/workflows/deploy-prod.yml` 在推送严格语义化版本 Tag（`vX.Y.Z`，例如 `v3.2.1`）时自动触发（`master` 普通 push 不再自动发生产）：

1. **发布校验（`validate`）**：校验 Tag 严格符合 `^v[0-9]+\.[0-9]+\.[0-9]+$`、对应提交位于 `origin/master` 历史中，且与 `backend/Cargo.toml`、`frontend/package.json`、`backend/crates/api/src/openapi.rs` 版本号完全一致；
2. **生产前端（`frontend`）**：执行 `pnpm i18n:check` + `pnpm cf:build`，发布 Cloudflare Worker `hgoj-web`（`API_UPSTREAM=https://api.hgoj.ac`）；
3. **版本镜像（`backend-images`）**：构建并推送固定版本号标签的镜像 `ghcr.io/joewt/hgoj-api:vX.Y.Z` 与 `ghcr.io/joewt/hgoj-judge:vX.Y.Z`（不使用 `:latest`），并复用 registry `buildcache`；
4. **生产后端（`deploy-backend`）**：通过 SSH 同步 `deploy/docker-compose.prod.yml` 与 `deploy/deploy-prod-remote.sh` 到 `joe-dev-tx-shanghai:/opt/hgoj/` 并执行远端升级：
   - 通过自建香港 GHCR 反代 `ghcr.hgoj.ac`（异常时自动回退 `ghcr.nju.edu.cn`）拉取 `vX.Y.Z` 镜像并打回 `ghcr.io/joewt/...:vX.Y.Z`（`postgres`/`redis` 仅在本地缺失时拉取，避免无谓重启数据库）；
   - 升级前自动 `pg_dump` 备份到 `/opt/hgoj/backup/hgoj-pre-<tag>-<ts>.sql.gz`（保留最近 10 份）；
   - 更新 `/opt/hgoj/.env` 中 `HGOJ_IMAGE_TAG=vX.Y.Z` 并 `docker compose -p hgoj -f docker-compose.prod.yml --env-file .env up -d --remove-orphans`；
   - 校验本机 `127.0.0.1:8080/api/v1/health` 与 `hgoj-judge-1` 均处于 `healthy`；
5. **端到端冒烟（`verify`）**：依次验证 `https://api.hgoj.ac/api/v1/health`（经香港 `joe-dev` 中转）与 `https://hgoj.ac/api/v1/health`、`https://hgoj.ac/`、`https://hgoj.ac/problems`、`https://hgoj.ac/api/v1/problems`。

> 说明：
> - 生产 API 流量**不走** Cloudflare Tunnel，始终由香港 `joe-dev` Caddy 反代到 `joe-dev-tx-shanghai:8080`；
> - CI 后端部署默认复用 `joe-dev-tx-shanghai` 现成的部署 SSH 通道（优先读取 `PROD_SSH_*`，未配置时回退 `DEMO_SSH_*`；如需直连 SSH，可配置仓库变量 `PROD_SSH_VIA_CLOUDFLARED=false` 与 `PROD_SSH_PORT`）；
> - 基础镜像（`postgres:18-alpine`、`redis:7-alpine`、`rustfs:latest`、`caddy:2-alpine`）可按需通过 `.github/workflows/images.yml` 手动触发同步到 `ghcr.io/joewt/hgoj-mirror/`。

> 如 GHCR 包为私有，服务器手动拉取前可执行 `docker login ghcr.hgoj.ac`（GitHub 账号 + 具备读包权限的 token），**不要**把 token 写进仓库。

### 中国大陆拉取注意

`ghcr.io` 的 manifest 可以访问，但镜像层 CDN `pkg-containers.githubusercontent.com` 在腾讯云上海不可达，直接 `docker pull ghcr.io/...` 会长时间停在 `Pulling fs layer`。
已在香港中转机 `joe-dev` 上通过 Caddy 搭建自用流式反代 `ghcr.hgoj.ac`（仅放行 `joewt/*` 命名空间，改写 `Www-Authenticate` realm 并将 blob `307` 重定向代理到 `/_blobs/*` 以原生支持 HTTP Range 续传）；手动拉取命令：

```bash
docker login ghcr.hgoj.ac -u <github-user> --password-stdin   # 输入 GitHub token（私有包需要）
./deploy/pull-images.sh v3.9.2
```

脚本会把镜像重新打上 `ghcr.io/joewt/...` 标签，Compose 无需改动。CI 远端部署脚本默认优先使用 `ghcr.hgoj.ac`（单镜像 180s 超时保护），异常时自动回退 `ghcr.nju.edu.cn`。

### Docker 29 注意事项

Ubuntu 26.04 自带的 Docker 29 默认启用 containerd snapshotter，在本机出现拉取卡死；
已通过 `/etc/docker/daemon.json` 关闭：

```json
{ "features": { "containerd-snapshotter": false } }
```

`systemctl restart docker` 后 `docker info` 应显示 `Storage Driver: overlay2`。

## 4. 服务器初始化

```bash
sudo apt-get update
sudo apt-get install -y docker.io docker-compose-v2
sudo usermod -aG docker ubuntu
sudo mkdir -p /opt/hgoj /opt/hgoj-demo /opt/hgoj-infra
sudo chown ubuntu:ubuntu /opt/hgoj /opt/hgoj-demo /opt/hgoj-infra
# 2 GB 机器建议加 swap（已配置 2 GB /swapfile）
```

## 5. 配置与启动

> 生产与 Demo 共用 `/opt/hgoj-infra`（第 2 节）。首次部署先启动共享底座或执行迁移脚本，再启动下面的应用栈；本 compose 已不包含 PostgreSQL / Redis / RustFS。

```bash
cd /opt/hgoj
cp /path/to/deploy/docker-compose.prod.yml .
cp /path/to/deploy/Caddyfile .
cp /path/to/deploy/.env.prod.example .env && chmod 600 .env
# 编辑 .env：POSTGRES_PASSWORD / JUDGE_BOOTSTRAP_TOKEN / INIT_ADMIN_* / HGOJ_IMAGE_TAG
docker compose -f docker-compose.prod.yml --env-file .env up -d
```

首次启动时 API 会自动执行 `backend/migrations`，并在**管理员数量为 0**时用 `INIT_ADMIN_*` 创建管理员。

验证：

```bash
curl -s http://127.0.0.1:8080/api/v1/health
docker compose -f docker-compose.prod.yml --env-file .env ps
docker logs --tail 50 hgoj-api-1
docker logs --tail 50 hgoj-judge-1
```

### 种子题库

`scripts/seed-problem-bank.py` 会通过管理员 API 幂等导入 33 道题及测试数据。
生产环境直接用宿主机运行即可（脚本内部只有 `set_captcha` 依赖 docker compose，可先手动关闭验证码）：

```bash
docker exec -i hgoj-infra-postgres-1 psql -U hgoj -d hgoj <<'SQL'
INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb)
ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;
SQL

set -a; . ./.env; set +a
API_URL=http://127.0.0.1:8080 python3 scripts/seed-problem-bank.py
```

> 由于 API 以 `COOKIE_SECURE=true` 运行时 Cookie 不会通过 HTTP 回传，
> 在服务器本机跑种子脚本时需临时把 `COOKIE_SECURE` 改为 `false` 并重建 api，导入完成后再改回 `true`。

### 独立判题集群（仅 judge，接入 demo / 生产）

`deploy/docker-compose.judge.yml` 只编排判题服务，不含 PostgreSQL / Redis / API / Web，
适合把判题算力单独放在开发机、专用判题机或第三方机器上，通过控制面接入**已部署**的环境：

- 默认接入 demo：`wss://demo.hgoj.ac/api/v1/internal/judge/ws`（需公网可达，Cloudflare 支持 WebSocket）；
- 生产可改为 `wss://hgoj.ac/api/v1/internal/judge/ws`，或与 API 同机时走内网 `ws://api:8080/api/v1/internal/judge/ws`；
- 判题机只主动出站（控制面 WS + 测试数据 HTTP 下载），不监听端口，不接触数据库与 Redis。

默认编排 3 个 worker（`judge-1/2/3`），每个 `JUDGE_CONCURRENCY=3`，合计 9 个判题位。

```bash
cp deploy/judge-cluster.env.example deploy/judge-cluster.env && chmod 600 deploy/judge-cluster.env
# 编辑 judge-cluster.env：JUDGE_TOKEN 填管理后台「系统 → 判题机」创建的令牌
docker compose -f deploy/docker-compose.judge.yml --env-file deploy/judge-cluster.env up -d
docker compose -f deploy/docker-compose.judge.yml --env-file deploy/judge-cluster.env ps
docker compose -f deploy/docker-compose.judge.yml --env-file deploy/judge-cluster.env logs -f judge-1
```

关键变量：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `JUDGE_HUB_URL` | `wss://demo.hgoj.ac/api/v1/internal/judge/ws` | 控制面地址；生产改成 `wss://hgoj.ac/...` 或内网 `ws://api:8080/...` |
| `JUDGE_API_BASE_URL` | 从 HUB_URL 推导 | 测试数据 API 地址；判题机与 API 同机/同 Docker 网络时设为内网 `http://api:8080`，可避免 20MB+ 测试数据经公网/Cloudflare 下载超时 |
| `JUDGE_HTTP_TIMEOUT_SECS` | `300` | 单次测试数据下载/读取总超时（秒）；大测试数据链路慢时需放宽 |
| `JUDGE_TOKEN` | 必填 | 判题机令牌，仅在服务端保存哈希；泄露后到后台吊销重建 |
| `JUDGE_CONCURRENCY` | `3` | 每个 worker 的并发槽位 |
| `JUDGE_WORKER_PREFIX` | `demo-local` | 节点名前缀，最终为 `demo-local-judge-1/2/3` |
| `JUDGE_IMAGE` | `ghcr.io/joewt/hgoj-judge:demo` | 判题镜像；生产建议固定版本号 `:vX.Y.Z` |
| `JUDGE_MEM_LIMIT` / `JUDGE_CACHE_MAX_BYTES` | `768m` / `1 GiB` | 单 worker 内存上限与测试数据缓存上限 |

验证连接：

```bash
docker compose -f deploy/docker-compose.judge.yml --env-file deploy/judge-cluster.env logs judge-1 | grep -E 'Starting|error|panic'
```

日志出现 `Starting decoupled hgoj-judge WebSocket worker ... concurrency=3` 且没有 `panic`，
随后在管理后台「系统 → 判题机」即可看到 3 个在线节点（总并发 9）。

> 若目标环境还没有包含当前修复的判题镜像，可先在本仓库构建本地镜像
> （`docker build -f deploy/Dockerfile.judge -t hgoj-judge:local .`）并在 `judge-cluster.env` 中把 `JUDGE_IMAGE` 指向它；
> 正式发布仍以 CI 推送的 `ghcr.io/joewt/hgoj-judge:vX.Y.Z` 为准。
>
> 同一台机器上再跑一套完整 demo 栈不会冲突：独立判题项目名为 `hgoj-judge`，
> 与 `scripts/demo-up.sh` 的 `hgoj-demo` 分离，容器名为 `hgoj-judge-judge-{1,2,3}-1`。

## 6. 升级与回滚

### 自动发布（推荐）

在 `master` 分支同步好版本号并合并后，打语义化版本 Tag 并推送即可自动完成前后端构建、部署与冒烟验收：

```bash
git checkout master && git pull
git tag -a v3.2.2 -m "Release v3.2.2"
git push origin v3.2.2
```

### 快速回滚 / 重新部署已有版本

在 GitHub Actions 中手动触发 **Deploy Production (hgoj.ac)**（`workflow_dispatch`）：
- `version_tag` 填写目标旧版本（例如 `v3.2.1`）；
- 勾选 `skip_build=true` 可直接复用 GHCR 中已推送的旧版本镜像，无需重新编译 Rust。

> 若涉及不可逆数据库迁移，可先从 `/opt/hgoj/backup/hgoj-pre-<tag>-*.sql.gz` 恢复数据库备份再回滚应用镜像。

### 手动在服务器升级

```bash
docker login ghcr.hgoj.ac -u <github-user>
./deploy/pull-images.sh v3.9.2
cd /opt/hgoj && sed -i 's/^HGOJ_IMAGE_TAG=.*/HGOJ_IMAGE_TAG=v3.9.2/' .env
docker compose -p hgoj -f docker-compose.prod.yml --env-file .env up -d
```

## 7. 数据与备份

| 卷 | 内容 |
| --- | --- |
| `hgoj-infra_pgdata` | 共享 PostgreSQL 数据（生产 `hgoj` + Demo `hgoj_demo`） |
| `hgoj-infra_redisdata` | 共享 Redis AOF（生产 DB 0 / Demo DB 1） |
| `hgoj-infra_rustfs_data` | 共享 RustFS 存储（`hgoj-prod-assets` / `hgoj-demo-assets`） |
| `hgoj_problem_data` | 生产题目测试数据文件 |
| `hgoj_asset_data` | 生产本地资源（切到 RustFS 前的历史文件） |
| `hgoj_judge_data` / `hgoj_judge_cache` | 生产判题工作目录与测试数据缓存 |
| `hgoj-demo_*` | Demo 对应的题目/资源/判题卷 |

```bash
# 备份数据库（共享实例；脚本同时备份 Redis RDB）
cd /opt/hgoj-infra && bash infra-remote.sh backup daily
# 备份题目数据卷
docker run --rm -v hgoj_problem_data:/data -v /opt/hgoj/backup:/backup alpine \
  tar czf /backup/problem_data-$(date +%F).tar.gz -C /data .
```

## 8. 反向代理与 HTTPS

当前 API 通过公网 `<server-ip>:8080` 由 Cloudflare Worker 回源，浏览器侧始终是 HTTPS（服务器公网 IP 不在仓库中记录）。
配置了域名后，可将 `deploy/Caddyfile` 中的 `API_DOMAIN` 指到该域并启用 `tls` profile，
由 Caddy 自动申请证书，随后把 Worker 的 `API_UPSTREAM` 改为 `https://<domain>` 并关闭 8080 公网入站。

## 9. 安全基线

- `.env` 权限 600，不提交仓库；
- `COOKIE_SECURE=true`，会话 Cookie HttpOnly + SameSite=Lax；
- 判题容器：`SYS_PTRACE` + `seccomp:unconfined`（沙箱需要）、`pids_limit`、`mem_limit`；
- 建议安全组仅放通 Cloudflare 回源网段访问 8080（见 <https://www.cloudflare.com/ips/>）；
- 定期轮换 `JUDGE_BOOTSTRAP_TOKEN` 与数据库密码；
- `INIT_ADMIN_*` 仅在库中无管理员时生效，后续改密请走站点/数据库。

## 10. 导入 FreeProblemSet 开源题库

生产环境已从 <https://github.com/zhblue/freeproblemset> 导入：

- 独立题库：`开源题库`（slug `fps`，bank_id 4），来源标签 `FreeProblemSet`（slug `freeproblemset`）；
- 共 **2097 道**：Codeforces 1912 道、LibreOJ 180 道、CSP-S 2024 提高级 4 道、其他 1 道；
- 题目测试数据已随 import 上传，判题机按需通过 API 拉取。

### 导入流程

```bash
# 1. 服务器无法直连 github.com，用镜像下载源码包
cd /opt/hgoj/import
curl -L -o fps.tar.gz "https://ghfast.top/https://github.com/zhblue/freeproblemset/archive/refs/heads/master.tar.gz"
tar xzf fps.tar.gz

# 2. 本机导入前临时关闭 Secure Cookie（API 以 HTTP 访问时 Cookie 才不会丢）
sed -i 's/^COOKIE_SECURE=.*/COOKIE_SECURE=false/' /opt/hgoj/.env
docker compose -f /opt/hgoj/docker-compose.prod.yml --env-file /opt/hgoj/.env up -d api

# 3. 关闭验证码（导入脚本需要登录管理员）
docker exec -i hgoj-infra-postgres-1 psql -U hgoj -d hgoj <<'SQL'
INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb)
ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;
SQL

# 4. 创建独立题库/标签并导入（幂等：按标题去重）
cd /opt/hgoj/import
set -a; . /opt/hgoj/.env; set +a
API_URL=http://127.0.0.1:8080 python3 fps-admin.py
API_URL=http://127.0.0.1:8080 TOGGLE_DOCKER_CAPTCHA=0 \
  python3 import-fps-clean.py \
  freeproblemset-master/fps-examples/fps-loj-small-pics.zip \
  freeproblemset-master/fps-examples/fps-www.educg.net-codeforce-1-2833.xml.zip \
  "freeproblemset-master/fps-examples/fps-zhblue-CSP-J_S 2024 第二轮认证 提高级.zip"

# 5. 归入 fps 题库并打来源标签
API_URL=http://127.0.0.1:8080 python3 fps-admin.py assign <导入前的最大 problem id>

# 6. 恢复安全配置
sed -i 's/^COOKIE_SECURE=.*/COOKIE_SECURE=true/' /opt/hgoj/.env
docker compose -f /opt/hgoj/docker-compose.prod.yml --env-file /opt/hgoj/.env up -d api
```

### 清洗规则（`scripts/import-fps-clean.py`）

- FPS XML 中的 HTML 题面转换为 Markdown，KaTeX 的 `katex-mathml` 还原为 `$...$` / `$$...$$`；
- 跳过无测试数据、含外部 `<img>`、交互题/文件 IO/提交答案、单题测试数据超过 60 MB 的题目；
- 测试数据按 `01.in/01.out` 命名压缩为 ZIP 上传；SPJ 会尝试编译，失败则自动隐藏该题；
- 按标题幂等去重，可安全重复执行；
- 题面文本后续可用 `scripts/fps-refresh-text.py` 重新清洗并 PATCH，不会影响测试数据。

### 剩余限制

- 仓库中 `fps-bas-3001-3482.xml`（480 题）与 `fps-my-1000-1128.xml`（129 题）只有题面、没有测试数据，已跳过；
- `fps-zhblue-SQL.xml`（3 题）需要 SQL 判题语言，当前判题机只支持 C/C++/Java/Python/Go，已跳过；
- CSP-J/S 2024 入门级包只有样例数据，已跳过；
- Codeforces 题面来自社区整理（educg.net），对外公开前请自行确认版权与来源标注；
- 题面中的外部图片被整体跳过，以保证不会出现裂图。


### 难度与算法标签

导入完成后，已为 **2102 道题**（含早前 5 道试导题）补齐难度与算法标签：

- 难度分布：`100 入门` 395、`200 简单` 410、`300 中等` 754、`400 困难` 543；
- 平均每题 3.2 个标签，全部题目至少有一个算法标签；
- Codeforces 题目通过官方 `problemset.problems` API 按标题匹配（1896 精确 + 1 前缀 + 3 模糊），使用官方 rating 与 tags；
- LibreOJ/CSP-S 2024/一本通等使用规则匹配 + 人工映射；无法判定的题目标记为 `综合`；
- 新增 18 个 HGOJ 标签（构造、树结构、网络流、组合数学、概率期望、博弈论、FFT/NTT、2-SAT 等），归入现有标签分组。

重新生成分类：

```bash
# 1. 导出待分类题目（在能访问数据库的机器上执行）
docker exec hgoj-infra-postgres-1 psql -U hgoj -d hgoj \
  -c "COPY (select id,source,title,statement_md from problems where bank_id=4 or id between 34 and 38 order by id) TO STDOUT WITH CSV" \
  > data/fps-problems.csv

# 2. 拉取 Codeforces 官方元数据（约 2 MB）
curl -s https://codeforces.com/api/problemset.problems -o data/cf-problems.json

# 3. 生成分类
python3 scripts/fps-classify.py
# 输出 data/fps-classification.csv 与 data/fps-classification.sql

# 应用前先备份，然后在服务器执行
docker exec hgoj-infra-postgres-1 pg_dump -U hgoj hgoj | gzip > /opt/hgoj/backup/hgoj-before-classify.sql.gz
docker exec -i hgoj-infra-postgres-1 psql -U hgoj -d hgoj -v ON_ERROR_STOP=1 < fps-classification.sql
```

难度阈值（Codeforces rating）：`<1200 → 100`、`1200–1599 → 200`、`1600–2199 → 300`、`>=2200 → 400`。


---

## 11. 资源存储（v3.19.0）

### 11.1 本地卷

```yaml
volumes:
  - problem_data:/data/problems
  - asset_data:/data/assets
environment:
  ASSETS_DATA_DIR: /data/assets
  STORAGE_BACKEND: local
```

`/data/assets` 使用 `yyyy/mm/<uuid>.<ext>` 结构；缩略图为 `<uuid>.thumb.webp`。容器内文件权限为 `0640`，请以运行用户与备份用户一致的方式挂载。

### 11.2 加密主密钥

后台保存 S3 AK/SK 前必须配置 **32 字节** 的 `STORAGE_ENCRYPTION_KEY`（hex 64 位或 base64）：

```bash
openssl rand -base64 32
```

- `STORAGE_ENCRYPTION_KEY`：当前密钥（保存/轮换使用）。
- `STORAGE_ENCRYPTION_KEYS_PREVIOUS`：逗号分隔历史密钥，仅用于解密旧密文。
- 缺主密钥时存储设置只读、新上传回退本地；旧 S3 资源可用 `S3_ACCESS_KEY_ID` / `S3_SECRET_ACCESS_KEY` 环境变量兜底读取。

**备份三件套必须一起做**：PostgreSQL + `asset_data`（或 S3 bucket）+ 加密主密钥。缺任意一项都可能导致资源不可恢复。

### 11.3 切换 S3 / SILO（MinIO 兼容）

后台“站点设置 → 存储与资源”填写并测试连接，再切换默认后端。也可用环境变量提供初始值：

```bash
STORAGE_BACKEND=s3
S3_PROVIDER=minio              # minio-compatible | rustfs | aliyun_oss | generic
S3_ENDPOINT=http://silo:9000
S3_BUCKET=hgoj-assets
S3_REGION=us-east-1
S3_PREFIX=assets
S3_ADDRESSING_STYLE=path
S3_ACCESS_KEY_ID=...
S3_SECRET_ACCESS_KEY=...
```

切换后旧资源仍按 `assets.storage_backend` 读取，本地卷与 S3 配置都应保留。

RustFS 是可选的自建 S3 后端（Apache-2.0，MinIO 风格，path-style）：

> 生产与 Demo 已统一使用 `/opt/hgoj-infra` 里的共享 RustFS：endpoint `http://infra-rustfs:9000`（仅内网），桶分别为 `hgoj-prod-assets` / `hgoj-demo-assets`，控制台见第 2 节。下面的本地启动方式仅用于单机验证。

```bash
docker compose -f docker-compose.rustfs.yml up -d
# 后台 S3 provider 选择 rustfs，endpoint http://<host>:9000，addressing_style=path
```

RustFS 默认 `rustfsadmin/rustfsadmin` 仅用于本地，生产必须设置 `RUSTFS_ACCESS_KEY` / `RUSTFS_SECRET_KEY`，并只暴露在内网或 TLS 反向代理之后。

### 11.4 阿里云 OSS（hgoj @ cn-hongkong）

```bash
STORAGE_BACKEND=s3
S3_PROVIDER=aliyun_oss
S3_REGION=cn-hongkong
S3_BUCKET=hgoj
S3_PREFIX=assets
S3_ENDPOINT=https://s3.oss-cn-hongkong.aliyuncs.com  # S3 兼容服务地址
S3_DISABLE_BULK_DELETE=1
```

后端会自动转换为 object_store 需要的 virtual-host endpoint：`https://hgoj.s3.oss-cn-hongkong.aliyuncs.com`。OSS 不支持 path-style（403 `SecondLevelDomainForbidden`）与批量 DeleteObjects；桶保持私有，读取统一经 API 代理。RAM 只授予目标 bucket/prefix 的 PutObject/GetObject/DeleteObject/HeadObject，不授予 DeleteBucket。

### 11.5 迁移与清理

- 后台创建“迁移到 S3/本地”任务：复制原图+缩略图并切读，**源对象保留**。
- 源对象清理由管理员手动完成（S3 lifecycle 或 `rm`）。
- 未绑定资源 24h、回收站 30 天、待审头像 7 天由后台任务自动处理。

### 11.6 直传票据与 CORS

题目包（≤256MB）可走一次性直传票据绕过 Cloudflare Worker：

```bash
PACKAGE_DIRECT_BASE_URL=https://api.hgoj.ac
PACKAGE_DIRECT_ORIGINS=https://oj.hgoj.ac,https://hgoj.ac
```

直连 API 必须 HTTPS 且可被浏览器访问；Caddy/Cloudflare 需允许 256MB 上传。本地无独立 API 域名时留空 `PACKAGE_DIRECT_BASE_URL` 走同源。

### 11.7 assets.hgoj.ac（本期仅预留）

本期不参与读取：DNS-only CNAME → `hgoj.oss-cn-hongkong.aliyuncs.com`，准备 TLS 证书即可。正式接 CDN 时再切橙云并配置回源。
