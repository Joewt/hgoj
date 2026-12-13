# HGOJ v3.19.0 技术设计：通用资源存储、资源库与用户头像

> 配套需求：[PRD](PRD.md) ｜ 实施清单：[TASKS](TASKS.md)

---

## 1. 总体架构

```text
Admin / User (Web, Desktop)
        │  multipart / markdown
        ▼
hgoj-api ── routes/assets.rs ──► asset service ──► AssetStorage trait
        │                          │                ├── LocalStorage  (ASSETS_DATA_DIR)
        │                          │                └── S3Storage     (object_store / aws)
        │                          ├── image processing (image + kamadak-exif, spawn_blocking)
        │                          ├── PostgreSQL (assets, variants, references, migration_jobs)
        │                          └── Redis (rate limit, storage.config.changed, tickets)
        ▼
hgoj-db (assets queries)     hgoj-domain (enums, parsing, visibility matrix, avatar_url)
```

- `hgoj-judge` 不参与资源存储，也不直连 DB/Redis（判题控制面解耦红线不变）。
- 所有读取统一走 API 代理；S3 桶保持私有，不使用公共读、签名直链或 CDN 直出。

## 2. 数据模型（迁移 `0019_asset_storage.sql`）

### assets
`id BIGSERIAL`（内部，绝不对外）、`public_id UUID DEFAULT gen_random_uuid()`（对外）、`kind`、`mime`、`ext`、`original_name`、`object_key`、`storage_backend`、`size_bytes`、`width`、`height`、`sha256`、`scope_type`、`scope_id`、`review_status`、`reviewed_by/at/note`、`uploaded_by`、`created_at`、`bound_at`、`deleted_at/by`。

索引：
- `assets_public_id_uidx (public_id)` 唯一
- `assets_backend_key_uidx (storage_backend, object_key)` 唯一
- `assets_scope_idx (scope_type, scope_id)`
- `assets_uploader_idx (uploaded_by, created_at DESC)`
- `assets_unbound_idx (created_at) WHERE scope_type='unbound' AND deleted_at IS NULL`
- `assets_trash_idx (deleted_at) WHERE deleted_at IS NOT NULL`
- `assets_review_idx (review_status, created_at) WHERE scope_type='avatar' AND deleted_at IS NULL`
- `assets_avatar_pending_uidx (scope_id) WHERE scope_type='avatar' AND review_status='pending' AND deleted_at IS NULL`

### asset_variants
`(asset_id, variant)` 主键；`thumb` 为唯一本期变体；记录自身 `storage_backend/object_key/size/宽高`；`asset_variants_backend_key_uidx` 唯一。

### asset_references
`(asset_id, ref_type, ref_id, field)` 主键；`ref_type ∈ problem|announcement|contest|user`；`field ∈ statement_md|input_md|output_md|hint_md|samples|content_md|description_md|avatar`；`asset_references_target_idx (ref_type, ref_id)`。

### storage_migration_jobs
`status ∈ pending|running|completed|failed|canceled`；`total/done/failed_assets`、`total/copied_bytes`、`last_error`、`created_by`、时间戳；`status_idx`。

### users
新增 `avatar_asset_id BIGINT REFERENCES assets(id) ON DELETE SET NULL` 与 `avatar_asset_public_id UUID`（denormalized，仅指向 approved）。审核通过/重置时同一事务更新；`asset_references(user/avatar)` 提供删除保护。

### settings
`storage.backend`、`storage.s3.provider/endpoint/bucket/region/prefix/addressing_style/disable_bulk_delete`、`storage.s3.access_key_enc/secret_key_enc/updated_at`、`storage.max_total_bytes(50GB)`、`storage.warn_percent(80)`、`storage.min_free_bytes(1GB)`、`storage.trash_retention_days(30)`、`storage.unbound_ttl_hours(24)`、`storage.upload_rate_per_min(30)`、`storage.package_max_bytes(256MB)`、`site.avatar_upload_enabled(true)`、`site.avatar_review_required(true)`、`site.avatar_pending_ttl_days(7)`、`site.avatar_upload_rate_per_day(5)`。

## 3. 存储内核

### trait
```rust
#[async_trait]
pub trait AssetStorage: Send + Sync {
    async fn put(&self, key: &str, bytes: Bytes, content_type: &str) -> Result<(), StorageError>;
    async fn get(&self, key: &str) -> Result<Bytes, StorageError>;
    async fn get_range(&self, key: &str, start: u64, end: u64) -> Result<Bytes, StorageError>;
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
    async fn health(&self) -> Result<(), StorageError>;
}
```
（实现上用 `async_trait` 或返回 `Pin<Box<dyn Future>>`；对外统一 `Bytes`。）

### LocalStorage
- 根目录 `ASSETS_DATA_DIR`（默认 `/data/assets`）。
- 对象键 `yyyy/mm/<uuid>.<ext>`，缩略图 `yyyy/mm/<uuid>.thumb.webp`。
- 写临时文件（同目录 `.tmp-<uuid>`）+ `rename`，文件权限 `0640`；读取前做 canonicalize 越界检查。
- 健康检查：写/读/删 `__healthcheck__/<uuid>`。
- 删除不存在对象视为成功（幂等）。

### S3Storage
- `object_store 0.14`（`aws` + `reqwest`）。
- 字段：endpoint、region、bucket、prefix、addressing style、allow_http、disable_bulk_delete。
- 阿里云 OSS：`provider=aliyun_oss` 时**强制 virtual-host**，由后端用 `bucket + region` 拼出 `https://{bucket}.s3.oss-{region}.aliyuncs.com`；`with_disable_bulk_delete(true)`；region 如 `cn-hongkong`。S3 兼容服务地址为 `https://s3.oss-{region}.aliyuncs.com`，object_store 实际 endpoint 含 bucket 子域。
- SILO/MinIO 兼容/自建：path-style，`allow_http` 可开。
- 对象键加 `prefix`：`<prefix>/yyyy/mm/<uuid>.<ext>`。

### StorageManager
- 同时持有 `local` 与可选 `s3` 运行时；写按 `default_backend`，读按 `asset.storage_backend`。
- `Arc<RwLock<StorageRuntime>>`，配置变更立即替换；Redis Pub/Sub `storage.config.changed` 通知其他副本；60s TTL 兜底重载。
- 缺失后端配置时，旧资源读取返回明确错误（`storage_backend_unavailable`）。
- 健康检查结果用于后台设置页；不缓存失败。

### 配置加密
- `STORAGE_ENCRYPTION_KEY`（32 字节，base64 或 hex）为当前密钥；`STORAGE_ENCRYPTION_KEYS_PREVIOUS` 逗号分隔历史密钥。
- 密文 `v1:base64(nonce||ciphertext)`（AES-256-GCM，随机 12 字节 nonce）。
- 解密依次尝试当前与历史；保存/轮换一律使用当前密钥。
- 缺当前密钥：设置只读、新上传走本地；环境变量 S3 凭证可兜底读取旧 S3 资源。
- `POST /api/v1/admin/storage/rotate-keys` 重加密 AK/SK；审计不含密钥。

## 4. 资源处理

- 魔数嗅探 `infer`；图片 `PNG/JPEG/WebP/GIF`，附件 `PDF/ZIP`；SVG/HTML 拒绝。
- 图片 ≤5MB、最长边 ≤4096、总像素上限；附件 ≤20MB；重编码后 >5MB 拒绝。
- `kamadak-exif` 读 Orientation → 旋转；`image` 重编码去元数据；JPEG 质量 90；GIF 保留动画（限帧数/总像素）；动画 WebP 拒绝。
- 文件名清洗：去路径、控制字符、CR/LF、引号，截断 ≤200 字符。
- 缩略图 256px 长边 WebP（透明保留；GIF 取首帧）；失败不阻断上传，前端回退原图。
- sha256 存原图；不做去重。
- 全部解码/编码/哈希在 `spawn_blocking`。

### 头像
- ≤2MB 图片；EXIF 方向纠正后居中裁剪正方形 → 512×512 WebP（透明保留）；GIF/动画 WebP 取首帧/拒绝动画。
- 资源：`kind=image, mime=image/webp, ext=webp, original_name=avatar.webp, 512×512`，`scope_type=avatar, scope_id=user_id, uploaded_by=user_id`；另生成 256×256 缩略图。不保留原始上传文件。

## 5. 引用与可见性

保存题目/公告/比赛时解析 Markdown 中 `/api/v1/assets/{public_id}`：
- 题目：`statement_md`、`input_md`、`output_md`、`hint_md`、`samples[].explanation`
- 公告：`content_md`；比赛：`description_md`

同一事务内替换该内容旧引用并插入新引用（按 field）。绑定矩阵：

| 资源当前 scope | 目标内容 | 结果 |
| --- | --- | --- |
| unbound | Admin 任意；Teacher 自建比赛 | 绑定 |
| 已绑定当前内容 | 同内容 | 通过 |
| global | 公开内容 | 通过 |
| global | 隐藏/未发布内容 | 拒绝 `asset_public_scope_forbidden` |
| 其他 scope | 不匹配 | 拒绝 `asset_scope_mismatch` |
| 不存在/已删除 | — | 拒绝 `asset_not_found` |

内容公开 → 隐藏时重新校验，存在 global 引用则拒绝保存。引用表用于删除保护、资源库“被谁使用”、未引用筛选、题目包导出；头像 approved 后写 `user/avatar` 引用。
`unreferenced` 筛选排除 `scope_type=avatar`。对外错误只带 public_id。

## 6. API 契约（摘要）

### 资源
| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST | `/api/v1/assets` | multipart：file、purpose(problem/announcement/contest/global)、scope_id；Admin/Teacher |
| GET | `/api/v1/assets/{public_id}` | 读取；单区间 Range 206，多区间 416，ETag 304 |
| GET | `/api/v1/assets/{public_id}/thumb` | 256px WebP |
| DELETE | `/api/v1/assets/{public_id}` | 软删除；有引用 409 |
| POST | `/api/v1/assets/{public_id}/restore` | 恢复 |
| DELETE | `/api/v1/admin/assets/{public_id}/purge` | 仅 Admin、仅回收站 |
| POST | `/api/v1/admin/assets/batch-delete` / `batch-restore` / `batch-purge` | 逐项 public_id 结果 |
| GET | `/api/v1/admin/assets` | status/kind/scope/review/uploader/q/from/to/unreferenced；分页 |
| GET | `/api/v1/admin/assets/{public_id}/references` | 引用列表 |
| GET | `/api/v1/admin/assets/usage` | 用量/配额/后端分布 |
| GET | `/api/v1/contests/{id}/assets` | Teacher/Admin 本比赛资源 |

### 存储
| 方法 | 路径 |
| --- | --- |
| GET/PUT | `/api/v1/admin/storage` |
| POST | `/api/v1/admin/storage/test` |
| POST | `/api/v1/admin/storage/rotate-keys` |
| POST | `/api/v1/admin/storage/migrations` |
| GET | `/api/v1/admin/storage/migrations/{id}` |
| POST | `/api/v1/admin/storage/migrations/{id}/cancel` |

### 头像
| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/v1/users/me/avatar` | approved/pending/rejected + can_upload/upload_enabled |
| POST | `/api/v1/users/me/avatar` | 需登录 + 邮箱已验证；审核开 202，关 200 |
| DELETE | `/api/v1/users/me/avatar` | 移除自定义头像 |
| DELETE | `/api/v1/users/me/avatar/pending` | 取消待审 |
| GET | `/api/v1/admin/avatars` | status/q/分页 |
| POST | `/api/v1/admin/avatars/{public_id}/approve` / `reject` | 审核 |
| DELETE | `/api/v1/admin/users/{id}/avatar` | 重置 |
| GET | `/api/v1/admin/avatars/pending-count` | 角标 |

### 题目包
| 方法 | 路径 |
| --- | --- |
| GET | `/api/v1/admin/problems/{id}/export/package` |
| POST | `/api/v1/admin/problems/import/package` |
| POST | `/api/v1/admin/problems/import/package/ticket` |
| POST | `/api/v1/admin/problems/{id}/export/package/ticket` |
| POST | `/api/v1/package/import`（Bearer ticket，直连） |
| GET | `/api/v1/package/export/{ticket}`（一次性下载） |

## 7. 可见性判定

```text
asset deleted                  -> Admin preview only (private,no-store); others 404
asset.scope = problem          -> problem visible? public : (creator/contest participant with access)
asset.scope = announcement     -> published? public : Admin
asset.scope = contest          -> contest visible/joined? public/participant : Admin + owner
asset.scope = avatar           -> approved: public; pending: uploader+Admin; rejected/canceled: Admin
asset.scope = global/unbound   -> Admin; bound public content decides (references)
```

隐藏/未发布内容引用的资源读取时按引用目标的可见性判定，而不是仅看资源自身 scope。

## 8. 清理与容量

- 启动 + 每日：未绑定 > `unbound_ttl_hours` 的资源彻底删除。
- 每日：回收站 > `trash_retention_days` purge（存储删除失败则保留行重试）。
- 每日：pending 头像 > `avatar_pending_ttl_days` 自动 canceled/rejected 并通知。
- 未引用但未删除资源不自动清理，仅提供筛选 + 手动删除。
- `used_bytes = assets.size_bytes + asset_variants.size_bytes`（含回收站/头像）；默认 50GB，0 不限；80% 警告。
- 本地写前检查可用空间 ≥ `min_free_bytes + 新文件大小`；不足 `storage_disk_full`；超额 `storage_quota_exceeded`。

## 9. 迁移任务

- 表记录任务；worker `FOR UPDATE SKIP LOCKED` 领取 pending。
- 复制原图 + 缩略图；校验 sha256/size；成功后更新 asset/variant 的 backend 与 object_key；源对象保留。
- 覆盖 active + trashed + avatar；新上传按当前 default_backend。
- public_id 不变；失败重试/可取消；目标未配置、磁盘/配额不足给出可读错误。

## 10. 题目包与票据

- ZIP：`manifest.json`、`problem.xml`、`assets/{old_public_id}/{filename}`、`testdata/`。
- manifest 只含 public_id；`problem.xml` 复用 FPS 1.2 导出；Markdown 保留旧 public_id，导入按映射重写。
- 导出通过 `asset_references` 收集资源；缺失资源直接报错；包含 global 副本；外部 URL 原样保留并提示。
- 导入校验条目数、解压总大小、单条大小、路径穿越、符号链接；预检容量；失败整体回滚并清理。
- 一次性票据：Redis `sha256(ticket)` → `{user_id,purpose,problem_id,max_bytes}`，TTL 10 分钟，GETDEL；Bearer 直连无 Cookie；CORS 白名单 `PACKAGE_DIRECT_ORIGINS`；`PACKAGE_DIRECT_BASE_URL` 决定直连地址；日志不记明文。

## 11. 头像状态机

```text
(no avatar) --upload(review on)--> pending --approve--> approved (users.* 更新, 通知)
                                      │ --reject--> rejected (软删, 通知)
                                      │ --re-upload/cancel--> canceled (软删)
                                      │ --7d timeout--> canceled/rejected (通知)
(no avatar) --upload(review off)--> approved
approved --replace--> old approved 软删 30 天
approved --admin reset--> 清除 users.*, 删引用, 软删, 审计
```

- pending 资源仅上传者与 Admin 可读；头像 URL 只解析 approved。
- 关闭上传只阻止新上传，已有 approved/pending 不受影响；审核仍可继续。
- `avatar_url(provider, email, Option<Uuid>)`：有 custom public_id → `/api/v1/assets/{public_id}`；否则 Cravatar/Gravatar；`none` → None。
- `UserInfo` 增加 `avatar_is_custom`；通知 kind 新增 `avatar_approved`、`avatar_rejected`。

## 12. 前端

- `MarkdownEditor.vue`：v-model；工具栏（加粗/斜体/代码/链接/标题/图片/附件/预览）；粘贴/拖拽上传；多文件顺序上传；进度/失败提示；插入 `![name](url)` / `[name](url)`；props `modelValue/rows/placeholder/purpose/scopeId`。
- 接入：`AdminProblemsView`（题面/输入/输出/提示）、`AdminAnnouncementsView`、`AdminContestsView`（含“本比赛资源”）。
- `/admin/assets`：活跃/回收站 Tab、用量卡片、筛选、public_id 短码、复制 URL/Markdown、引用、软删/恢复/purge、批量。
- `AdminSettingsView` 增加“存储与资源”；`/admin/avatars` 审核页；`AdminUserDetailView` 重置头像；个人中心头像卡片。
- 通知中心补头像通过/驳回文案。

## 13. 部署与运维

- compose 新增 `asset_data` 卷 → `/data/assets`；环境变量 `ASSETS_DATA_DIR`、`STORAGE_BACKEND`、`STORAGE_ENCRYPTION_KEY`、`STORAGE_ENCRYPTION_KEYS_PREVIOUS`、`S3_*`、`PACKAGE_DIRECT_BASE_URL`、`PACKAGE_DIRECT_ORIGINS`。
- 本地 CI 起 SILO（MinIO 兼容）并创建 bucket；OSS 真桶验收通过私密卡片注入 AK/SK，只写 `hgoj-ci/{run_id}/` 前缀，结束清理测试对象，保留桶。
- `assets.hgoj.ac` 本期仅预留：DNS-only CNAME → `hgoj.oss-cn-hongkong.aliyuncs.com`，准备 TLS；不参与读取。
- 备份三件套：PostgreSQL + `asset_data`（或 S3 bucket）+ 加密主密钥，必须一起备份。
- 阿里云 OSS 配置：`provider=aliyun_oss`、`region=cn-hongkong`、`bucket=hgoj`、`prefix`、virtual-host endpoint、`disable_bulk_delete=true`；桶保持私有。

## 14. 主要文件

后端：`migrations/0019_asset_storage.sql`、`domain/src/assets.rs`、`domain/src/profile.rs`、`db/src/assets.rs`、`db/src/users.rs`、`api/src/storage/*`、`api/src/routes/{assets,avatars,packages,storage_admin}.rs`、`api/src/state.rs`、`api/src/main.rs`、`api/src/audit/registry.rs`、`api/src/openapi.rs`、`api/tests/storage_matrix.rs`。
前端：`MarkdownEditor.vue`、`UserAvatar.vue`、`api/assets.ts`、`AdminAssetsView.vue`、`AdminAvatarsView.vue`、`AdminProblemsView.vue`、`AdminAnnouncementsView.vue`、`AdminContestsView.vue`、`AdminSettingsView.vue`、`views/profile/SettingsSection.vue`、router/nav、i18n、`frontend/tests/`。
部署/文档：compose 三套、`.env.prod.example`、`deploy/README.md`、`scripts/local-ci.sh`、`docker-compose.silo.yml`、`docker-compose.rustfs.yml`（可选）、`scripts/storage-matrix.sh`、`docs/releases/v3.19.0/STORAGE_ACCEPTANCE.md`。

## 15. 风险

| 风险 | 缓解 |
| --- | --- |
| public_id 与内部 id 混用 | 全链路 public_id；集成测试覆盖数字 id 404 |
| 隐藏题资源泄露 | 隐藏内容强制私有绑定 + 公开转隐藏校验 |
| 头像待审内容公开 | pending 仅上传者/Admin；URL 只解析 approved |
| 主密钥丢失 | 三件套备份文档 + 启动告警 + 环境变量兜底 |
| OSS 仅支持 virtual-host | provider=aliyun_oss 自动拼 bucket 子域 |
| OSS 不支持批量删除/尾随校验 | `disable_bulk_delete=true`；早期 spike 校验 |
| AK/SK 泄露 | 私密卡片注入、最小权限 RAM、不入库/日志、验收后轮换 |
| 256MB 票据滥用 | 短 TTL、单次、绑定用户/用途、CORS 白名单、不记明文 |
| ZIP 攻击 | 条目/解压大小限制、路径穿越/符号链接拒绝 |
| 公开缓存导致删除后仍可见 | public_id 不复用；文档说明 |
