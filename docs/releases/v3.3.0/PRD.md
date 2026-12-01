# HGOJ v3.3.0 需求文档（PRD）— 邮箱验证与多通道可扩展邮件路由

> **版本**：`v3.3.0`（MINOR，向下兼容的认证增强与通用发信基础设施）
> **配套技术设计**：[`DESIGN.md`](DESIGN.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`v3.2.0 PRD`](../v3.2.0/PRD.md) · [`v3.2.1 CHANGELOG`](../../CHANGELOG.md)

---

## 1. 背景与痛点

`v3.0.0` ~ `v3.2.1` 已建立完整的注册/登录认证体系与图形验证码防护，但当前注册流程（`POST /api/v1/auth/register`）对邮箱仅做基础格式校验（包含 `@` 且长度不超过 128 字符），存在以下现实问题：

1. **虚假邮箱与恶意批量注册**：任何访客均可随意填写不存在或他人的邮箱完成注册，缺少邮箱归属验证，导致垃圾账号污染榜单与提交记录。
2. **后续找回密码与通知缺少可信前提**：若注册阶段未验证邮箱真实性，后续的密码重置、比赛通知、账号异常提醒均无法安全落地。
3. **单一发信服务商存在锁定与投递差异风险**：
   - HGOJ 面向高校学生，国内邮箱（QQ 邮箱、163/126 邮箱、高校 `.edu.cn`）占比高，直接走海外共享 IP 发信容易遭遇限流或进垃圾箱；而海外邮箱（Gmail、Outlook、iCloud）在国际通道（如 Resend、Brevo）上往往有更佳表现或更高的免费额度。
   - 若直接把某一家服务商的 SDK/HTTP 逻辑硬编码在注册接口中，未来新增通道、按收件域名分流或主通道欠费/故障切备时将付出高昂的重构成本。
4. **本地开发与 CI 环境依赖约束**：开发环境、`demo-up.sh` 一键演示栈与 `scripts/full-compose-test.sh` 全量自动化验收不应强依赖真实云端邮件服务商凭证。

---

## 2. 版本目标与成功指标

**v3.3.0** 的目标是在 HGOJ 中落地**注册邮箱验证功能**，并以**阿里云邮件推送（DirectMail）**作为首期生产主通道；同时从第一天起按**「通道无关抽象 + 配置化按域名路由 + 失败自动降级」**设计邮件子系统，使系统未来可零侵入扩展任意第三方发信服务。

**成功指标（Definition of Success）**

| 指标 | 目标 |
| --- | --- |
| 通道扩展性 | 新增第三方发信服务（如 Resend、Brevo、腾讯云 SES、SMTP）仅需实现统一的 `EmailProvider` Trait 并注册配置，**零修改**注册/认证业务代码 |
| 域名分流与降级 | 支持按收件人域名精确匹配（如 `qq.com`）与通配后缀匹配（如 `*.qq.com`、`*.edu.cn`）路由到不同通道；支持主通道可重试故障时按序自动降级至备用通道 |
| 首期生产落地 | 完整支持基于 `hgoj.ac` 子域名（如 `noreply@mail.hgoj.ac`）的阿里云邮件推送 `SingleSendMail` HTTP API，零 SMTP 端口依赖 |
| 存量与教学零破坏 | 存量用户、管理员批量生成的比赛账号（`extras.rs`）与 CLI 创建的管理员默认标记为已验证；通过站点设置开关控制是否强制开启，默认关闭以兼容现有演示与 CI |
| 安全与防刷 | 发送验证码前置图形验证码 + CSRF 校验 + Redis 三层限流（60s 冷却 / 单邮箱日上限 / 单 IP 限流）；验证码仅以哈希落库/入缓存，单码最多试错 5 次 |
| 国际化与主题 | 前端新增交互与错误码 100% 同步 `zh-CN` / `en-US`，邮件正文支持按语言渲染，`pnpm i18n:check` 与 `pnpm typecheck` 零报错 |

---

## 3. 目标用户与核心场景

| 角色 | 典型场景 |
| --- | --- |
| **新注册学生 / 访客** | 填写邮箱并完成图形验证码后点击「发送验证码」，在 QQ/163/Gmail 等邮箱收到 6 位验证码（10 分钟有效），填入后完成注册并自动标记邮箱已验证 |
| **系统管理员（Admin）** | 在后台「站点设置」按需开启或关闭「注册强制邮箱验证」；通过运维配置文件按收件人域名编排阿里云/其他发信通道与降级策略；必要时在后台查看最近发信审计日志排查退信 |
| **课程教师 / 比赛运维** | 使用管理端批量生成比赛账号时不受邮箱验证拦截，生成的账号默认处于已验证状态可直接参赛 |
| **开发者 / CI** | 在未配置真实阿里云凭证的本地开发或 Docker Compose 演示环境中，自动回退至 `console` 通道将验证码打印到服务端日志，不阻塞开发与 E2E 测试 |

---

## 4. 功能需求清单（FR）

### 4.1 通用可扩展发信抽象与多通道域名路由（FR-01）

1. **统一通道抽象**：后端构建独立 `mail` 子模块，抽象 `EmailMessage`、`SendReceipt`、`MailError` 与 `EmailProvider` Trait，彻底隔离业务层与具体厂商协议。
2. **配置驱动的多通道注册**：支持通过配置文件/环境变量同时声明多个命名通道实例（例如 `aliyun_cn`、`resend_global`、`console_dev`），敏感密钥支持 `${ENV_VAR}` 环境变量展开，禁止明文写入仓库。
3. **按收件人域名路由**：
   - 支持精确域名匹配（如 `qq.com`、`163.com`）与通配后缀匹配（如 `*.qq.com`、`*.edu.cn`），未命中任何规则时走 `default_providers`。
   - 匹配优先级固定为：**精确域名 > 最长通配后缀 > 默认通道**。
4. **链式故障降级（Fallback）**：
   - 每条路由规则可配置有序通道列表（如 `["aliyun_cn", "resend_global"]`）。
   - 当主通道返回网络超时、5xx 或限流/配额耗尽等**可降级错误**时，路由器自动切换至列表中的下一通道并记录告警日志；当返回收件人格式非法等**不可重试错误**时立即终止，避免浪费备用通道额度。

### 4.2 首期内置通道：阿里云邮件推送 + Console 本地通道（FR-02）

1. **阿里云邮件推送通道（`aliyun_dm`）**：
   - 基于现有 `reqwest 0.12` 调用 [阿里云 `SingleSendMail` HTTP API](https://help.aliyun.com/zh/direct-mail/api-dm-2015-11-23-singlesendmail)（版本 `2015-11-23`），不引入重型 SMTP 库，规避云服务器封禁 25/465/587 端口问题。
   - 支持自定义接入点（如华东 1 `https://dm.aliyuncs.com` 或新加坡 `https://dm.ap-southeast-1.aliyuncs.com`）、发信地址（如 `noreply@mail.hgoj.ac`）、发信人昵称（`FromAlias`，长度小于 15 字符）与可选标签（`TagName`）。
   - 默认关闭点击追踪（`ClickTrace = "0"`），避免验证码邮件被收件方改写链接或误判营销邮件。
2. **本地开发日志通道（`console`）**：
   - 当未配置任何外部通道时自动作为默认兜底通道，将发信目标、主题、验证码及路由命中结果写入 `tracing::info!`，零外部网络依赖。
3. **扩展预留**：在设计文档与模块结构中明确 `resend` / `brevo` / `smtp` 等后续适配器的接入契约，确保后续可在单文件内增量实现。

### 4.3 注册邮箱验证码闭环与防刷机制（FR-03）

1. **发送验证码接口（`POST /api/v1/auth/email-code`）**：
   - 校验有效会话与 CSRF Token。
   - 当站点开启图形验证码时，强制先通过图形验证码校验（防止脚本恶意刷消耗云厂商发信额度）。
   - 校验邮箱格式合法性；若为 `register` 场景且该邮箱已被注册，返回明确业务错误码（`email_already_registered`），不触发实际发信。
   - 生成 6 位随机数字验证码，仅将哈希值写入 Redis（TTL 10 分钟，最大校验失败次数 5 次），并调用 `EmailRouter` 发送中英文双语验证码邮件。
2. **注册接口升级（`POST /api/v1/auth/register`）**：
   - 新增可选字段 `email_code`。
   - 当 `site.email_verification_required == true` 时，强制校验 `email_code` 与当前提交 `email` 匹配；校验通过后立即原子消费（删除）该 Redis 验证码，并在创建用户时写入 `email_verified = true` 与 `email_verified_at = now()`。
   - 当 `site.email_verification_required == false` 时，保持现有注册行为不变（无需填 `email_code`）。
3. **三层发送频控（复用 Redis）**：
   - 单邮箱冷却：60 秒内同一邮箱仅可发送 1 次。
   - 单邮箱日上限：24 小时内同一邮箱最多发送 5 次。
   - 单 IP 限流：每分钟最多 3 次、24 小时内最多 20 次。

### 4.4 站点动态开关与存量/批量账号兼容（FR-04）

1. **站点配置开关**：在 `settings` 表与 `SiteSettings` 中新增 `site.email_verification_required`（布尔，默认 `false`），管理员可在 `AdminSettingsView.vue` 实时开启/关闭；前端通过 `GET /api/v1/auth/me` 或 `GET /api/v1/site` 感知该开关并动态控制注册页验证码输入框显隐。
2. **存量与特殊账号兼容**：
   - 数据库迁移 `0006` 自动将所有已有用户的 `email_verified` 回填为 `true`。
   - 管理员批量生成的比赛账号（`backend/crates/api/src/routes/extras.rs`）与 `hgoj-admin` CLI 创建的管理员账号默认写入 `email_verified = true`。

### 4.5 发信审计日志与管理端可观测性（FR-05）

1. **脱敏审计日志**：每次实际调用 `EmailRouter::send`（无论成功、降级或失败）均异步或同步记录脱敏后的发信审计记录（含 `email_masked` 如 `ab***@qq.com`、场景 `purpose`、命中 `provider_id`、状态 `sent / failed`、上游 `provider_msg_id` 与截断后的错误摘要），严禁记录明文验证码。
2. **管理端查询接口**：提供 `GET /api/v1/admin/email-logs`（仅 `Admin` 可访问，分页查询，支持按状态/通道/场景筛选），用于运维排查退信与核对各通道发信量。

### 4.6 前端交互与国际化（FR-06）

1. **注册页改造（`RegisterView.vue`）**：
   - 当 `site.email_verification_required` 为 `true` 时，在邮箱输入框下方展示「邮箱验证码」输入项与「发送验证码」按钮（带 60 秒本地倒计时与发送中 Loading 态）。
   - 若同时开启图形验证码，引导用户先填图形验证码再点发送（或在发送失败/刷新后自动刷新图形验证码）。
2. **站点设置页改造（`AdminSettingsView.vue`）**：
   - 新增「注册需验证邮箱」开关及说明文案（提示开启前需确认邮件发信通道已配置并验证通过）。
3. **双语与错误码映射**：新增全部文案及后端新错误码（`email_code_invalid`、`email_code_expired`、`email_code_rate_limited`、`email_already_registered`、`mail_send_failed`）同步写入 `zh-CN` 与 `en-US`，严格遵循 `{'@'}` 转义规范。

---

## 5. 非功能需求与安全约束（NFR）

1. **RBAC 与 CSRF 红线**：`POST /api/v1/auth/email-code` 必须校验 CSRF Token；`GET /api/v1/admin/email-logs` 与修改 `site.email_verification_required` 仅限 `Admin` 角色。
2. **最小权限云凭证**：生产环境阿里云 AccessKey 必须使用独立 RAM 子账号，且仅授予 `dm:SingleSendMail` 权限；严禁使用主账号密钥或写入代码仓库。
3. **验证码安全**：使用密码学安全随机数生成器（`rand::rngs::OsRng`）生成 6 位数字码；Redis 中仅存加盐 SHA-256 哈希，校验使用常数时间比较（复用现有 `subtle` crate）；错误达到 5 次立即失效。
4. **数据库迁移红线**：严禁修改 `0001`–`0005`；新迁移脚本 `0006_email_verification.sql` 必须保持全量幂等（`IF NOT EXISTS`）。
5. **OpenAPI 单一事实源**：所有新增/变更接口同步补充 `utoipa` 注解并在 `openapi.rs` 注册，执行 `./scripts/export-openapi.sh` 刷新 `docs/openapi.json` 与 `frontend/src/api/schema.d.ts`。
6. **亮/暗双主题与 i18n 门禁**：前端遵循 `theme.css` CSS 变量规范，提交前通过 `pnpm typecheck`、`pnpm i18n:check` 与 `pnpm build`。

---

## 6. 验收标准（Definition of Done）

- [x] **通用架构与路由单测**：`EmailRouter` 单元测试覆盖精确域名匹配、通配后缀匹配、默认路由、可降级错误自动切换备用通道、不可重试错误立即返回、`${ENV_VAR}` 环境变量展开。
- [x] **发信适配器验证**：通用 `SmtpProvider`（真实 TCP 投递与 MIME 单测）与 `AliyunDirectMailProvider`（V3 签名计算单测）全部通过；生产环境通过 `SMTP_*` 环境变量或 `mail.json` 接入即可投递。
- [x] **注册闭环与开关控制**：`email_verification_required = false` 时原有注册流程与 `full-compose-test.sh` 全量通过；开启为 `true` 后，无验证码或错误验证码无法注册，正确验证码可正常注册且 `users.email_verified = true`。
- [x] **防刷与安全**：60 秒冷却、单邮箱/单 IP 频控、错误 5 次作废、已注册邮箱不重复发信均按预期生效；日志与数据库审计表不含明文验证码。
- [x] **存量与批量账号**：已有用户迁移后均为 `email_verified = true`；管理员批量生成比赛账号与 `hgoj-admin` 创建管理员默认 `email_verified = true`。
- [x] **工程门禁**：`cargo check --workspace`、`cargo test --workspace`、`./scripts/export-openapi.sh`、`pnpm typecheck`、`pnpm i18n:check`、`pnpm build` 全部通过。

---

## 7. 范围外（Out of Scope）

1. **忘记密码 / 邮件重置密码**与**个人中心换绑邮箱**：本期仅在 Redis Key 命名（`purpose`）与 `EmailMessage` 结构上做好扩展预留，具体页面与接口留待后续迭代实现。
2. **后台管理界面在线编辑发信商密钥与路由规则**：首期发信通道配置与域名路由表通过服务端配置文件/环境变量管理，避免密钥落库带来的额外加密密钥管理复杂度。
3. **Resend / Brevo / 腾讯云 SES 完整代码实现**：本期先落地 `AliyunDirectMailProvider` 与 `ConsoleProvider` 并固化 Trait 与配置格式，其他服务商适配器按需增量接入。
4. **未验证存量用户的强制弹窗补验**：存量用户默认回填为已验证，不对老用户制造登录阻断。

---

## 8. 风险与应对

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| 恶意脚本狂刷发送验证码接口消耗阿里云额度 | 产生异常费用或触发云厂商限流 | 发送接口强制前置图形验证码 + CSRF + Redis 三层频控（60s 冷却 / 单邮箱 5 次/日 / 单 IP 20 次/日） |
| Cloudflare DNS 误开小黄云或 CNAME Flattening | 阿里云域名所有权/DKIM 校验失败或邮件进垃圾箱 | 使用独立子域名 `mail.hgoj.ac`，全部 TXT/MX/CNAME 记录严格设为灰云（DNS only）并关闭对应 CNAME 展平 |
| 管理员在未配置真实发信通道时误开强制邮箱验证 | 导致线上所有新用户无法注册 | 后端在检测到仅有 `console` 通道时，管理端设置页给出醒目告警提示；并提供环境变量/接口状态标识 `mail_configured` |
| 阿里云免费 2,000 封用完后账号欠费导致发信中断 | 新用户收不到验证码 | 路由器原生支持多通道降级（可配置免费 Resend/Brevo 作为备用通道），同时在阿里云后台开启余额预警 |
