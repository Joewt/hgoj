# HGOJ 生产部署（腾讯云上海 + Cloudflare）

当前生产环境：

| 项目 | 值 |
| --- | --- |
| 后端服务器 | 腾讯云上海 `joe-dev-tx-shanghai`（Ubuntu 26.04，2 vCPU / 2 GB RAM / 49 GB SSD，公网 IP 见服务器资产表，**不写入仓库**） |
| API 中转 | 香港服务器 `joe-dev`（Caddy 承载 `https://api.hgoj.ac` 并反代到 `joe-dev-tx-shanghai:8080`，含 SSE `flush_interval -1` 与 Origin 改写） |
| 前端 | Cloudflare Worker `hgoj-web`（`hgoj.ac` / `www.hgoj.ac`，静态资源 + `/api/*` 反代到 `https://api.hgoj.ac`） |
| 后端部署 | `/opt/hgoj`，Docker Compose（project `hgoj`）：PostgreSQL 18 + Redis 7 + hgoj-api (`:8080`) + hgoj-judge |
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
        ┌───────────┼───────────┐
   PostgreSQL     Redis      hgoj-judge
   (volume)      (volume)   (WebSocket 控制面, 无 DB/Redis 凭证)
```

API 与判题机通过内网 `ws://api:8080/api/v1/internal/judge/ws` 通信；判题机只从 API 拉取测试数据。

## 2. 版本 Tag 自动发布流水线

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
> - 基础镜像（`postgres:18-alpine`、`redis:7-alpine`、`caddy:2-alpine`）可按需通过 `.github/workflows/images.yml` 手动触发同步到 `ghcr.io/joewt/hgoj-mirror/`。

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

## 3. 服务器初始化

```bash
sudo apt-get update
sudo apt-get install -y docker.io docker-compose-v2
sudo usermod -aG docker ubuntu
sudo mkdir -p /opt/hgoj && sudo chown ubuntu:ubuntu /opt/hgoj
# 2 GB 机器建议加 swap（已配置 2 GB /swapfile）
```

## 4. 配置与启动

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
docker exec -i hgoj-postgres-1 psql -U hgoj -d hgoj <<'SQL'
INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', 'false'::jsonb)
ON CONFLICT (key) DO UPDATE SET value = 'false'::jsonb;
SQL

set -a; . ./.env; set +a
API_URL=http://127.0.0.1:8080 python3 scripts/seed-problem-bank.py
```

> 由于 API 以 `COOKIE_SECURE=true` 运行时 Cookie 不会通过 HTTP 回传，
> 在服务器本机跑种子脚本时需临时把 `COOKIE_SECURE` 改为 `false` 并重建 api，导入完成后再改回 `true`。

## 5. 升级与回滚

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

## 6. 数据与备份

| 卷 | 内容 |
| --- | --- |
| `hgoj_pgdata` | PostgreSQL 数据 |
| `hgoj_problem_data` | 题目测试数据文件 |
| `hgoj_judge_data` / `hgoj_judge_cache` | 判题工作目录与测试数据缓存 |
| `hgoj_redisdata` | Redis AOF |

```bash
# 备份数据库
docker exec hgoj-postgres-1 pg_dump -U hgoj hgoj | gzip > /opt/hgoj/backup/hgoj-$(date +%F).sql.gz
# 备份题目数据卷
docker run --rm -v hgoj_problem_data:/data -v /opt/hgoj/backup:/backup alpine \
  tar czf /backup/problem_data-$(date +%F).tar.gz -C /data .
```

## 7. 反向代理与 HTTPS

当前 API 通过公网 `<server-ip>:8080` 由 Cloudflare Worker 回源，浏览器侧始终是 HTTPS（服务器公网 IP 不在仓库中记录）。
配置了域名后，可将 `deploy/Caddyfile` 中的 `API_DOMAIN` 指到该域并启用 `tls` profile，
由 Caddy 自动申请证书，随后把 Worker 的 `API_UPSTREAM` 改为 `https://<domain>` 并关闭 8080 公网入站。

## 8. 安全基线

- `.env` 权限 600，不提交仓库；
- `COOKIE_SECURE=true`，会话 Cookie HttpOnly + SameSite=Lax；
- 判题容器：`SYS_PTRACE` + `seccomp:unconfined`（沙箱需要）、`pids_limit`、`mem_limit`；
- 建议安全组仅放通 Cloudflare 回源网段访问 8080（见 <https://www.cloudflare.com/ips/>）；
- 定期轮换 `JUDGE_BOOTSTRAP_TOKEN` 与数据库密码；
- `INIT_ADMIN_*` 仅在库中无管理员时生效，后续改密请走站点/数据库。

## 9. 导入 FreeProblemSet 开源题库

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
docker exec -i hgoj-postgres-1 psql -U hgoj -d hgoj <<'SQL'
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
docker exec hgoj-postgres-1 psql -U hgoj -d hgoj \
  -c "COPY (select id,source,title,statement_md from problems where bank_id=4 or id between 34 and 38 order by id) TO STDOUT WITH CSV" \
  > data/fps-problems.csv

# 2. 拉取 Codeforces 官方元数据（约 2 MB）
curl -s https://codeforces.com/api/problemset.problems -o data/cf-problems.json

# 3. 生成分类
python3 scripts/fps-classify.py
# 输出 data/fps-classification.csv 与 data/fps-classification.sql

# 应用前先备份，然后在服务器执行
docker exec hgoj-postgres-1 pg_dump -U hgoj hgoj | gzip > /opt/hgoj/backup/hgoj-before-classify.sql.gz
docker exec -i hgoj-postgres-1 psql -U hgoj -d hgoj -v ON_ERROR_STOP=1 < fps-classification.sql
```

难度阈值（Codeforces rating）：`<1200 → 100`、`1200–1599 → 200`、`1600–2199 → 300`、`>=2200 → 400`。

