# HGOJ v3.10.2 实施清单（TASKS）

> **版本**：`v3.10.2` ｜ **状态**：全部完成
> **关联文档**：[PRD](PRD.md) ｜ [DESIGN](DESIGN.md) ｜ [RELEASE_NOTES](RELEASE_NOTES.md)

---

## 阶段 0：告警核查与升级可行性验证

- [x] 通过 GitHub API 拉取 Dependabot open 告警，逐条核对受影响包与版本区间
  - 结论：7 条 open（zip ×3 含 1 critical、katex ×2、minimatch ×2），版本层面全部属实；`zip` 三条对应 `extract()` / `ZipStreamReader` / `aes-crypto`，本项目均未使用。
- [x] 对比 crates.io / npm 最新稳定版本，产出落后清单
  - 后端 31 个直接依赖：19 个最新、12 个跨主版本落后；前端 29 个直接依赖：20 个最新、9 个跨主版本落后。
- [x] 在工作区改版本号做真实编译验证（验证后 `git checkout` 还原）
  - `zip 9` / `utoipa 6` / `utoipa-scalar 0.4` / `base64 0.23` / `sha2 0.11` / `tower-http 0.7` / `tokio-tungstenite 0.30`：零代码改动通过。
  - `reqwest 0.13`：仅特性名变更；`rand 0.10` / `argon2 0.6`：少量 API 迁移。
  - `katex 0.19.1`：`pnpm add` + `pnpm build` 通过。

## 阶段 1：后端依赖升级与代码迁移

- [x] `backend/Cargo.toml`：12 个直接依赖升到当前稳定主版本（含 `redis 1.8`、`sqlx 0.9`）
- [x] `Cargo.lock` 全量刷新，`libsqlite3-sys 0.30.1 → 0.40.0` 清除 RUSTSEC-2026-0459
- [x] `rand 0.10` 迁移：`thread_rng()` → `rng()`、`OsRng` → `rng()`、`gen_range` → `random_range`、`RngCore` → `Rng`（9 个文件）
- [x] `argon2 0.6` 迁移：`phc::PasswordHash`、去掉显式 `SaltString`（[`backend/crates/api/src/security.rs`](../../../backend/crates/api/src/security.rs)）
- [x] `sqlx 0.9` 迁移：8 处动态 SQL 加 `AssertSqlSafe` 并逐条审计（passkeys / problems / comments）
- [x] `reqwest 0.13` 特性迁移：`rustls-tls` → `rustls`，补 `form`
- [x] 验证：`cargo check --workspace`、`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib`（30 + 1 + 29 + 10 项全绿）

## 阶段 2：前端依赖升级

- [x] `katex 0.16.47 → 0.19.1`（修复 GHSA-238p-pmpm-9mq7）
- [x] `pnpm build`（含 `vue-tsc --noEmit`）通过，公式渲染无代码改动

## 阶段 3：Rust 判题语言

- [x] 新增迁移 [`0014_rust_language.sql`](../../../backend/migrations/0014_rust_language.sql)：`id=21`、`enabled=true`、`ON CONFLICT DO NOTHING`
- [x] [`language.rs`](../../../backend/crates/domain/src/language.rs) 新增 `LANG_RUST` 规格（`rustc --edition 2021 -O`、30s 编译上限、`VmPeak`）
- [x] [`judge/main.rs`](../../../backend/crates/judge/src/main.rs) 自检增加 `/usr/bin/rustc`
- [x] [`deploy/Dockerfile.judge`](../../../deploy/Dockerfile.judge) 安装 `rustc`
- [x] 前端 [`CodeEditor.vue`](../../../frontend/src/components/CodeEditor.vue) 增加 Rust 高亮（`@codemirror/lang-rust`）
- [x] [`sandbox_regression.rs`](../../../backend/crates/judge/tests/sandbox_regression.rs) 增加 Rust A+B 用例
- [x] 本地验证 `rustc --edition 2021 -O -o Main Main.rs` 编译产物 491 KB 并可正确运行；`cargo test -p hgoj-judge --test sandbox_regression --no-run` 编译通过

## 阶段 4：CI 审计门禁

- [x] [`ci.yml`](../../../.github/workflows/ci.yml)：`taiki-e/install-action` 安装 `cargo-audit` + `cargo audit`
- [x] [`ci.yml`](../../../.github/workflows/ci.yml)：`pnpm audit --prod --audit-level moderate`
- [x] CI apt 安装列表补 `rustc`（沙箱回归需要）
- [x] 本地 `cargo audit`：0 vulnerability、1 条 `chrono` unmaintained 警告（已登记）
- [x] 本地 `pnpm audit --prod`：`No known vulnerabilities found`

## 阶段 5：规范与文档

- [x] [`AGENTS.md`](../../../AGENTS.md)：新增第 9 条红线「依赖安全与版本新鲜度」，更新技术栈/基线/文档地图/命令，迁移列表补 `0014`
- [x] [`scripts/export-openapi.sh`](../../../scripts/export-openapi.sh)：改用本地 `openapi-typescript` 二进制，规避 `pnpm exec` 的 store 校验
- [x] 版本号同步：`backend/Cargo.toml`、`frontend/package.json`、`openapi.rs` → `3.10.2`
- [x] 重新生成 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`（utoipa 6 序列化细节 + 版本号）
- [x] 新增 PRD / DESIGN / TASKS / RELEASE_NOTES，更新 `CHANGELOG.md` 与 `docs/releases/README.md` 版本总览

## 阶段 6：最终验收

- [x] `cargo check --workspace` + `cargo clippy -- -D warnings` + `cargo test --workspace --lib` 全绿
- [x] `cargo audit` 无 vulnerability
- [x] `pnpm typecheck` / `pnpm build` / `pnpm audit --prod` 全绿
- [x] `pnpm style:check` / `pnpm i18n:check` 全绿
- [x] `./scripts/export-openapi.sh` 可重复执行且产物稳定（二次运行无 diff）
- [x] Compose E2E（`bash scripts/full-compose-test.sh`）在全新数据卷上全量通过（Suites A–G）
  - 结果：`✅ ALL FULL-SCALE DOCKER COMPOSE TESTS PASSED (Suites A - G)`；覆盖 Nginx 前门、CSRF/Origin、ZIP 测试数据上传（zip 9 路径）、多语言判题、全部 verdict、沙箱攻防（fork 炸弹/socket/Landlock 读 `/etc/passwd`）、SPJ/TPJ、SSE、Passkey 守卫。
- [x] Rust 判题实机验证（同一 Compose 栈）
  - `GET /api/v1/languages` 返回 `rust`（`id=21`、`enabled=true`）；判题节点注册语言 `{0,1,3,6,17,21}`；Rust A+B 提交 `accepted`（1–3 ms / 2852 KB），语法错误 `compile_error`，`panic!` 为 `runtime_error`。
  - 过程中发现并修复沙箱 ptrace 白名单缺项：Rust std 启动会调用 `poll/ppoll`（aarch64 上为 `ppoll`）与 `sched_getaffinity`，原白名单未放行，Rust 程序统一被判 `RuntimeError: Forbidden system call`。已在 [`syscalls.rs`](../../../backend/crates/sandbox/src/syscalls.rs) 的 x86_64 / aarch64 列表补齐。
