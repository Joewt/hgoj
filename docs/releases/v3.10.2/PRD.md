# HGOJ v3.10.2 需求文档（PRD）— 依赖安全升级、Rust 判题支持与审计门禁

> **版本**：`v3.10.2`（PATCH 安全加固，向下兼容，新增一条幂等数据迁移 `0014`）
> **状态**：已发布（2026-12-02）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md) ｜ **发布说明**：[`RELEASE_NOTES.md`](RELEASE_NOTES.md)
> **前置基线**：[`v3.10.1 PRD`](../v3.10.1/PRD.md) · [`v3.10.0 PRD`](../v3.10.0/PRD.md)

---

## 1. 背景与痛点

1. **Dependabot 告警堆积**：仓库 security 页存在 7 条 open 告警——`zip` 3 条（含 1 条 critical）、`katex` 2 条、`minimatch` 2 条。逐条核对后确认：告警在**版本层面全部属实**，但 `zip` 三条的触发路径（`ZipArchive::extract()`、`ZipStreamReader`、`aes-crypto`）在本项目中均未使用，`minimatch` 仅在 `devDependencies` 的构建链路里。真实风险不高，但依赖版本确实落后。
2. **依赖新鲜度漂移**：后端 31 个直接依赖中 12 个跨主版本落后（`zip 2.6.1 → 9.9.0`、`redis 0.27.6 → 1.8.3`、`sqlx 0.8.6 → 0.9.1`、`rand 0.8.8 → 0.10.4`、`utoipa 5 → 6`、`reqwest 0.12 → 0.13`、`tower-http 0.6 → 0.7`、`tokio-tungstenite 0.26 → 0.30`、`base64 0.22 → 0.23`、`sha2 0.10 → 0.11`、`argon2 0.5 → 0.6`、`utoipa-scalar 0.3 → 0.4`）；前端 `katex 0.16.47` 落后到 `0.19.1`。
3. **缺乏持续的审计门禁**：依赖风险只能靠人工点开 GitHub security 页面，CI 全绿也不代表依赖干净。
4. **判题语言缺少 Rust**：作为 2026 年的 OJ，`Rust` 已成为竞赛与教学的主流语言之一，但 `languages` 字典与判题镜像都没有内置支持。

---

## 2. 版本目标与成功指标

**v3.10.2** 的目标是**在不引入破坏性变更的前提下，把依赖安全面收敛干净，并补齐 Rust 判题能力**。

| 指标 | 目标 |
| --- | --- |
| 依赖告警 | GitHub Dependabot open 告警归零；`cargo audit` 无 vulnerability |
| 依赖新鲜度 | 后端直接依赖全部升到当前稳定主版本；前端运行时依赖 `katex` 升到 `0.19.x` |
| 编译兼容 | 升级后 `cargo check/clippy -D warnings/test` 与 `pnpm typecheck/build` 全绿，代码改动仅限 API 迁移必需处 |
| Rust 判题 | 新装/升级后 `languages` 自动包含 `rust`（默认启用），判题机检测到 `/usr/bin/rustc` 即接受 `language_id = 21` |
| 审计门禁 | CI 新增 `cargo audit` 与 `pnpm audit --prod --audit-level moderate`，任一 vulnerability 阻断合并 |
| 规范沉淀 | `AGENTS.md` 新增「依赖安全与版本新鲜度红线」，后续迭代不得再引入旧主版本 |
| 兼容性 | 无接口/字段/权限变更；`0014` 迁移幂等且不覆盖管理端语言启停状态；`v3.10.1` 数据可直接升级 |

---

## 3. 功能需求清单（FR）

### 3.1 依赖安全升级（FR-01）

1. **后端（`backend/Cargo.toml`）**：`sqlx 0.9`、`redis 1.8`、`utoipa 6` + `utoipa-scalar 0.4`、`zip 9`、`reqwest 0.13`、`rand 0.10`、`argon2 0.6`、`tower-http 0.7`、`tokio-tungstenite 0.30`、`base64 0.23`、`sha2 0.11`，并同步刷新 `Cargo.lock`（含 `libsqlite3-sys` 0.30.1 → 0.40.0，清除 RUSTSEC-2026-0459）。
2. **前端**：`katex ^0.19.1`（修复 GHSA-238p-pmpm-9mq7 / CVE-2026-103923），新增 `@codemirror/lang-rust`。
3. **代码迁移最小化**：`rand` 改为 `rand::rng()` / `random_range`；`argon2` 改为 `password_hash::phc::PasswordHash` + 隐式盐生成；`sqlx` 对 8 处动态 SQL 显式 `AssertSqlSafe` 并逐条审计；`reqwest` 特性名 `rustls-tls → rustls` 并补 `form`。
4. **不引入行为变更**：`zip` 解压仍走 `ZipArchive + by_index`（禁止 `extract()`），`sqlx` 动态 SQL 仅拼装静态常量与白名单分支。

### 3.2 内置 Rust 判题语言（FR-02）

1. **数据迁移 `0014_rust_language.sql`**：`INSERT INTO languages (21, 'rust', 'Rust', 'rs', true, 25) ON CONFLICT DO NOTHING`，幂等、不覆盖已有行。
2. **语言规格（唯一事实源 `hgoj-domain::language`）**：新增 `LANG_RUST = 20`，源文件 `Main.rs`，编译 `rustc --edition 2021 -O -o Main Main.rs`，运行 `./Main`，`VmPeak` 内存口径、无时间加成、编译上限 30 秒、`max_procs = 1`、非 relaxed 地址空间。
3. **判题机自检（`hgoj-judge`）**：`detect_supported_languages()` 增加 `/usr/bin/rustc` 探测；未安装 rustc 的节点不会声明支持 20，避免把提交派发给无法编译的节点。
4. **运行时镜像（`deploy/Dockerfile.judge`）**：`apt-get install rustc`（Debian 官方包，安装到 `/usr/bin/rustc`，其 sysroot 位于 `/usr/lib/rustlib`，与编译期 Landlock 只读放行 `/usr` 的策略一致）。
5. **前端**：`CodeEditor.vue` 增加 `rust()` 语法高亮分支，`language_id = 21` 的提交与题目页提交框自动生效。
6. **回归测试**：`sandbox_regression` 增加 Rust A+B 用例（存在 `/usr/bin/rustc` 时执行），验证编译、运行与判题结果。

### 3.3 依赖审计门禁（FR-03）

1. **后端**：CI `backend` job 增加 `taiki-e/install-action` 安装 `cargo-audit` 并执行 `cargo audit`，命中任何 RUSTSEC / GitHub Advisory 漏洞即失败。
2. **前端**：CI `frontend-and-contract` job 增加 `pnpm audit --prod --audit-level moderate`，只审计运行时依赖（`devDependencies` 不进入产物）。
3. **豁免规则**：无补丁的 `unmaintained` 告警不阻断构建，但必须在发布说明中登记（本版为 `chrono 0.4.45`）。

### 3.4 工程规范与工具修复（FR-04）

1. **`AGENTS.md`**：新增第 9 条红线「依赖安全与版本新鲜度」，明确「引入依赖直接用最新稳定主版本」、跨主版本升级的验证组合、审计告警处置与判题语言改动边界；同步更新技术栈版本、当前基线、文档地图与常用命令。
2. **`scripts/export-openapi.sh`**：优先调用 `frontend/node_modules/.bin/openapi-typescript`，避免 `pnpm exec` 触发 install 状态校验（在 node_modules 由非默认 store 链接的环境下会直接失败）。
3. **并发安全**：`pnpm-lock.yaml` 与 `Cargo.lock` 全量刷新后仍通过 `--frozen-lockfile` 校验，保证 CI 与本地一致。

---

## 4. 非功能需求（NFR）

| 类别 | 要求 |
| --- | --- |
| 兼容性 | 无 API 契约变更（`docs/openapi.json` 仅序列化细节与 `info.version` 变化）；无权限模型变更 |
| 数据安全 | `0014` 仅插入一行语言字典，`ON CONFLICT DO NOTHING`；不回填、不改动用户数据 |
| 判题安全 | Rust 与 C/C++ 同级：Landlock 只读放行 `/usr`，编译期禁网禁读 `/etc/passwd` 与测试数据目录，运行期独立 seccomp/rlimit 策略 |
| 性能 | 编译上限 30 秒；Rust 二进制约 0.5 MB（远低于 64 MB FSIZE 上限）；运行时无额外内存加成 |
| 可维护性 | 语言定义仍集中在 `language.rs`；依赖升级点均有注释说明（`AssertSqlSafe` 审计依据、argon2 盐来源） |

---

## 5. 验收标准

1. `cargo check --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全绿。
2. `cargo audit` 无 vulnerability（仅允许登记过的 unmaintained 警告）。
3. `pnpm install --frozen-lockfile`、`pnpm style:check`、`pnpm i18n:check`、`pnpm typecheck`、`pnpm build` 全绿。
4. `pnpm audit --prod --audit-level moderate` 无输出（无已知漏洞）。
5. `./scripts/export-openapi.sh` 可重复执行且 `git diff --exit-code docs/openapi.json frontend/src/api/schema.d.ts` 稳定。
6. Compose 环境中以 Rust 提交 A+B 题目返回 `Accepted`，且 `languages` 接口返回 `rust`（`enabled = true`）。
