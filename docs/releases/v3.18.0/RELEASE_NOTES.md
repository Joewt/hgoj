# HGOJ v3.18.0 发布说明：社区盘活与全站体验升级

> 发布日期：2026-12-12 ｜ 类型：MINOR ｜ 数据库迁移：`0018` ｜ 桌面端：版本号同步至 `3.18.0`（桌面工作台已适配多组样例）

---

## 1. 核心亮点

本版围绕**社区正向激励、账号安全自闭环、题面体验升级与首屏性能瘦身**六大模块全面升级：

1. **独立题解区与积分打赏（模块 A）**：
   - 公开题详情页非比赛态扩展为「题面 | 题解 | 讨论」三标签页，支持 `?tab=solutions` 与 `#solution-{id}` 深链，支持按语言筛选及综合推荐/最新/最多赞/最多赏 4 种排序。
   - 打通双轨积分首个消费出口（`solution_tip_sent` / `solution_tip_received`）：单事务按 `user_id` 升序加锁双向记账，**仅扣减/增加可用积分 `points_balance`，不改变累计成长值 `lifetime_points`**（`delta_lifetime = 0`），并具备单次/单题解/UTC+8 每日上限与 `(tipper_id, idempotency_key)` 幂等防重。
   - 严守防泄题红线：隐藏题与进行中比赛题（`start_at <= now() <= end_at`）禁止普通用户访问或发布题解；管理端新增「题解治理」（`/admin/solutions`）集中审核、处理举报、设精华/置顶及热配打赏风控参数。
2. **站内通知中心（模块 B）**：
   - 新增可扩展 `notifications` 表（含 `actor_nickname` / `actor_avatar_url` 快照与 `dedupe_key` 去重索引），首批接入评论回复、题解打赏/精华/审核、积分变动/追回（含竞赛发放合并通知）、账号安全事件。
   - 顶栏新增未读红点铃铛与浮层（60s 可见轮询 + 聚焦刷新），个人中心新增「站内通知」（`/profile/notifications`）支持分类筛选、已读/全部已读与删除。
3. **题目多组样例（模块 C）**：
   - `problems` 新增 `samples jsonb` 并幂等回填存量单样例，写入时自动与 `sample_input` / `sample_output` 双写同步，保持 100% 向后兼容。
   - 题面逐组展示样例与 Markdown 说明（单题最多 20 组，默认展示前 5 组可展开）、支持单组复制与一键填入在线自测；后台题目编辑器支持动态增删与排序；桌面工作台与 FPS 导入导出全面适配多组样例。
4. **活跃会话与登录设备管理（模块 D）**：
   - `sessions` 新增对外 UUID 代理标识 `public_id`（绝不暴露真实 session token）与设备摘要、登录方式、客户端类型、来源 IP 及 5 分钟节流更新的 `last_seen_at`。
   - 个人中心「安全设置」支持查看全部活跃设备、下线单个设备或一键下线其他全部设备。
5. **用户自助换绑邮箱（模块 E）**：
   - 个人中心「安全设置」支持通过「当前登录密码 + 新邮箱 6 位验证码」自助换绑邮箱；成功后自动轮换当前会话并返回新 `csrf_token`、注销其他全部设备会话、复用 `email_verify:{user_id}` 幂等键防积分套利、向旧邮箱发送安全提醒并落审计日志。
6. **前端按需引入与拆包瘦身（模块 F）**：
   - 接入 `unplugin-vue-components`（`32.1.0`）与 `unplugin-auto-import`（`21.1.0`）按需引入 Element Plus，将 `katex/dist/katex.min.css` 下沉至 `MarkdownView.vue`，采用 Vite 8.4 / Rolldown 1.3 `build.rolldownOptions.output.codeSplitting.groups` 拆分核心依赖：

| 产物 | 优化前（v3.17.0 基线） | 优化后（v3.18.0） | 变化 |
| --- | ---: | ---: | ---: |
| 主入口 JS (`index-*.js`) | 1,436.93 kB (gzip 467.04 kB) | **90.45 kB (gzip 26.90 kB)** | **-93.7%** |
| 主入口 CSS (`index-*.css`) | 423.54 kB (gzip 63.77 kB) | **28.37 kB (gzip 6.29 kB)** | **-93.3%** |
| Element Plus CSS（按需） | 合并于主入口 423.54 kB | **212.85 kB (gzip 28.75 kB)** | 剔除未用组件样式 |
| Markdown + KaTeX (`markdown-*.js/css`) | 随首屏/题面加载 | 独立懒加载 chunk (`387.90 kB` / `29.80 kB`) | 首屏 0 阻塞 |
| CodeMirror (`codemirror-*.js`) | 独立 736.18 kB | 命名 vendor chunk (`733.74 kB`) | 仅编辑页加载 |

---

## 2. 数据库迁移

- 新增 `backend/migrations/0018_community_and_ux.sql`（API 启动时自动执行，历史迁移 `0001`–`0017` 未做任何修改）：
  - `point_reason` 枚举追加 `solution_tip_sent`、`solution_tip_received`。
  - `problems` 追加 `solutions_locked`、`samples jsonb` 并幂等回填存量 `sample_input`/`sample_output`。
  - 新建 `solutions`、`solution_likes`、`solution_reports`、`solution_tips` 表及默认 `site.solution_config` 配置。
  - 新建 `notifications` 表与多维查询索引、去重部分唯一索引。
  - `sessions` 两阶段安全回填 `public_id`（先可空回填再设 `NOT NULL` 与默认值）并追加会话元信息列。

---

## 3. 新增环境变量

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `NOTIFICATION_RETENTION_DAYS` | `90` | 站内通知自动保留天数；`0` 表示关闭自动清理，有效范围 `1..3650`。已在 `deploy/.env.prod.example` 与 4 份 Compose 文件中显式透传。 |

---

## 4. 升级步骤

1. 正常部署 `v3.18.0` 镜像与前端产物；API 启动时将自动应用迁移 `0018` 并完成存量题目样例与活跃会话 `public_id` 的幂等回填。
2. 可选：在生产 `.env` 中配置 `NOTIFICATION_RETENTION_DAYS`（默认 90 天）。
3. 管理员可在「用户社区 → 题解治理」中按需调整题解准入、审核模式与打赏限额。
4. 无 Breaking Changes；既有 API、权限、判题控制面与数据均向下兼容。

---

## 5. 安全与合规说明

- 隐藏题与进行中比赛题严格禁止普通用户读写/点赞/打赏题解。
- 活跃会话仅向前端暴露随机 UUID `public_id`，绝不暴露真实 session ID；撤销接口强制校验归属且禁止撤销当前会话。
- 换绑邮箱强制校验当前密码与新邮箱验证码，成功后轮换当前会话并注销其他全部会话，旧邮箱收到安全变更提醒，审计日志仅记录脱敏邮箱。
- 安全审计：`cargo audit` 零漏洞（仅保留 `chrono` unmaintained 等既定允许告警）；`pnpm audit --prod --audit-level moderate` 零漏洞。

---

## 6. 验证记录

- **5 处版本号一致性**：`bash scripts/local-ci.sh static` 通过（`3.18.0`）。
- **后端编译与单测**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib`（`hgoj-api` 68 / `hgoj-domain` 55 / `hgoj-judge` 19 / `hgoj-sandbox` 6）与 `desktop` 工作区 `cargo check` 全部通过。
- **PostgreSQL 18 + Redis 7 集成测试**：
  - `db_integration`：8/8 通过（含 `v3_18_solutions_notifications_samples_and_sessions`）。
  - `api_integration`：8/8 通过（含 `v3_18_solutions_notifications_samples_sessions_and_email_change`）。
- **前端全量门禁**：`pnpm style:check`（0 error / 0 warning / 35/60 inline styles）、`pnpm i18n:check`（2383 静态键 / 2913 语言包键，双语编译无误）、`pnpm test`（19 文件 / 138 用例全绿）、`pnpm typecheck`、`pnpm build`、`CF_BUILD=1 pnpm cf:build` 与 `pnpm audit --prod --audit-level moderate` 全部通过。
- **OpenAPI 契约**：`./scripts/export-openapi.sh` 已同步更新 `docs/openapi.json`（`3.18.0`）与 `frontend/src/api/schema.d.ts`。
- **本地 Linux Docker CI 全量验证**：`bash scripts/local-ci.sh static backend integration frontend` 全绿通过（涵盖 5 处版本号一致性、Linux `cargo fmt / audit / clippy / unit / sandbox_regression`、OpenAPI 零漂移校验、PG18 + Redis7 `db_integration` 8/8 与 `api_integration` 8/8、以及容器内前端全量门禁与生产构建）。注：本地网络直连 Docker Hub 拉取 BuildKit `docker/dockerfile:1.7` 超时，Compose 镜像构建与 `full-compose-test.sh` 将由 GitHub Actions CI/发布流水线执行。
