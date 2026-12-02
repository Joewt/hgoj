# HGOJ v3.10.2 发布说明（Release Notes）

> **版本**：`v3.10.2` ｜ **发布日期**：2026-12-02 ｜ **类型**：PATCH 安全加固（依赖升级 + Rust 判题 + 审计门禁，向下兼容）  
> **关联文档**：[需求文档（PRD）](PRD.md) ｜ [技术设计（DESIGN）](DESIGN.md) ｜ [实施清单（TASKS）](TASKS.md)

---

## 1. 版本亮点

1. **Dependabot / RustSec 告警清零**：后端 12 个直接依赖升到当前稳定主版本（`sqlx 0.9`、`redis 1.8`、`utoipa 6`、`zip 9`、`reqwest 0.13`、`rand 0.10`、`argon2 0.6`、`tower-http 0.7`、`tokio-tungstenite 0.30`、`base64 0.23`、`sha2 0.11`、`utoipa-scalar 0.4`），前端 `katex 0.16.47 → 0.19.1`；`Cargo.lock` 内 `libsqlite3-sys` 升到 0.40.0 清除 RUSTSEC-2026-0459。
2. **新增内置 Rust 判题**：迁移 `0014` 写入 `languages(21, 'rust', 'Rust', 'rs', enabled = true)`，判题机按 `rustc --edition 2021 -O` 编译、`./Main` 运行，前端提交编辑器同步提供 Rust 语法高亮；提交 `language_id = 21` 即可使用。
3. **CI 增加依赖审计门禁**：`cargo audit`（RustSec + GitHub Advisory）与 `pnpm audit --prod --audit-level moderate` 进入流水线，任一运行时依赖漏洞即阻断合并。
4. **工程规范补强**：`AGENTS.md` 新增「依赖安全与版本新鲜度红线」——后续迭代原则上一律采用最新稳定主版本，跨主版本升级需成组验证；判题语言改动收敛到 `language.rs` + 迁移 + 镜像。
5. **工具链修复**：`scripts/export-openapi.sh` 改用本地 `openapi-typescript` 二进制，不再因 `pnpm exec` 的 install 状态校验而失败（node_modules 由非默认 store 链接时必现）。

---

## 2. 升级与迁移说明

- **数据库迁移**：新增 `backend/migrations/0014_rust_language.sql`，**API 启动时自动执行**，仅插入一行语言字典；`ON CONFLICT DO NOTHING` 保证重复执行安全，且不会覆盖管理端对 `rust` 的启停设置。
- **判题节点（必须先更新）**：`deploy/Dockerfile.judge` 增加了 `rustc` 安装。**旧判题镜像没有 rustc，`detect_supported_languages()` 不会声明支持 `language_id = 21`**，此时 Rust 提交不会被派发成功。请先重建判题镜像并滚动替换，再开放 Rust 题目。若临时不希望启用 Rust，可在判题节点设置 `JUDGE_LANGUAGES` 显式排除 `21`，或 `UPDATE languages SET enabled = false WHERE id = 21`。
- **后端**：`hgoj-api` 可直接滚动更新（自动跑 `0014`）。
- **前端**：需重新构建部署（`pnpm build` 产物 + Cloudflare `cf:build/deploy` 或 `Dockerfile.frontend` 镜像），否则提交框没有 Rust 高亮（不影响提交本身）。
- **本地开发环境**：`cargo` 侧无额外操作；若本机未装 `rustc`，`cargo check` 不受影响，但 Compose 内 Rust 判题需要重建 judge 镜像。

---

## 3. Breaking Changes

**无接口/字段/权限变更**。需要留意的两点：

1. `docs/openapi.json` 与 `frontend/src/api/schema.d.ts` 有 diff，但只是 utoipa 6 的序列化细节（省略空 `description`、union 成员顺序调整）与 `info.version`，路径数量（122）与 schema 数量（205）完全一致。
2. 判题镜像的 `rustc` 是新增运行时依赖；未更新镜像的节点不会支持 Rust（见上一节）。

---

## 4. 风险登记（需在下一版本复核）

| 项 | 状态 | 影响与缓解 |
| --- | --- | --- |
| `chrono 0.4.45` unmaintained（RUSTSEC-2026-0543） | 接受 | 无可用替代补丁；仅用于时间类型与格式化，不解析不可信输入。`cargo audit` 报 warning 不阻断 CI。下一 minor 评估 `jiff`/`time` 迁移 |
| `minimatch 9.0.9`（GHSA-g3hv-75wg-m249 / GHSA-c859-jr93-m5j4） | 接受 | 仅 `vue-tsc` 的 devDependency 链路，不进产物、不处理用户输入；随「前端工具链升级」批次处理 |
| `zip 2.6.1 → 9.9.0` 跨 7 个主版本 | 已缓解 | 代码只使用 `ZipArchive`/`ZipWriter` 的稳定 API，且解压入口为管理员上传；Compose E2E 已覆盖测试数据上传/下载与判题机缓存同步（Suite B/C） |

---

## 5. 验证记录

```text
# 后端
cargo check --workspace                            -> Finished (0 warnings)
cargo fmt --all -- --check                         -> 无输出
cargo clippy --workspace --all-targets -- -D warnings -> 通过
cargo test --workspace --lib                       -> 30 + 1 + 29 + 10 passed, 0 failed
cargo audit                                        -> 0 vulnerability, 1 warning (chrono unmaintained)

# 前端
pnpm install --frozen-lockfile                     -> 通过
pnpm typecheck / pnpm build                        -> 通过（katex 0.19.1 + @codemirror/lang-rust）
pnpm audit --prod --audit-level moderate           -> No known vulnerabilities found
pnpm style:check / pnpm i18n:check                 -> 通过

# 契约
./scripts/export-openapi.sh                        -> info.version=3.10.2, paths=122, schemas=205（与 3.10.1 一致）
```

**Rust 编译参数实测**（本机，同判题参数）：

```text
$ rustc --edition 2021 -O -o Main Main.rs   # 206 B 源码
$ echo '7 8' | ./Main
15
$ ls -lh Main                              # 491 KB，远低于 64 MB RLIMIT_FSIZE
```

**Compose 全量 E2E（全新数据卷，`bash scripts/full-compose-test.sh`）**

```text
Suite A: Nginx 前门 / SPA 资源 / OpenAPI / 跨源 POST 403        -> PASS
Suite B: 15 步 API 冒烟（CSRF、ZIP 测试数据上传、四种 verdict、RBAC、自测、FPS、考试模式、批量用户、SIM 查重） -> PASS
Suite C: C / C++ / Java / Python / Go 实机判题                  -> 全部 accepted
Suite D: PE / TLE / MLE / OLE / RE + 沙箱攻防（fork 炸弹、socket、Landlock 读 /etc/passwd） -> PASS
Suite E: HUSTOJ spj.cc 与 Codeforces testlib tpj.cc             -> PASS
Suite F: Nginx 前置的 SSE 流式事件                               -> PASS
Suite G: Passkey 守卫与管理员接口                                -> PASS
✅ ALL FULL-SCALE DOCKER COMPOSE TESTS PASSED (Suites A - G)
```

**Rust 判题实机验证（同一 Compose 栈）**

```text
GET /api/v1/languages                -> rust id=21 enabled=true
judge node supported_languages       -> {0,1,3,6,17,21}
Rust A+B 提交                        -> accepted (1-3 ms, 2852 KB)
Rust 语法错误                        -> compile_error
Rust panic!                          -> runtime_error
```

> 注：E2E 过程中发现沙箱 ptrace 白名单缺少 Rust std 启动所需的 `poll/ppoll/pselect6` 与 `sched_getaffinity`，已在本版修复（见设计文档 §3.3）。

---

## 6. 下一迭代

前端工具链升级已单独排期（Vite 8 / TypeScript 7 / vue-tsc 3 / vue-router 5 / Pinia 4 / markdown-it 15 / openapi-fetch 0.17），peer 兼容性已在 [`DESIGN.md`](DESIGN.md) 第 5 节核对完毕；该批次涉及构建产物与类型检查行为变化，按 MINOR 版本处理。
