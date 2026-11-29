# HGOJ v3 Greenfield 方案（方案迭代 v2）：Rust + PostgreSQL + Vue

> 版本说明：由于早期 Go 实现已发布 **HGOJ v1**（`v1.0`/`v1.1`）与 **HGOJ v2**（`v2.0.0`），本 Rust 重构版对应产品版本号为 **HGOJ v3**。文中“v1 → v2”指代的是迁移可行性方案的第一版（原地迁移）与第二版（Greenfield 重建）之间的方案演进。
> 前提变更（2026-11-29）：**不保留旧数据**、**MySQL 改为 PostgreSQL**、**Web 前后端分离**、后端 **Rust + axum**、前端 **Vue 3**。
> 本文替代 v1 报告中“保留旧数据 / MySQL / 服务端模板”的部分；v1 的现状盘点与判题沙箱细节仍可参考。
> 配套产物：[`docs/postgres-schema.sql`](postgres-schema.sql)（已在 PostgreSQL 18 容器中执行通过）、[`docs/rust-migration-feasibility.md`](rust-migration-feasibility.md)（现状与沙箱分析）。

## 0. 结论摘要

**可行，而且比“保留旧数据”的迁移更干净；但工作量更大，判题上线更硬。**

- **干净重建的红利**：不用复刻非标准 MD5、gob session、Zip Slip、XSRF 假校验、MySQL 5.7/utf8、20 张旧表、47 个 Go 模板。可以直接用 Argon2 密码哈希、`citext`、`timestamptz`、`jsonb`、`bigint identity`、`FOR UPDATE SKIP LOCKED`、正式 migration。
- **新的硬耦合**：判题核心的 C 版只认 MySQL；数据库换 PostgreSQL 后，**C 版不能作为生产回退**。Rust 判题核心必须和 PostgreSQL 同批上线，C 版只能在测试环境做 oracle。
- **前后端分离的代价**：后端不再搬 47 个模板，但前端要重做约 22–25 个页面；总工作量比 v1 的“Rust + 服务端模板”高，约 **47–61 人周（10–14 人月）**。
- **推荐排期**：3 人（后端 / 前端 / 判题）并行约 **4.5–5.5 个月**；2 人约 6–7 个月；最小可用约 **30–36 人周**。
- **上线方式**：不迁移旧数据，新旧系统并行；新系统邀请制 beta，用 C 版 oracle 做判题一致性校验，达标后切 DNS；旧系统保留 2 周回退。

### 关键技术判断

| 维度 | 结论 |
| --- | --- |
| PostgreSQL | ✅ 合适；`SKIP LOCKED` 队列、`jsonb` 判题明细、`citext`、`timestamptz`、`INET` 都比 MySQL 方案干净 |
| axum JSON API | ✅ 合适；OpenAPI + 生成 TS 类型，前后端契约可 CI 校验 |
| Vue 3 SPA | ✅ 可行；Element Plus + CodeMirror + ECharts 足够覆盖 OJ 场景 |
| 判题核心 Rust | ✅ 可行、高风险；沙箱方案沿用 v1（一期 ptrace，二期 seccomp/landlock） |
| C 版生产回退 | ❌ 不可用（C 版只连 MySQL）；只能作为测试 oracle 或临时改 C 版 DB 层（不推荐） |
| 旧数据/账号 | 不迁移；新系统从空库开始，管理员用 CLI/env 初始化 |

---

## 1. 需求变更与影响

### 1.1 v1 → v2 假设对照

| 维度 | v1（迁移） | v2（Greenfield） | 影响 |
| --- | --- | --- | --- |
| 旧数据 | 保留并迁移 | 不保留，空库启动 | 删除 MD5/session/schema 兼容；用户重新注册 |
| 数据库 | MySQL 5.7 | PostgreSQL 18 | SQL 重写；`SKIP LOCKED` 队列；C 判题不兼容 |
| Web | beego 服务端模板 | axum JSON API + Vue SPA | 不搬 47 个模板；新增前端与 OpenAPI 工作 |
| 路由 | 保留 58 条 HTML 路由 | 新 `/api/v1` + SPA 路由 | 无需兼容旧 URL；可重新设计信息架构 |
| 认证 | 文件 session + gob + 非标准 MD5 | HttpOnly Cookie session + CSRF + Argon2 | 更安全；需要重新设计登录/注册流程 |
| 判题 | C 版 + MySQL 可灰度 | Rust 版 + PostgreSQL，必须首发 | 判题成为上线关键路径；需要 oracle 验证 |
| 后台 | 服务端渲染 + jQuery | Vue 管理端 + REST | 交互更好；前端工作量增加 |
| 部署 | 6 服务 + 预构建 judge 镜像 | Postgres/backend/judge/nginx（+可选 Redis） | 更少组件、可复现构建 |

### 1.2 可以直接删掉的历史包袱

| 包袱 | v2 处理 |
| --- | --- |
| 非标准 MD5（逐字节 hex 不补零） | 删除；改用 Argon2，首次管理员由 CLI 创建 |
| gob 文件 session / 全员重登 | 删除；新 session 表/Redis，天然新用户 |
| Zip Slip | 删除；`zip` + `enclosed_name` + 大小/条目限制 |
| XSRF 假校验 | 删除；真正校验 CSRF + Origin |
| Redis `HSET ... EX` 错误 | 删除；首页统计用 `SETEX` 或物化统计 |
| MySQL 5.7 / `utf8` / `RunSyncdb` 自动建表 | 删除；PostgreSQL 18 + sqlx migrations |
| 20 个 ORM 模型中的 8 个未接线模型 | 删除（气球/打印/站内信/论坛/分享/在线/登录日志/独立权限表） |
| `problem.submit` 不更新、排名 O(n³) | 修正；计数事务更新 + SQL 聚合排名 |
| 47 个 Go 模板 + beego 模板函数 | 删除；Vue 组件 + API |

### 1.3 仍然必须保留的行为

无旧数据 ≠ 无行为兼容。以下属于**产品语义**，不能因为换语言就改：

- 判题结果含义：AC/PE/WA/TLE/MLE/OLE/RE/CE，以及 OI 模式的部分分 `pass_rate`。
- 时间/内存口径：单点/最大/总时间、`VmPeak`/page fault、Java/Python 宽限与误判修正。
- 比赛规则：ACM 罚时（AC 时间 + 错误次数 × 20 分钟）、OI 得分、题目顺序/标签。
- 特殊 judge：`spj` 二进制、退出码 0 = AC。
- 评测数据布局：`{data}/{problem_id}/{case}.in/.out`、`spj`，判题机与 Web 共享卷。
- 功能范围（除非明确砍掉）：题库、提交、状态、比赛/排名、个人中心、公告、后台题目/数据/用户/重判。

### 1.4 建议先砍/后置的功能

| 功能 | 建议 |
| --- | --- |
| 题目导入/导出（JSON+zip） | 后置；先保证单题 zip 上传/下载 |
| 批量生成账号 | 后置；用 CLI/SQL 脚本替代 |
| 私有赛密码 / 报名 | 后置；先做公开赛 |
| OI 模式 / 部分分 | 可后置到第二阶段，但 schema 与判题接口要预留 `pass_rate` |
| 自定义输入（当前 Web 未接线） | 不做；判题接口保留 `custom` 类型扩展位 |
| 12 种语言 | 首期只启用 C++/Java/Python/Go（ID 1/3/6/17），其余保留配置 |
| 气球/打印/站内信/论坛 | 不做 |
| 邮箱验证/找回密码 | 先做管理员重置；SMTP 后置 |

---

## 2. 目标架构

```
Browser
  │  HTTPS
  ▼
Nginx :443
  ├── /            → Vue dist（静态）
  └── /api/        → axum backend :8080
                        │
                        ├── PostgreSQL 18（主库：业务 + 判题队列 + session）
                        └── Redis（可选：限流、首页缓存、SSE 扇出）

hgoj-judge (Rust) ── SELECT ... FOR UPDATE SKIP LOCKED ──▶ PostgreSQL
      │
      └── hgoj-sandbox → fork/exec → 编译器 / 选手程序（ptrace/seccomp/landlock）

共享卷：/data/problems（测试数据、spj）、/data/judge（运行目录）
```

### 2.1 仓库结构（monorepo）

```
hgoj/
├── backend/                 # Rust workspace
│   ├── crates/api/          # axum：路由、鉴权、OpenAPI、SSE、上传
│   ├── crates/judge/        # 判题守护：队列、编译、比较、SPJ、回写
│   ├── crates/sandbox/      # fork/exec、rlimit、chroot/setuid、ptrace/seccomp/landlock
│   ├── crates/db/           # sqlx 实体/查询/迁移
│   └── crates/domain/       # 结果码、语言、比赛计分、配置
├── frontend/                # Vue 3 + Vite + TS
├── deploy/                  # compose、nginx、Dockerfile、备份脚本
├── docs/                    # 本方案、schema、API 契约
└── scripts/                 # 初始化管理员、导入种子数据、E2E
```

### 2.2 为什么用 Cookie session 而不是 JWT

- SPA 与 API 同源（Nginx 反代），HttpOnly Cookie 不需要把 token 放 localStorage，XSS 拿不到。
- 服务端 session 可即时吊销（封禁、改密、登出所有设备），JWT 做吊销要额外黑名单。
- CSRF 用 SameSite=Lax + 自定义头 token + Origin 校验，成本低。
- 如果未来有移动端/第三方，再单独加 OAuth2/JWT，不影响 Web。

### 2.3 为什么判题队列用 PostgreSQL 而不是 Redis

- `SELECT ... FOR UPDATE SKIP LOCKED` 是 PostgreSQL 原生能力，单表即可安全多 worker；
- 少一个生产组件（Redis 可选，仅做缓存/限流）；
- 队列与业务数据同库，提交/重判/状态更新在同一事务模型里；
- 需要更低延迟时，用 `LISTEN/NOTIFY` 唤醒 worker（或 500ms 轮询），不需要引入消息队列。

---

## 3. PostgreSQL 数据模型

完整 DDL 见 [`docs/postgres-schema.sql`](postgres-schema.sql)。该文件已在 `postgres:18-alpine` 容器中执行通过，并验证了队列 SQL 与 `CHECK` 约束。

### 3.1 表一览（9 张）

| 表 | 作用 | 关键点 |
| --- | --- | --- |
| `users` | 用户/角色 | `citext` 用户名/邮箱；Argon2 哈希；`user_role` 枚举 |
| `languages` | 语言字典 | 沿用 C 版语言 ID（0–20），`enabled` 控制 UI；首期启用 1/3/6/17 |
| `problems` | 题目 | Markdown 正文；`time_limit_ms`/`memory_limit_kb`；SPJ 开关；计数缓存列 |
| `contests` | 比赛 | `timestamptz` 起止；`scoring_rule`（acm/oi）；公开/密码 |
| `contest_problems` | 比赛题目 | `label`（A/B/C…）+ `ordinal`；唯一约束防重复 |
| `submissions` | 提交/判题队列 | `status` + `result` 分离；`jsonb` 单点明细；租约字段 |
| `submission_sources` | 源码 | 单独表，避免列表查询拖大字段 |
| `announcements` | 公告/文章 | Markdown + 置顶/可见 |
| `settings` | 站点配置 | `jsonb` 值，避免为每个开关加列 |

> 会话表：推荐 `tower-sessions` + `tower-sessions-sqlx-store`（0.16 与 sqlx 0.9、tower-sessions 0.15 匹配），其 migration 自带表；CSRF token 放 session data。若想少一个依赖，也可自建 `sessions(id text pk, user_id, data jsonb, expires_at)`。
>
> `citext` 需要扩展权限；若托管 PostgreSQL 不允许，退化为 `lower(username)`/`lower(email)` 唯一索引。

### 3.2 判题状态与结果分离

- `status`：`queued` → `judging` → `finished` / `failed`。
- `result`：`accepted` / `presentation_error` / `wrong_answer` / `time_limit_exceeded` / `memory_limit_exceeded` / `output_limit_exceeded` / `runtime_error` / `compile_error` / `internal_error`。
- `pass_rate`：OI 模式部分分；ACM 为 NULL。
- `judge_detail jsonb`：每个测试点 `{case, result, time_ms, memory_kb}`，前端直接渲染，不再解析 C 版的 `time_space_table` 字符串。
- `compile_output` / `runtime_output`：各限制 64KB，避免大字段拖库。
- `error_message`：判题失败/worker 异常的原因；`failed` 状态时前端展示。

### 3.3 判题队列（已实测）

```sql
WITH next AS (
  SELECT id FROM submissions
  WHERE status = 'queued'
  ORDER BY priority DESC, id
  FOR UPDATE SKIP LOCKED
  LIMIT 1
)
UPDATE submissions s
SET status = 'judging',
    judge_started_at = now(),
    judge_worker = $1,
    judge_attempts = judge_attempts + 1
FROM next
WHERE s.id = next.id
RETURNING s.id, s.user_id, s.problem_id, s.language_id, s.contest_id;
```

- 索引：`CREATE INDEX ... ON submissions (priority DESC, id) WHERE status='queued'`；实测 `EXPLAIN` 走 Index Only Scan。
- 租约回收：`status='judging' AND judge_started_at < now() - interval '10 minutes'` 时重新入队；配合 worker 心跳或判题超时。
- 重判：把目标提交重置为 `status='queued', result=NULL, judged_at=NULL`，`judge_attempts` 保留。
- 多 worker：`SKIP LOCKED` 天然互斥；`judge_worker` 记录节点，便于排查。

### 3.4 结果码映射（C ↔ 新枚举）

| C 码 | C 含义 | 新 `result` |
| ---: | --- | --- |
| 4 | AC | `accepted` |
| 5 | PE | `presentation_error` |
| 6 | WA | `wrong_answer` |
| 7 | TLE | `time_limit_exceeded` |
| 8 | MLE | `memory_limit_exceeded` |
| 9 | OLE | `output_limit_exceeded` |
| 10 | RE | `runtime_error` |
| 11 | CE | `compile_error` |
| 0/1/2/3/12/13 | 队列/编译/运行中 | 由 `status` 表达，不再作为 `result` |

判题 oracle 对比时，把 C 的 `result` 映射到新枚举；C 的 2/3（编译中/运行中）不参与最终结果比较。

### 3.5 计数与排名

- 单位约定：C 版 `time_limit` 是秒、`memory_limit` 是 MB；新库用毫秒/KB。判题读取时统一换算，oracle 对比也按同一单位比较，避免“1s vs 1000ms”的低级错误。
- 普通判题完成时，在**同一事务**里更新 `submissions` 和 `problems.accepted_count/submission_count`（按结果增减）。
- 重判批量结束后，对该 `problem_id` 用一条聚合 SQL 重算，避免增删反复漂移。
- 比赛排名用 SQL 窗口函数按 `(user_id, problem_id)` 取首次 AC 与罚时，避免 C 版的三重循环；数据量大时加 10s 缓存。
- 个人页 AC/提交数直接 `COUNT(*) FILTER (WHERE result='accepted')`，配合 `(user_id, id DESC)` 索引。

---

## 4. axum JSON API 设计

### 4.1 技术选型

| 能力 | 选型 | 说明 |
| --- | --- | --- |
| HTTP | `axum 0.8.9` + `tokio 1.54.1` | 路由、提取器、中间件；与 `tower-http 0.7.1` 组合 |
| 数据库 | `sqlx 0.9.1`（PostgreSQL） | 异步、参数化、`query_as`/`query!`（离线 `.sqlx`）；`sqlx-cli 0.9.1` 管 migration；MSRV 1.94 |
| 会话 | `tower-sessions 0.15` + `tower-sessions-sqlx-store 0.16` | 已核对依赖：store 0.16 与 sqlx 0.9 / tower-sessions-core 0.15 匹配 |
| OpenAPI | `utoipa 6.0` + `utoipa-axum 0.3` + `utoipa-scalar 0.4` | `/api/docs` 与 `/api/openapi.json`；前端生成 TS 类型 |
| 密码 | `argon2 0.6` | Argon2；参数 m=19MiB、t=2、p=1（OWASP 基线），后续可调 |
| 限流 | `tower-governor 0.8`（可选） | 登录/提交/验证码按 IP+账号限流；也可用 Redis 计数器 |
| 验证码 | `captcha 1.0` | 生成 PNG，答案存 session；5 分钟 TTL、一次性 |
| 上传/压缩 | `axum` multipart + `zip 9.9` | 64MB 上限；`enclosed_name` + 条目/解压大小限制 |
| 日志/追踪 | `tracing 0.1` + `tracing-subscriber` | JSON 日志、request id、慢查询日志 |
| 其他 | `serde`、`time`/`chrono`、`uuid`、`rand 0.10`、`subtle 2.6` | 时间统一 UTC；CSRF 常数时间比较 |

### 4.2 认证、会话与 CSRF

- **Cookie**：`hgoj_sid`，`HttpOnly; Secure; SameSite=Lax; Path=/`，7 天；登录成功轮换 session id，防 fixation。
- **Session 存储**：PostgreSQL（`tower-sessions-sqlx-store`）；单实例也可用内存，但重启掉线，不推荐。
- **CSRF**：session 内随机 32 字节 token；`GET /api/v1/auth/me` 返回；所有 `POST/PATCH/PUT/DELETE` 要求 `X-CSRF-Token`，常数时间比较；同时校验 `Origin`/`Referer`。
- **SPA 启动流程**：前端启动先 `GET /api/v1/auth/me` 建立匿名 session 并取 CSRF；登录/注册也带同一个头，避免“未登录拿不到 token”的死锁。
- **密码**：Argon2；最短 8 位、最长 128；注册/改密时校验强度；管理员重置生成一次性密码并强制改密。
- **验证码**：注册/登录可配置开启；`POST /api/v1/auth/captcha` 返回 `{captcha_id, png_base64}`，答案存 session。
- **管理员初始化**：不 seed 密码；首次启动用 CLI `hgoj-admin create --username ... --password-stdin`，或环境变量只在空库时创建。
- **限流**：登录 5 次/分钟/IP+账号，失败 15 分钟锁；提交 10 次/分钟/用户；验证码 20 次/分钟/IP。
- **角色**：`user` / `teacher` / `admin`；admin 全量；teacher 管理自己创建的比赛；题目与用户管理仅 admin（与现状的教师权限差异需产品确认）。

### 4.3 API 约定

- 前缀 `/api/v1`；JSON；时间 RFC3339 UTC；ID 为 bigint（JSON number，远小于 2^53）。
- 成功：资源对象或分页对象；创建返回 `201` + `Location`；删除 `204`。
- 错误：`{"error":{"code":"problem_not_found","message":"题目不存在","details":null}}`；HTTP 400/401/403/404/409/422/429/500。
- 分页：`?page=1&page_size=20`；响应 `{items, total, page, page_size}`；`page_size` 上限 100。
- 排序/过滤：白名单字段，禁止把用户输入拼进 SQL；sqlx 全参数化。
- 提交源码：`submission_sources` 单独表；列表接口不返回源码；源码接口仅本人/管理员/教师（比赛内按规则）。

### 4.4 接口清单（首期）

**认证**

| 方法 | 路径 | 鉴权 | 说明 |
| --- | --- | --- | --- |
| POST | `/api/v1/auth/register` | 公开 | 用户名/邮箱/密码/昵称/学校/验证码 |
| POST | `/api/v1/auth/login` | 公开 | 用户名或邮箱 + 密码 + 验证码 |
| POST | `/api/v1/auth/logout` | 登录 | 删除 session |
| GET | `/api/v1/auth/me` | 可选 | 当前用户 + 角色 + CSRF token + 站点配置 |
| POST | `/api/v1/auth/captcha` | 公开 | 返回验证码图片 |
| PATCH | `/api/v1/auth/password` | 登录 | 旧密码 + 新密码 |

**公开资源**

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/v1/site` | 站点名、是否开放注册、公告开关、启用语言 |
| GET | `/api/v1/stats/overview` | 今日提交/AC、总题数/用户数 |
| GET | `/api/v1/stats/submissions?days=7` | 近 N 日提交/AC 序列 |
| GET | `/api/v1/problems` | 分页 + 关键词 + 是否可见 |
| GET | `/api/v1/problems/{id}` | 题面/样例/限制/计数；不返回测试数据 |
| GET | `/api/v1/languages` | 启用语言列表 |
| GET | `/api/v1/submissions` | 分页筛选（用户/题目/比赛/结果/语言） |
| GET | `/api/v1/submissions/{id}` | 结果/时间/内存/明细 |
| GET | `/api/v1/submissions/{id}/source` | 源码（权限校验） |
| GET | `/api/v1/submissions/{id}/events` | SSE 判题状态 |
| POST | `/api/v1/submissions` | 提交代码，返回 `{id,status}` |
| GET | `/api/v1/contests` | 比赛列表 |
| GET | `/api/v1/contests/{id}` | 比赛详情/进度 |
| GET | `/api/v1/contests/{id}/problems` | 比赛题目（按 label） |
| GET | `/api/v1/contests/{id}/scoreboard` | ACM/OI 排名 |
| GET | `/api/v1/contests/{id}/submissions` | 比赛内提交 |
| GET | `/api/v1/users/{id}` | 公开资料/统计 |
| GET | `/api/v1/announcements` | 公告列表 |
| GET | `/api/v1/announcements/{id}` | 公告详情 |

**管理端（admin；teacher 仅比赛）**

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST/PATCH/DELETE | `/api/v1/admin/problems[/{id}]` | 题目 CRUD |
| POST | `/api/v1/admin/problems/{id}/testdata` | 上传 zip（安全解压、覆盖） |
| GET | `/api/v1/admin/problems/{id}/testdata` | 下载 zip |
| POST | `/api/v1/admin/rejudge` | `{scope: problem/contest/submission, id}` |
| POST/PATCH/DELETE | `/api/v1/admin/contests[/{id}]` | 比赛 CRUD |
| PUT | `/api/v1/admin/contests/{id}/problems` | 设置题目顺序/标签 |
| GET | `/api/v1/admin/users` | 用户列表/搜索 |
| PATCH | `/api/v1/admin/users/{id}` | 角色/启用状态 |
| POST | `/api/v1/admin/users/{id}/reset-password` | 重置密码 |
| POST/PATCH/DELETE | `/api/v1/admin/announcements[/{id}]` | 公告 CRUD |
| GET/PATCH | `/api/v1/admin/settings` | 站点配置 |
| GET/PATCH | `/api/v1/admin/languages` | 启用/排序 |

> 详细字段与示例在 OpenAPI 中维护；上表用于工作量与路由盘点。

### 4.5 提交与 SSE

提交事务：

1. 校验题目可见、比赛时间/权限、语言启用、源码长度（≤64KB）。
2. `INSERT submissions (status='queued')` + `INSERT submission_sources`。
3. `NOTIFY new_submission`（可选）；返回 `{id, status:'queued'}`。

SSE：`GET /api/v1/submissions/{id}/events`

- 事件：`status`（queued/judging/finished/failed）、`result`（最终）、`error`（失败原因）。
- 每 15 秒心跳；终态后关闭；客户端 5 分钟超时后转轮询。
- 同源 Cookie 自动携带；Nginx 对该路径关闭缓冲（`proxy_buffering off`）。
- 单实例可用内存广播；多实例用 PostgreSQL `LISTEN/NOTIFY` 或 Redis pub/sub。

### 4.6 OpenAPI 与前端类型

- 后端 DTO 派生 `ToSchema`，聚合 `OpenApi`；`/api/docs` 用 Scalar 展示，`/api/openapi.json` 供生成。
- CI 中导出 `openapi.json`，用 `openapi-typescript 7.13` 生成 `frontend/src/api/schema.d.ts`，提交到仓库；CI 检查“生成结果是否有 diff”。
- 前端用 `openapi-fetch 0.17` 得到类型安全的 `GET/POST`，避免手写重复类型。

### 4.7 上传与安全

- multipart 上限 64MB；只接受 `.zip`；解压前校验条目数（≤2000）、单文件（≤32MB）、总大小（≤256MB）。
- `enclosed_name()` + 目标路径 canonicalize；拒绝 `..`、绝对路径、符号链接条目。
- 先解压到临时目录，校验存在 `.in/.out` 后再原子替换题目数据目录；失败不破坏旧数据。
- SPJ：只允许管理员上传源码（`spj.c/spj.cc`）由判题机编译，或上传已编译二进制并记录校验和；二进制以 judge 用户运行、受 rlimit。
- 响应头：CSP、`X-Content-Type-Options`、`Referrer-Policy`；Vue 端 Markdown 渲染必须经 DOMPurify。

### 4.8 CORS 与开发环境

- 生产：Nginx 同源反代，无 CORS。
- 开发：Vite `server.proxy['/api'] = 'http://127.0.0.1:8080'`；不要在浏览器里跨域带 Cookie。
- 若必须分离域名：`tower-http::cors` 只允许精确 origin + `credentials`，禁止 `*`；同时保留 CSRF + Origin 校验。

---

## 5. Vue 前端设计

### 5.1 技术栈（2026-11 版本快照）

| 能力 | 选型 | 说明 |
| --- | --- | --- |
| 框架 | `vue 3.5.46` | Composition API + `<script setup>` |
| 构建 | `vite 8.4.0` + `@vitejs/plugin-vue 6.0.11` | 需要 Node 20+；本项目 Node 22 可用 |
| 语言 | `typescript 7.0.2` + `vue-tsc 3.3.14` | TS 7 较新，POC 先验证 vue-tsc/Element Plus；不兼容则锁 TS 5.9/6 |
| 路由 | `vue-router 5.5.3` | 新 major，API 与 4 基本一致；锁版本 |
| 状态 | `pinia 4.1.0` | auth/site/UI 状态 |
| 服务端状态 | `@tanstack/vue-query 5.108.4` | 列表缓存、轮询、失效 |
| UI | `element-plus 2.14.9` | 表格/表单/对话框齐全，适合管理端 |
| 编辑器 | `codemirror 6.0.2` + 语言包 | 比 Monaco 轻；懒加载 C++/Java/Python/Go |
| Markdown | `markdown-it 15.0.3` + `dompurify 3.5.0` | 先渲染再 sanitize；禁止原始 HTML |
| 图表 | `echarts 6.1.0` + `vue-echarts 8.3.2` | 首页/统计；按需引入 |
| HTTP | `openapi-fetch 0.17.0`（生成类型）+ `axios 1.21.1`（可选） | 优先 openapi-fetch，减少手写 |
| 校验 | Element Plus 表单规则（或 `zod 4.6.7` + `vee-validate 4.15.1`） | 二选一，别重复 |
| 测试 | `vitest 5.1.2` + `@playwright/test 1.65.1` | 组件/工具单测 + 关键流程 E2E |
| 工具 | `@vueuse/core 15.1.0`、`unplugin-vue-components 32.1.0` | 按需引入、常用 hooks |

### 5.2 页面地图

| 路由 | 页面 | 角色 |
| --- | --- | --- |
| `/` | 首页：公告、今日统计、7 日趋势 | 公开 |
| `/problems` | 题库列表（分页/搜索/状态） | 公开 |
| `/problems/:id` | 题目详情 + 编辑器 + 提交 | 登录可提交 |
| `/status` | 提交状态（筛选/分页） | 公开 |
| `/submissions/:id` | 提交详情：结果、时间/内存、代码、CE/RE、单点明细 | 本人/管理员 |
| `/contests` | 比赛列表 | 公开 |
| `/contests/:id` | 比赛详情/题目/进度 | 公开 |
| `/contests/:id/problems/:label` | 比赛内题目 | 公开（未开始可限制） |
| `/contests/:id/scoreboard` | 排名榜 | 公开 |
| `/login`、`/register` | 登录/注册 | 公开 |
| `/profile`、`/users/:id` | 个人中心/公开资料 | 登录/公开 |
| `/announcements`、`/announcements/:id` | 公告 | 公开 |
| `/admin/problems`、`/admin/problems/new`、`/admin/problems/:id/edit` | 题目管理 | admin |
| `/admin/problems/:id/data` | 测试数据上传/下载 | admin |
| `/admin/contests`、`/admin/contests/new`、`/admin/contests/:id/edit` | 比赛管理 | admin/teacher |
| `/admin/users` | 用户管理 | admin |
| `/admin/announcements` | 公告管理 | admin |
| `/admin/rejudge` | 重判 | admin |
| `/admin/settings` | 站点设置/语言 | admin |

### 5.3 组件与状态

- `layouts/PublicLayout.vue`（顶栏/页脚）、`AdminLayout.vue`（侧边栏）、`AuthLayout.vue`。
- `components/ProblemStatement.vue`（Markdown + 样例）、`CodeEditor.vue`（CodeMirror）、`ResultBadge.vue`、`SubmissionTable.vue`、`PaginationBar.vue`、`ContestCountdown.vue`、`ScoreboardTable.vue`、`ZipUpload.vue`、`StatChart.vue`、`MarkdownView.vue`。
- `stores/auth.ts`：user、csrfToken、permissions、login/logout/fetchMe；`stores/site.ts`：站点配置/语言。
- `vue-query`：`useProblems`、`useProblem`、`useSubmissions`、`useSubmission`、`useScoreboard`；SSE 用 `useSubmissionEvents` 组合式函数。
- 路由守卫：`requiresAuth`、`requiresAdmin`、`requiresTeacher`；401 跳登录并带 `redirect`，403 显示无权限页。

### 5.4 请求与 CSRF

- 生成类型客户端：`createClient<paths>({ baseUrl: '/api/v1', credentials: 'include' })`。
- 请求拦截：从 auth store 取 `csrfToken`，对变更方法加 `X-CSRF-Token`。
- 401：清空 auth、跳 `/login?redirect=...`；403：提示；422：把字段错误映射到表单。
- SSE：`new EventSource('/api/v1/submissions/'+id+'/events', { withCredentials: true })`；不支持时降级为 1s 轮询。

### 5.5 Markdown、编辑器与安全

- 题目/公告用 Markdown；渲染链路 `markdown-it` → `DOMPurify.sanitize`；禁止 `v-html` 直接渲染后端原始 HTML。
- 代码高亮用 Shiki 或 highlight.js，按需加载；不执行用户代码。
- 编辑器懒加载，避免首屏 1MB+；提交前做长度/语言校验。
- 表单错误、加载态、空状态统一组件，避免每个页面重复。

### 5.6 测试与构建

- 单元：Vitest 测 store、格式化、权限判断、CSRF 头。
- E2E：Playwright 覆盖 注册→登录→选题→提交→状态变 AC、管理员建题→上传数据→重判、比赛排名。
- 构建：`vite build` 输出 `dist`；Nginx 托管；路由 history 模式需 `try_files $uri /index.html`。
- 提交前：`eslint` + `vue-tsc --noEmit` + `vitest run`；CI 同样执行。

---

## 6. 判题核心与上线验证（无 C 回退）

### 6.1 硬约束

C 版 `judge_client`/`judged` 通过 MySQL C client 读写 `solution/source_code/...`；PostgreSQL 不兼容。因此：

- **生产环境只有 Rust 判题**；C 版不能作为生产 fallback。
- C 版仅作为**测试环境 oracle**：独立 MySQL 容器 + C judge 镜像，用于对比结果，不接生产流量。
- 若上线日期不可移动，可考虑给 C 版加 PostgreSQL 支持（替换 ~15 条 SQL + libpq），约 3–4 人周；这是临时保险，不建议长期保留。

### 6.2 判题实现要点

- 队列：PostgreSQL `SKIP LOCKED` + 租约；worker 启动清理 `/data/judge/run*`。
- 语言：沿用 C 的 ID 与 `okcalls` 表；配置放 `judge.toml`（编译命令、扩展名、syscall profile、内存策略、Java/Python 宽限）；DB 只存启用/排序。
- 沙箱：一期 1:1 复刻 ptrace 版（v1 第 4 节）；二期 seccomp 全线程 + landlock。
- 结果：`judge_detail` 写每点结果；`compile_output`/`runtime_output` 截断 64KB；更新 `submissions` 与题目计数。
- OI：跑完所有点，`pass_rate`，`result` 取最差；ACM：首错不计罚时，AC 才计。
- SPJ：`{data}/{pid}/spj infile outfile userfile`，退出码 0=AC；rlimit + judge 用户。
- 安全：fork 炸弹、socket、读宿主文件、线程内违规 syscall、超大输出，全部纳入回归。

### 6.3 一致性验证（C oracle）

1. 测试环境起 MySQL 5.7（或 MySQL 8 + `mysql_native_password`） + C judge；PostgreSQL + Rust judge。
2. 同一组题目/测试数据/源码，分别写入两边；C 版用其 `solution` 流程，Rust 版用 PG 队列。
3. 归一化结果：C 码 → 新枚举；时间/内存按容差比较（结果码必须一致；time ±10% 或 ±10ms；memory ±5%）。
4. 覆盖矩阵：C++/Java/Python/Go × AC/WA/PE/TLE/MLE/OLE/RE/CE × SPJ × OI ×（可选）自定义输入 × 恶意程序。
5. 输出报告：一致率、差异清单、边界样本（TLE/MLE 临界）单独标注。

**上线门槛**：核心语料结果码一致率 ≥ 99.5%；所有差异有解释/修复；边界样本人工复核。

### 6.4 不迁数据的并行上线

```
旧系统（MySQL + C judge）──继续服务现有用户──┐
                                             ├─ 新旧并行，不迁移数据
新系统（PG + Rust judge）──beta 域名/邀请制──┘
```

1. 新系统空库启动，创建管理员、导入 10–20 道题与测试数据。
2. beta 用户在新系统提交；后台把 beta 提交的源码/题目复制到 oracle 测试库，用 C 版跑一遍，对比。
3. 达标后切 DNS/入口；旧系统保留 2 周只读/可回退。
4. 回退：DNS 切回旧系统；新系统数据保留（不丢），但不与旧系统同步。

### 6.5 可选保险（按需）

| 方案 | 工作量 | 适用 |
| --- | ---: | --- |
| C 版加 PostgreSQL 支持（libpq） | 3–4 人周 | 上线日期固定，必须有 C 回退 |
| C↔PG 同步桥（judge-bridge） | 4–5 人周 | 不想改 C，但接受双写一致性风险 |
| 只做 oracle（推荐） | 1 人周 | 可接受 beta 期验证，不需要生产 C 回退 |

---

## 7. 仓库、部署与 CI

### 7.1 运行组件

| 服务 | 镜像/构建 | 说明 |
| --- | --- | --- |
| `postgres` | `postgres:18-alpine` | 已用该镜像验证 schema；数据卷 + 每日 `pg_dump` |
| `backend` | Rust 多阶段构建 | axum :8080；启动时 `sqlx migrate run`（advisory lock） |
| `judge` | Rust 多阶段构建 | 需要 root 启动 + judge 用户；挂载 `/data` |
| `nginx` | `nginx:alpine` | Vue dist + `/api` 反代；SSE 关闭缓冲 |
| `redis`（可选） | `redis:7-alpine` | 仅缓存/限流/多实例 SSE 扇出；不是必需 |

### 7.2 Nginx 关键配置

```nginx
server {
  listen 443 ssl;
  http2 on;
  server_name oj.example.edu;

  client_max_body_size 64m;

  location /api/ {
    proxy_pass http://backend:8080;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;
  }

  # SSE：关闭缓冲，长连接
  location ~ ^/api/v1/submissions/[0-9]+/events$ {
    proxy_pass http://backend:8080;
    proxy_buffering off;
    proxy_cache off;
    proxy_read_timeout 1h;
  }

  location / {
    root /usr/share/nginx/html;
    try_files $uri $uri/ /index.html;
  }
}
```

### 7.3 迁移与备份

- 迁移文件放 `backend/migrations/`，命名 `0001_init.sql`、`0002_...`；`sqlx migrate run` 在部署时执行一次，带 advisory lock 防并发。
- 生产变更走“向前兼容”策略：先加列/表，再改代码，再删旧列；避免不可逆操作。
- 备份：每日 `pg_dump -Fc` + 保留 14 天；重要变更前手动快照；恢复演练每季度一次。
- 判题数据 `/data/problems` 与数据库分开备份；题目数据变更记录 `data_updated_at`。

### 7.4 CI 流水线

| 阶段 | 内容 |
| --- | --- |
| backend | `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test`（Postgres service） |
| sqlx | 若用 `query!`：`cargo sqlx prepare --check`；离线 `.sqlx` 入库 |
| frontend | `eslint`、`vue-tsc --noEmit`、`vitest run`、`vite build` |
| contract | 导出 `openapi.json` → `openapi-typescript`；有 diff 则失败 |
| e2e | `docker compose up` + Playwright 关键流程 |
| judge | Linux runner 跑沙箱单测 + 语料回归；产物镜像 |
| security | 依赖审计（`cargo audit`、`npm audit`）、容器扫描（Trivy） |

### 7.5 环境

- `dev`：Vite 5173 + axum 8080 + Postgres 5432；Vite proxy。
- `staging`：完整 compose；C oracle（MySQL 容器）只在 staging 启用。
- `prod`：无 MySQL、无 C judge；Nginx + backend + judge + Postgres；Redis 可选。

---

## 8. 阶段与工作量

### 8.1 阶段（3 人并行：后端 / 前端 / 判题）

| 阶段 | 工期 | 产出 | 退出标准 |
| --- | --- | --- | --- |
| P0 设计与契约 | 第 1–2 周 | ADR、DDL、OpenAPI 骨架、判题行为清单、语料清单、CI 骨架 | schema 可执行；API 契约冻结 v0；语料可跑 |
| P1 基础设施 + 认证 | 第 3–5 周 | monorepo、compose、migration、session/CSRF、Vue 登录/布局 | 注册/登录/me/登出；CSRF 生效；能建题 |
| P2 判题核心 | 第 3–20 周（关键路径，与 P1/P3 并行） | sandbox、judge、PG 队列、4 语言、SPJ、结果明细、C oracle | C++ AC/WA/TLE/RE 与 C 版一致；语料 ≥95% |
| P3 业务功能 | 第 6–19 周（后端业务 + 前端页面并行） | 题库/提交/状态/比赛/排名/后台 + Vue 页面 | 公开流程 + 后台 CRUD 可用 |
| P4 联调/安全/性能 | 第 17–21 周 | E2E、压测、安全测试、beta、oracle 对比报告 | 语料 ≥99.5%；无 P1；p95 达标 |
| P5 上线 | 第 21–22 周 | DNS/HTTPS、备份、监控、runbook、回退演练 | 切流成功；旧系统可回退 |

总计约 **20–22 周（4.5–5.5 个月）**，关键路径是 P2 判题（15–20 人周），所以它的起止时间最长；前端可在 P0 后用 OpenAPI mock 先行，不必等后端全部完成。

### 8.2 工作量

| 模块 | 工作 | 人周 |
| --- | --- | ---: |
| 后端基础 | 配置/日志/迁移/OpenAPI/错误/中间件 | 2 |
| 后端认证 | session/CSRF/Argon2/验证码/角色/限流 | 2 |
| 后端题目 | 题目 CRUD + 测试数据上传/下载 | 3 |
| 后端提交 | 提交/队列/状态/SSE/源码权限 | 3 |
| 后端比赛 | 比赛 CRUD + 排名（SQL 聚合） | 3 |
| 后端管理 | 用户/公告/设置/重判 | 3 |
| 后端测试 | 集成测试/可观测性 | 2 |
| **后端小计** | | **15–18** |
| 前端基础 | 脚手架/路由/Pinia/API client/布局 | 2 |
| 前端认证 | 登录/注册/个人中心 | 1 |
| 前端题库 | 列表/详情/编辑器/提交/状态/详情 | 3 |
| 前端比赛 | 列表/详情/排名/倒计时 | 2 |
| 前端后台 | 题目/数据/比赛/用户/公告/重判/设置 | 5 |
| 前端组件 | 编辑器/Markdown/图表/上传/响应式打磨 | 2 |
| 前端测试 | Vitest + Playwright | 2 |
| **前端小计** | | **14–18** |
| 判题基础 | 守护/配置/队列/DB | 2 |
| 判题沙箱 | 编译/运行/chroot/setuid/rlimit/ptrace/wait4 | 6 |
| 判题语义 | compare/SPJ/OI/结果明细/CE/RE | 2 |
| 判题强化 | syscall 表/seccomp/landlock/租约 | 3 |
| 判题验证 | 语料/差分/恶意程序/压测 | 4 |
| **判题小计** | | **15–20** |
| 集成 | compose/Nginx/CI/备份/监控/beta/切流 | 3–5 |
| **合计** | | **47–61（约 10–14 人月）** |

### 8.3 人力场景

| 人力 | 日历时间 | 说明 |
| --- | --- | --- |
| 3 人（后端/前端/判题） | 4.5–5.5 个月 | 推荐；判题与前端并行 |
| 2 人（全栈 + 判题） | 6–7 个月 | 前端/后端串行，风险较低但慢 |
| 1 人 | 11–14 个月 | 不推荐；判题与前端都是长任务 |
| 最小可用（30–36 人周） | 3–4 个月（3 人） | 只做 4 语言、公开流程 + 基础后台，砍导入导出/批量账号/OI |

> 与 v1（32–44 人周）相比：省掉了旧数据/模板/兼容层约 4–6 人周，但新增 SPA 前端约 12–16 人周，净增约 10–17 人周。这是“前后端分离”的真实代价。

---

## 9. 风险登记

| 风险 | 概率 | 影响 | 缓解 |
| --- | --- | --- | --- |
| 无 C 生产回退，Rust 判题首发失败 | 高 | 高 | C oracle 语料；beta 并行；达到 99.5% 才切；旧系统保留 |
| 判题语义与 C 版不一致 | 高 | 高 | 结果码/时间/内存/SPJ/OI 全矩阵；边界样本人工复核 |
| 前端范围蔓延/页面做不完 | 高 | 中 | 冻结页面清单；Element Plus；MVP 先上线；UI 改版单列 |
| SPA 鉴权/CSRF 实现错误 | 中 | 高 | HttpOnly+SameSite+自定义头；安全测试；登录/改密轮换 session |
| OpenAPI 与实现漂移 | 中 | 中 | 生成 TS + CI diff；契约评审 |
| PostgreSQL 运维/迁移失误 | 中 | 中 | migration 评审；备份/恢复演练；advisory lock |
| 新前端 major 工具链不兼容（Vite 8/TS 7/Router 5/Pinia 4） | 中 | 中 | POC 先验证；锁 lockfile；不兼容回退稳定 major |
| 时间/内存口径差异引发争议 | 高 | 中 | 明确容差；同策略测量；文档公示 |
| 多语言运行时/新 syscall 误判 | 高 | 中 | 首期 4 语言；seccomp 按语言回归；固定镜像 |
| 并行 beta 期间双系统运营 | 中 | 高 | 明确入口/公告；只回退不双写；2 周窗口 |
| 团队 Rust/Vue 经验不足 | 中 | 高 | 2 周 POC；代码评审；关键模块外部支持 |
| 许可证（判题 GPL-2.0） | 低 | 中 | 判题 crate 保持 GPL；其余 Apache-2.0；法务确认 |
| 需求蔓延（顺手加功能） | 高 | 中 | 范围冻结；改进项 backlog；按阶段验收 |

---

## 10. 决策点与下一步

### 10.1 需要先确认

1. **功能范围**：首期是否只做 4 语言、公开赛、ACM；OI/SPJ/私有赛/导入导出哪些必须首发？
2. **账号**：是否开放注册？是否需要邮箱验证/找回密码（SMTP）？旧账号不迁移是否已公告？
3. **部署**：单实例还是多实例？域名/HTTPS/服务器配置？PostgreSQL 18 还是 19？
4. **UI**：Element Plus 默认风格还是需要品牌设计？是否复用旧站配色/Logo？
5. **判题**：是否接受“无 C 生产回退”；如果不接受，是否投入 3–4 周给 C 版加 PostgreSQL？
6. **许可证**：判题核心保持 GPL-2.0 是否可接受？

### 10.2 建议的 2 周 POC

| 天 | 内容 | 验收 |
| --- | --- | --- |
| 1–2 | monorepo + compose（PG 18/backend/judge/nginx）+ migration | 一键起 |
| 3–4 | 后端登录/me/CSRF + 建题 + 提交 + 队列 | 提交进 queued |
| 5–7 | 判题 C++：编译/运行/ptrace/rlimit/结果回写 | AC/WA/TLE/RE 正确 |
| 8–9 | 前端登录/题库/题目/提交/状态 | 浏览器全流程 |
| 10 | C oracle 对比 20 条提交 | 结果码一致 |
| 11 | 压测/安全冒烟 | 无卡单/无越权 |
| 12 | 评审与决策 | 进入 P0 或调整 |

### 10.3 下一步可以直接做

- 把 `docs/postgres-schema.sql` 接入 `sqlx migrate`，生成 `0001_init.sql`；
- 搭 `backend` workspace 与 `/api/v1/health`、`/auth/me`；
- 搭 `frontend` Vite + Element Plus 骨架与登录页；
- 用 C oracle 跑通第一条 C++ 提交的差分。

---

## 附录 A：语言 ID（沿用 C 版）

| ID | code | 名称 | 首期启用 |
| ---: | --- | --- | --- |
| 0 | c | C | 否 |
| 1 | cpp | C++ | ✅ |
| 2 | pascal | Pascal | 否 |
| 3 | java | Java | ✅ |
| 4 | ruby | Ruby | 否 |
| 5 | bash | Bash | 否 |
| 6 | python | Python | ✅ |
| 7–16 | php/perl/csharp/objc/freebasic/scheme/clang/clangpp/lua/nodejs | — | 否 |
| 17 | go | Go | ✅ |
| 18–20 | sql/fortran/octave | — | 否 |

## 附录 B：验证记录（2026-11-29）

- `postgres:18-alpine` 执行 `docs/postgres-schema.sql` 成功：9 张表、21 条语言、4 条启用。
- 队列 SQL（`FOR UPDATE SKIP LOCKED`）实测返回 1 条 `judging`；`EXPLAIN` 走 `submissions_queue_idx` 的 Index Only Scan。
- `CHECK (status <> 'finished' OR result IS NOT NULL)` 实测拦截了“finished 但 result 为空”的更新。
- 未做：C oracle 与 Rust judge 的实际差分（需要 MySQL + C judge 镜像 + 语料，属于 P0/P2 工作）。

## 附录 C：版本快照

- Rust：axum 0.8.9、tokio 1.54.1、sqlx 0.9.1、tower-http 0.7.1、tower-sessions 0.15.0、tower-sessions-sqlx-store 0.16.0、utoipa 6.0.0、utoipa-axum 0.3.0、utoipa-scalar 0.4.0、argon2 0.6.0、captcha 1.0.0、zip 9.9.0、sqlx-cli 0.9.1。
- Vue：vue 3.5.46、vite 8.4.0、typescript 7.0.2、vue-tsc 3.3.14、vue-router 5.5.3、pinia 4.1.0、element-plus 2.14.9、@tanstack/vue-query 5.108.4、codemirror 6.0.2、markdown-it 15.0.3、dompurify 3.5.0、echarts 6.1.0、vue-echarts 8.3.2、openapi-typescript 7.13.0、openapi-fetch 0.17.0、vitest 5.1.2、@playwright/test 1.65.1。
- PostgreSQL：18.x（已验证 18-alpine；19 已发布，可评估）。

## 附录 D：相关文件

- [`docs/postgres-schema.sql`](postgres-schema.sql)：可执行 DDL。
- [`docs/rust-migration-feasibility.md`](rust-migration-feasibility.md)：现状盘点与判题沙箱分析（v1）。
- v1 中的判题核心细节（ptrace/okcalls/compare/SPJ）继续适用于本方案。
