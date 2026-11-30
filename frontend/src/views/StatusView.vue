<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { Refresh } from '@element-plus/icons-vue'
import { api, type JudgeResult, type LanguageRow, type SubmissionSummary } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import ResultBadge from '@/components/ResultBadge.vue'

const { t } = useI18n()
const router = useRouter()
const loading = ref(false)
const items = ref<SubmissionSummary[]>([])
const languages = ref<LanguageRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)

const filterProblemId = ref('')
const filterUsername = ref('')
const filterResult = ref<JudgeResult | ''>('')
const filterLangId = ref<number | ''>('')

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
  if (!silent) loading.value = true
  try {
    const pid = filterProblemId.value.trim() ? Number(filterProblemId.value.trim()) : undefined
    const { data } = await api.GET('/api/v1/submissions', {
      params: {
        query: {
          problem_id: Number.isFinite(pid) ? pid : undefined,
          username: filterUsername.value.trim() || undefined,
          result: filterResult.value || undefined,
          language_id: filterLangId.value === '' ? undefined : filterLangId.value,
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

function handleFilter() {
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
    <div class="header-row">
      <h1 class="page-title">{{ t('status.title') }}</h1>
      <div class="filter-bar">
        <el-input
          v-model="filterProblemId"
          :placeholder="t('common.fields.problemId')"
          clearable
          size="small"
          style="width: 110px"
          @keyup.enter="handleFilter"
        />
        <el-input
          v-model="filterUsername"
          :placeholder="t('common.fields.username')"
          clearable
          size="small"
          style="width: 140px"
          @keyup.enter="handleFilter"
        />
        <el-select
          v-model="filterResult"
          :placeholder="t('status.filters.result')"
          clearable
          size="small"
          style="width: 170px"
          @change="handleFilter"
        >
          <el-option v-for="opt in resultOptions" :key="opt.value" :label="t(opt.labelKey)" :value="opt.value" />
        </el-select>
        <el-select
          v-model="filterLangId"
          :placeholder="t('common.fields.language')"
          clearable
          size="small"
          style="width: 120px"
          @change="handleFilter"
        >
          <el-option v-for="lang in languages" :key="lang.id" :label="lang.name" :value="lang.id" />
        </el-select>
        <el-button size="small" type="primary" @click="handleFilter">{{ t('common.actions.filter') }}</el-button>
        <el-button size="small" :icon="Refresh" @click="fetchStatus()">{{ t('common.actions.refresh') }}</el-button>
      </div>
    </div>

    <div class="surface-card table-wrap">
      <el-table
        v-loading="loading"
        :data="items"
        style="width: 100%"
        row-class-name="clickable-row"
        @row-click="(row: SubmissionSummary) => router.push(`/submissions/${row.id}`)"
      >
        <el-table-column prop="id" :label="t('common.fields.id')" width="90">
          <template #default="{ row }">
            <span class="mono tabular-nums">#{{ row.id }}</span>
          </template>
        </el-table-column>

        <el-table-column :label="t('common.fields.problem')" min-width="200">
          <template #default="{ row }">
            <router-link :to="`/problems/${row.problem_id}`" class="link" @click.stop>
              #{{ row.problem_id }} {{ row.problem_title }}
            </router-link>
          </template>
        </el-table-column>

        <el-table-column :label="t('common.fields.user')" width="140">
          <template #default="{ row }">
            <span>{{ row.nickname }}</span>
          </template>
        </el-table-column>

        <el-table-column :label="t('common.fields.result')" width="190">
          <template #default="{ row }">
            <ResultBadge :status="row.status" :result="row.result" />
          </template>
        </el-table-column>

        <el-table-column :label="t('common.fields.language')" width="100">
          <template #default="{ row }">{{ row.language_name }}</template>
        </el-table-column>

        <el-table-column :label="t('common.fields.time')" width="95" align="right">
          <template #default="{ row }">
            <span class="tabular-nums">{{ row.time_ms != null ? `${row.time_ms} ms` : '-' }}</span>
          </template>
        </el-table-column>

        <el-table-column :label="t('common.fields.memory')" width="105" align="right">
          <template #default="{ row }">
            <span class="tabular-nums">{{ formatMem(row.memory_kb) }}</span>
          </template>
        </el-table-column>

        <el-table-column :label="t('common.fields.submittedAt')" width="180" align="right">
          <template #default="{ row }">
            <span class="time-text tabular-nums">{{ formatDateTime(row.queued_at) }}</span>
          </template>
        </el-table-column>
      </el-table>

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
.header-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
  flex-wrap: wrap;
}

.page-title {
  margin: 0;
  font-size: 22px;
  font-weight: 700;
}

.filter-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.table-wrap {
  overflow: hidden;
}

.link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 500;
}

.time-text {
  font-size: 12.5px;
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
</style>
