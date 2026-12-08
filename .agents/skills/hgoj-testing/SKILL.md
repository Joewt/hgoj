---
name: hgoj-testing
description: >-
  Run, write, and troubleshoot HGOJ v3 backend Rust unit/integration tests (PostgreSQL 18 + Redis 7)
  and frontend Vitest + jsdom + Vue Test Utils tests (including Cloudflare Worker proxy tests).
  Use when adding tests, debugging test failures, checking coverage, or running pre-commit verification gates.
---

# HGOJ v3 Full-Stack Testing Runbook

## 0. Recommended: One-Command Docker Linux CI (`scripts/local-ci.sh`)
Prefer running tests inside Docker via `scripts/local-ci.sh` (using `scripts/Dockerfile.ci`) to mirror GitHub Actions Ubuntu CI (including `cargo audit`, `pnpm audit --prod`, real Linux `sandbox_regression`, PG18+Redis7 integration, and desktop Linux WebKitGTK + all 6 languages `HGOJ_REQUIRE_ALL_LANGS=1`) without polluting macOS host `target/` or `node_modules/`:
```bash
bash scripts/local-ci.sh                           # native Docker arch (arm64 on Apple Silicon)
bash scripts/local-ci.sh --arch amd64              # exact GitHub Actions / prod linux/amd64 (x86_64 seccomp)
bash scripts/local-ci.sh --arch both backend       # dual-arch linux/arm64 + linux/amd64 backend & sandbox verification
bash scripts/local-ci.sh static backend desktop    # run specific stages only
```

## 1. Backend Testing (Rust Workspace)

### 1.1 Fast Offline Unit Tests
```bash
cd backend && cargo fmt --all -- --check
cd backend && cargo clippy --workspace --all-targets -- -D warnings
cd backend && cargo test --workspace --lib
```
- Linux-only seccomp/syscall unit tests (`hgoj-sandbox`) and `hgoj-judge --test sandbox_regression` run on Ubuntu CI (root required for uid/gid 1536 privilege drop).
- `zip 9` API note: `ZipFile::name()` returns `Result<Cow<'_, str>, ZipError>` (not `&str`).

### 1.2 PostgreSQL 18 + Redis 7 Integration Tests (`db_integration` & `api_integration`)
1. Spin up ephemeral containers (if not using an existing test DB):
   ```bash
   docker run -d --name hgoj-test-pg \
     -e POSTGRES_USER=hgoj -e POSTGRES_PASSWORD=hgoj -e POSTGRES_DB=hgoj_test \
     -p 127.0.0.1:55432:5432 postgres:18-alpine
   docker run -d --name hgoj-test-redis \
     -p 127.0.0.1:56379:6379 redis:7-alpine
   ```
2. Run both suites serially (`--test-threads=1` is required because suites share the test DB):
   ```bash
   cd backend
   CI_REQUIRE_INTEGRATION=1 \
     TEST_DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:55432/hgoj_test \
     TEST_REDIS_URL=redis://127.0.0.1:56379 \
     cargo test -p hgoj-db --test db_integration -- --test-threads=1
   CI_REQUIRE_INTEGRATION=1 \
     TEST_DATABASE_URL=postgres://hgoj:hgoj@127.0.0.1:55432/hgoj_test \
     TEST_REDIS_URL=redis://127.0.0.1:56379 \
     cargo test -p hgoj-api --test api_integration -- --test-threads=1
   ```
3. Tear down containers when done:
   ```bash
   docker rm -f hgoj-test-pg hgoj-test-redis
   ```

### 1.3 Backend Integration Pitfalls & Isolation Rules
- **Graceful local skip vs CI hard fail**: When `TEST_DATABASE_URL` is unset, integration tests skip cleanly unless `CI_REQUIRE_INTEGRATION=1` is set (enforced in `.github/workflows/ci.yml`).
- **FIFO queue isolation**: Because `db_integration` and `api_integration` share one Postgres DB, drain stale `queued` rows (`UPDATE submissions/custom_runs SET status = 'failed' WHERE status = 'queued'`) before asserting `claim_next_submission` / `claim_next_custom_run` returns a specific ID.
- **Unique test entities**: Always suffix usernames, emails, bank/tag slugs & names with a random UUID fragment so repeated runs against the same DB never hit unique-constraint violations.
- **Comment rate-limit isolation**: `POST /api/v1/comments` enforces a Redis per-user cooldown (`429`); when testing both blocked sensitive words and normal comment creation in one test, post them with different users.
- **HTTP status & session rotation contracts**:
  - `POST /api/v1/auth/logout`, `POST /api/v1/contests/{id}/join`, `DELETE /api/v1/admin/contests/{id}/participants/{uid}`, and `DELETE /api/v1/admin/judge-tokens/{id}` return `204 No Content`.
  - `POST /api/v1/comments` returns `200 OK` (with `CommentItem`), and sensitive-word blocks return `400 Bad Request`.
  - `PATCH /api/v1/auth/password` rotates the session and returns a refreshed `csrf_token`; clients must update their CSRF token before subsequent requests.

## 2. Frontend Testing (Vitest + jsdom + Vue Test Utils)

### 2.1 Commands
```bash
cd frontend && pnpm test
cd frontend && pnpm test:coverage
cd frontend && pnpm style:check && pnpm i18n:check && pnpm typecheck && pnpm build
```
- If `pnpm add` fails with `ERR_PNPM_UNEXPECTED_STORE`, pass `--store-dir /Volumes/dev/work/hgoj/.pnpm-store`.

### 2.2 Critical Frontend Test Pitfalls
- **Keep `environment: 'jsdom'` (never switch to `happy-dom`)**: `happy-dom` has a `NodeIterator` bug when used with `DOMPurify`, causing `MarkdownView.vue`'s `FORBID_TAGS` (e.g. stripping `<img>` in comment mode) and `<h1>` rendering to silently break.
- **Cloudflare Worker tests require Node environment**: Place `// @vitest-environment node` at the top of `frontend/tests/worker.test.ts` so `new Request(..., { headers: { Origin: ... } })` does not strip browser-forbidden headers like `Origin`.
- **Mocking `openapi-fetch`**: `openapi-fetch` binds `globalThis.fetch` at `createClient()` module-import time. Either pass `{ baseUrl: 'http://localhost:3000', fetch: mockFetch }` to test middleware directly (Node Undici requires absolute URLs), or spy on `api.GET` / `api.POST` / `api.PATCH`.
- **Test directory isolation**: Always place test files under `frontend/tests/` (never inside `frontend/src/`) so `pnpm style:check` and `pnpm i18n:check` only scan production code.
- **Element Plus stubs**: Declare consumed props (`modelValue`, `size`) on `<input>` stubs to avoid invalid native DOM attribute warnings, and do not add redundant `@click="$emit('click')"` on native `<button>` stubs (causes double click emissions).
