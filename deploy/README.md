# HGOJ 生产部署（腾讯云上海 + Cloudflare）

当前生产环境：

| 项目 | 值 |
| --- | --- |
| 服务器 | 腾讯云上海 `joe-dev-tx-shanghai`（Ubuntu 26.04，2 vCPU / 2 GB RAM / 49 GB SSD，公网 IP 见服务器资产表，**不写入仓库**） |
| 前端 | Cloudflare Worker `hgoj-web`（静态资源 + `/api/*` 同源反代） |
| 后端 | `/opt/hgoj`，Docker Compose：PostgreSQL 18 + Redis 7 + hgoj-api + hgoj-judge |
| 镜像 | GitHub Actions 构建并推送 GHCR，再由 NJU 镜像站回源拉取（见下文） |

## 1. 架构与流量

```text
浏览器 ──HTTPS──> Cloudflare Worker (hgoj-web)
                    │  静态资源：Workers Static Assets
                    │  /api/*：改写 Origin 后 fetch 到 API_UPSTREAM
                    ▼
              http://<server-ip>:8080 (hgoj-api)
                    │
        ┌───────────┼───────────┐
   PostgreSQL     Redis      hgoj-judge
   (volume)      (volume)   (WebSocket 控制面, 无 DB/Redis 凭证)
```

API 与判题机通过内网 `ws://api:8080/api/v1/internal/judge/ws` 通信；判题机只从 API 拉取测试数据。

## 2. 镜像构建流水线

`.github/workflows/images.yml` 在 `master` 分支后端代码变更时触发：

- 构建 `ghcr.io/joewt/hgoj-api:{latest,<sha>}` 与 `ghcr.io/joewt/hgoj-judge:{latest,<sha>}`；
- 把 `postgres:18-alpine`、`redis:7-alpine`、`caddy:2-alpine` 镜像同步到 `ghcr.io/joewt/hgoj-mirror/`；
- 使用 registry 缓存加速后续构建。

> GHCR 包默认私有。服务器需要执行一次 `docker login ghcr.io`（GitHub 账号 + 具备读包权限的 token），
> 或把包可见性改为 public。**不要**把 token 写进仓库。

### 中国大陆拉取注意

`ghcr.io` 的 manifest 可以访问，但镜像层 CDN `pkg-containers.githubusercontent.com` 在腾讯云上海不可达，
直接 `docker pull ghcr.io/...` 会长时间停在 `Pulling fs layer`。使用南京大学镜像站：

```bash
docker login ghcr.nju.edu.cn -u <github-user> --password-stdin   # 输入 GitHub token
./deploy/pull-images.sh <sha|latest>
```

脚本会把镜像重新打上 `ghcr.io/joewt/...` 标签，Compose 无需改动。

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

## 5. 升级

```bash
# CI 构建完成后，在服务器：
docker login ghcr.nju.edu.cn -u <github-user>
./deploy/pull-images.sh <new-sha>
cd /opt/hgoj && sed -i 's/^HGOJ_IMAGE_TAG=.*/HGOJ_IMAGE_TAG=<new-sha>/' .env
docker compose -f docker-compose.prod.yml --env-file .env up -d
```

镜像按 commit SHA 打标签，回滚只需把 `HGOJ_IMAGE_TAG` 改回旧 SHA 并 `up -d`。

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
