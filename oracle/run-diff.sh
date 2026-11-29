#!/usr/bin/env bash
set -euo pipefail

# Differential comparison harness: Legacy HUSTOJ C judge_client vs Rust hgoj-judge
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
NET="hgoj-oracle-$$"
MY="oracle-mysql"
PG="oracle-pg"

cleanup() {
  docker rm -f "$MY" "$PG" >/dev/null 2>&1 || true
  docker network rm "$NET" >/dev/null 2>&1 || true
}
trap cleanup EXIT

echo "Starting ephemeral MySQL 8.4 (C oracle) and PostgreSQL 18 (Rust judge)..."
docker network create "$NET" >/dev/null
docker run -d --rm --name "$MY" --network "$NET" \
  -e MYSQL_ROOT_PASSWORD=oracle \
  -v "$ROOT_DIR/oracle/mysql-init.sql:/docker-entrypoint-initdb.d/01-init.sql:ro" \
  mysql:8.4 --mysql-native-password=ON >/dev/null

docker run -d --rm --name "$PG" --network "$NET" \
  -e POSTGRES_USER=hgoj -e POSTGRES_PASSWORD=hgoj -e POSTGRES_DB=hgoj \
  postgres:18-alpine >/dev/null

READY=0
for _ in $(seq 1 60); do
  if docker exec "$MY" mysqladmin ping -h 127.0.0.1 -uroot -poracle --silent >/dev/null 2>&1 \
     && docker exec "$PG" pg_isready -U hgoj -d hgoj >/dev/null 2>&1; then
    READY=1
    break
  fi
  sleep 1
done
if [ "$READY" != "1" ]; then
  echo "ERROR: MySQL or PostgreSQL failed to become ready"
  docker logs "$MY" 2>&1 | tail -n 20 || true
  exit 1
fi

docker run --rm --network "$NET" \
  -v "$ROOT_DIR:/repo" \
  -v /Volumes/dev/cache/cargo-registry:/usr/local/cargo/registry \
  -v hgoj-oracle-target:/tmp/target-oracle \
  -w /repo/backend \
  rust:1-slim bash -c '
set -euo pipefail
apt-get update -qq && apt-get install -y -qq --no-install-recommends \
  gcc g++ python3 default-libmysqlclient-dev default-mysql-client postgresql-client >/dev/null

mkdir -p /etc/mysql/conf.d
printf "[client]\nssl=0\n" > /etc/mysql/conf.d/99-oracle.cnf

useradd -m -u 1536 -s /sbin/nologin judge || true
mkdir -p /home/judge/etc /home/judge/data /home/judge/run0 /data/judge
cp /repo/oracle/judge.conf /home/judge/etc/judge.conf
chown -R judge:judge /home/judge/run0 /data/judge

# 1. Compile legacy C judge_client
g++ -O2 -w -I/usr/include/mariadb -I/usr/include/mysql \
  /repo/oracle/core/core/judge_client/judge_client.cc \
  -o /usr/local/bin/judge_client -lmariadbclient

# 2. Build Rust hgoj-judge
cargo build --offline --target-dir /tmp/target-oracle -p hgoj-judge --bin hgoj-judge

# 3. Prepare shared test data under /home/judge/data/{1,2,3,4}
mkdir -p /home/judge/data/1 /home/judge/data/2 /home/judge/data/3 /home/judge/data/4
printf "1 2\n" > /home/judge/data/1/01.in && printf "3\n" > /home/judge/data/1/01.out
printf "100 250\n" > /home/judge/data/1/02.in && printf "350\n" > /home/judge/data/1/02.out

printf "1 2\n" > /home/judge/data/2/01.in && printf "1 2\n" > /home/judge/data/2/01.out

printf "1 2\n" > /home/judge/data/3/01.in && printf "3\n" > /home/judge/data/3/01.out

printf "10\n" > /home/judge/data/4/01.in && printf "3.14159265\n" > /home/judge/data/4/01.out
cat << "SPJ" > /home/judge/data/4/spj.cc
#include <cmath>
#include <fstream>
int main(int argc, char** argv) {
    if (argc < 4) return 1;
    std::ifstream fexp(argv[2]), fusr(argv[3]);
    double a = 0, b = 0;
    if (!(fexp >> a) || !(fusr >> b)) return 1;
    return std::fabs(a - b) <= 1e-4 ? 0 : 1;
}
SPJ
g++ -O2 /home/judge/data/4/spj.cc -o /home/judge/data/4/spj
chmod 755 /home/judge/data/4/spj

# 4. Run Rust hgoj-judge in background (auto-runs PG migrations)
export DATABASE_URL=postgres://hgoj:hgoj@oracle-pg:5432/hgoj
export PROBLEMS_DATA_DIR=/home/judge/data
export JUDGE_WORK_DIR=/data/judge
export JUDGE_CONCURRENCY=1
/tmp/target-oracle/debug/hgoj-judge >/tmp/rust-judge.log 2>&1 &
RUST_PID=$!
sleep 2

# 5. Seed matching problems in both MySQL and PostgreSQL and run corpus diff
python3 /repo/oracle/diff_runner.py

kill $RUST_PID >/dev/null 2>&1 || true
'
