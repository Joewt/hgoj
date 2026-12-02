#!/usr/bin/env bash
# 从自建香港 GHCR 镜像反代（ghcr.hgoj.ac，位于 joe-dev）拉取 HGOJ 生产镜像并打回 ghcr.io 标签。
# 原因：GitHub Container Registry 的 blob CDN（pkg-containers.githubusercontent.com）
# 在中国大陆服务器上不可达；ghcr.hgoj.ac 通过香港中转流式代理 ghcr.io 与 blob CDN（支持 Range 续传）。
#
# 前置：docker login ghcr.hgoj.ac -u <github-user> --password-stdin
# 用法：./deploy/pull-images.sh <version-tag>   # 例如 ./deploy/pull-images.sh v3.9.2
set -euo pipefail

TAG="${1:?version tag required (e.g. v3.9.2)}"
MIRROR="${GHCR_MIRROR:-ghcr.hgoj.ac}"
OWNER="${GHCR_OWNER:-joewt}"

pull_and_tag() {
  local src="$1" dst="$2"
  echo "==> $src"
  docker pull "$src"
  docker tag "$src" "$dst"
}

pull_and_tag "$MIRROR/$OWNER/hgoj-api:$TAG" "ghcr.io/$OWNER/hgoj-api:$TAG"
pull_and_tag "$MIRROR/$OWNER/hgoj-judge:$TAG" "ghcr.io/$OWNER/hgoj-judge:$TAG"
pull_and_tag "$MIRROR/$OWNER/hgoj-mirror/postgres:18-alpine" "ghcr.io/$OWNER/hgoj-mirror/postgres:18-alpine"
pull_and_tag "$MIRROR/$OWNER/hgoj-mirror/redis:7-alpine" "ghcr.io/$OWNER/hgoj-mirror/redis:7-alpine"
pull_and_tag "$MIRROR/$OWNER/hgoj-mirror/caddy:2-alpine" "ghcr.io/$OWNER/hgoj-mirror/caddy:2-alpine"

echo "镜像已就绪（tag=$TAG）。随后执行："
echo "  cd /opt/hgoj && docker compose -f docker-compose.prod.yml --env-file .env up -d"
