# HGOJ v3 设计规范：API 契约、权限细节与 UI 风格

> 版本说明：由于早期 Go 实现已有 **v1**（`v1.0`/`v1.1`）与 **v2**（`v2.0.0`），本 Rust + PostgreSQL + Vue 3 重构版本正式命名为 **HGOJ v3**（早期重构开发分支曾使用过 `refactor/v2-rust-vue`）。  
> 基线参考：[`greenfield-rust-postgres-vue-plan.md`](file:///Volumes/dev/work/hgoj/docs/greenfield-rust-postgres-vue-plan.md)、[`postgres-schema.sql`](file:///Volumes/dev/work/hgoj/docs/postgres-schema.sql)

---

## 1. 分支策略、Monorepo 结构与 MVP 边界

### 1.1 分支与目录重构方案
- **新分支名**：`refactor/v2-rust-vue`（从当前主分支切出，历史代码完整保留在原分支）。
- **旧代码处置**：
  - 删除旧 Go Web 相关文件（`main.go`、`controllers/`、`models/`、`routers/`、`views/`、`static/`、`conf/`、`cache/`、`setting/`、`syserror/`、`tools/`、`go.mod`、`go.sum`、`user_test.go` 等）。
  - 将旧 C 判题核心 `core/` 整体迁移至 `oracle/core/`，仅用于搭建测试环境 C Judge Oracle 做判题结果一致性对比，不参与生产构建。
- **目标 Monorepo 目录**：

```text
hgoj/
├── backend/                  # Rust Cargo Workspace
│   ├── Cargo.toml
│   ├── migrations/           # sqlx PostgreSQL migrations (0001_init.sql...)
│   └── crates/
│       ├── domain/           # 领域类型：结果码、语言配置、比赛计分、错误定义
│       ├── db/               # sqlx 查询、事务、判题队列 (SKIP LOCKED)
│       ├── sandbox/          # Linux 沙箱：fork/exec、rlimit、chroot/setuid、ptrace、wait4
│       ├── judge/            # 判题守护：拉取队列、编译、比较器、SPJ、回写、租约回收
│       └── api/              # axum HTTP API、Session/CSRF、OpenAPI (utoipa)、SSE、CLI
├── frontend/                 # Vue 3 + Vite + TypeScript + Element Plus
├── deploy/                   # docker-compose (dev/prod/oracle)、Dockerfiles、nginx.conf
├── oracle/                   # 旧 C 判题核心 (原 core/) + MySQL Oracle 对比脚本
├── docs/                     # 方案文档、设计规范、OpenAPI 导出
└── scripts/                  # 初始化管理员、种子数据、契约类型生成脚本
```

### 1.2 MVP 交付优先级（聚焦 Rust 判题核心闭环）

| 阶段 | 核心目标 | 交付物 |
| --- | --- | --- |
| **MVP-1：基建与后端骨架** | 跑通数据库、鉴权、题目与提交入队 | `docker-compose` (PG 18)、`sqlx` 迁移、`api` 认证/CSRF/题目 CRUD/测试数据安全上传/提交入队/SSE、`hgoj-admin` 建管理员 CLI |
| **MVP-2：Rust 判题核心（重点）** | Linux Docker 内打通完整沙箱与判题引擎 | `sandbox` (`ptrace` + `rlimit` + `chroot` + `setuid` + `wait4`/`VmPeak`) + `judge`（PG 队列 + 租约回收 + C++ 编译运行 + `compare_zoj` 精确/PE 比较 + SPJ）+ **C Oracle 差分对比** |
| **MVP-3：多语言扩展 + 前端核心闭环** | 4 语言判题 + 浏览器端完整可用 | 判题扩展 Java / Python / Go + 恶意程序回归；Vue 前端落地登录/注册、题库、分栏题目页、提交状态、提交详情、管理员建题/上传数据/重判 |
| **v1.1：比赛与完整后台** | 按已定契约补齐比赛与运营功能 | 比赛 CRUD/编排、ACM 排行榜、Teacher 权限页、个人中心、公告、统计图表、OI 部分分 |

---

## 2. 权限矩阵与安全细节（RBAC）

### 2.1 角色定义（严格最小权限）
系统内置 4 类访问主体（数据库枚举 `user_role`: `'user' | 'teacher' | 'admin'`）：

| 角色 | 定位 | 权限摘要 |
| --- | --- | --- |
| **Guest**（未登录） | 公开访问 | 浏览公开题库/题面、公开提交列表、公开比赛与榜单、公告、公开用户资料；不可提交、不可看他人源码 |
| **User**（普通用户） | 参赛/刷题 | Guest 全部权限 + 提交代码、查看**本人**提交源码/CE/RE、修改个人资料与密码 |
| **Teacher**（教师） | 赛事组织者 | User 全部权限 + **仅限自己创建 (`created_by`) 的比赛**的 CRUD 与题目编排 + 查看自己比赛内的所有提交源码；**不可**管理题目/测试数据/用户/公告/站点设置 |
| **Admin**（管理员） | 系统管理员 | 全量管理权限：题目 CRUD、测试数据与 SPJ 上传下载、全部比赛管理、重判、用户管理与重置密码、公告、站点设置、语言开关、查看任意源码 |

### 2.2 详细资源权限矩阵

| 模块 / 操作 | Guest | User | Teacher | Admin | 补充规则 |
| --- | :---: | :---: | :---: | :---: | --- |
| 注册 / 登录 / 验证码 | ✅ | — | — | — | 受 `site.registration_enabled` 与 `site.captcha_enabled` 控制 |
| 查看公开题目 (`is_visible=true`) | ✅ | ✅ | ✅ | ✅ | 不返回测试数据路径或用例内容 |
| 查看隐藏题目 (`is_visible=false`) | ❌ (404) | ❌ (404) | ❌ (404) | ✅ | **比赛例外**：若隐藏题挂载于某进行中比赛，允许通过 `/contests/{cid}/problems/{label}` 访问与提交，避免赛前泄题 |
| 题目 CRUD / 上下架 / 测试数据与 SPJ 上传下载 | ❌ | ❌ | ❌ | ✅ | 仅 Admin |
| 提交代码（普通题库） | ❌ | ✅ | ✅ | ✅ | 校验题目可见、语言启用、源码 ≤ 64KB、用户 `is_active=true` |
| 提交代码（比赛内） | ❌ | ✅ | ✅ | ✅ | 校验比赛已开始且未结束、题目属于该比赛、用户可访问该比赛 |
| 查看提交列表 / 摘要 | ✅ | ✅ | ✅ | ✅ | 列表不返回源码；隐藏题目的非赛内提交仅本人/Admin 可见 |
| 查看提交详情（含单点 `judge_detail`、CE/RE） | 部分 | 本人全量 | 本人+自建赛全量 | ✅ | 他人查看公开提交仅看总状态/耗时/内存，不暴露 CE/RE 细节与源码（可配置） |
| 查看提交源码 (`/submissions/{id}/source`) | ❌ | 仅本人 | 本人 + **自建比赛内提交** | ✅ | 严格按 `submission.user_id == me` 或 `contest.created_by == me` 或 `admin` 校验 |
| 订阅判题状态 SSE (`/submissions/{id}/events`) | ✅(公开提交) | ✅ | ✅ | ✅ | 隐藏题提交仅本人/赛主/Admin 可订阅 |
| 比赛列表 / 详情 / 排行榜 | 公开赛 | 公开赛 | 公开赛 + 自建赛 | 全部 | 未开始比赛不暴露题目列表（Admin 与该赛 Teacher 除外） |
| 比赛 CRUD / 编排赛题 | ❌ | ❌ | **仅自建比赛** | ✅ | Teacher 编排赛题时可选用系统已有题目（含由 Admin 预建的隐藏题 ID） |
| 重判 (`POST /admin/rejudge`) | ❌ | ❌ | ❌ | ✅ | 涉及全量判题资源消耗，首期严格限定 Admin |
| 用户管理 / 角色变更 / 封禁 / 重置密码 | ❌ | ❌ | ❌ | ✅ | 禁止 Admin 取消自身唯一管理员角色或封禁自己 |
| 公告 / 站点设置 / 语言开关 | 仅读 | 仅读 | 仅读 | 读写 | — |

### 2.3 认证、会话与安全基线
1. **Cookie Session**：Cookie 名 `hgoj_sid`，属性 `HttpOnly; SameSite=Lax; Path=/`（生产环境 `Secure`），有效期 7 天；登录成功和改密成功强制轮换 Session ID，改密/封禁立即销毁该用户旧 Session。
2. **CSRF 防护**：
   - SPA 启动调用 `GET /api/v1/auth/me` 自动建立匿名 Session 并下发 `csrf_token`（32 字节随机串，存 Session）。
   - 所有 `POST / PUT / PATCH / DELETE` 请求必须携带 `X-CSRF-Token` 请求头（常数时间比对），并校验 `Origin` / `Referer` 同源。
3. **密码与重置**：
   - 使用 **Argon2id**（OWASP 基线 `m=19MiB, t=2, p=1`），密码长度 8–128 字符。
   - `users` 表新增 `must_change_password boolean NOT NULL DEFAULT false`：管理员重置密码后置为 `true`，该用户登录后除 `GET /auth/me`、`POST /auth/logout`、`PATCH /auth/password` 外，其余接口返回 `403 password_change_required`。
   - 首个管理员不写入 seed SQL，通过 `hgoj-admin create-admin` CLI 或空库启动环境变量初始化。
4. **限流阈值**（首期内存实现 `tower-governor`，后续可无缝切 Redis）：
   - 登录：5 次/分钟（按 IP + 账号），连续失败 5 次锁定 15 分钟。
   - 提交代码：10 次/分钟/用户。
   - 验证码：20 次/分钟/IP；验证码 5 分钟过期且一次性消费。
5. **测试数据与 SPJ 上传安全**：
   - 仅接受 `.zip`，大小上限 64MB；解压前校验条目数 ≤ 2000、单文件 ≤ 32MB、总解压大小 ≤ 256MB。
   - 强制 `enclosed_name()` + 拒绝符号链接/绝对路径/`..`，先解压至临时目录，校验至少包含 1 对同名 `.in`/`.out` 后再原子替换 `/data/problems/{problem_id}`。
   - SPJ 仅允许 Admin 上传 `spj.c` 或 `spj.cc`（由判题机/后端沙箱编译为 `spj` 并记录 `spj_sha256`），避免直接上传不可信可执行文件。

---

## 3. API v1 契约规范

### 3.1 通用约定
- **Base URL**：`/api/v1`（OpenAPI 文档：`/api/openapi.json`、`/api/docs`）。
- **数据类型**：JSON；时间统一 RFC3339 UTC（如 `2026-11-29T02:45:00Z`）；主键 ID 为 `i64`（JSON number）。
- **成功响应**：
  - 单资源：直接返回资源 JSON 对象（HTTP `200`，创建返回 `201` + `Location`）。
  - 删除/无内容操作：HTTP `204 No Content`。
  - 列表分页：query `?page=1&page_size=20`（`page_size` 最大 100），响应体：
    ```json
    {
      "items": [],
      "total": 120,
      "page": 1,
      "page_size": 20
    }
    ```
- **统一错误信封**（配合准确 HTTP 状态码 `400/401/403/404/409/422/429/500`）：
  ```json
  {
    "error": {
      "code": "validation_error",
      "message": "提交参数校验失败",
      "details": {
        "source": ["代码长度不能超过 65536 字节"]
      }
    }
  }
  ```
- **核心错误码**：`unauthorized`、`forbidden`、`password_change_required`、`csrf_invalid`、`captcha_invalid`、`invalid_credentials`、`account_disabled`、`not_found`、`conflict`、`validation_error`、`rate_limited`、`contest_not_started`、`contest_ended`、`language_disabled`、`invalid_testdata_archive`、`internal_error`。

### 3.2 核心数据对象（DTO 要点）

#### `AuthMeResponse`
```json
{
  "user": {
    "id": 1,
    "username": "alice",
    "email": "alice@example.edu",
    "nickname": "Alice",
    "school": "HGOJ",
    "role": "admin",
    "must_change_password": false
  },
  "csrf_token": "base64url-32bytes...",
  "site": {
    "name": "HGOJ",
    "registration_enabled": true,
    "captcha_enabled": true
  }
}
```
> 未登录时 `"user": null`，仍返回 `csrf_token` 与 `site`。

#### `SubmissionDetail` 与 `judge_detail` 结构
```json
{
  "id": 10042,
  "user_id": 1,
  "username": "alice",
  "nickname": "Alice",
  "problem_id": 1001,
  "problem_title": "A + B Problem",
  "contest_id": null,
  "language_id": 1,
  "language_code": "cpp",
  "language_name": "C++",
  "status": "finished",
  "result": "accepted",
  "time_ms": 14,
  "memory_kb": 1536,
  "pass_rate": null,
  "code_length": 128,
  "judge_detail": [
    {
      "case": "01",
      "result": "accepted",
      "time_ms": 4,
      "memory_kb": 1536
    },
    {
      "case": "02",
      "result": "accepted",
      "time_ms": 14,
      "memory_kb": 1536
    }
  ],
  "compile_output": null,
  "runtime_output": null,
  "error_message": null,
  "queued_at": "2026-11-29T02:45:00Z",
  "judge_started_at": "2026-11-29T02:45:00.200Z",
  "judged_at": "2026-11-29T02:45:01.050Z"
}
```

#### SSE 事件契约：`GET /api/v1/submissions/{id}/events`
- 响应头：`Content-Type: text/event-stream`、`Cache-Control: no-cache`、`X-Accel-Buffering: no`。
- 事件类型：
  - `event: status` → `{"id": 10042, "status": "judging"}`
  - `event: finished` → 完整 `SubmissionDetail` 摘要（含 `status`, `result`, `time_ms`, `memory_kb`, `pass_rate`, `judge_detail`, `compile_output`, `runtime_output`, `error_message`），发送后服务端主动关闭流。
  - `event: heartbeat` → `{"ts": "..."}`（每 15 秒一次）。
- 若订阅时提交已处于终态（`finished` / `failed`），服务端立即推送一次 `finished` 事件并关闭流，避免竞态丢失。

### 3.3 全量接口清单（标注 MVP 优先级）

> 优先级标记：**MVP** = 首期闭环必做；**v1.1** = 第二批按同契约补齐。

#### A. 认证与站点
| 方法 | 路径 | 权限 | 阶段 | 说明 |
| --- | --- | --- | :---: | --- |
| `GET` | `/api/v1/health` | 公开 | **MVP** | 健康检查（DB 连通性） |
| `GET` | `/api/v1/auth/me` | 公开 | **MVP** | 当前用户 + `csrf_token` + 站点配置 |
| `POST` | `/api/v1/auth/captcha` | 公开 | **MVP** | 返回 `{ captcha_id, png_base64 }` |
| `POST` | `/api/v1/auth/register` | 公开 | **MVP** | 注册账号并自动登录 |
| `POST` | `/api/v1/auth/login` | 公开 | **MVP** | 用户名或邮箱 + 密码（+ 验证码） |
| `POST` | `/api/v1/auth/logout` | 登录 | **MVP** | 销毁当前 Session |
| `PATCH` | `/api/v1/auth/password` | 登录 | **MVP** | 修改密码并清除 `must_change_password` |
| `GET` | `/api/v1/languages` | 公开 | **MVP** | 获取已启用语言列表 |
| `GET` | `/api/v1/site` | 公开 | **MVP** | 站点基本信息与开关 |
| `GET` | `/api/v1/stats/overview` | 公开 | v1.1 | 今日提交/AC、总题数/用户数 |
| `GET` | `/api/v1/stats/submissions` | 公开 | v1.1 | `?days=7` 近 N 日提交趋势 |

#### B. 题库与提交（核心闭环）
| 方法 | 路径 | 权限 | 阶段 | 说明 |
| --- | --- | --- | :---: | --- |
| `GET` | `/api/v1/problems` | 公开 | **MVP** | 分页 + `q` 关键词筛选 + 登录用户附带个人解题状态 (`solved`/`attempted`/`none`) |
| `GET` | `/api/v1/problems/{id}` | 公开 | **MVP** | 题面、样例、时间/内存限制、是否 SPJ、计数 |
| `POST` | `/api/v1/submissions` | 登录 | **MVP** | `{ problem_id, contest_id?, language_id, source }`，返回 `201 { id, status: "queued" }` |
| `GET` | `/api/v1/submissions` | 公开 | **MVP** | 分页筛选：`user_id`、`username`、`problem_id`、`contest_id`、`result`、`status`、`language_id` |
| `GET` | `/api/v1/submissions/{id}` | 公开/细粒度 | **MVP** | 提交详情、单点明细、CE/RE（按权限裁剪敏感输出） |
| `GET` | `/api/v1/submissions/{id}/source` | 本人/赛主/Admin | **MVP** | `{ submission_id, language_id, source }` |
| `GET` | `/api/v1/submissions/{id}/events` | 公开/细粒度 | **MVP** | SSE 实时推送判题进度 |

#### C. 比赛、用户与公告
| 方法 | 路径 | 权限 | 阶段 | 说明 |
| --- | --- | --- | :---: | --- |
| `GET` | `/api/v1/contests` | 公开 | v1.1 | 比赛列表（分页 + 状态筛选） |
| `GET` | `/api/v1/contests/{id}` | 公开 | v1.1 | 比赛详情与服务器当前时间（防客户端时钟漂移） |
| `GET` | `/api/v1/contests/{id}/problems` | 公开 | v1.1 | 按 `label` (A/B/C) 排序的赛题列表 |
| `GET` | `/api/v1/contests/{id}/problems/{label}` | 公开 | v1.1 | 比赛上下文中的题目详情（支持隐藏题） |
| `GET` | `/api/v1/contests/{id}/scoreboard` | 公开 | v1.1 | ACM 实时榜（AC 数、总罚时、各题首 A/罚时/WA 次数） |
| `GET` | `/api/v1/contests/{id}/submissions` | 公开 | v1.1 | 比赛内提交列表 |
| `GET` | `/api/v1/users/{id}` | 公开 | v1.1 | 用户公开资料、AC 题号列表与统计 |
| `PATCH` | `/api/v1/users/me` | 登录 | v1.1 | 修改个人昵称、学校 |
| `GET` | `/api/v1/announcements` | 公开 | v1.1 | 公告列表（置顶优先） |
| `GET` | `/api/v1/announcements/{id}` | 公开 | v1.1 | 公告详情 |

#### D. 管理端（Admin；比赛接口对自建比赛的 Teacher 开放）
| 方法 | 路径 | 权限 | 阶段 | 说明 |
| --- | --- | --- | :---: | --- |
| `GET` | `/api/v1/admin/problems` | Admin | **MVP** | 含隐藏题的全量题目列表 |
| `POST` | `/api/v1/admin/problems` | Admin | **MVP** | 创建题目 |
| `PATCH` | `/api/v1/admin/problems/{id}` | Admin | **MVP** | 更新题目（含可见性、限制、SPJ 开关） |
| `DELETE` | `/api/v1/admin/problems/{id}` | Admin | **MVP** | 删除题目（无提交时硬删，有提交时提示或软隐藏） |
| `GET` | `/api/v1/admin/problems/{id}/testdata` | Admin | **MVP** | 查看当前测试点清单（文件名、大小、是否含 SPJ、更新时间） |
| `POST` | `/api/v1/admin/problems/{id}/testdata` | Admin | **MVP** | Multipart 上传 `.zip` 测试数据，安全校验并原子替换 |
| `GET` | `/api/v1/admin/problems/{id}/testdata/download` | Admin | **MVP** | 打包下载题目测试数据 `.zip` |
| `POST` | `/api/v1/admin/problems/{id}/spj` | Admin | **MVP** | 上传 `spj.c` / `spj.cc` 源码，编译校验并保存校验和 |
| `POST` | `/api/v1/admin/rejudge` | Admin | **MVP** | `{ scope: "submission" \| "problem" \| "contest", id }`，重置入队 |
| `GET/PATCH` | `/api/v1/admin/languages` | Admin | **MVP** | 启用/禁用语言及排序 |
| `GET/POST/PATCH/DELETE` | `/api/v1/admin/contests[/{id}]` | Admin / Teacher(自建) | v1.1 | 比赛 CRUD |
| `PUT` | `/api/v1/admin/contests/{id}/problems` | Admin / Teacher(自建) | v1.1 | 批量设置赛题列表 `[{ problem_id, label, ordinal }]` |
| `GET` | `/api/v1/admin/users` | Admin | v1.1 | 用户分页搜索 |
| `PATCH` | `/api/v1/admin/users/{id}` | Admin | v1.1 | 修改角色 / 启停账号 |
| `POST` | `/api/v1/admin/users/{id}/reset-password` | Admin | v1.1 | 重置一次性密码并返回明文（仅显示一次），强制改密 |
| `POST/PATCH/DELETE` | `/api/v1/admin/announcements[/{id}]` | Admin | v1.1 | 公告 CRUD |
| `GET/PATCH` | `/api/v1/admin/settings` | Admin | v1.1 | 站点配置读写 |

### 3.4 对 `postgres-schema.sql` 的微小增量调整
在正式生成 `backend/migrations/0001_init.sql` 时，建议在现有 [postgres-schema.sql](file:///Volumes/dev/work/hgoj/docs/postgres-schema.sql) 基础上补充 2 处字段：
1. `users` 表增加 `must_change_password boolean NOT NULL DEFAULT false`（支撑管理员重置密码后强制改密）。
2. `problems` 表增加 `spj_sha256 text`（记录已编译 SPJ 二进制校验和，判题前可校验完整性）。

---

## 4. UI 风格与设计规范（现代极简风）

### 4.1 设计原则
- **视觉参考**：结合 **Hydro** 的干净学术排版与 **LeetCode** 的高频刷题交互效率。
- **核心特征**：低噪点表面（大面积中性灰/白画布 + 1px 细腻边框）、高信息扫描效率（数据列等宽数字对齐）、零装饰性冗余动画。
- **双主题支持**：默认跟随系统偏好，顶栏提供一键切换「亮色 / 暗色」（基于 CSS Variables + Element Plus `html.dark` + CodeMirror 主题联动，持久化至 `localStorage`）。

### 4.2 色彩与排版系统

| Token | 亮色模式 (Light) | 暗色模式 (Dark) | 用途 |
| --- | --- | --- | --- |
| `--bg-canvas` | `#F8FAFC` | `#0B0F19` | 全局页面底色 |
| `--bg-surface` | `#FFFFFF` | `#111827` | 卡片、面板、导航栏 |
| `--bg-subtle` | `#F1F5F9` | `#1E293B` | 代码块底色、表头、样例区 |
| `--border-default` | `#E2E8F0` | `#1F2937` | 分割线、面板边框 |
| `--text-primary` | `#0F172A` | `#F1F5F9` | 标题与主正文 |
| `--text-secondary` | `#64748B` | `#94A3B8` | 次要信息、元标签 |
| `--brand-primary` | `#2563EB` | `#3B82F6` | 主操作按钮、链接、激活态 |

**判题结果专属色系（Badge 规范，亮/暗模式均保证 ≥ 4.5:1 对比度）：**
- `accepted` (AC)：翠绿 `#16A34A`
- `wrong_answer` (WA)：珊瑚红 `#DC2626`
- `time_limit_exceeded` (TLE)：琥珀橙 `#D97706`
- `memory_limit_exceeded` (MLE)：紫罗兰 `#7C3AED`
- `runtime_error` (RE)：玫红 `#E11D48`
- `compile_error` (CE)：芥末黄 `#CA8A04`
- `presentation_error` (PE)：青蓝 `#0284C7`
- `output_limit_exceeded` (OLE)：深橙 `#EA580C`
- `queued` / `judging`：冷灰蓝 `#64748B` / `#2563EB`（带微妙呼吸脉冲动效）
- `failed` / `internal_error`：深灰 `#475569`

**字体规范：**
- 正文：`Inter, -apple-system, BlinkMacSystemFont, "PingFang SC", "Noto Sans SC", sans-serif`
- 代码/样例/终端：`JetBrains Mono, Fira Code, ui-monospace, SFMono-Regular, monospace`
- 所有题号、通过率、耗时（`ms`）、内存（`MB`/`KB`）、排名时间统一启用 `font-variant-numeric: tabular-nums`。

### 4.3 核心页面布局规范

1. **全局顶栏 (`PublicLayout`)**：
   - 高度 `56px`，吸顶毛玻璃（`backdrop-filter: blur(8px)`）+ `1px` 底边框；内容最大宽度 `1320px`，与 `.page-container` 对齐（`v3.21.0+`）。
   - 左侧：`HGOJ` 品牌标识 + 响应式导航：`≥1280px` 7 个扁平入口（**首页**、**题库**、**题单**、**比赛**、**讨论**、**排名**、**提交**）；`768–1279.98px` 4 个主入口（**题库**、**比赛**、**社区**、**提交**），题库展开题库 / 题单，比赛展开比赛 / 排名。
   - 右侧：语言切换 + 主题三档切换（亮/暗/跟随系统）+ 管理后台入口（仅 Admin/Teacher 显示）+ 通知 + 用户下拉菜单（个人中心 / 改密 / 退出）。
   - `<768px` 收为抽屉，按 4 个主入口分组；`v3.21.0+` 抽屉关闭后焦点回到触发按钮。

2. **题目详情页（`/problems/:id` — 核心交互）**：
   - **桌面端默认采用可拖拽左右分栏**（默认左 52% / 右 48%，范围 28–70，比例写入 `hgoj_problem_split_ratio`；支持拖动中轴分割线、左右方向键调整与 Enter/Space 恢复 52%；窄屏 `< 1024px` 自动上下布局）。
   - **左栏（题面区）**：独立滚动，包含题号与标题、紧凑元信息胶囊（时间限制、内存限制、SPJ 徽章、通过/提交数）、Markdown 渲染正文（经 DOMPurify 净化，支持 LaTeX 数学公式 `KaTeX`）、样例输入输出卡片（带右上角「复制」按钮）、提示与来源。
   - **右栏（编程区）**：
     - 顶部工具栏：语言下拉框（记住上次选择）、字号调节、自测 / 提交按钮；1024–1279.98px 空间不足时隐藏「重置模板」，`<768px` 右侧按钮组换行。
     - 中部：CodeMirror 6 编辑器（行号、括号匹配、自动缩进、随主题切换）。
     - 底部结果面板：提交后无需跳页，直接通过 SSE 实时展示本次提交的状态变化、总耗时/内存、单点结果卡片及 CE/RE 信息，并提供「查看完整详情」链接；桌面默认高度 32%（范围 20–44%，写入 `hgoj_problem_result_height`），`<1024px` 最大 50vh 且隐藏拖拽把手。

3. **提交状态页（`/status`）与提交详情页（`/submissions/:id`）**：
   - 状态页：顶部单行紧凑筛选条（题号、用户、结果、语言、刷新），表格每行高度 `44px`，`queued`/`judging` 行自动刷新或通过 SSE 更新。
   - 详情页：顶部大号结果摘要卡片 + **测试点矩阵（Testcase Grid）**（每个测试点一块小卡片展示编号、结果色块、耗时、内存）+ CE/RE 诊断输出折叠区 + 带一键复制的只读高亮源码块。

4. **管理后台 (`AdminLayout`)**：
   - 左侧 `220px` 可折叠深/浅一致侧边栏 + 顶部面包屑；Admin 可见全部菜单，Teacher 仅见「比赛管理」。
   - **题目数据管理页**：支持拖拽上传 `.zip`，展示已解析的 `.in/.out` 用例列表、文件大小与配对异常告警，以及独立 SPJ 源码上传/编译状态指示器。

---

## 5. 待确认项与下一步动作

请确认以上规范是否符合你的预期；如有任何想调整的地方（例如：是否允许 Teacher 重判自己比赛的提交、是否需要题目支持 KaTeX 数学公式、前端分支名等），请直接提出。

确认后我将立即执行以下动作：
1. 新建分支 `refactor/v2-rust-vue`，按 monorepo 整理目录（保留 `oracle/core/`，清理旧 Go 文件）并将本规范归档至 `docs/`。
2. 初始化 `deploy/docker-compose.yml`（PostgreSQL 18）和 `backend/` Rust Workspace（含 `0001_init.sql` 迁移）。
3. 优先搭建 **MVP-1 + MVP-2（后端核心 API + Linux Docker 内的 Rust 沙箱与判题引擎）**，跑通第一条 C++ 提交与 C Oracle 对比。
