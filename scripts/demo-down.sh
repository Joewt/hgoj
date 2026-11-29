#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export COMPOSE_PROJECT_NAME="${COMPOSE_PROJECT_NAME:-hgoj-demo}"

COMPOSE_FILES=(
  -f "$ROOT_DIR/deploy/docker-compose.yml"
  -f "$ROOT_DIR/deploy/docker-compose.demo.yml"
)

if [ "${1:-}" = "--volumes" ] || [ "${1:-}" = "-v" ]; then
  docker compose "${COMPOSE_FILES[@]}" down -v
else
  docker compose "${COMPOSE_FILES[@]}" down
fi
