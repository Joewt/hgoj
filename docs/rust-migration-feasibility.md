# HGOJ 迁移 Rust 可行性研究报告

> **2026-11-29 方案更新**：若采用“不保留旧数据 + PostgreSQL + Vue 前后端分离”的新前提，请以 [HGOJ v3 Greenfield 方案](greenfield-rust-postgres-vue-plan.md) 为准（历史 Go 版本已有 v1/v2，Rust 重构版对应产品版本为 HGOJ v3）。本报告的现状盘点（第 2 节）与判题沙箱分析（第 4 节）仍然适用；旧数据/MySQL/服务端模板相关章节仅作历史参考。

> 研究对象：`/Volumes/dev/work/hgoj`（Go Web + C 判题核心）及其部署仓库 `HGOJ-Deploy`（Docker Compose）。
> 结论基于 2026-11-29 的代码、配置、一次 Linux 容器内的最小 POC，以及 crates.io 当前版本快照。

## 0. 摘要

**技术结论：可行。** Web 层用 Rust（axum + sqlx + minijinja）重写是常规工程；判题核心用 Rust 重写同样可行，C 版本用到的 fork/exec、setrlimit、chroot、setuid、ptrace、wait4、/proc 读取，在 Rust 中都有直接、成熟的对应能力。我们在 Linux 容器里用约 120 行 Rust（仅依赖 libc）验证了两件最关键的事：

- `ptrace(PTRACE_TRACEME/PTRACE_SYSCALL/PTRACE_GETREGSET)` 逐系统调用跟踪可正常工作（跟踪 `/bin/true` 得到 55 次 syscall 停点、正常退出）；
- `prctl(PR_SET_NO_NEW_PRIVS)` + `prctl(PR_SET_SECCOMP)` 安装 seccomp-bpf 过滤器可正常工作（拒绝 `getpid` 后返回 -1），**无需 privileged、无需关闭 Docker 默认 seccomp**。

**工程结论：不建议一次性大爆炸重写。** 这个项目的风险不在 Web（约 5.2k 行 Go、58 条路由），而在判题语义：判题结果、时间/内存口径、OI 模式、PE/OLE/RE 判定、12 种语言的白名单，都是“看起来能跑、细看全是隐式约定”的部分。推荐路线是：

1. **先 Rust 化 Web**，复用现有 MySQL 表、静态资源与 C 判题容器；
2. **判题核心先 1:1 复刻 ptrace 版**，用 `OJ_TOTAL/OJ_MOD` 与 C 版按 solution_id 分片并行跑，做差分；
3. 差分稳定后再切 seccomp/landlock 强化，最后下线 C 版。

**工作量（1 名熟悉 Rust 的资深后端，做到功能对等 + 测试 + 灰度上线）：**

| 范围 | 人周 | 说明 |
| --- | ---: | --- |
| 仅 Web（判题保留 C） | 13–17 | 风险低，可独立交付 |
| 仅判题核心（Web 保留 Go） | 16–22 | 风险最高，需 Linux CI + 差分语料 |
| Web + 判题 + 集成/迁移 | 32–44（约 8–11 人月） | 2 人并行约 4–5.5 个月；1 人约 8–11 个月 |
| 最小可用（只做核心页 + 4 种语言） | 17–22 总 | 砍掉导入导出、批量账号、冷门语言 |

若目标只是“换语言”，不建议动判题核心；若目标是**解决 C 判题的安全/可维护性问题、统一技术栈、让部署可复现**，则这个项目适合分阶段迁移。

### 验证范围与限制

- **已做**：逐文件阅读 Web/C 代码与部署配置；统计路由、模板、模型、语言、配置；`go build ./...` 编译验证；在 Linux 容器内做 ptrace/seccomp POC；解析 `HGOJ-Deploy` 的 compose、Dockerfile、judge.conf。
- **未做**：端到端跑起整套系统（需要生产 MySQL 数据、预构建 judge 镜像、测试数据），也没有对 C/Rust 判题结果做运行对照。因此第 4 节的判题结论是**源码级**结论；正式立项前必须用阶段 0 的语料做运行验证。

---

## 1. 结论与建议

### 1.1 技术判断

| 维度 | 判断 | 依据 |
| --- | --- | --- |
| Web 重写 | ✅ 可行、低风险 | 58 条路由、47 个模板、20 个模型，均为常规 CRUD + 模板渲染；Rust 生态齐全 |
| 判题核心重写 | ✅ 可行、高风险 | C 版核心 4,045 行 + 759 行头文件；所需系统调用在 Rust 中均有 1:1 映射；难点是语义与多语言兼容 |
| 数据兼容 | ✅ 可行 | Web 与判题只通过 MySQL 表耦合；保留表结构即可双栈并行 |
| 部署兼容 | ✅ 可行 | 判题容器仍可保持“root 启动 + 子进程降权到 uid 1536”的模型；默认 Docker 权限足够 |
| 多架构 | ⚠️ 需专项 | C 版有 x86_64/i386/arm/aarch64/mips 白名单；Rust 首期建议只保证 x86_64（生产）与 aarch64（开发机/ARM 服务器） |
| 法律许可 | ⚠️ 需确认 | 仓库根是 Apache-2.0，但 `core/` 来自 HUSTOJ，文件头是 GPL-2.0；逐行移植的 Rust 判题核心应按 GPL 处理，或做 clean-room |

### 1.2 推荐路线（分阶段，可回退）

```
阶段 0  基线固化：生产 schema、判题语料、基线指标、可复现构建
阶段 1  Rust Web 灰度：读写分离上线，C 判题不动
阶段 2  Rust 判题 1:1 复刻（ptrace）：影子库差分 + OJ_MOD 分片
阶段 3  Rust 判题全量：seccomp/landlock 强化、队列租约、监控
阶段 4  下线 C 判题与旧镜像，收敛部署
```

每个阶段的退出标准见第 5 节；任何阶段都可以停在“Rust Web + C 判题”这个稳定组合。

### 1.3 三个必须提前接受的事实

1. **判题核心不是“翻译代码”，而是“复刻行为”。** C 版里有大量隐式行为：TL 且 memory=0 时改判 ML、`use_max_time` 下用最大单点时间、Java/Python 的误判修正、OLE 的 2 倍文件阈值、PE 的 token 比较、SPJ 以退出码判定、CE 信息截断 40KB 等。任何一条漏掉都会产生“结果不一样”的投诉。
2. **C 判题的沙箱本身有已知缺陷。** `PTRACE_O_TRACECLONE` 被注释掉，白名单只作用于主线程；多线程程序（Java/Go）可以绕过 syscall 白名单。Rust 版如果继续用 ptrace，会继承这个缺陷；要真正修复，必须上 seccomp（对所有线程生效）。
3. **迁移成本的大头在验证，不在编码。** 判题核心 16–22 人周里，至少 1/3 是语料、差分、边界与回归。没有语料就不要开工。

---

## 2. 现状盘点

### 2.1 技术栈与规模

| 层 | 现状 | 规模/版本 |
| --- | --- | --- |
| Web | Go 1.13 module，beego v2.0.1（adapter 模式） | 48 个 `.go` 文件，5,210 行（含 613 行生成路由、37 行测试） |
| 模板 | Go `html/template` + beego 函数 | 47 个 HTML，约 300KB；14 个独立页面，5 个公共 partial |
| 静态资源 | Bootstrap/Inspinia/jQuery/Ace/layui 等 | 12MB（JS 8.7MB、CSS 1.9MB） |
| 数据 | MySQL（beego ORM，`RunSyncdb` 自动建表） | 20 个模型，约 11 张表真正参与业务 |
| 缓存 | Redis（仅首页 7 日统计） | `redigo` 连接池 |
| 会话 | beego 文件 session + gob | `./data/session`，cookie 名 `hgoj` |
| 认证 | 自定义 MD5 + 全局 salt | 角色 0/1/2（普通/管理员/教师） |
| 判题核心 | HUSTOJ C++（judged + judge_client） | 4,045 行 + 759 行头文件；sim 第三方 7,325 行 |
| 部署 | Docker Compose 六服务 | hgoj / mysql 5.7 / judge / nginx / phpmyadmin / redis |
| 构建验证 | `go build ./...` 通过（Go 1.24 + 隔离缓存） | 说明当前代码可编译，但 `go.mod` 仍标 1.13 |

### 2.2 功能地图

**公开面（游客/普通用户）**

| 功能 | 入口 | 说明 |
| --- | --- | --- |
| 首页 | `/index` | 今日提交/AC、近 7 日折线数据（Redis 缓存）、最新 2 篇文章 |
| 题库/题目 | `/problemset`、`/problem/:id` | 分页；Markdown 描述（前端 `marked`）；样例；语言选择 + Ace 编辑器提交 |
| 提交/状态 | `POST /submit`、`/status` | 写 `solution` + `source_code`；状态分页 |
| 比赛 | `/contest`、`/contest/cid/:id`、`/contest/problem/:id/:cid` | 进度条、题目列表、比赛内提交 |
| 排名 | `/contestrank/cid/:cid` | ACM 罚时：AC 时间 + 错误次数 × 20 分钟；按 AC 数、总时间排序 |
| 个人中心 | `/profile`、`/profile/:uid` | 最近提交、AC 题目、通过率、Gravatar 头像 |
| 注册/登录/登出 | `/reg`、`/login`、`/logout` | 邮箱或用户名登录；图片验证码；XSRF 字段（实际未校验，见 2.6） |
| 文章 | `/article/:artid` | 最新文章/公告 |
| 编译/运行信息 | `/ceinfo/:sid`、`/contest/ceinfo/:sid` | 仅本人或管理员 |

**后台（管理员/教师）**

| 功能 | 入口 | 说明 |
| --- | --- | --- |
| 题目 CRUD/上下架 | `/problem/add`、`/problem/edit/:id`、`/problem/updatestatus` | 时间/内存限制、SPJ 开关、Markdown 描述 |
| 测试数据 | `/problem/fileupload`、`/upload/fileupload/:pid`、`/download/testdata` | zip 上传/下载；解压到 `/home/judge/data/{pid}` |
| 导入/导出 | `/problem/export`、`/problem/inport` | JSON + 数据目录打包；按标题去重 |
| 重判 | `/admin/rejudge` | 按题目/比赛/单提交把 `result` 置 1，等待判题机重新领取 |
| 比赛管理 | `/contest/add`、`/contest/update`、`/contest/updatestatus` | 创建/编辑/上下架；私有赛字段实际被清空 |
| 用户/权限 | `/user/list`、`/admin/user/generate`、`/admin/permissions/*`、`/admin/changepwd` | 批量生成 `前缀_序号` 账号；改角色/密码 |
| 文章管理 | `/admin/art/add`、`/admin/art/list` | 公告/文章 |

**模型存在但未接线（可视为历史遗留/未来功能）**：气球（balloon）、打印（printer）、站内信（mail）、论坛主题（topic）、代码分享（share_code）、在线用户（online）、登录日志（login_log）、独立权限表（privilege）。Rust 重写可先不实现。

### 2.3 Web 请求链路

```
Browser → nginx:80 → hgoj:8086 (beego) → MySQL:3306
                                      → Redis:6379（仅首页统计）
静态资源：beego SetStaticPath("/", "static")，12MB
会话：文件 ./data/session（gob 序列化 models.Users）
日志：logs/app.log（beego file adapter）
定时：每小时清理 ./static/down 与 /home/judge/data/tempzip
```

关键实现：`main.go` 启动/模板函数/session/静态目录；`controllers/base.go:45` 的 `Prepare()` 从 session 恢复用户并注入模板变量；`routers/commentsRouter_controllers.go` 是 beego 根据注解生成的路由表（67 个 method 绑定，58 条唯一路径）。

### 2.4 判题链路（重点）

**Go 不调用判题。** 全仓库只有 `controllers/file.go` 用 `os/exec` 调 `cp`；提交只写数据库。判题是独立容器里的 C 守护进程完成的：

```
POST /submit
  → models.AddSolution：事务插入 solution(result=0) + source_code
  → （无通知）

judge 容器：/usr/bin/judged 每 1s 轮询
  → SELECT solution_id FROM solution
      WHERE language IN (0..11) AND result < 2
      AND MOD(solution_id, OJ_TOTAL)=OJ_MOD
      ORDER BY result, solution_id LIMIT 2*OJ_RUNNING
  → UPDATE solution SET result=2,time=0,memory=0,judgetime=NOW()
      WHERE solution_id=? AND result<2   ← 原子抢占
  → fork/exec /usr/bin/judge_client <sid> <runner_id> /home/judge
      → 读 source_code.problem/user/language/contest_id
      → 读 problem.time_limit/memory_limit/spj
      → 编译（gcc/g++/fpc/javac/ruby -c/...）
      → 对每个 {case}.in：fork，子进程 chroot+setuid(1536)+rlimit+ptrace(TRACEME)+exec
      → 父进程 ptrace 逐 syscall 计数（okcalls*.h 白名单）、wait4 计 CPU、/proc VmPeak 或 page fault 计内存
      → 比较输出（compare/compare_zoj，PE 检测）或执行 spj 二进制
      → 回写 solution/compileinfo/runtimeinfo/sim
      → 更新 users.solved/submit、problem.accepted、contest_problem.c_accepted/c_submit
```

关键文件：

- 守护进程：[`core/core/judged/judged.cc:503`](../core/core/judged/judged.cc#L503)（work 循环）、[`core/core/judged/judged.cc:460`](../core/core/judged/judged.cc#L460)（checkout）；
- 单题执行：[`core/core/judge_client/judge_client.cc:2955`](../core/core/judge_client/judge_client.cc#L2955)（main）；
- 编译：[`core/core/judge_client/judge_client.cc:1187`](../core/core/judge_client/judge_client.cc#L1187)；
- 运行/降权：[`core/core/judge_client/judge_client.cc:2175`](../core/core/judge_client/judge_client.cc#L2175)；
- 跟踪/计量：[`core/core/judge_client/judge_client.cc:2537`](../core/core/judge_client/judge_client.cc#L2537)；
- 比较：[`core/core/judge_client/judge_client.cc:713`](../core/core/judge_client/judge_client.cc#L713)；
- SPJ：[`core/core/judge_client/judge_client.cc:2388`](../core/core/judge_client/judge_client.cc#L2388)；
- 回写：[`core/core/judge_client/judge_client.cc:798`](../core/core/judge_client/judge_client.cc#L798)、[`:1080`](../core/core/judge_client/judge_client.cc#L1080)、[`:1128`](../core/core/judge_client/judge_client.cc#L1128)。

### 2.5 数据、配置与部署

**表（由 beego ORM 自动创建，仓库没有完整 schema）**：`users`、`problem`、`solution`、`source_code`、`compileinfo`、`runtimeinfo`、`sim`、`custominput`、`contest`、`contest_problem`、`news`，以及未使用的 `balloon`、`printer`、`mail`、`topic`、`share_code`、`online`、`login_log`、`privilege`。

**表结构是迁移的第一号未知数**：仓库里 `conf/app.conf.dev` 只有连接信息，部署仓库的 `mysql/init/schema.sql` 只有 `CREATE DATABASE`；具体列类型、索引、字符集是 `models/models.go:43` 的 `RunSyncdb` 在首次启动时生成的。迁移前必须从生产库 `mysqldump --no-data` 固化。

**判题配置**（部署仓库 `judge/conf/judge.conf` 实际值）：

| 配置 | 值 | 含义 |
| --- | --- | --- |
| `OJ_RUNNING` | 1 | 同时最多 1 个判题进程 |
| `OJ_SLEEP_TIME` | 1 | 轮询间隔 1s |
| `OJ_TOTAL` / `OJ_MOD` | 1 / 0 | 单机；可扩展为多机分片 |
| `OJ_OI_MODE` | 1 | OI 模式：跑完所有点、算 pass_rate |
| `OJ_SHM_RUN` | 1 | 工作目录放 `/dev/shm` |
| `OJ_USE_MAX_TIME` | 1 | `time` 取最大单点，而非总和 |
| `OJ_COMPILE_CHROOT` | 0 | 编译不做 chroot（无 mount 需求） |
| `OJ_SIM_ENABLE` | 0 | 查重关闭 |
| `OJ_LANG_SET` | 0..11 | C/C++/Pascal/Java/Ruby/Bash/Python/PHP/Perl/C#/ObjC/FreeBasic |
| `OJ_JAVA_*` | +2s/+64MB，-Xms64M/-Xmx128M | Java 宽限 |
| `OJ_CPU_COMPENSATION` | 1.00 | CPU 时间系数 |

**部署形态**：`hgoj`（构建时从 Gitee 克隆，监听 8086）、`mysql:5.7`、`judge`（预构建镜像，`CMD judged && tail -f /dev/null`）、`nginx`、`phpmyadmin`、`redis`。判题与 Web 通过共享卷 `/home/judge/data` 和 MySQL 交互；judge 容器没有 `privileged`，也没有额外 capabilities。

### 2.6 现有代码的问题、坑与安全发现

这些不是“顺手吐槽”，而是迁移时必须显式决策的点：**保持兼容，还是借机修掉**。

| # | 发现 | 位置 | 迁移影响 |
| --- | --- | --- | --- |
| 1 | **密码是“非标准 MD5”**：逐字节 `FormatInt(v,16)` 不补零，哈希长度 0–32 可变，与标准 MD5 hex 不同 | [`tools/tool.go:112`](../tools/tool.go#L112) | Rust 必须复刻该编码，否则所有老用户无法登录；建议同时引入新哈希并在登录时升级 |
| 2 | **Zip Slip**：`dest + file.Name` 未做路径校验 | [`tools/tool.go:195`](../tools/tool.go#L195) | Rust 用 `zip` + `enclosed_name()`；老数据导入需兼容但必须修 |
| 3 | **XSRF 实际未启用**：模板生成 `_xsrf`，但 `WebConfig.EnableXSRF` 默认 false 且从未开启，路由层不会校验 | `main.go`、`controllers/*` | Rust 应真正实现 CSRF；前端字段名保持 `_xsrf` |
| 4 | **Redis 缓存 TTL 写法错误**：`HSET key field value EX 3600` 把 `EX` 当字段写入，没有过期；按天 key 掩盖了问题 | [`controllers/index.go:110`](../controllers/index.go#L110) | Rust 用 `SET ... EX` 或 `HSET` + `EXPIRE`，语义修正 |
| 5 | **判题无租约/超时回收**：checkout 置 2 后若 judge 崩溃，该提交永久卡在“编译中” | [`core/core/judged/judged.cc:460`](../core/core/judged/judged.cc#L460) | Rust 可用 `judgetime` 做租约回收；或加 `judge_attempt` 字段（需协调 C 版下线） |
| 6 | **ptrace 多线程绕过**：`PTRACE_O_TRACECLONE` 被注释，白名单只管主线程 | [`core/core/judge_client/judge_client.cc:2559`](../core/core/judge_client/judge_client.cc#L2559) | Rust 版要么继承（兼容优先），要么上 seccomp（安全优先） |
| 7 | **`problem.submit` 从不更新**：判题只更新 `accepted`，前端却展示 `submit` | [`core/core/judge_client/judge_client.cc:1128`](../core/core/judge_client/judge_client.cc#L1128) | Rust 可顺手修正；但会让历史统计数据“突然变化” |
| 8 | **提交代码事务写法怪异**：`scid != 0` 回滚，依赖 beego 对非自增主键 Insert 返回 0 的行为 | [`models/solution.go:349`](../models/solution.go#L349) | Rust 用显式事务 + `rows_affected`，行为等价即可 |
| 9 | **个人页时间/内存查询可能取错行**：`All(&data)` 传入单结构而非切片 | [`models/solution.go`](../models/solution.go) | Rust 用 `ORDER BY ... LIMIT 1` 明确语义 |
| 10 | **比赛创建忽略 `role`/`limituser`，密码被清空**；更新时已删除的题目不会移除 | [`models/contest.go`](../models/contest.go) | 功能对等时保持现状；修则属于产品变更 |
| 11 | **排名计算 O(用户 × 题目 × 提交)**，大赛会卡 | [`controllers/contest.go:494`](../controllers/contest.go#L494) | Rust 可用一次 SQL 聚合或 Redis 缓存，性能显著改善 |
| 12 | **存储型 XSS 风险**：`marked({{.problem.Description}})`，前端 `sanitize:false` | [`views/problems.html:239`](../views/problems.html#L239) | 迁移时加 HTML sanitizer 或限制 Markdown 原始 HTML |
| 13 | **MySQL 5.7 已 EOL**；字符集 `utf8`（非 utf8mb4）；部署把 `max_connections` 调到 2000，Go 也开 2000 连接池，连接数上限被当成并发银弹，内存与调度压力大 | [`models/models.go`](../models/models.go)、部署仓库 | 迁移是升级 MySQL 8 的好窗口，但要单独评估 |
| 14 | **判题镜像不可复现**：`judge/Dockerfile` 基于阿里云私有 registry 的 `judge:v1`；Web 镜像从 Gitee 克隆 | 部署仓库 | 迁移应把 Dockerfile、依赖、语料都收进仓库 |
| 15 | **几乎无测试**：只有 `user_test.go` 依赖 `data.xlsx` | 仓库根 | 迁移前先补“判题黄金语料 + 路由冒烟” |
| 16 | **许可证不一致**：根 LICENSE 是 Apache-2.0，`core/` 文件头是 GPL-2.0 | `LICENSE`、`core/core/*` | Rust 判题核心建议保持 GPL-2.0，或做 clean-room 并法务确认 |

---

## 3. Rust 目标架构与选型

### 3.1 工作区布局

```
hgoj-rs/
├── Cargo.toml                 # workspace
├── crates/
│   ├── hgoj-web/              # axum 二进制：路由、模板、会话、上传、后台
│   ├── hgoj-judge/            # judged 兼容守护进程 + 单题调度
│   ├── hgoj-sandbox/          # fork/exec、rlimit、chroot/setuid、ptrace/seccomp/landlock、计量
│   ├── hgoj-db/               # sqlx 实体与查询（web/judge 共用）
│   └── hgoj-domain/           # 结果码、语言表、比赛计分、配置解析
├── templates/                 # 从 views/ 迁移（minijinja）
├── static/                    # 原样复用 12MB 资源
├── migrations/                # 生产 schema 基线 + 增量索引
├── docker/                    # web/judge 多阶段构建
└── tests/                     # 路由冒烟、判题黄金语料、差分测试
```

两个二进制：`hgoj-web`（监听 8086，替换 beego）与 `hgoj-judged`（替换 `/usr/bin/judged`，可直接复用同一份 `judge.conf`）。判题核心不再拆成 `judged` + `judge_client` 两个进程，而是一个守护进程 + 内部沙箱模块；也可以用隐藏子命令 `hgoj-judged run <sid> <runner>` 保持“一题一进程”的隔离与可观测性。

目标运行形态：

```
Browser → nginx:80 → hgoj-web:8086 (axum) → MySQL:3306
                                          → Redis:6379（session/统计/可选队列）

hgoj-judged (Rust) ⇄ MySQL/Redis
  └─ hgoj-sandbox → fork/exec → 编译器 / 选手程序（ptrace/seccomp/landlock）
共享卷：/home/judge/data（测试数据、spj、工作目录）
```

### 3.2 Web 层选型

| 能力 | 选型 | 说明 |
| --- | --- | --- |
| HTTP/异步 | `axum 0.8.9` + `tokio 1.54.1` + `tower-http` | 主流、生态完整；路由/提取器/中间件清晰 |
| 数据库 | `sqlx 0.9.1`（MySQL 8）；MySQL 5.7 用 `sqlx 0.8.6` 或 `mysql_async` | 异步、参数化、运行时 `query_as`；`query!` 需 `DATABASE_URL` 或离线 `.sqlx`；**0.9 官方不支持 5.7，CI 也不测** |
| 模板 | `minijinja 3.1.0`（推荐）或 `askama 0.16.1` | minijinja 运行时可加载、便于逐页对照迁移；askama 编译期检查但改模板要重编译 |
| 会话 | `tower-sessions 0.15` + Redis store | 复用已部署 Redis；单实例也可用 MemoryStore；cookie 名可保持 `hgoj`；登录后轮换 session id；切换后旧 session 失效（需公告） |
| 认证 | 自定义中间件 + 角色检查 | 只需 3 种角色，`axum-login 0.19` 偏重；保留 legacy MD5 校验并支持升级哈希 |
| CSRF | 自实现 token（session + `_xsrf` 字段/头） | 现有 XSRF 实际未校验；新实现要真正校验 POST/PUT/DELETE |
| 验证码 | `captcha` crate（PNG） | 生成 4 位数字/字母；UUID 作 `captcha_id`、答案存 session 并设 5 分钟 TTL；字段保持 `captcha_id`/`captcha`，模板函数输出 `<img>` |
| Redis | `redis 1.8.3` | 首页统计用 `SETEX`；后续可做排行榜缓存/队列 |
| 上传/压缩 | `axum` multipart + `zip 9.9.0` | 显式 body limit；解压用 `enclosed_name()` 防 Zip Slip |
| Excel | `calamine 0.38`（可选） | 仅历史测试脚本用；正式后台没有 Excel 导入 |
| 密码 | `md-5 0.11` | **必须按旧编码输出**（逐字节 hex 不补零），并加兼容测试向量 |
| 日志 | `tracing 0.1` + `tracing-appender` | 按天滚动，替代 beego file logger |
| 配置 | 自写 INI/`config` crate | 读取 `conf/app.conf` 同名 key，环境变量覆盖 |
| 错误页 | 401/404/500 模板 + JSON `{code,msg,action}` | 注意：现有 JSON 错误实际以 HTTP 200 返回（先写响应再 Abort），前端 `$.post` 只认 success；迁移不要“顺手”改成 4xx/5xx，否则前端全部失效 |

**MySQL 版本是 Web 选型的硬约束。** sqlx 0.9 的官方支持矩阵不含 MySQL 5.7，CI 也不测；协议上大概率能连，但类型推断/排序规则没有保证。若必须保留 5.7：优先 `sqlx 0.8.6`（其 CI 仍测 5.7），或改用 `mysql_async`；最稳的是借迁移升到 MySQL 8。

**选择 minijinja 的理由**：47 个模板里大量 `{{if}}`/`{{range}}`/`{{template}}`/自定义函数（约 500 处动作语法、66 处 include），Go 模板语法与 Jinja 相似但不等价。minijinja 允许运行时加载、改一个模板不用重编译，适合“逐页迁移 + 浏览器对照”的过程；askama 编译期更安全，但需要为 47 个页面建类型化上下文，且模板函数不能查库（现有 `uidToUname` 会在渲染期查库，必须改成预取）。

**不建议**直接引入完整 Web 框架（如 Loco/leptos SSR）：这个项目是传统服务端渲染 + jQuery，用 axum + 模板最贴近现状，迁移面最小。

### 3.3 判题核心选型

| 能力 | 方案 | 说明 |
| --- | --- | --- |
| 进程/降权 | `nix 0.32.0`（fork/chroot/setuid/setrlimit）+ `libc 0.2` | nix 覆盖大部分；`wait4` 需 `libc::wait4`（nix 0.32 只提供 waitpid/wait/waitid） |
| 跟踪 | `ptrace`（nix）+ `PTRACE_GETREGSET/GETREGS` | x86_64 用 `PTRACE_GETREGS` 取 `orig_rax`；aarch64 用 `PTRACE_GETREGSET(NT_PRSTATUS)` 取 `x8` |
| 强制隔离 | `seccompiler 0.5.0`（可选） | 生成 BPF 白名单；只能 allow/deny，不能按次计数；对全部线程生效，能修复 ptrace 的主线程绕过 |
| 文件隔离 | `landlock 0.4.8`（推荐加） | 默认 Docker 放行 `landlock_*`，无需特权；比 cgroup/namespace 现实 |
| cgroup | `cgroups-rs 0.5.1`（暂不用） | 当前容器 `/sys/fs/cgroup` 只读，写不进去；无法作为内存限制手段 |
| namespace | 暂不用 | 默认容器无 `CAP_SYS_ADMIN`，`clone3` 直接 EPERM；user/mount/pid ns 走不通 |
| 数据库 | 与 Web 共用 `sqlx` | 保持 `judge.conf` 的 host/user/password/db 配置 |
| 并发 | `tokio` + `spawn_blocking` + 信号量 | fork/ptrace/wait4 都是阻塞调用，一题一个 blocking 任务；`OJ_RUNNING` 控制并发 |

**一个必须注意的坑：`std::process::Command` 的执行顺序。** Rust 标准库在子进程中先 `setgid/setuid`，再 `chroot`，最后执行 `pre_exec` 闭包；如果同时用 `Command::uid(1536)` 和 `pre_exec(|| chroot(...))`，会先降权再 chroot，得到 EPERM。正确做法是在**同一个 `pre_exec` 里先 chroot、再 setgid/setuid**，或者干脆自己 `fork` + `execve`。`pre_exec` 还要求只调用 async-signal-safe 函数，不能分配内存、不能 println。

### 3.4 数据与队列

- **阶段 1–2 保持 MySQL 轮询**：与 C 版完全相同的 `SELECT ... result<2 ... MOD(...)` 与原子 `UPDATE ... WHERE result<2`，不改表结构即可双栈并行。
- **索引**：至少补 `solution(result, language, solution_id)`、`solution(contest_id, solution_id)`、`solution(user_id, problem_id, result)`、`problem(defunct)`、`contest(defunct, start_time)`；先在生产 `EXPLAIN` 验证再加。
- **阶段 3 可选 Redis 队列**：Web 提交后 `LPUSH`，判题 `BRPOP`，把轮询延迟从 1s 降到毫秒级；同时保留 DB 兜底扫描，防止消息丢失。
- **租约**：Rust 判题可用 `judgetime` 作为领取时间，启动时/定期回收“result=2 且超过 N 分钟”的提交；这一步会改变 C 版行为，放在 C 下线后做。
- **计数器**：保持 C 版 SQL 语义（`users.solved/submit`、`problem.accepted`、`contest_problem.c_accepted/c_submit`），修复 `problem.submit` 属于产品决策，建议单独开关。

### 3.5 兼容层清单

迁移不是“重写一遍功能”，而是“重写实现 + 保留契约”。必须写兼容测试的契约：

1. **密码编码**：`legacy_md5(salt + pwd + salt)`，每字节按十六进制输出且不补零；用至少 20 组线上样本做测试向量（不落库，脱敏）。
2. **JSON 响应**：`{code,msg,action}`；成功 `code=0`；多数错误 HTTP 200；`Abort("500")` 后的状态以实际抓包为准。
3. **分页**：`PageCal`/`PageRangeCal` 的 `pagePrev/pageNext` 边界（0/1 基混用）要逐页对照。
4. **模板变量**：`menu`、`islogin`、`isadmin`、`isteacher`、`User`、`Path`、`AvatarURL` 等全局变量；`get_res`/`get_res_class`/`menu_eq`/`Language_map`/`ParseTime` 等函数。
5. **验证码**：`create_captcha` 输出、`captcha_id`/`captcha` 字段、`/captcha/` 路由。
6. **上传**：字段名 `file`、返回 `{key, filename}`、临时目录 `{ojdata}/tempzip`；下载 `/static/down/...`。
7. **URL**：58 条路径必须逐一保留（附录 A），包括 `/contest/status/cid/:cid/:page` 这类多段路径。

---

## 4. 判题核心 C → Rust 深度分析

### 4.1 必须复刻的行为（按重要性排序）

| 行为 | C 版实现 | Rust 要求 |
| --- | --- | --- |
| 结果码 | 0 PD/1 PR/2 CI/3 RJ/4 AC/5 PE/6 WA/7 TLE/8 MLE/9 OLE/10 RE/11 CE/12 CO/13 TR | 枚举 + 与 `JUDGERES` 中文映射一致 |
| 抢占 | `UPDATE result=2 WHERE result<2` | 同一 SQL；失败则跳过 |
| 编译 | 12 种命令表；`RLIMIT_CPU/FSIZE/AS`；可选 chroot；`ce.txt` | 保持命令、工作目录、`Main.*` 文件名、`ce.txt` 语义 |
| 运行 | 子进程 `chroot`、`setgid/setuid(1536)`、`RLIMIT_*`、`alarm`、`ptrace(TRACEME)`、`exec` | 顺序与限制一致；`setgroups(0)` 可加 |
| syscall 白名单 | 每语言一份数组；计数到 `HOJ_MAX_LIMIT`；超限 RE | 数组可直接移植；建议去掉 `% CALL_ARRAY_SIZE`，改为按真实 syscall 号索引 |
| CPU 时间 | `wait4` 的 `ru_utime+ru_stime`，乘 `cpu_compensation` | `libc::wait4` 取最终 rusage；同样乘系数 |
| 内存 | 一般读 `VmPeak`；Java/PHP/C#/Clang/Node/Go/Octave 用 `ru_minflt*page_size` | 同策略；注意容器内 `VmPeak` 含运行时预留，MLE 口径会与 cgroup 方案不同 |
| TLE | `RLIMIT_CPU` + `alarm(1+time_lmt)` + 信号解释 | 一致；`SIGXCPU/SIGKILL/SIGALRM` 映射 TLE |
| OLE | `user.out > 2*outfile_size+1024` 时杀 | 一致；SPJ 题不启用 |
| RE | 非白名单 syscall、非零退出、致命信号；stderr 写入 `error.out` | 一致；`runtimeinfo` 前 40KB |
| PE | 先按空白 token 全等，再逐行比较（忽略行尾空白） | 直接移植 `compare_zoj`；逐字符状态机可用 Rust 重写 |
| SPJ | fork，降权，`RLIMIT_CPU/FSIZE`，执行 `{data}/{pid}/spj infile outfile userfile`，退出码 0=AC | 一致；spj 二进制仍是外部 C/C++ |
| OI 模式 | 跑完所有点，`pass_rate`，最终结果取“最差” | 一致；循环条件、失败继续跑的行为要对齐 |
| `use_max_time` | `time = max(单点)`，否则总和 | 一致（部署为 1） |
| 自定义输入 | `p_id=0`，读 `custominput.input_text`，结果 `TR`，`user.out` 写 `runtimeinfo` | 一致 |
| Java/Python 修正 | grep `Exception`/`OutOfMemoryError`/`MemoryError` 改判 | 一致（或在新版本中显式声明行为变更） |
| 计数器 | `users.solved/submit`、`problem.accepted`、`contest_problem.*` | 一致；`problem.submit` 是否修由产品决定 |
| 查重 | `sim.sh` + `sim_*`；`sim` 表 | 部署已禁用，可先不实现；保留接口开关 |
| 工作目录 | `/home/judge/run{id}` 或 `/dev/shm/hustoj/...`，启动时清理 | 一致；注意 Docker 默认 `/dev/shm` 仅 64MB |

### 4.2 C 函数 → Rust 模块映射

| C 函数 | Rust 位置 | 备注 |
| --- | --- | --- |
| `judged::work/check_out/run_client` | `hgoj-judge::daemon` | 轮询、抢占、并发、回收 |
| `judge_client::main` | `hgoj-judge::job::run` | 单题状态机 |
| `compile` | `hgoj-sandbox::compile` | `Command` + `pre_exec` rlimit/chroot/uid；捕获 `ce.txt` |
| `run_solution` | `hgoj-sandbox::run` | 手动 `fork` + `execve`；fd 重定向、rlimit、chroot、setuid |
| `watch_solution` | `hgoj-sandbox::monitor` | `libc::wait4(__WALL)`；ptrace 循环；内存/时间 |
| `init_syscalls_limits` + `okcalls*.h` | `hgoj-sandbox::syscalls` | 按 `cfg(target_arch)` 选择表；build.rs 可从 C 头生成 |
| `compare_zoj` | `hgoj-judge::compare` | 纯函数，最容易做 fuzz |
| `special_judge` | `hgoj-judge::spj` | 子进程 + 退出码 |
| `update_solution/update_user/update_problem` | `hgoj-db::judge` | 参数化 SQL，事务边界 |
| `get_sim` | `hgoj-judge::sim`（可选） | 禁用状态下返回 0 |
| `clean_workdir/mk_shm_workdir` | `hgoj-judge::workdir` | 递归删除、防符号链接逃逸 |

### 4.3 沙箱方案对比（结合当前 Docker 环境）

| 方案 | 能力 | 当前容器可用性 | 结论 |
| --- | --- | --- | --- |
| ptrace 逐 syscall | 计数、拦截、RE | ✅ 默认 Docker 放行 ptrace；trace 自己的子进程不需要 CAP_SYS_PTRACE | **一期采用**，保证与 C 版行为一致 |
| seccomp-bpf | 全线程强制、零 stop、性能好 | ✅ 无需特权（`no_new_privs` + `prctl`）；默认 profile 放行 | **二期采用**，修复线程绕过；不能按次计数 |
| landlock | 文件系统最小权限 | ✅ 默认放行 `landlock_*` | **建议二期加**，替代/补强 chroot |
| cgroup v2 | 精确内存/CPU | ❌ `/sys/fs/cgroup` 只读，无委派 | 不可用；别把 MLE 精确性押在它上面 |
| user/mount/pid ns | 强隔离 | ❌ 无 `CAP_SYS_ADMIN`；`clone3` 直接 EPERM | 不可用 |
| 独立容器/VM per submission | 最强 | 成本高、延迟大 | 不适合本项目的 1s 级判题 |

**结论**：一期用 ptrace 复刻（兼容优先），二期用 seccomp（全线程白名单）+ landlock（文件白名单）+ 去掉不必要的能力；不要为了“更现代”在一期就换 seccomp，否则结果口径会和 C 版对不上，差分测试失去意义。

**先例**：go-judge / Hydro 依赖 cgroup v2 + namespace + seccomp（需要特权）；Judge0 用 isolate（ns + cgroup + libseccomp）；DOMjudge 的 runguard 只做 setuid + rlimit + libcgroup；Rustbox 是 Rust 实现的商业沙箱（ns + cgroup + seccomp）。Rust 目前没有可直接照搬的成熟开源判题沙箱，但各层积木齐全。

### 4.4 运行环境与权限

| 项 | 现状 | Rust 版要求 |
| --- | --- | --- |
| 容器 | judge 容器 root 启动，`CMD judged` | 相同；启动时检查 `uid=0`、`judge` 用户存在 |
| 子进程 | `chroot` + `setuid(1536)` | 相同；建议补 `setgroups(0)`、`prctl(PR_SET_NO_NEW_PRIVS)` |
| 能力 | 默认 caps（含 SETUID/SYS_CHROOT） | 相同；不需要 privileged |
| 编译 chroot | 配置 0，不启用 | 保持一致；启用时需要 mount，当前容器无 CAP_SYS_ADMIN，实际不可用 |
| 工作目录 | `/dev/shm`（64MB）或 `/home/judge/run*` | 建议默认 `/home/judge/run*`，`/dev/shm` 作为可选项 |
| 测试数据 | `/home/judge/data/{pid}/{case}.in/.out` + `spj` | 相同；路径必须做 `..` 与符号链接校验 |
| 网络 | 靠 syscall 白名单阻止 socket | 二期用 seccomp 直接拒绝 socket/connect；或 judge 容器 `--network none` |
| 架构 | x86_64/i386/arm/aarch64/mips | 首期 x86_64 + aarch64；其它架构显式报“不支持”而不是误判 |

### 4.5 安全改进（Rust 版应做，但要分阶段）

1. **seccomp 全线程白名单**：修复 `PTRACE_O_TRACECLONE` 未开启导致的多线程逃逸；注意 JVM/CPython 白名单很长，要按语言维护并用真实程序回归。
2. **拒绝 `clone3` 的兼容问题**：默认容器里 `clone3` 返回 EPERM（不是 ENOSYS），一些新运行时（glibc/JVM/Go）会直接失败；Rust 编译器/运行时要测，必要时降级到 `clone` 或在镜像里固定旧运行时。
3. **landlock**：限制选手程序只能读工作目录、`/usr`、`/lib`、`/etc/ld.so.cache` 等；写只允许工作目录与 `/tmp`。
4. **去掉 `system()` 与 `sprintf`**：C 版用 shell 拼命令，测试数据文件名中的引号有注入风险；Rust 用 `Command`/`fs` API，路径参数化。
5. **路径与符号链接**：工作目录、测试数据、sim 软链接都要 `O_NOFOLLOW`/canonicalize 校验，防止选手通过 symlink 读写宿主。
6. **崩溃/卡死回收**：租约 + 启动清理 + 子进程组 kill（`setsid` + `killpg`），避免 fork 炸弹残留。
7. **资源上限**：`RLIMIT_NPROC/NOFILE/CORE=0`；容器 `pids_limit`；输出文件上限。

### 4.6 差分测试矩阵（必须做）

| 维度 | 取值 |
| --- | --- |
| 语言 | 至少 C、C++、Java、Python；完整覆盖 0–11 |
| 结果 | AC、WA、PE、TLE、MLE、OLE、RE、CE、OI 部分分、自定义输入 TR |
| 输入形态 | 空输出、超大输出、CRLF、行尾空格、Unicode、二进制、缺 `.out` |
| 特殊题 | SPJ 通过/拒绝/崩溃；多测试点；`use_max_time` |
| 恶意程序 | fork 炸弹、sleep、socket、读 `/etc/passwd`、写工作目录外、kill 父进程、线程内违规 syscall |
| 统计口径 | 同一提交分别跑 C/Rust，比较 result、time（容差）、memory（容差）、pass_rate、CE/RE 文本 |

容差建议：结果码必须完全一致；`time` 允许 ±10% 或 ±10ms（取大者）；`memory` 允许 ±5%（两者都用 VmPeak 时）；边界 TLE/MLE 样本单独标注，不纳入“必须一致”的硬指标。

---

## 5. 迁移路线（可回退）

> 以下阶段工期按 2 人并行估算；1 人串行约为 1.8–2 倍。工作量口径见第 6 节。

### 阶段 0：基线固化（1–2 周）

| 工作 | 产出 |
| --- | --- |
| 从生产库导出 `mysqldump --no-data` + 脱敏样本 | `migrations/0001_baseline.sql`、ER 说明 |
| 固化判题镜像 | 把 `/usr/bin/judged`、`judge_client`、编译器版本、`judge.conf`、`java0.policy` 收进仓库 Dockerfile |
| 建黄金语料 | `tests/corpus/{lang}/{result}/`：源码、题目配置、测试数据、期望结果 |
| 采基线 | 近 7 日提交量、P50/P95 判题时延、结果分布、TLE/MLE 比例、CE 文本样例 |
| 路由冒烟 | 58 条路径 × 游客/用户/教师/管理员四种身份 |

**退出标准**：一台干净 Linux 机器用仓库内 compose 能跑起当前系统，并通过语料与冒烟；生产 schema 已入库。

### 阶段 1：Rust Web 影子与切换（4–6 周）

1. 脚手架：配置、日志、DB 池、迁移、静态资源、错误页。
2. 认证：legacy MD5 校验、session、CSRF、验证码、角色中间件。
3. 页面：先公开页（首页/题库/题目/状态/比赛/排名/个人/文章），再后台（题目/比赛/用户/文章/重判）。
4. 上传/导入导出：zip、JSON、临时目录、清理任务。
5. 影子对比：同一数据库副本，用脚本抓取 C/Rust 页面文本与 JSON，逐项 diff；关键流程用浏览器手工验收。
6. 切换：维护窗口（30 分钟）内切 nginx upstream；旧二进制保留 1 周可回滚。

**退出标准**：58 路由冒烟全过；登录/提交/后台 CRUD/上传/导入导出人工验收；页面 p95 不劣于 Go；回滚演练 < 5 分钟。

### 阶段 2：Rust 判题 1:1 复刻（5–8 周）

1. `hgoj-sandbox`：fork/exec、rlimit、chroot、setuid、ptrace、wait4、VmPeak/page fault。
2. `hgoj-judge`：编译表、比较器、SPJ、OI、`use_max_time`、自定义输入、CE/RE/diff 回写。
3. 差分：复制生产库到 staging，同一批提交分别用 C 与 Rust 跑（各自副本），比较结果码、时间、内存、`pass_rate`、CE/RE 文本。
4. 分片：`OJ_TOTAL=2`，C 用 `OJ_MOD=0`、Rust 用 `OJ_MOD=1`；观察 2 周。
5. 回滚：保持 C 镜像与配置，异常时把 `OJ_TOTAL` 改回 1、`OJ_MOD=0`。

**退出标准**：语料结果码一致率 ≥ 99.5%（边界样本单列）；分片 2 周无 P1；无卡在 `result=2` 的提交；性能不劣于 C + 10%。

### 阶段 3：全量与强化（3–5 周）

1. Rust 判题 100%，加租约回收、启动清理、子进程组 kill。
2. seccomp 全线程白名单 + landlock 文件白名单；按语言回归。
3. 指标：队列长度、判题时延、各结果占比、卡单数、沙箱拒绝次数；日志结构化。
4. 压测：50 并发提交、1 万条历史数据、DB 断连/磁盘满/judge 被 kill 的故障注入。

**退出标准**：7 天稳定；无卡单；恶意程序测试全部被拦截；OOM/fork 炸弹不影响宿主。

### 阶段 4：下线 C 与收敛（1–2 周）

- 删除 `core/`、旧 judge 镜像、Gitee 构建依赖；统一 `docker/` 多阶段构建；更新 README/部署文档。
- 可选：MySQL 5.7 → 8.0（单独窗口，先做兼容测试）；`utf8` → `utf8mb4`。

**退出标准**：单仓库可复现构建；新人按 README 30 分钟跑起来；旧镜像不再被引用。

---

## 6. 工作量与排期

假设：1 名熟悉 Rust、能读 C 的后端；不包含 UI 改版、新功能、MySQL 大版本升级；包含测试与灰度。

| 模块 | 工作 | 人周 |
| --- | --- | ---: |
| Web 骨架 | 配置/日志/DB/迁移/静态/错误页 | 2 |
| Web 认证 | session/CSRF/captcha/角色/密码兼容 | 2 |
| Web 公开页 | 首页/题库/题目/状态/比赛/排名/个人/文章 | 4–5 |
| Web 后台 | 题目/比赛/用户/权限/文章/重判 | 5–6 |
| Web 文件 | 上传/下载/导入导出/清理 | 2–3 |
| Web 基础设施 | Redis 统计/定时/监控 | 1 |
| Web 测试/灰度 | 冒烟/影子/浏览器验收 | 3 |
| **Web 小计** | | **13–17** |
| 判题守护 | 配置/轮询/抢占/并发/回写 | 2 |
| 编译 | 12 种语言命令与 rlimit | 2 |
| 沙箱 | fork/exec/chroot/setuid/rlimit/ptrace/wait4 | 4 |
| 语义 | compare/SPJ/OI/use_max_time/CE/RE/custom | 2 |
| syscall 表 | 多架构白名单移植与校验 | 2 |
| 强化 | seccomp/landlock/租约/回收 | 3 |
| 判题测试 | 语料/差分/恶意程序/压测 | 4 |
| **判题小计** | | **16–22** |
| 集成/迁移 | compose/nginx/灰度/回滚/文档 | 3–5 |
| **合计** | | **32–44（约 8–11 人月）** |

**排期场景**

| 人力 | 日历时间 | 说明 |
| --- | --- | --- |
| 1 人全职 | 8–11 个月 | Web 与判题串行，风险最低但最慢 |
| 2 人（Web + 判题并行） | 4–5.5 个月 | 推荐；阶段 0 与语料共享 |
| 3 人（+ 测试/运维） | 3–4 个月 | 需要更强的接口约定与代码评审 |
| 只换 Web（保留 C 判题） | 3–4 个月（1 人） | 风险最低的起点 |
| 最小可用（核心页 + 4 语言） | 4–5 个月（1 人） | 砍掉导入导出、批量账号、冷门语言 |

> Web 侧独立估算（另一份调研）：58 路由/67 绑定/47 模板约 **15–17 人周**（P50），与本表 13–17 一致；模板上下文与副作用函数 2.5–3 周、比赛排名/罚时 1.5–2 周、兼容与数据面约 2 周。

**最容易被低估的三件事**：① 判题边界样本（TLE/MLE/OLE/PE）与语言运行时差异；② 模板里隐藏的 JS 契约（HTTP 200 + `code` 字段、`marked` 的 XSS 语义）；③ 双栈期间的运维与数据一致性。

---

## 7. 风险登记

| 风险 | 概率 | 影响 | 缓解 |
| --- | --- | --- | --- |
| 判题语义与 C 版不一致 | 高 | 高 | 阶段 0 语料；影子差分；`OJ_MOD` 分片；一键回滚 |
| 沙箱权限/内核差异导致跑不起来 | 中 | 高 | Linux CI；固定镜像与内核；POC 先行；记录 caps/seccomp 依赖 |
| 多线程/新 syscall（clone3/io_uring/rseq）误判 | 高 | 中 | 一期 ptrace 兼容；二期 seccomp 按语言回归；镜像固定运行时版本 |
| 时间/内存口径差异导致 TLE/MLE 争议 | 高 | 中 | 明确容差；同策略测量；边界样本人工复核；文档说明 |
| 生产 schema 与模型不一致 | 中 | 高 | `mysqldump` 基线；只做增量迁移；上线前对比 `SHOW CREATE TABLE` |
| 密码/会话不兼容 | 中 | 高 | legacy MD5 测试向量；切换公告；保留旧登录校验一个版本 |
| 双栈期间队列/数据错乱 | 高 | 中 | 原子 checkout；分片；监控卡单；回滚开关 |
| 判题镜像不可复现 | 中 | 高 | 阶段 0 重建 Dockerfile；锁定编译器版本；镜像入库 |
| MySQL 5.7 EOL / sqlx 兼容 | 中 | 中 | sqlx 0.9 官方不支持 5.7；保留 5.7 则选 `sqlx 0.8.6` 或 `mysql_async` 并自测；最优路径是升 MySQL 8.0（单独窗口） |
| 许可证问题 | 低 | 中 | 判题 crate 保持 GPL-2.0 或 clean-room；法务确认 |
| 团队 Rust 经验不足 | 中 | 中 | 先用 2 周 POC 评估；Web 与判题分开负责人；代码评审 |
| 需求蔓延（顺手重构 UI/加功能） | 高 | 中 | 冻结范围；兼容优先；改进项单列 backlog |

---

## 8. 替代方案对比

| 方案 | 内容 | 工作量 | 风险 | 适用 |
| --- | --- | --- | --- | --- |
| A. 只换 Web | Rust Web + 现有 C 判题 | 13–17 人周 | 低 | 想统一技术栈/提升 Web 可维护性，但不想碰判题 |
| B. 分阶段双栈（推荐） | Rust Web + Rust 判题，C 版灰度/回退 | 32–44 人周 | 中 | 既要 Rust 化又要安全/可维护性 |
| C. 一次性全量 | 停旧系统，Rust 重写后直接上线 | 26–36 人周（不含灰度/回滚） | 高 | 有充足测试与停机窗口，不推荐 |
| D. 不迁移，只加固 | 修 Zip Slip/XSRF/缓存/依赖，补 seccomp wrapper | 4–6 人周 | 低 | 目标只是“别出事” |
| E. 换现成判题 | Rust Web + go-judge/Hydro/Judge0 | 10–16 人周 | 中 | 接受非 Rust 判题、愿意改数据/部署模型 |
| F. Rust 外壳 + C 执行器 | Rust 守护进程管队列/租约/监控，仍调 C `judge_client` | 6–8 人周 | 低–中 | 先解决卡单/可观测性，暂不重写沙箱；可作为 B 的过渡 |

**建议**：如果组织的目标是“长期用 Rust 维护这个 OJ”，选 B；如果只是“想试试 Rust / 提升可维护性”，选 A；如果痛点是判题卡单、无法观测，选 F 作为第一步。

---

## 9. 下一步（建议 2 周 POC）

在正式立项前，用 2 周做以下 POC，花小钱验证大风险：

1. **Rust Web 纵切**：实现 5 条路由（`/index`、`/problemset`、`/problem/:id`、`/status`、`POST /submit`）+ 登录/session + 一个 minijinja 模板，接生产库副本。
2. **Rust 沙箱纵切**：单语言（C++）跑通 AC/WA/TLE/RE，ptrace 白名单计数，`wait4` 计时，`VmPeak` 计内存。
3. **差分**：把 20 条真实提交（脱敏）分别用 C 与 Rust 跑，比较结果。
4. **测量**：单题启动开销、每 syscall 开销、50 并发下的内存/CPU。
5. **决策**：若 POC 结果码全一致、开销可接受，则进入阶段 0；否则优先考虑方案 A/F。

需要业务方先确认的问题：

- 是否接受切换时所有用户重新登录（session 格式不兼容）？
- 是否必须保留 12 种语言，还是只保留 UI 的 4 种（C/C++/Java/Python/Go）？
- 生产是 x86_64 还是 ARM？是否需要多架构？
- 是否借迁移升级 MySQL 8 / utf8mb4？
- 修 bug（Zip Slip、XSRF、problem.submit、Redis TTL）与“完全兼容”冲突时，优先级是什么？
- 许可证：判题核心保持 GPL-2.0 是否可接受？

---

## 附录 A：58 条路由（按模块）

**公开/用户（28）**：`/`、`/index`、`/faqs`、`/problemset`、`/problemset/:page`、`/problem/:id`、`/status`、`/status/:page`、`/contest`、`/contest/:page`、`/contest/cid/:id`、`/contest/problem/:id/:cid`、`/contest/status/cid/:cid`、`/contest/status/cid/:cid/:page`、`/contestrank/cid/:cid`、`/profile`、`/profile/:uid`、`/profile/update`、`/login`、`/reg`、`/user/reg`（POST）、`/logout`、`/forgotpwd`、`/forgotpwd/sendemail`、`/article/:artid`、`/ceinfo/:sid`、`/contest/ceinfo/:sid`、`/submit`。

**后台与管理（30）**：`/admin`、`/admin/rejudge`、`/admin/art/add`、`/admin/art/list`、`/admin/user/generate`、`/admin/permissions/add`、`/admin/permissions/list`、`/admin/changepwd`、`/user/list`、`/user/list/:page`、`/contest/add`、`/contest/update`、`/contest/update/:cid`、`/contest/updatestatus`、`/contest/list`、`/contest/list/:page`、`/problem/add`、`/problem/edit/:id`、`/problem/update`、`/problem/updatestatus`、`/problem/del`、`/problem/list`、`/problem/list/:page`、`/problem/editdata/:pid`、`/problem/exinport`、`/problem/export`、`/problem/inport`、`/problem/fileupload`、`/download/testdata`、`/upload/fileupload/:pid`。

> 注：同一路径可能有 GET/POST 两个 handler（如 `/login`、`/problem/add`），合计 67 个 method 绑定。

## 附录 B：20 个模型与使用状态

| 模型 | 表 | 使用 |
| --- | --- | --- |
| Users | `users` | Web 登录/注册/角色；判题更新 solved/submit |
| Problem | `problem` | Web CRUD；判题读限制/SPJ、更新 accepted |
| Solution | `solution` | Web 列表；判题读写结果 |
| SourceCode | `source_code` | Web 写入；判题读取 |
| Compileinfo | `compileinfo` | 判题写 CE；Web 展示 |
| Runtimeinfo | `runtimeinfo` | 判题写 RE/custom；Web 展示 |
| Sim | `sim` | 查重（部署禁用） |
| Custominput | `custominput` | 自定义输入（判题读） |
| Contest | `contest` | Web CRUD |
| ContestProblem | `contest_problem` | Web 比赛题目；判题更新计数 |
| News | `news` | 文章/公告 |
| Balloon / Printer / Mail / Topic / ShareCode / Online / LoginLog / Privilege | 同名表 | 未接线，可暂不实现 |

## 附录 C：结果码、语言、配置

**结果码**：0 判题中、1 等待重判、2 编译中、3 运行并评判、4 正确、5 格式错误、6 答案错误、7 时间超限、8 内存超限、9 输出超限、10 运行错误、11 编译错误、12 编译成功、13 运行完成。

**语言 ID**（`LANG_SET=0..11` 为部署启用）：0 C、1 C++、2 Pascal、3 Java、4 Ruby、5 Bash、6 Python、7 PHP、8 Perl、9 C#、10 Objective-C、11 FreeBasic；12 Scheme、13 Clang、14 Clang++、15 Lua、16 Node.js、17 Go、18 SQL、19 Fortran、20 Octave（代码表存在，部署未启用）。UI 只暴露 1/3/6/17。

**`judge.conf` 关键项**：`OJ_HOST_NAME`、`OJ_USER_NAME`、`OJ_PASSWORD`、`OJ_DB_NAME`、`OJ_PORT_NUMBER`、`OJ_RUNNING`、`OJ_SLEEP_TIME`、`OJ_TOTAL`、`OJ_MOD`、`OJ_OI_MODE`、`OJ_SHM_RUN`、`OJ_USE_MAX_TIME`、`OJ_USE_PTRACE`、`OJ_COMPILE_CHROOT`、`OJ_SIM_ENABLE`、`OJ_LANG_SET`、`OJ_JAVA_TIME_BONUS`、`OJ_JAVA_MEMORY_BONUS`、`OJ_JAVA_XMS/XMX`、`OJ_CPU_COMPENSATION`。

## 附录 D：关键文件索引

| 文件 | 作用 |
| --- | --- |
| [`main.go`](../main.go) | 启动、模板函数、session、静态、日志、定时 |
| [`routers/commentsRouter_controllers.go`](../routers/commentsRouter_controllers.go) | 生成路由表（67 绑定/58 路径） |
| [`controllers/base.go`](../controllers/base.go) | 登录态/角色/JSON 错误/模板公共变量 |
| [`controllers/solution.go`](../controllers/solution.go) | 提交与状态页 |
| [`controllers/file.go`](../controllers/file.go) | 测试数据上传/下载/导入导出 |
| [`controllers/contest.go`](../controllers/contest.go) | 比赛/排名（O(n³) 循环） |
| [`models/models.go`](../models/models.go) | ORM 初始化/自动建表 |
| [`models/solution.go`](../models/solution.go) | solution/source_code 事务与查询 |
| [`tools/tool.go`](../tools/tool.go) | 非标准 MD5、zip 解压（Zip Slip） |
| [`core/core/judge_client/judge_client.cc`](../core/core/judge_client/judge_client.cc) | 单题判题核心 |
| [`core/core/judged/judged.cc`](../core/core/judged/judged.cc) | 判题守护/排队 |
| [`core/core/make.sh`](../core/core/make.sh) | C 核心构建/安装 |

## 附录 E：最小 POC 结果（2026-11-29）

- 环境：Docker 29.8.2（Linux aarch64）、`rust:1-slim`、仅用 `libc`，不依赖第三方 crate。
- 代码：约 120 行 Rust，`fork` + `ptrace(TRACEME/SYSCALL/GETREGSET)` 跟踪 `/bin/true`，以及 `prctl(NO_NEW_PRIVS)` + `prctl(SET_SECCOMP)` 安装 BPF 过滤器拒绝 `getpid`。
- 结果：跟踪到 55 次 syscall 停点、`/bin/true` 正常退出；seccomp 安装返回 0，`getpid` 返回 -1（EPERM）。**未使用 `--privileged`，未关闭 Docker 默认 seccomp。**
- 结论：ptrace 与 seccomp 两条关键路径在目标容器环境可用；生产 x86_64 需单独验证 syscall 号与寄存器（aarch64 用 x8，x86_64 用 orig_rax）。

---

## 备注：参考与版本

- 版本快照（crates.io，2026-11-29）：axum 0.8.9、sqlx 0.9.1、askama 0.16.1、minijinja 3.1.0、tower-sessions 0.15.0、tokio 1.54.1、redis 1.8.3、seccompiler 0.5.0、landlock 0.4.8、cgroups-rs 0.5.1、nix 0.32.0、libc 0.2.191、zip 9.9.0、md-5 0.11.0。
- Docker 默认 seccomp：ptrace 在 4.8+ 内核放行；chroot 需要 `CAP_SYS_CHROOT`（默认有）；`clone3` 在无 `CAP_SYS_ADMIN` 时返回 EPERM；`landlock_*` 无条件放行。
- 先例：go-judge、Hydro、Judge0（isolate）、DOMjudge runguard、Rustbox；Rust 暂无成熟开源判题沙箱可直接复用。

**参考链接**

- crates.io：[axum](https://crates.io/crates/axum)、[sqlx](https://crates.io/crates/sqlx)、[minijinja](https://crates.io/crates/minijinja)、[askama](https://crates.io/crates/askama)、[tower-sessions](https://crates.io/crates/tower-sessions)、[nix](https://crates.io/crates/nix)、[seccompiler](https://crates.io/crates/seccompiler)、[landlock](https://crates.io/crates/landlock)、[cgroups-rs](https://crates.io/crates/cgroups-rs)、[zip](https://crates.io/crates/zip)。
- Docker 默认 seccomp profile：[moby/profiles/seccomp/default.json](https://github.com/moby/moby/blob/master/profiles/seccomp/default.json)。
- go-judge 设计（cgroup/namespace 限制）：[docs.goj.ac/cn/design](https://docs.goj.ac/cn/design)。
- isolate（Judge0 使用的沙箱）：[github.com/ioi/isolate](https://github.com/ioi/isolate)。
- DOMjudge runguard：[github.com/DOMjudge/domjudge](https://github.com/DOMjudge/domjudge)。
- sqlx 变更记录（MySQL 兼容性以实测为准）：[CHANGELOG.md](https://github.com/launchbadge/sqlx/blob/main/CHANGELOG.md)。
