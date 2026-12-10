<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Delete, Download } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AuditLogFacets,
  type AuditLogFacetsResponse,
  type AuditLogItem,
  type AuditRetentionView,
} from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import AuditLogDetailDrawer from './components/AuditLogDetailDrawer.vue'
import {
  EMPTY_AUDIT_FILTERS,
  actionLabel,
  actorKindLabel,
  buildAuditQuery,
  categoryLabel,
  operationLabel,
  outcomeLabel,
  outcomeTagType,
  roleLabel,
  severityLabel,
  severityTagType,
  sourceLabel,
  targetLabel,
  targetTypeLabel,
  type AuditLogFilters,
} from './auditLogUtils'

const { t } = useI18n()
const translate = (key: string) => t(key)

const loading = ref(false)
const items = ref<AuditLogItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const filters = reactive<AuditLogFilters>({ ...EMPTY_AUDIT_FILTERS })
const range = ref<[Date, Date] | null>(null)
const facets = ref<AuditLogFacets | null>(null)
const retention = ref<AuditRetentionView | null>(null)
const facetsError = ref(false)

const selected = ref<AuditLogItem | null>(null)
const drawerVisible = ref(false)

const exportLoading = ref(false)
const pruneVisible = ref(false)
const pruneSaving = ref(false)
const pruneForm = reactive({
  before_days: 180,
  category: '',
  source: '',
})

const STATIC_SOURCES = ['web', 'api', 'judge', 'desktop', 'system']
const STATIC_CATEGORIES = ['admin', 'auth', 'security', 'system', 'judge', 'desktop', 'other']
const STATIC_SEVERITIES = ['info', 'warning', 'critical']
const STATIC_OUTCOMES = ['success', 'failure', 'denied']
const STATIC_ACTOR_KINDS = ['user', 'system', 'judge', 'api_token', 'anonymous']

type FacetKey =
  | 'sources'
  | 'categories'
  | 'actions'
  | 'operations'
  | 'severities'
  | 'outcomes'
  | 'actor_kinds'
  | 'target_types'

function facetValues(key: FacetKey): string[] {
  return facets.value?.[key]?.map((item) => item.value) ?? []
}

function mergeOptions(staticValues: string[], facetKey: FacetKey): string[] {
  return [...new Set([...facetValues(facetKey), ...staticValues])]
}

const sourceOptions = computed(() => mergeOptions(STATIC_SOURCES, 'sources'))
const categoryOptions = computed(() => mergeOptions(STATIC_CATEGORIES, 'categories'))
const severityOptions = computed(() => mergeOptions(STATIC_SEVERITIES, 'severities'))
const outcomeOptions = computed(() => mergeOptions(STATIC_OUTCOMES, 'outcomes'))
const actorKindOptions = computed(() => mergeOptions(STATIC_ACTOR_KINDS, 'actor_kinds'))
const actionOptions = computed(() => facetValues('actions'))
const operationOptions = computed(() => facetValues('operations'))
const targetTypeOptions = computed(() => facetValues('target_types'))

const retentionText = computed(() => {
  const info = retention.value
  if (!info) return ''
  const base = t('adminAudit.retentionNotice', { days: info.default_days })
  const overrides = Object.entries(info.overrides ?? {})
  if (!overrides.length) return base
  const detail = overrides
    .map(([category, days]) => `${categoryLabel(category, translate)} (${days}d)`)
    .join(', ')
  return `${base} ${t('adminAudit.retentionOverrides', { overrides: detail })}`
})

function currentQuery(pageValue = page.value, sizeValue = pageSize.value) {
  return buildAuditQuery({
    ...filters,
    range: range.value,
    page: pageValue,
    pageSize: sizeValue,
  })
}

async function fetchFacets() {
  facetsError.value = false
  const { data, error } = await api.GET('/api/v1/admin/audit-logs/facets')
  if (error || !data) {
    facetsError.value = true
    ElMessage.error(extractApiError(error, 'adminAudit.messages.facetsFailed'))
    return
  }
  const payload = data as AuditLogFacetsResponse
  facets.value = payload.facets
  retention.value = payload.retention
}

async function fetchList() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/audit-logs', {
      params: { query: currentQuery() },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'adminAudit.messages.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
  } finally {
    loading.value = false
  }
}

function applyFilters() {
  page.value = 1
  void fetchList()
}

function resetFilters() {
  Object.assign(filters, EMPTY_AUDIT_FILTERS)
  range.value = null
  page.value = 1
  void fetchList()
}

function onPageChange(next: number) {
  page.value = next
  void fetchList()
}

function onSizeChange(size: number) {
  pageSize.value = size
  page.value = 1
  void fetchList()
}

function openDetail(row: AuditLogItem) {
  selected.value = row
  drawerVisible.value = true
}

function durationText(row: AuditLogItem): string {
  return row.duration_ms == null ? '-' : `${row.duration_ms} ms`
}

function openPrune() {
  const preferred = retention.value?.default_days ?? 180
  pruneForm.before_days = preferred > 0 ? preferred : 180
  pruneForm.category = ''
  pruneForm.source = ''
  pruneVisible.value = true
}

async function exportCsv() {
  if (total.value === 0) {
    ElMessage.warning(t('adminAudit.export.empty'))
    return
  }
  exportLoading.value = true
  try {
    const query = currentQuery(1, 1)
    const params = new URLSearchParams()
    for (const [key, value] of Object.entries(query)) {
      if (value !== undefined && value !== '') params.set(key, String(value))
    }
    const response = await fetch(`/api/v1/admin/audit-logs/export?${params.toString()}`, {
      credentials: 'include',
    })
    if (!response.ok) throw new Error(t('adminAudit.export.failed'))
    if (response.headers.get('x-audit-export-truncated') === '1') {
      ElMessage.warning(t('adminAudit.export.truncated'))
    }
    const blob = await response.blob()
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-')
    anchor.href = url
    anchor.download = `${t('adminAudit.export.filename')}-${stamp}.csv`
    anchor.click()
    anchor.remove()
    URL.revokeObjectURL(url)
  } catch (error: unknown) {
    ElMessage.error(error instanceof Error ? error.message : t('adminAudit.export.failed'))
  } finally {
    exportLoading.value = false
  }
}

async function submitPrune() {
  const days = Number(pruneForm.before_days)
  if (!Number.isInteger(days) || days < 1 || days > 3650) {
    ElMessage.warning(t('adminAudit.prune.invalidDays'))
    return
  }
  pruneSaving.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/audit-logs/prune', {
      body: {
        before_days: days,
        category: pruneForm.category || null,
        source: pruneForm.source || null,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'adminAudit.prune.failed'))
    }
    ElMessage.success(t('adminAudit.prune.success', { count: data.deleted }))
    pruneVisible.value = false
    await Promise.all([fetchList(), fetchFacets()])
  } catch (error: unknown) {
    ElMessage.error(error instanceof Error ? error.message : t('adminAudit.prune.failed'))
  } finally {
    pruneSaving.value = false
  }
}

onMounted(() => {
  void Promise.all([fetchFacets(), fetchList()])
})
</script>

<template>
  <div class="audit-page">
    <div class="audit-toolbar">
      <div>
        <h1 class="audit-title">{{ t('adminAudit.title') }}</h1>
        <p class="audit-subtitle">{{ t('adminAudit.subtitle') }}</p>
      </div>
      <div class="audit-toolbar-actions">
        <el-button :icon="Download" :loading="exportLoading" @click="exportCsv">
          {{ t('adminAudit.export.button') }}
        </el-button>
        <el-button type="danger" plain :icon="Delete" @click="openPrune">
          {{ t('adminAudit.prune.button') }}
        </el-button>
      </div>
    </div>

    <el-alert
      v-if="retentionText"
      class="audit-retention"
      type="info"
      :closable="false"
      show-icon
      :title="retentionText"
    />

    <el-alert
      v-if="facetsError"
      class="audit-retention"
      type="warning"
      :closable="false"
      show-icon
      :title="t('adminAudit.messages.facetsFailed')"
    />

    <div class="surface-card audit-filters">
      <el-form class="audit-filter-form" label-position="top" @submit.prevent>
        <el-form-item :label="t('adminAudit.filters.source')">
          <el-select v-model="filters.source" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in sourceOptions"
              :key="option"
              :label="sourceLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.category')">
          <el-select v-model="filters.category" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in categoryOptions"
              :key="option"
              :label="categoryLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.action')">
          <el-select
            v-model="filters.action"
            clearable
            filterable
            allow-create
            default-first-option
            :placeholder="t('adminAudit.filters.actionPlaceholder')"
          >
            <el-option v-for="option in actionOptions" :key="option" :label="option" :value="option" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.operation')">
          <el-select
            v-model="filters.operation"
            clearable
            filterable
            allow-create
            default-first-option
            :placeholder="t('adminAudit.filters.all')"
          >
            <el-option
              v-for="option in operationOptions"
              :key="option"
              :label="operationLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.severity')">
          <el-select v-model="filters.severity" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in severityOptions"
              :key="option"
              :label="severityLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.outcome')">
          <el-select v-model="filters.outcome" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in outcomeOptions"
              :key="option"
              :label="outcomeLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.actorKind')">
          <el-select v-model="filters.actorKind" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in actorKindOptions"
              :key="option"
              :label="actorKindLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.actor')">
          <el-input v-model="filters.actor" clearable @keyup.enter="applyFilters" />
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.targetType')">
          <el-select
            v-model="filters.targetType"
            clearable
            filterable
            allow-create
            default-first-option
            :placeholder="t('adminAudit.filters.all')"
          >
            <el-option
              v-for="option in targetTypeOptions"
              :key="option"
              :label="targetTypeLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.filters.targetId')">
          <el-input v-model="filters.targetId" clearable @keyup.enter="applyFilters" />
        </el-form-item>
        <el-form-item class="audit-filter-range" :label="t('adminAudit.filters.timeRange')">
          <el-date-picker
            v-model="range"
            type="datetimerange"
            clearable
            :start-placeholder="t('adminAudit.filters.startTime')"
            :end-placeholder="t('adminAudit.filters.endTime')"
          />
        </el-form-item>
        <el-form-item class="audit-filter-keyword" :label="t('adminAudit.filters.keyword')">
          <el-input
            v-model="filters.q"
            clearable
            :placeholder="t('adminAudit.filters.keywordPlaceholder')"
            @keyup.enter="applyFilters"
          />
        </el-form-item>
        <el-form-item class="audit-filter-actions">
          <el-button type="primary" @click="applyFilters">{{ t('adminAudit.filters.apply') }}</el-button>
          <el-button @click="resetFilters">{{ t('adminAudit.filters.reset') }}</el-button>
        </el-form-item>
      </el-form>
    </div>

    <div class="surface-card audit-table-card">
      <div class="scroll-x">
        <el-table
          v-loading="loading"
          :data="items"
          row-key="id"
          :empty-text="t('adminAudit.table.empty')"
          @row-click="openDetail"
        >
          <el-table-column :label="t('adminAudit.table.time')" width="180">
            <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.severity')" width="100">
            <template #default="{ row }">
              <el-tag :type="severityTagType(row.severity)" size="small">
                {{ severityLabel(row.severity, translate) }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.source')" width="110">
            <template #default="{ row }">{{ sourceLabel(row.source, translate) }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.actor')" min-width="160">
            <template #default="{ row }">
              <div class="audit-actor">
                <span class="audit-actor-name">
                  {{ row.actor_username || t('adminAudit.table.anonymous') }}
                </span>
                <el-tag v-if="row.actor_role" size="small" type="info">
                  {{ roleLabel(row.actor_role, translate) }}
                </el-tag>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.action')" min-width="220">
            <template #default="{ row }">
              <div class="audit-action">
                <span>{{ actionLabel(row, translate) }}</span>
                <code class="audit-action-key">{{ row.action }}</code>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.target')" min-width="180">
            <template #default="{ row }">{{ targetLabel(row, translate) }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.outcome')" width="130">
            <template #default="{ row }">
              <el-tag :type="outcomeTagType(row.outcome)" size="small">
                {{ outcomeLabel(row.outcome, translate) }}
              </el-tag>
              <span class="audit-status">{{ row.status_code }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.ip')" width="140">
            <template #default="{ row }">{{ row.client_ip || '-' }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.duration')" width="100">
            <template #default="{ row }">{{ durationText(row) }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAudit.table.detail')" width="84" align="right">
            <template #default="{ row }">
              <el-button size="small" @click.stop="openDetail(row)">
                {{ t('adminAudit.table.detail') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </div>

      <div class="audit-pager">
        <el-pagination
          :current-page="page"
          :page-size="pageSize"
          :total="total"
          :page-sizes="[20, 50, 100]"
          layout="total, sizes, prev, pager, next"
          @current-change="onPageChange"
          @size-change="onSizeChange"
        />
      </div>
    </div>

    <AuditLogDetailDrawer v-model="drawerVisible" :item="selected" />

    <el-dialog v-model="pruneVisible" :title="t('adminAudit.prune.title')" width="min(92vw, 520px)">
      <el-alert
        type="warning"
        :closable="false"
        show-icon
        :title="t('adminAudit.prune.hint')"
      />
      <el-form class="audit-prune-form" label-position="top">
        <el-form-item :label="t('adminAudit.prune.days')">
          <el-input-number
            v-model="pruneForm.before_days"
            :min="1"
            :max="3650"
            :placeholder="t('adminAudit.prune.daysPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('adminAudit.prune.category')">
          <el-select v-model="pruneForm.category" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in categoryOptions"
              :key="option"
              :label="categoryLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminAudit.prune.source')">
          <el-select v-model="pruneForm.source" clearable :placeholder="t('adminAudit.filters.all')">
            <el-option
              v-for="option in sourceOptions"
              :key="option"
              :label="sourceLabel(option, translate)"
              :value="option"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="pruneVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="pruneSaving" @click="submitPrune">
          {{ t('adminAudit.prune.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.audit-page {
  display: flex;
  flex-direction: column;
}

.audit-toolbar {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-4);
}

.audit-title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}

.audit-subtitle {
  margin: var(--space-1) 0 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.audit-toolbar-actions {
  display: flex;
  flex-shrink: 0;
  gap: var(--space-2);
}

.audit-retention {
  margin-bottom: var(--space-3);
}

.audit-filters {
  margin-bottom: var(--space-4);
}

.audit-filter-form {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-3);
  align-items: flex-end;
}

.audit-filter-form :deep(.el-form-item) {
  margin-bottom: 0;
}

.audit-filter-form :deep(.el-select),
.audit-filter-form :deep(.el-input) {
  width: 160px;
}

.audit-filter-range :deep(.el-date-editor) {
  width: 340px;
}

.audit-filter-keyword :deep(.el-input) {
  width: 220px;
}

.audit-filter-actions {
  margin-left: auto;
}

.audit-table-card {
  overflow: hidden;
}

.audit-actor {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.audit-actor-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.audit-action {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.audit-action-key {
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
  word-break: break-all;
}

.audit-status {
  margin-left: var(--space-1);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}

.audit-pager {
  display: flex;
  justify-content: flex-end;
  padding: var(--space-3) 0 0;
}

.audit-prune-form {
  margin-top: var(--space-4);
}

@media (max-width: 767.98px) {
  .audit-toolbar {
    flex-direction: column;
    align-items: stretch;
  }

  .audit-toolbar-actions {
    justify-content: flex-end;
  }

  .audit-filter-form :deep(.el-form-item),
  .audit-filter-form :deep(.el-select),
  .audit-filter-form :deep(.el-input) {
    width: 100%;
  }

  .audit-filter-range :deep(.el-date-editor),
  .audit-filter-keyword :deep(.el-input) {
    width: 100%;
  }

  .audit-filter-actions {
    margin-left: 0;
  }
}
</style>
