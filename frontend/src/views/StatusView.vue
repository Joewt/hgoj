<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { Refresh } from '@element-plus/icons-vue'
import { api, type JudgeResult, type LanguageRow, type SubmissionSummary } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import ResultBadge from '@/components/ResultBadge.vue'
import ProblemSelector from '@/components/selectors/ProblemSelector.vue'
import PageHeader from '@/components/ui/PageHeader.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { useResponsiveColumns } from '@/composables/useResponsiveColumns'

const { t } = useI18n()
const router = useRouter()
const route = useRoute()
const loading = ref(false)
const loadedOnce = ref(false)
const loadError = ref(false)
const items = ref<SubmissionSummary[]>([])
const languages = ref<LanguageRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)

const filterProblemId = ref<number | null>(null)
const filterUsername = ref(typeof route.query.username === 'string' ? route.query.username : '')
const filterResult = ref<JudgeResult | ''>('')
const filterLangId = ref<number | ''>('')

const { isColumnVisible } = useResponsiveColumns([
  { key: 'id', priority: 'primary' },
  { key: 'problem', priority: 'primary' },
  { key: 'user', priority: 'primary' },
  { key: 'result', priority: 'primary' },
  { key: 'language', priority: 'secondary' },
  { key: 'time', priority: 'secondary' },
  { key: 'memory', priority: 'secondary' },
  { key: 'submittedAt', priority: 'secondary' },
])

const hasActiveFilters = computed(
  () =>
    filterProblemId.value !== null ||
    !!filterUsername.value.trim() ||
    filterResult.value !== '' ||
    filterLangId.value !== '',
)

let autoRefreshTimer: number | null = null

const resultOptions: { labelKey: string; value: JudgeResult }[] = [
  { labelKey: 'common.verdict.accepted', value: 'accepted' },
  { labelKey: 'common.verdict.wrongAnswer', value: 'wrong_answer' },
  { labelKey: 'common.verdict.timeLimitExceeded', value: 'time_limit_exceeded' },
  { labelKey: 'common.verdict.memoryLimitExceeded', value: 'memory_limit_exceeded' },
  { labelKey: 'common.verdict.runtimeError', value: 'runtime_error' },
  { labelKey: 'common.verdict.compileError', value: 'compile_error' },
  { labelKey: 'common.verdict.presentationError', value: 'presentation_error' },
  { labelKey: 'common.verdict.outputLimitExceeded', value: 'output_limit_exceeded' },
]

async function fetchStatus(silent = false) {
  if (!silent) {
    loading.value = true
    loadError.value = false
  }
  try {
    const { data, error } = await api.GET('/api/v1/submissions', {
      params: {
        query: {
          problem_id: filterProblemId.value ?? undefined,
          username: filterUsername.value.trim() || undefined,
          result: filterResult.value || undefined,
          language_id: filterLangId.value === '' ? undefined : filterLangId.value,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (error || !data) {
      if (!silent) loadError.value = true
      return
    }
    items.value = data.items
    total.value = data.total
    loadedOnce.value = true
  } catch {
    if (!silent) loadError.value = true
  } finally {
    loading.value = false
  }
}

function handleFilter() {
  if (page.value === 1) {
    fetchStatus()
  } else {
    page.value = 1
  }
}

function resetFilters() {
  filterProblemId.value = null
  filterUsername.value = ''
  filterResult.value = ''
  filterLangId.value = ''
  page.value = 1
  fetchStatus()
}

function formatMem(kb?: number | null) {
  if (kb == null) return '-'
  return kb >= 1024 ? `${(kb / 1024).toFixed(1)} MB` : `${kb} KB`
}

watch(page, () => fetchStatus())

onMounted(async () => {
  const { data } = await api.GET('/api/v1/languages')
  if (data) languages.value = data
  await fetchStatus()
  autoRefreshTimer = window.setInterval(() => {
    if (items.value.some((s) => s.status === 'queued' || s.status === 'judging')) {
      fetchStatus(true)
    }
  }, 2000)
})

onBeforeUnmount(() => {
  if (autoRefreshTimer !== null) window.clearInterval(autoRefreshTimer)
})
</script>

<template>
  <div class="page-container">
    <PageHeader :title="t('status.title')">
      <template #actions>
        <div class="filter-bar">
          <div class="filter-problem">
            <ProblemSelector
              v-model="filterProblemId"
              scope="public"
              size="small"
              @change="handleFilter"
            />
          </div>
          <el-input
            v-model="filterUsername"
            :placeholder="t('status.filters.usernamePlaceholder')"
            clearable
            size="small"
            class="filter-user"
            @keyup.enter="handleFilter"
            @clear="handleFilter"
          />
          <el-select
            v-model="filterResult"
            :placeholder="t('status.filters.result')"
            clearable
            size="small"
            class="filter-result"
            @change="handleFilter"
          >
            <el-option v-for="opt in resultOptions" :key="opt.value" :label="t(opt.labelKey)" :value="opt.value" />
          </el-select>
          <el-select
            v-model="filterLangId"
            :placeholder="t('common.fields.language')"
            clearable
            size="small"
            class="filter-lang"
            @change="handleFilter"
          >
            <el-option v-for="lang in languages" :key="lang.id" :label="lang.name" :value="lang.id" />
          </el-select>
          <el-button size="small" type="primary" @click="handleFilter">{{ t('common.actions.filter') }}</el-button>
          <el-button size="small" :icon="Refresh" @click="fetchStatus()">{{ t('common.actions.refresh') }}</el-button>
        </div>
      </template>
    </PageHeader>

    <div class="surface-card table-wrap">
      <SkeletonBlock v-if="loading && !loadedOnce" preset="table" :rows="8" :loading="true" />
      <EmptyState v-else-if="loadError && !loadedOnce" variant="error" @retry="fetchStatus()" />
      <div v-else class="scroll-x">
        <el-table
          v-loading="loading"
          :data="items"
          class="w-full"
          row-class-name="clickable-row"
          @row-click="(row: SubmissionSummary) => router.push(`/submissions/${row.id}`)"
        >
          <el-table-column prop="id" :label="t('common.fields.id')" width="84">
            <template #default="{ row }">
              <span class="mono tabular-nums">#{{ row.id }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.problem')" min-width="190">
            <template #default="{ row }">
              <router-link :to="`/problems/${row.problem_id}`" class="link" @click.stop>
                #{{ row.problem_id }} {{ row.problem_title }}
              </router-link>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.user')" width="130">
            <template #default="{ row }">
              <span>{{ row.nickname }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.result')" width="180">
            <template #default="{ row }">
              <ResultBadge :status="row.status" :result="row.result" :masked="row.is_masked" />
            </template>
          </el-table-column>

          <el-table-column v-if="isColumnVisible('language')" :label="t('common.fields.language')" width="100">
            <template #default="{ row }">{{ row.language_name }}</template>
          </el-table-column>

          <el-table-column v-if="isColumnVisible('time')" :label="t('common.fields.time')" width="95" align="right">
            <template #default="{ row }">
              <span class="tabular-nums">{{ row.time_ms != null ? `${row.time_ms} ms` : '-' }}</span>
            </template>
          </el-table-column>

          <el-table-column v-if="isColumnVisible('memory')" :label="t('common.fields.memory')" width="105" align="right">
            <template #default="{ row }">
              <span class="tabular-nums">{{ formatMem(row.memory_kb) }}</span>
            </template>
          </el-table-column>

          <el-table-column v-if="isColumnVisible('submittedAt')" :label="t('common.fields.submittedAt')" width="180" align="right">
            <template #default="{ row }">
              <span class="time-text tabular-nums">{{ formatDateTime(row.queued_at) }}</span>
            </template>
          </el-table-column>

          <template #empty>
            <EmptyState
              compact
              :variant="loadError ? 'error' : hasActiveFilters ? 'no-result' : 'empty'"
              @retry="fetchStatus()"
              @reset="resetFilters"
            />
          </template>
        </el-table>
      </div>

      <div class="pagination-row">
        <el-pagination
          v-model:current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          background
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.filter-bar {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
}

.filter-problem { width: 220px; }
.filter-user { width: 140px; }
.filter-result { width: 170px; }
.filter-lang { width: 120px; }

.table-wrap {
  overflow: hidden;
}

.link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-medium);
}

.time-text {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.pagination-row {
  padding: 14px 16px;
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}

:deep(.clickable-row) {
  cursor: pointer;
}

@media (max-width: 767.98px) {
  .filter-problem,
  .filter-user,
  .filter-result,
  .filter-lang {
    width: 100%;
  }
}
</style>
