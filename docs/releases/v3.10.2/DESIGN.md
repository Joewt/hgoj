# HGOJ v3.10.2 技术设计（DESIGN）— 依赖升级、Rust 判题与审计门禁

> **版本**：`v3.10.2` ｜ **类型**：PATCH 安全加固 ｜ **迁移**：`0014_rust_language.sql`（仅插入数据）
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [实施清单（TASKS）](TASKS.md) ｜ [发布说明（RELEASE_NOTES）](RELEASE_NOTES.md)

---

## 1. 依赖升级矩阵（后端）

升级前先做了一次「改版本号 + 真实编译」的可行性验证（`cargo check -p hgoj-api -p hgoj-judge`），再决定是否纳入本版。

| 依赖 | 旧 → 新 | 影响面 | 实测结论 | 代码改动 |
| --- | --- | --- | --- | --- |
| `zip` | 2.6.1 → 9.9.0 | `api/routes/admin.rs`、`api/testdata_bundle.rs`、`judge/cache.rs` | `cargo check` 直接通过 | 无 |
| `utoipa` / `utoipa-scalar` | 5.5.0 / 0.3.0 → 6.0.0 / 0.4.0 | 41 个文件、192 处引用 | 直接通过；`utoipa-scalar 0.4` 依赖 `axum ^0.8.4`，无需连带升 axum | 无 |
| `reqwest` | 0.12.28 → 0.13.5 | `judge`、`api/mail`、`turnstile` | 特性名变更 | `rustls-tls` → `rustls`，补 `form` 特性（`RequestBuilder::form`） |
| `tower-http` | 0.6.11 → 0.7.1 | 2 处（CORS/limit 层） | 直接通过 | 无 |
| `tokio-tungstenite` | 0.26.2 → 0.30.0 | `judge` WS 客户端 | 直接通过 | 无 |
| `base64` | 0.22.1 → 0.23.1 | 9 处 | 直接通过 | 无 |
| `sha2` | 0.10.9 → 0.11.3 | 21 个文件 | 直接通过（与 `sqlx`/`webauthn` 内的 sha2 0.10 并存） | 无 |
| `argon2` | 0.5.3 → 0.6.0 | `api/security.rs` | `password-hash 0.6` 重构了 API | 2 处：`SaltString` 路径、`hash_password` 少一个参数 |
| `rand` | 0.8.8 → 0.10.4 | 9 个文件（验证码、OTP、令牌、抖动） | `OsRng`/`thread_rng`/`gen_range` 全部改名 | 3 类机械改动 |
| `redis` | 0.27.6 → 1.8.3 | `api/redis_bus.rs` 等 17 个文件 | 直接通过（`tokio-comp` / `connection-manager` 特性仍存在） | 无 |
| `sqlx` | 0.8.6 → 0.9.1 | 31 个文件、590 处 | 新增 `SqlSafeStr` 类型级防注入守卫 | 8 处动态 SQL 加 `AssertSqlSafe` |
| `libsqlite3-sys` | 0.30.1 → 0.40.0 | 仅传递依赖 | 清除 RUSTSEC-2026-0459 | 无 |

### 1.1 需要改代码的三处细节

**`rand 0.10`**（`rand_core` 0.10 系列）：
- `rand::thread_rng()` → `rand::rng()`；`rand::rngs::OsRng` 已移除，统一改用 `rand::rng()`（`ThreadRng` 仍是 `CryptoRng`，由 OS 熵源播种，满足令牌/OTP/盐的安全要求）。
- `RngCore` → `rand::Rng`（`fill_bytes`）；`gen_range` → `random_range`（需 `rand::RngExt` 在作用域内）。
- 涉及文件：`api/{security,judge_hub}.rs`、`api/routes/{auth,extras,judges}.rs`、`api/mail/otp.rs`、`api/passkey/store.rs`、`db/sessions.rs`、`judge/main.rs`。

**`argon2 0.6`**（`password-hash 0.6`）：
- `argon2::password_hash::{PasswordHash, SaltString}` → `argon2::password_hash::phc::PasswordHash`，`SaltString` 不再需要——`Argon2::hash_password(password)` 内部通过 `getrandom` 生成 16 字节盐（`argon2` 默认启用 `getrandom` 特性）。
- 参数不变（m=19456 KiB、t=2、p=1、V0x13），**存量口令哈希完全兼容**（PHC 字符串格式未变）。

**`sqlx 0.9`** 的 `SqlSafeStr`：
- 0.9 起 `query()` 只接受 `&'static str`，动态拼接必须显式 `AssertSqlSafe`，这是防 SQL 注入的「减速带」。
- 本项目 8 处全部为 `format!` 拼接**静态常量/白名单分支**：`PASSKEY_COLUMNS`（passkeys.rs）、`FILTER_WHERE_CLAUSE`（problems.rs）、`ORDER BY` 分支（`build_order_clause` 返回 `&'static str`、`comments.rs` 的 `CommentSort` match）。无用户输入进入 SQL 文本，逐条审计后加 `AssertSqlSafe` 并留注释。

---

## 2. 前端依赖

| 依赖 | 旧 → 新 | 说明 |
| --- | --- | --- |
| `katex` | 0.16.47 → 0.19.1 | 修复 GHSA-238p-pmpm-9mq7；`renderToString` 与 `dist/katex.min.css` 路径均未变，`pnpm build`（含 `vue-tsc`）直接通过 |
| `@codemirror/lang-rust` | 新增 6.0.2 | 提交编辑器 Rust 语法高亮 |

---

## 3. Rust 判题语言设计

### 3.1 数据迁移 `0014_rust_language.sql`

```sql
INSERT INTO languages (id, code, name, extension, enabled, sort_order)
VALUES (21, 'rust', 'Rust', 'rs', true, 25)
ON CONFLICT DO NOTHING;
```

- `id = 21`：`languages.id` 是 `smallint PRIMARY KEY`，0001_init.sql 已占用 0–20（含 HUSTOJ 编号约定的 `octave`），21 为下一个空闲位。**不得**改用其它编号，否则会与历史提交的 `language_id` 语义冲突。
- `ON CONFLICT DO NOTHING`（不带目标）：同时覆盖 `id` 主键冲突与 `code` 唯一约束冲突；重复执行不会覆盖管理端 `enabled` 设置。
- `sort_order = 25`：位于 C++（20）之后、Java（40）之前，默认语言下拉里排第二。

### 3.2 语言规格（`backend/crates/domain/src/language.rs`）

| 字段 | 取值 | 理由 |
| --- | --- | --- |
| `source_file` | `Main.rs` | 与其它语言统一使用 `Main.*` |
| `compile_cmd` | `/usr/bin/rustc --edition 2021 -O -o Main Main.rs` | 绝对路径与现有 gcc/g++/go 一致；`--edition 2021` 明确语义；`-O` 等价 opt-level=2，避免 debug 构建在 1s 时限下超时 |
| `run_cmd` | `./Main` | 与 C/C++/Go 一致 |
| `memory_mode` | `VmPeak` | Rust 静态链接二进制地址空间规整，不像 JVM/Go 预留大段虚拟内存 |
| `time_bonus_ms` | `0` | 无运行时启动成本 |
| `memory_bonus_kb` | `0` | 与 C/C++ 同等对待，避免变相放宽内存限制 |
| `compile_time_limit_sec` | `30` | rustc 单文件 `-O` 约 0.3–1s，但首次代码生成 + 链接在低配节点上余量更大 |
| `relaxed_as` / `max_procs` | `false` / `1` | 标准库不起线程；保持与 C/C++ 相同的严格策略 |

实测（macOS 本地，同参数）：源码 206 B，产物 491 KB，`7 8` → `15`，远低于 64 MB 的 `RLIMIT_FSIZE`。

### 3.3 判题链路

1. `POST /api/v1/submissions` 用 `get_language_by_id` 读 `languages` 行（`enabled` 由数据迁移置 `true`），再按 `language_id` 组装判题任务。
2. 控制面下发的 `language_id = 21` 落到 `hgoj-judge`；`LanguageSpec::by_id(21)` 返回上述规格。
3. 编译在 `sandbox::compile_command` 中执行：`PATH` 固定、`HOME`/`TMPDIR`/`GOCACHE` 指向工作目录、`RLIMIT_CPU`/`RLIMIT_FSIZE`(64MB)/`RLIMIT_CORE`(0)，并施加**编译期 Landlock**——只读放行 `/usr`、`/lib`、`/bin`、`/etc/ld.so*` 等，可写仅工作目录。
   - 因此 `rustc` 必须装到 `/usr/bin/rustc` 且 sysroot 在 `/usr/lib/rustlib` 下（Debian 官方 `rustc` 包满足）。**不要**在判题机用 rustup 装到 `/usr/local` 或 `$HOME`：Landlock 未放行这些路径，编译会失败。
4. 运行阶段走与 C++ 相同的 seccomp + rlimit（`max_procs = 1`、`VmPeak` 口径）。

> **E2E 发现的必要修正**：判题运行时在 seccomp 之外还有一层基于 ptrace 的**系统调用白名单**（`crates/sandbox/src/syscalls.rs`）。Rust std 在进程启动阶段会调用 `poll(2)`（aarch64 上 libc 映射到 `ppoll`）做 stdio fd 校验，并通过 `sched_getaffinity` 探测 CPU 数；原白名单只覆盖 C/C++/Java/Python/Go 所需集合，导致任意 Rust 程序（含空 `main`）被判 `RuntimeError: Forbidden system call: 73/123`。已在 x86_64 与 aarch64 两份列表中补齐 `poll` / `ppoll` / `pselect6` / `sched_getaffinity`（均为只读、无提权/无网络能力，不削弱隔离）。seccomp denylist 未改动。

### 3.4 运行时镜像（`deploy/Dockerfile.judge`）

```dockerfile
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates gcc g++ python3 default-jdk-headless golang-go rustc \
```

- 选 Debian 包而非 rustup：路径与 Landlock 策略一致，镜像增量约数百 MB 且无需维护 toolchain 环境变量。
- Debian trixie 的 `rustc` 支持 `--edition 2021`；若未来需要更新版本，应同步调整编译命令与镜像，并在 `RELEASE_NOTES` 记录。

### 3.5 判题机自检

`detect_supported_languages()` 增加 `(LANG_RUST, &["/usr/bin/rustc"])`：未装 rustc 的节点不会在 WS 注册里声明支持 20，调度端不会把 Rust 提交派给它（避免「节点没编译器 → 全员 CE」）。`JUDGE_LANGUAGES` 环境变量可覆盖自动探测。

### 3.6 前端

`CodeEditor.vue` 的 `langExtension()` 增加 `case 'rust': return rust()`；语言下拉与提交框由 `GET /api/v1/languages` 驱动，无需新增 i18n 文案（语言名来自数据库 `name` 字段）。

### 3.7 回归测试

`backend/crates/judge/tests/sandbox_regression.rs::multi_language_python_java_go` 增加 Rust 分支（`/usr/bin/rustc` 存在才执行），验证「编译 → 运行 → 判 AC」全链路；CI 的 apt 安装列表同步加 `rustc`。

---

## 4. 审计门禁

### 4.1 后端

```yaml
- uses: taiki-e/install-action@v2
  with:
    tool: cargo-audit
- name: RustSec audit
  working-directory: backend
  run: cargo audit
```

- 预编译安装（秒级），避免每次 CI `cargo install` 的 2–3 分钟开销。
- `cargo audit` 命中 vulnerability 时退出码非 0 → job 失败；`unmaintained`/`unsound` 归类为 warning，不阻断。

### 4.2 前端

```yaml
- name: Audit production dependencies
  working-directory: frontend
  run: pnpm audit --prod --audit-level moderate
```

只审计运行时依赖：`vue-tsc` / `openapi-typescript` 链路里的 `minimatch 9.0.9`（GHSA-g3hv-75wg-m249、GHSA-c859-jr93-m5j4）不会进入产物、也不处理用户输入，因此排除在阻断范围外；升级随前端工具链批次处理。

### 4.3 风险登记

| 项 | 状态 | 说明 |
| --- | --- | --- |
| `chrono 0.4.45` unmaintained（RUSTSEC-2026-0543） | 接受 | 无可用替代补丁；`chrono` 仅用于时间类型与格式化，无解析不可信输入的路径。复核时间：下一个 minor 版本，届时评估 `time`/`jiff` 迁移成本 |
| `minimatch 9.0.9`（dev） | 接受 | 仅 `vue-tsc` 使用，不进产物；随 Vite 8 / TS 7 / vue-tsc 3 一起升级 |
| `zip 9` 跨 7 个主版本 | 已缓解 | 代码路径只暴露 `ZipArchive`/`ZipWriter`，且入口是管理员上传；仍需 Compose E2E 验证测试数据上传/下载与判题机缓存同步 |

---

## 5. 未纳入本版的升级（下一迭代）

前端工具链保持原版本，原因是它们需要成组升级且会改变构建产物与类型检查行为，不属于 PATCH 的安全加固范围：

| 依赖 | 当前 | 最新 | 兼容性结论（已核对 peer） |
| --- | --- | --- | --- |
| `vite` | 7.3.8 | 8.4.0 | 要求 node `^20.19 \|\| >=22.12`，CI/Docker 的 node 22（22.23.2）满足 |
| `typescript` | 5.9.3 | 7.0.2 | `vue-tsc 3` peer 为 `>=5.0.0`，可并存 |
| `vue-tsc` | 2.2.12 | 3.3.14 | 需与 TS、Vite 同批验证 |
| `vue-router` | 4.6.5 | 5.6.0 | peer：`vue ^3.5.34`、`vite ^7.3 \|\| ^8`、`pinia ^3.0.4 \|\| ^4.0.2`，与当前 vue 3.5.46 兼容 |
| `pinia` | 3.0.4 | 4.1.0 | peer：`vue ^3.5.11`；新增 `@vue/devtools-api ^8.2.1` peer |
| `markdown-it` | 14.3.3 | 15.0.3 | 需回归题目/评论 Markdown 渲染 |
| `openapi-fetch` | 0.13.8 | 0.17.0 | 升级后需重跑 `export-openapi.sh` 对齐类型 |

---

## 6. 兼容性与回滚

- **数据**：`0014` 只增加一行字典数据，回滚只需 `DELETE FROM languages WHERE id = 21`（若有基于 21 的提交，需先评估历史提交展示）。
- **API**：无契约变更；`docs/openapi.json` 的差异仅为 utoipa 6 的序列化细节（省略空 `description`、union 成员顺序）与 `info.version`。
- **部署顺序**：先发布 `hgoj-api`（应用 `0014`），再重建并滚动更新 `hgoj-judge` 镜像（安装 rustc）。在判题机镜像更新完成前，Rust 提交会因节点未声明支持而排队失败——**必须先更新判题节点**，或临时在 `JUDGE_LANGUAGES` 中显式去掉 20。
