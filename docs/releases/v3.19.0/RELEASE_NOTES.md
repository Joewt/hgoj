# HGOJ v3.19.0 发布说明

> **版本**：`v3.19.0`（MINOR） ｜ **日期**：2026-12-12
> **需求**：[PRD](PRD.md) ｜ **设计**：[DESIGN](DESIGN.md) ｜ **实施清单**：[TASKS](TASKS.md) ｜ **存储验收**：[STORAGE_ACCEPTANCE](STORAGE_ACCEPTANCE.md)

---

## 1. 核心亮点

### 通用资源存储与资源库
- 新增 `assets` / `asset_variants` / `asset_references` / `storage_migration_jobs` 与迁移 `0019`。
- 资源对外只用随机 **public_id（UUIDv4）**；URL `/api/v1/assets/{public_id}` 与 `/thumb` 不暴露内部自增 id、不携带原始文件名。
- 图片（PNG/JPEG/WebP/GIF）≤5MB、最长边 4096px；附件（PDF/ZIP）≤20MB；服务端魔数嗅探，SVG/HTML 拒绝；EXIF 方向纠正、去元数据重编码、GIF 保留动画、动画 WebP 拒绝、256px WebP 缩略图。
- 统一读取端点支持 ETag/304、单区间 Range 206、多区间 416、公开长缓存与私有 `no-store`；隐藏题/未发布公告/隐藏比赛按内容可见性严格鉴权。
- 保存题目/公告/比赛时解析 Markdown 资源引用并在同一事务同步引用表；隐藏内容禁止引用 global 资源；公开转隐藏重新校验。
- 资源库支持活跃/回收站、引用查看、未引用筛选、软删除/恢复/彻底删除、批量操作、用量统计与配额告警。
- 上传限流、50GB 默认配额、本地 1GB 余量保护、未绑定 24h 清理、回收站 30 天清理。

### 本地 / S3（SILO / RustFS）/ 阿里云 OSS
- 存储内核 `AssetStorage`（put/get/range/delete/health），本地卷与 S3 兼容对象存储可切换；每条资源记录自身后端，旧资源继续可读。
- S3 凭证使用 `STORAGE_ENCRYPTION_KEY` 加密（AES-256-GCM，`v1:` 前缀），支持历史密钥 `STORAGE_ENCRYPTION_KEYS_PREVIOUS` 与后台轮换。
- 阿里云 OSS：`provider=aliyun_oss` 自动将 `https://s3.oss-cn-hongkong.aliyuncs.com` 规范化为包含 bucket 子域的 virtual-host endpoint，并默认 `disable_bulk_delete=true`。
- 后台迁移任务复制原图+缩略图到目标后端并切读，源对象保留；进度/失败/取消可见。
- `assets.hgoj.ac` 本期仅预留 DNS-only CNAME 与 TLS，不参与读取；桶保持私有。

### 用户头像
- 头像上传 ≤2MB，居中裁剪 512×512 WebP，256×256 缩略图；GIF 取首帧。
- 默认先审后显（`site.avatar_review_required=true`），独立 `/admin/avatars` 审核页，7 天未处理自动退回并通知。
- 审核通过后评论/题解/讨论/个人主页/通知头像立即生效；驳回回退；Admin 可重置；站点头像上传开关。
- 通知新增 `avatar_approved` / `avatar_rejected`，审计记录上传/通过/驳回/重置。

### 完整题目包
- 导出/导入 `manifest.json + problem.xml + assets/{old_public_id}/ + testdata/`，上限 256MB。
- 导入生成新 public_id 并重写 Markdown，整体回滚并清理已写文件；ZIP 校验路径穿越/符号链接/条目数/解压总大小。
- 一次性直传票据（10 分钟、单次、绑定用户与用途、Redis GETDEL、Bearer、CORS 白名单），绕过 Cloudflare Worker 100MB 限制。

### 前端
- 新增 `MarkdownEditor`（工具栏、图片/附件、粘贴/拖拽、多文件顺序上传、进度、预览）并接入题目/公告/比赛编辑。
- 新增 `/admin/assets` 资源库、`/admin/avatars` 头像审核、后台“存储与资源”面板、个人中心头像卡片。
- 全量 zh-CN / en-US 文案与设计令牌；新增前端测试。

## 2. 升级步骤

1. 备份数据库、`asset_data` 卷（或 S3 bucket）与 `STORAGE_ENCRYPTION_KEY`（三者必须一起备份）。
2. 拉取新镜像并执行迁移 `0019`（启动时自动运行）。
3. 在 compose 中确认新增 `asset_data:/data/assets` 卷与 `ASSETS_DATA_DIR`。
4. 如需 S3：先在后台填写 provider/endpoint/bucket/region/prefix/凭证并“测试连接”，再切换默认后端；切换后旧资源仍按记录后端可读。
5. 如需迁移：创建“迁移到 S3/本地”任务，观察进度；源对象不会自动删除，确认后再手动清理。
6. OSS 生产建议：`provider=aliyun_oss`、`region=cn-hongkong`、`bucket=hgoj`、virtual-host、`disable_bulk_delete=true`、桶保持私有。

## 3. Breaking Changes

- 无破坏性 API 变更；`UserInfo` 新增 `avatar_is_custom` 字段，`avatar_url` 在存在已通过自定义头像时改为 `/api/v1/assets/{public_id}`。
- 新增迁移 `0019`；不修改历史迁移。
- 资源 URL 只接受 UUID，旧的数字 ID 访问一律 404（此前不存在资源 API，无兼容负担）。

## 4. 验收记录

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --lib` 通过。
- PostgreSQL 18 + Redis 7：`db_integration` 9 项、`api_integration` 13 项通过（含资源/头像/题目包/隐藏内容 global 拒绝，以及批量隐藏、头像驳回保护、隐藏比赛赛前不泄露、JPEG 包往返与直传票据回归）。
- 本地存储矩阵与 SILO（MinIO 兼容）全链路通过；阿里云 OSS 真桶验收见 [STORAGE_ACCEPTANCE](STORAGE_ACCEPTANCE.md)。
- 前端 `typecheck` / `style:check` / `i18n:check` / `vitest` / `build` 通过。
- OpenAPI 已重新导出。

## 5. 已知事项

- 题目包当前在内存中构建/解析（受 256MB 上限约束）；后续可改为临时文件流式处理。
- 公开资源使用 1 年 immutable 缓存，删除后浏览器/CDN 可能短期仍显示；public_id 永不复用。
- `assets.hgoj.ac` 尚未接入读取链路，本期所有读取仍经 API 代理。
