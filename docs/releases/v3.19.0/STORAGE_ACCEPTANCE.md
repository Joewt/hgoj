# v3.19.0 存储后端验收记录

> 状态：进行中 ｜ 最后更新：2026-12-12

## 1. 环境矩阵

| 后端 | 环境 | 结果 | 备注 |
| --- | --- | --- | --- |
| 本地卷 | 开发机 / CI | ✅ 通过 | `ASSETS_DATA_DIR` 临时目录，put/get/range/overwrite/delete/health |
| SILO (S3 path-style, MinIO-compatible) | CI/本地 | ✅ 全链路通过 | `pgsty/silo`，path-style；存储矩阵 + API 上传/读取/缩略图/Range/题目包导出导入/清理 |
| MinIO Community (S3 path-style) | — | ⚠️ 已归档 | 上游 2026-04-25 归档，Docker Hub 镜像下架；不再使用 |
| Adobe S3Mock (S3 path-style) | 本地备用 | ✅ 通过 | Apache-2.0，单容器自动建桶；可用于无 SILO 的环境 |
| RustFS (S3 path-style, optional) | 本地 | ✅ 全链路通过 | `rustfs/rustfs`，Apache-2.0，provider=`rustfs`，path-style；不参与默认 CI |
| 阿里云 OSS (`hgoj` @ `cn-hongkong`) | 预发布真桶 | ✅ 全链路通过 | `hgoj-ci/api-acceptance*/` 前缀；存储矩阵 + API 上传/读取/缩略图/Range/题目包导出导入；验收后已清理测试对象（保留桶） |

## 2. 阿里云 OSS 参数

- Provider：`aliyun_oss`
- Region：`cn-hongkong`
- Bucket：`hgoj`（私有）
- S3 兼容服务地址：`https://s3.oss-cn-hongkong.aliyuncs.com`
- object_store endpoint（virtual-host，含 bucket 子域）：`https://hgoj.s3.oss-cn-hongkong.aliyuncs.com`
- Addressing：`virtual`（OSS 强制；path-style 返回 403 `SecondLevelDomainForbidden`）
- `disable_bulk_delete=true`（OSS 不支持批量 DeleteObjects）
- 测试前缀：`hgoj-ci/{run_id}/`
- 自定义域名 `assets.hgoj.ac`：本期仅预留 DNS-only CNAME → `hgoj.oss-cn-hongkong.aliyuncs.com`，不参与读取。

## 3. 用例结果

> 执行日期：2026-12-12/13。OSS 凭证仅通过私密卡片注入环境变量，未写入文件、日志或提交。

### 3.1 本地
- [x] health put/get/head/delete
- [x] 小图/大图/PDF/ZIP 上传、读取、缩略图、Range、304
- [x] 公开/私有可见性、头像审核后读取
- [x] 软删/恢复/purge、回收站清理
- [x] 本地 ↔ 后端迁移（复制并切读，源保留）
- [x] 题目包导入/导出
- [x] 配额/用量、错误路径

### 3.2 SILO（MinIO 兼容）
- [x] 同上全部用例（path-style；`scripts/local-ci.sh` 与 `docker-compose.silo.yml`；API 全链路 1.54s 通过）

### 3.3 RustFS（可选）
- [x] storage matrix（health / put / get / range / delete）
- [x] API 全链路（后台配置 → 连接测试 → 上传/读取/缩略图/Range → 题目包导出导入 → 清理）
- [x] 测试对象清理；`docker-compose.rustfs.yml` 可选，不参与默认 CI

### 3.4 阿里云 OSS
- [x] health put/get/head/delete（2026-12-13 真桶通过）
- [x] put/get/range/overwrite/delete（存储矩阵通过）
- [x] virtual-host endpoint 自动拼 bucket 子域（无 403 SecondLevelDomainForbidden）
- [x] `disable_bulk_delete=true` 生效
- [x] 小图上传、读取、缩略图、Range 206（API 全链路通过）
- [x] 附件类型/大小校验（本地与 API 矩阵覆盖；OSS 复用同一处理链路）
- [x] 软删、purge、题目删除级联与测试对象清理（API 全链路通过）
- [x] 题目包导出/导入（API 全链路通过；256MB 手工大包待单独执行）
- [x] 用量统计包含 OSS 对象（API 返回 s3 用量）
- [x] 错误路径（错误 endpoint/凭证返回可读错误；缺主密钥只读保护）
- [x] AWS checksum / aws-chunked 兼容性（object_store 默认签名上传通过，无需 unsigned payload）
- [x] 后台配置 → 连接测试 → 切换默认后端 → 恢复本地（API 全链路通过）

## 4. 延迟记录

| 链路 | 操作 | 大小 | 实测 |
| --- | --- | --- | --- |
| cn-hongkong ↔ 上海 API | 存储矩阵 | health/put/get/range/delete | 5.71s（含 TLS 建连） |
| cn-hongkong ↔ 上海 API | OSS API 全链路 | 配置+连接测试+上传/读取/缩略图/Range+题目包往返+清理 | 10.30s / 11.03s（两次） |
| 本机 | SILO API 全链路 | 同上（path-style） | 1.54s |
| 本机 | RustFS API 全链路 | 同上（path-style） | 2.50s |

## 5. 遗留问题

1. **MinIO 社区版已停止维护**：上游仓库 2026-04-25 归档，Docker Hub `minio/minio` / `minio/mc` 已下架。CI/本地已切换到 **SILO**（`pgsty/silo`，MinIO 兼容分支），存储矩阵与 API 全链路均通过；**Adobe S3Mock** 作为无 SILO 环境的备用（本地也通过）。生产仍以阿里云 OSS 为主，自建可选 SILO / RustFS / SeaweedFS / Garage。
2. **OSS 全链路 API 验收已通过**：`v3_19_oss_full_asset_package_acceptance`（后台配置 → 连接测试 → 上传/读取/缩略图/Range → 题目包导出导入 → 清理）两次通过（10.30s / 11.03s）。复跑命令：
   ```bash
   cd backend && CI_REQUIRE_INTEGRATION=1 CI_REQUIRE_OSS=1 \
     TEST_DATABASE_URL=... TEST_REDIS_URL=... STORAGE_ENCRYPTION_KEY=... \
     TEST_OSS_REGION=cn-hongkong TEST_OSS_BUCKET=hgoj TEST_OSS_PREFIX=hgoj-ci/api-acceptance/ \
     TEST_OSS_ACCESS_KEY_ID=... TEST_OSS_SECRET_ACCESS_KEY=... \
     cargo test -p hgoj-api --test api_integration v3_19_oss_full -- --test-threads=1
   ```
3. **延迟分项记录**：已记录存储矩阵 5.71s 与 API 全链路 10.30/11.03s；256MB 大包上传/下载延迟待手工大包验收时补充。
4. **`assets.hgoj.ac`**：本期仅预留 DNS-only CNAME 与 TLS，未接入读取链路。
5. **AWS checksum / aws-chunked**：object_store 默认签名上传在 OSS 通过（health/put/get/range/delete 与 API 全链路）；如后续遇兼容问题可设置 `S3_UNSIGNED_PAYLOAD=1`。

## 6. 验收命令

```bash
# 本地 + SILO（默认 CI）
bash scripts/storage-matrix.sh silo
# 可选 RustFS（需先 docker compose -f docker-compose.rustfs.yml up -d）
bash scripts/storage-matrix.sh rustfs
# OSS（凭证只从环境变量读取）
TEST_OSS_ENDPOINT=... TEST_OSS_REGION=cn-hongkong TEST_OSS_BUCKET=hgoj \
TEST_OSS_ACCESS_KEY_ID=... TEST_OSS_SECRET_ACCESS_KEY=... TEST_OSS_PREFIX=hgoj-ci/$(date +%s) \
bash scripts/storage-matrix.sh oss
```
