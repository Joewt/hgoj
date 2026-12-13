# HGOJ v3.19.0 实施清单

> 需求：[PRD](PRD.md) ｜ 设计：[DESIGN](DESIGN.md) ｜ 验收：[STORAGE_ACCEPTANCE](STORAGE_ACCEPTANCE.md)

## Steps

- [x] 1. 版本与文档骨架
- [x] 2. 数据模型
- [x] 3. 存储内核
- [x] 4. 资源处理
- [x] 5. 引用同步与绑定
- [x] 6. 资源 API
- [x] 7. 回收站与清理
- [x] 8. 容量与磁盘保护
- [x] 9. 后台资源库 API
- [x] 10. 存储设置与迁移工具
- [x] 11. 内容集成
- [x] 12. 头像管理
- [x] 13. 完整题目包
- [x] 14. 前端 MarkdownEditor
- [x] 15. 后台页面
- [x] 16. 部署与运维
- [x] 17. 测试与门禁（本地/DB/API/前端/OSS 全链路通过；SILO 本地/CI 全链路通过；MinIO 社区版已归档）
- [x] 18. 发布收尾

---

## 1. 版本与文档骨架
- [x] `docs/releases/v3.19.0/{PRD,DESIGN,TASKS}.md`
- [x] `backend/Cargo.toml` workspace 版本 `3.19.0`
- [x] `frontend/package.json` 版本 `3.19.0`
- [x] `openapi.rs` 版本字符串 `3.19.0`
- [x] `backend/migrations/0019_asset_storage.sql` 新建（不改历史迁移）

## 2. 数据模型
- [x] 迁移 0019：`assets` / `asset_variants` / `asset_references` / `storage_migration_jobs` / `users.avatar_asset*` / storage+avatar settings
- [x] `hgoj-domain::assets` 枚举（kind/scope/review/backend/provider/addressing）
- [x] `hgoj-db::assets` 模型与基础 CRUD
- [x] `UserRow` 增加 `avatar_asset_id` / `avatar_asset_public_id`，全部 SELECT/RETURNING 同步
- [x] 单元测试：public_id UUID、枚举解析、文件名清洗

## 3. 存储内核
- [x] `AssetStorage` trait（put/get/get_range/delete/health）
- [x] `LocalStorage`（yyyy/mm、临时文件+rename、0640、越界检查）
- [x] `S3Storage`（object_store 0.14、path/virtual、OSS 自动子域、disable_bulk_delete）
- [x] `StorageManager`（按记录后端读、默认后端写、RwLock 热加载）
- [x] 配置加密 v1 + 历史密钥轮换
- [x] Redis `storage.config.changed` 与 60s TTL 兜底
- [x] 健康检查（本地/S3）

## 4. 资源处理
- [x] 魔数嗅探、类型/大小/像素限制、SVG/HTML 拒绝
- [x] EXIF Orientation、去元数据重编码、GIF 动画、动画 WebP 拒绝
- [x] 256px WebP 缩略图（GIF 首帧、失败不阻断）
- [x] 头像 512×512 WebP 居中裁剪 + 256 缩略图
- [x] `spawn_blocking`、sha256

## 5. 引用同步与绑定
- [x] Markdown public_id 解析（UUID）
- [x] scope 绑定矩阵 + 错误码
- [x] 保存时同事务替换 `asset_references`
- [x] 隐藏内容拒绝 global；公开转隐藏重新校验
- [x] 未引用筛选排除头像

## 6. 资源 API
- [x] `POST /api/v1/assets`（multipart、CSRF、RBAC、限流）
- [x] `GET /api/v1/assets/{public_id}`（MIME/ETag/Range/304/416、缓存头）
- [x] `GET /api/v1/assets/{public_id}/thumb`
- [x] 软删除/恢复/purge
- [x] 数字 ID / 非法 UUID 一律 404

## 7. 回收站与清理
- [x] 引用保护 409；恢复原 scope / unbound
- [x] 30 天回收站清理
- [x] 未绑定 24h 清理
- [x] 7 天 pending 头像退回
- [x] 每日 + 启动任务

## 8. 容量与磁盘保护
- [x] 用量汇总含 variants/回收站/头像
- [x] 50GB 默认、0 不限、80% 警告
- [x] 本地 1GB 余量检查
- [x] 题目包导入前置预检

## 9. 后台资源库 API
- [x] `GET /admin/assets`（status/kind/scope/review/uploader/q/from/to/unreferenced）
- [x] `GET /admin/assets/{public_id}/references`
- [x] `GET /admin/assets/usage`
- [x] `GET /contests/{id}/assets`
- [x] 批量 delete/restore/purge，逐项 public_id

## 10. 存储设置与迁移工具
- [x] `GET/PUT /admin/storage`（脱敏 AK/SK）
- [x] `POST /admin/storage/test`
- [x] `POST /admin/storage/rotate-keys`
- [x] 迁移任务创建/查询/取消 + worker
- [x] 审计登记

## 11. 内容集成
- [x] 题目保存（statement/input/output/hint/samples）
- [x] 公告 content_md
- [x] 比赛 description_md
- [x] 可见性变更校验
- [x] 内容删除级联（绑定软删、global 仅删引用）

## 12. 头像管理
- [x] 用户 GET/POST/DELETE avatar、取消 pending
- [x] 审核 GET/approve/reject/reset/pending-count
- [x] 状态机与 7 天超时
- [x] `avatar_url` 扩展 public_id，全站返回点补字段
- [x] 通知 avatar_approved/avatar_rejected
- [x] 审计

## 13. 完整题目包
- [x] manifest + problem.xml + assets + testdata 导出
- [x] 导入校验、public_id 重写、整体回滚
- [x] 256MB 限制
- [x] 一次性票据签发/直传/直下
- [x] CORS 白名单与审计

## 14. 前端 MarkdownEditor
- [x] 工具栏与 v-model
- [x] 图片/附件类型大小校验
- [x] 粘贴/拖拽/多文件顺序上传/进度
- [x] 预览复用 MarkdownView
- [x] 接入题目/公告/比赛编辑页

## 15. 后台页面
- [x] `/admin/assets` 活跃/回收站/用量/筛选/批量
- [x] 存储设置与迁移
- [x] 题目包导入导出
- [x] `/admin/avatars` 审核页 + 导航角标
- [x] 个人中心头像卡片、用户详情重置
- [x] i18n zh-CN/en-US、tokens

## 16. 部署与运维
- [x] compose 三套 `asset_data` + 环境变量
- [x] `.env.prod.example`、`deploy/README.md`
- [x] `scripts/local-ci.sh` SILO
- [x] `docker-compose.silo.yml`
- [x] `docker-compose.rustfs.yml`（可选，不参与默认 CI）
- [x] OSS 文档与 `assets.hgoj.ac` 预留

## 17. 测试与门禁
- [x] 单元：类型/EXIF/缩略图/头像/解析/加密/容量/Range/票据/状态机
- [x] DB 集成：CRUD/引用/软删/清理/头像/迁移
- [x] API 集成：权限/可见性/Range/引用保护/头像/票据/包
- [x] 存储矩阵：本地通过 + OSS 真桶全链路通过
- [x] 存储矩阵：SILO（本地/CI 全链路通过）
- [x] 存储矩阵：RustFS（可选，本地全链路通过）
- [x] 前端测试
- [x] `cargo fmt` / `clippy -D warnings` / `cargo test --lib` / 集成
- [x] `export-openapi.sh`、`pnpm style:check` / `i18n:check` / `test` / `typecheck` / `build` / `audit`

## 18. 发布收尾
- [x] `CHANGELOG.md`
- [x] `RELEASE_NOTES.md`
- [x] `docs/releases/README.md` 版本总览
- [x] `AGENTS.md` 当前基线
- [x] 桌面端版本号同步（如发布）
