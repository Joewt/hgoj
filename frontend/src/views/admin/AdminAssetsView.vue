<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Search, Delete, RefreshLeft, Refresh, CopyDocument, Link, View } from '@element-plus/icons-vue'
import { api, extractApiError, type Schemas } from '@/api/client'
import { fetchAssetUsage, formatBytes, assetThumbUrl, type AdminAssetItem, type AssetUsageResponse } from '@/api/assets'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const tab = ref<'active' | 'trashed'>('active')
const loading = ref(false)
const items = ref<AdminAssetItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const q = ref('')
const kind = ref('')
const scopeType = ref('')
const unreferenced = ref(false)
const selection = ref<AdminAssetItem[]>([])
const usage = ref<AssetUsageResponse | null>(null)
const references = ref<Schemas['AssetReferenceView'][]>([])
const refsVisible = ref(false)
const refsLoading = ref(false)

const usagePercent = computed(() => {
  if (!usage.value) return 0
  const max = usage.value.usage.max_total_bytes
  if (!max) return 0
  return Math.min(100, Math.round((usage.value.usage.total_bytes / max) * 100))
})

async function fetchUsage() {
  try {
    usage.value = await fetchAssetUsage()
  } catch {
    usage.value = null
  }
}

async function fetchList() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/assets', {
      params: {
        query: {
          status: tab.value,
          kind: kind.value || undefined,
          scope_type: scopeType.value || undefined,
          q: q.value.trim() || undefined,
          unreferenced: unreferenced.value || undefined,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

function onSelectionChange(rows: AdminAssetItem[]) {
  selection.value = rows
}

function batchKey(action: 'delete' | 'restore' | 'purge') {
  if (action === 'delete') return 'adminAssets.messages.batchDeleteConfirm'
  if (action === 'restore') return 'adminAssets.messages.batchRestoreConfirm'
  return 'adminAssets.messages.batchPurgeConfirm'
}

async function refresh() {
  page.value = 1
  await Promise.all([fetchList(), fetchUsage()])
}

function onThumbError(event: Event, fallbackUrl: string) {
  const img = event.target as HTMLImageElement | null
  if (!img || img.dataset.fallbackApplied) return
  img.dataset.fallbackApplied = '1'
  img.src = fallbackUrl
}

function shortId(id: string) {
  return id.slice(0, 8)
}

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success(t('adminAssets.messages.copied'))
  } catch {
    ElMessage.error(t('common.hints.copyFailed'))
  }
}

function markdown(row: AdminAssetItem) {
  const label = row.original_name.replace(/[[\]]/g, '')
  return row.kind === 'image' ? `![${label}](${row.url})` : `[${label}](${row.url})`
}

async function openReferences(row: AdminAssetItem) {
  refsVisible.value = true
  refsLoading.value = true
  references.value = []
  try {
    const { data } = await api.GET('/api/v1/admin/assets/{public_id}/references', {
      params: { path: { public_id: row.public_id } },
    })
    references.value = data ?? []
  } finally {
    refsLoading.value = false
  }
}

async function deleteOne(row: AdminAssetItem) {
  try {
    await ElMessageBox.confirm(
      t('adminAssets.messages.deleteConfirm', { name: row.original_name }),
      t('adminAssets.messages.deleteTitle'),
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/assets/{public_id}', { params: { path: { public_id: row.public_id } } })
    if (error) throw new Error(extractApiError(error, 'adminAssets.messages.deleteFailed'))
    ElMessage.success(t('adminAssets.messages.deleted'))
    await refresh()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('adminAssets.messages.deleteFailed'))
  }
}

async function restoreOne(row: AdminAssetItem) {
  const { error } = await api.POST('/api/v1/assets/{public_id}/restore', { params: { path: { public_id: row.public_id } } })
  if (error) {
    ElMessage.error(extractApiError(error, 'adminAssets.messages.restoreFailed'))
    return
  }
  ElMessage.success(t('adminAssets.messages.restored'))
  await refresh()
}

async function purgeOne(row: AdminAssetItem) {
  try {
    await ElMessageBox.confirm(
      t('adminAssets.messages.purgeConfirm', { name: row.original_name }),
      t('adminAssets.messages.purgeTitle'),
      { type: 'warning', confirmButtonClass: 'el-button--danger' },
    )
    const { error } = await api.DELETE('/api/v1/admin/assets/{public_id}/purge', { params: { path: { public_id: row.public_id } } })
    if (error) throw new Error(extractApiError(error, 'adminAssets.messages.purgeFailed'))
    ElMessage.success(t('adminAssets.messages.purged'))
    await refresh()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('adminAssets.messages.purgeFailed'))
  }
}

async function batch(action: 'delete' | 'restore' | 'purge') {
  const ids = selection.value.map((row) => row.public_id)
  if (!ids.length) return
  try {
    await ElMessageBox.confirm(
      t(batchKey(action), { count: ids.length }),
      t('adminAssets.messages.batchTitle'),
      { type: 'warning' },
    )
    const { data, error } = await api.POST(`/api/v1/admin/assets/batch-${action}`, { body: { public_ids: ids } })
    if (error || !data) throw new Error(extractApiError(error, 'adminAssets.messages.batchFailed'))
    const failed = data.results.filter((r) => !r.ok).length
    if (failed) ElMessage.warning(t('adminAssets.messages.batchPartial', { failed, total: ids.length }))
    else ElMessage.success(t('adminAssets.messages.batchDone', { count: ids.length }))
    await refresh()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('adminAssets.messages.batchFailed'))
  }
}

onMounted(refresh)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminAssets.title') }}</h1>
        <p class="sub">{{ t('adminAssets.subtitle') }}</p>
      </div>
      <el-button :icon="Refresh" @click="refresh">{{ t('common.actions.refresh') }}</el-button>
    </div>

    <div v-if="usage" class="usage-grid">
      <el-card shadow="never" class="usage-card">
        <div class="usage-head">
          <span>{{ t('adminAssets.usage.total') }}</span>
          <span class="tabular-nums">{{ formatBytes(usage.usage.total_bytes) }}</span>
        </div>
        <el-progress :percentage="usagePercent" :status="usage.warn_threshold_hit ? 'warning' : undefined" />
        <div class="usage-hint">
          {{ t('adminAssets.usage.quota', { used: formatBytes(usage.usage.total_bytes), max: usage.usage.max_total_bytes ? formatBytes(usage.usage.max_total_bytes) : t('adminAssets.usage.unlimited') }) }}
        </div>
      </el-card>
      <el-card shadow="never" class="usage-card">
        <el-descriptions :column="2" size="small">
          <el-descriptions-item :label="t('adminAssets.usage.images')">{{ formatBytes(usage.usage.image_bytes) }}</el-descriptions-item>
          <el-descriptions-item :label="t('adminAssets.usage.attachments')">{{ formatBytes(usage.usage.attachment_bytes) }}</el-descriptions-item>
          <el-descriptions-item :label="t('adminAssets.usage.trash')">{{ formatBytes(usage.usage.trash_bytes) }}</el-descriptions-item>
          <el-descriptions-item :label="t('adminAssets.usage.backend')">{{ usage.default_backend }}</el-descriptions-item>
        </el-descriptions>
      </el-card>
    </div>

    <div class="surface-card table-card">
      <el-tabs v-model="tab" @tab-change="() => refresh()">
        <el-tab-pane :label="t('adminAssets.tabs.active')" name="active" />
        <el-tab-pane :label="t('adminAssets.tabs.trashed')" name="trashed" />
      </el-tabs>

      <div class="filters">
        <el-input v-model="q" :placeholder="t('adminAssets.filters.search')" clearable class="filter-input" @keyup.enter="refresh">
          <template #prefix><el-icon><Search /></el-icon></template>
        </el-input>
        <el-select v-model="kind" clearable :placeholder="t('adminAssets.filters.kind')" class="filter-select" @change="refresh">
          <el-option value="image" :label="t('adminAssets.kind.image')" />
          <el-option value="attachment" :label="t('adminAssets.kind.attachment')" />
        </el-select>
        <el-select v-model="scopeType" clearable :placeholder="t('adminAssets.filters.scope')" class="filter-select" @change="refresh">
          <el-option value="problem" :label="t('adminAssets.scope.problem')" />
          <el-option value="announcement" :label="t('adminAssets.scope.announcement')" />
          <el-option value="contest" :label="t('adminAssets.scope.contest')" />
          <el-option value="global" :label="t('adminAssets.scope.global')" />
          <el-option value="unbound" :label="t('adminAssets.scope.unbound')" />
          <el-option value="avatar" :label="t('adminAssets.scope.avatar')" />
        </el-select>
        <el-checkbox v-model="unreferenced" @change="refresh">{{ t('adminAssets.filters.unreferenced') }}</el-checkbox>
        <div class="spacer" />
        <template v-if="tab === 'active'">
          <el-button :disabled="!selection.length" type="danger" plain @click="batch('delete')">{{ t('adminAssets.actions.batchDelete') }}</el-button>
        </template>
        <template v-else>
          <el-button :disabled="!selection.length" @click="batch('restore')">{{ t('adminAssets.actions.batchRestore') }}</el-button>
          <el-button :disabled="!selection.length" type="danger" plain @click="batch('purge')">{{ t('adminAssets.actions.batchPurge') }}</el-button>
        </template>
      </div>

      <div class="scroll-x">
        <el-table v-loading="loading" :data="items" class="w-full" @selection-change="onSelectionChange">
          <el-table-column type="selection" width="44" />
          <el-table-column :label="t('adminAssets.columns.preview')" width="88">
            <template #default="{ row }">
              <img
                v-if="row.kind === 'image'"
                :src="assetThumbUrl(row.public_id)"
                :alt="row.original_name"
                class="thumb"
                loading="lazy"
                @error="onThumbError($event, row.url)"
              />
              <span v-else class="file-kind">{{ row.ext.toUpperCase() }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAssets.columns.name')" min-width="220">
            <template #default="{ row }">
              <div class="name">{{ row.original_name }}</div>
              <div class="mono id-line">{{ shortId(row.public_id) }} · {{ row.mime }}</div>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAssets.columns.scope')" width="130">
            <template #default="{ row }">
              <el-tag size="small" effect="plain">{{ t(`adminAssets.scope.${row.scope}`) }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAssets.columns.size')" width="110">
            <template #default="{ row }">{{ formatBytes(row.size_bytes) }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAssets.columns.uploader')" width="140" prop="uploader_name" />
          <el-table-column :label="t('adminAssets.columns.references')" width="100" prop="reference_count" />
          <el-table-column :label="t('adminAssets.columns.createdAt')" width="170">
            <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
          </el-table-column>
          <el-table-column v-if="tab === 'trashed'" :label="t('adminAssets.columns.expires')" width="120">
            <template #default="{ row }">{{ t('adminAssets.daysLeft', { days: row.trash_days_left ?? 0 }) }}</template>
          </el-table-column>
          <el-table-column :label="t('common.fields.actions')" width="280" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="CopyDocument" :title="t('adminAssets.actions.copyUrl')" @click="copy(row.url)" />
              <el-button size="small" :icon="Link" :title="t('adminAssets.actions.copyMarkdown')" @click="copy(markdown(row))" />
              <el-button size="small" :icon="View" :title="t('adminAssets.actions.references')" @click="openReferences(row)" />
              <template v-if="tab === 'active'">
                <el-button size="small" type="danger" plain :icon="Delete" :title="t('common.actions.delete')" @click="deleteOne(row)" />
              </template>
              <template v-else>
                <el-button size="small" :icon="RefreshLeft" :title="t('adminAssets.actions.restore')" @click="restoreOne(row)" />
                <el-button size="small" type="danger" plain :icon="Delete" :title="t('adminAssets.actions.purge')" @click="purgeOne(row)" />
              </template>
            </template>
          </el-table-column>
        </el-table>
      </div>

      <div class="pager">
        <el-pagination
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :total="total"
          :page-sizes="[20, 50, 100]"
          layout="total, sizes, prev, pager, next"
          @current-change="fetchList"
          @size-change="refresh"
        />
      </div>
    </div>

    <el-drawer v-model="refsVisible" :title="t('adminAssets.references.title')" size="420px">
      <div v-loading="refsLoading">
        <el-empty v-if="!references.length" :description="t('adminAssets.references.empty')" />
        <ul v-else class="ref-list">
          <li v-for="ref in references" :key="`${ref.ref_type}-${ref.ref_id}-${ref.field}`">
            <router-link v-if="ref.ref_url" :to="ref.ref_url" class="ref-title ref-link">
              {{ ref.ref_title || `#${ref.ref_id}` }}
            </router-link>
            <div v-else class="ref-title">{{ ref.ref_title || `#${ref.ref_id}` }}</div>
            <div class="ref-meta">
              <el-tag size="small" effect="plain">{{ ref.ref_type }}</el-tag>
              <span class="mono">{{ ref.field }}</span>
            </div>
          </li>
        </ul>
      </div>
    </el-drawer>
  </div>
</template>

<style scoped>
.top-bar {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-5);
}
.title {
  margin: 0;
  font-size: var(--fs-2xl);
}
.sub {
  margin: var(--space-1) 0 0;
  color: var(--text-secondary);
}
.usage-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
  gap: var(--space-4);
  margin-bottom: var(--space-5);
}
.usage-card {
  border-radius: var(--radius-lg);
}
.usage-head {
  display: flex;
  justify-content: space-between;
  margin-bottom: var(--space-2);
  font-weight: var(--fw-semibold);
}
.usage-hint {
  margin-top: var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.table-card {
  padding: var(--space-4);
}
.filters {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
  margin: var(--space-3) 0;
}
.filter-input {
  width: 240px;
}
.filter-select {
  width: 150px;
}
.spacer {
  flex: 1;
}
.thumb {
  width: 48px;
  height: 48px;
  object-fit: cover;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
}
.file-kind {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 48px;
  height: 48px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}
.name {
  font-weight: var(--fw-medium);
  word-break: break-all;
}
.id-line {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.pager {
  display: flex;
  justify-content: flex-end;
  margin-top: var(--space-3);
}
.ref-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.ref-list li {
  padding: var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
}
.ref-title {
  font-weight: var(--fw-medium);
}
.ref-link {
  color: var(--brand-primary);
  text-decoration: none;
}
.ref-link:hover {
  text-decoration: underline;
}
.ref-meta {
  display: flex;
  gap: var(--space-2);
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
