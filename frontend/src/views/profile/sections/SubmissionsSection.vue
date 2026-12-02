<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { api, type JudgeResult, type LanguageRow, type SubmissionSummary } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import ResultBadge from '@/components/ResultBadge.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { formatDateTime } from '@/i18n/datetime'
import SectionHeader from '../SectionHeader.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const items = ref<SubmissionSummary[]>([])
const total = ref(0)
const loading = ref(false)
const languages = ref<LanguageRow[]>([])
const pageSize = 20

const RESULT_OPTIONS: { labelKey: string; value: JudgeResult }[] = [
  { labelKey: 'common.verdict.accepted', value: 'accepted' },
  { labelKey: 'common.verdict.wrongAnswer', value: 'wrong_answer' },
  { labelKey: 'common.verdict.timeLimitExceeded', value: 'time_limit_exceeded' },
  { labelKey: 'common.verdict.memoryLimitExceeded', value: 'memory_limit_exceeded' },
  { labelKey: 'common.verdict.runtimeError', value: 'runtime_error' },
  { labelKey: 'common.verdict.compileError', value: 'compile_error' },
]

const page = computed(() => {
  const n = Number(route.query.page)
  return Number.isInteger(n) && n > 0 ? n : 1
})
const result = computed(() => (typeof route.query.result === 'string' ? (route.query.result as JudgeResult) : ''))
const languageId = computed(() => {
  const n = Number(route.query.lang)
  return Number.isInteger(n) && n > 0 ? n : ''
})

function patchQuery(patch: Record<string, string | undefined>) {
  router.replace({ query: { ...route.query, ...patch } })
}

async function load() {
  const uid = auth.user?.id
  if (!uid) return
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/submissions', {
      params: {
        query: {
          user_id: uid,
          result: result.value || undefined,
          language_id: languageId.value === '' ? undefined : languageId.value,
          page: page.value,
          page_size: pageSize,
        },
      },
    })
    items.value = data?.items ?? []
    total.value = data?.total ?? 0
  } finally {
    loading.value = false
  }
}

function formatMem(kb?: number | null) {
  if (kb == null) return '-'
  return kb >= 1024 ? `${(kb / 1024).toFixed(1)} MB` : `${kb} KB`
}

watch(
  () => (route.name === 'profile-submissions' ? [page.value, result.value, languageId.value].join('|') : null),
  (key) => {
    if (key !== null) load()
  },
  { immediate: true },
)
onMounted(async () => {
  const { data } = await api.GET('/api/v1/languages')
  languages.value = data ?? []
})
</script>

<template>
  <section>
    <SectionHeader :title="t('profile.menu.submissions')">
      <router-link v-if="auth.user" :to="{ path: '/status', query: { username: auth.user.username } }">
        <el-button>{{ t('profile.submissions.viewInStatus') }}</el-button>
      </router-link>
    </SectionHeader>

    <div class="toolbar">
      <el-select
        :model-value="result"
        :placeholder="t('profile.submissions.allResults')"
        clearable
        class="filter"
        @update:model-value="(v: JudgeResult | '' | undefined) => patchQuery({ result: v || undefined, page: undefined })"
      >
        <el-option v-for="o in RESULT_OPTIONS" :key="o.value" :label="t(o.labelKey)" :value="o.value" />
      </el-select>
      <el-select
        :model-value="languageId"
        :placeholder="t('profile.submissions.allLanguages')"
        clearable
        class="filter"
        @update:model-value="(v: number | '' | undefined) => patchQuery({ lang: v ? String(v) : undefined, page: undefined })"
      >
        <el-option v-for="l in languages" :key="l.id" :label="l.name" :value="l.id" />
      </el-select>
    </div>

    <div class="surface-card table-card scroll-x">
      <el-table v-loading="loading" :data="items" size="small" class="w-full">
        <el-table-column :label="t('common.fields.id')" width="76">
          <template #default="{ row }">
            <router-link :to="`/submissions/${row.id}`" class="link mono">#{{ row.id }}</router-link>
          </template>
        </el-table-column>
        <el-table-column :label="t('common.fields.problem')" min-width="150" show-overflow-tooltip>
          <template #default="{ row }">
            <router-link :to="`/problems/${row.problem_id}`" class="link">
              {{ row.problem_id }} {{ row.problem_title }}
            </router-link>
          </template>
        </el-table-column>
        <el-table-column :label="t('common.fields.result')" width="132">
          <template #default="{ row }">
            <ResultBadge :status="row.status" :result="row.result" :masked="row.is_masked" />
          </template>
        </el-table-column>
        <el-table-column :label="t('common.fields.language')" width="84" prop="language_name" />
        <el-table-column :label="t('common.fields.time')" width="78" align="right">
          <template #default="{ row }">
            <span class="tabular-nums text-xs">{{ row.time_ms != null ? `${row.time_ms} ms` : '-' }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('common.fields.memory')" width="84" align="right">
          <template #default="{ row }">
            <span class="tabular-nums text-xs">{{ formatMem(row.memory_kb) }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('common.fields.submittedAt')" width="152">
          <template #default="{ row }">
            <span class="tabular-nums text-xs">{{ formatDateTime(row.queued_at) }}</span>
          </template>
        </el-table-column>
        <template #empty>
          <EmptyState compact :title="t('profile.submissions.empty')" description="" />
        </template>
      </el-table>
    </div>

    <div v-if="total > pageSize" class="pager">
      <el-pagination
        :current-page="page"
        :page-size="pageSize"
        :total="total"
        layout="total, prev, pager, next"
        background
        size="small"
        @current-change="(p: number) => patchQuery({ page: p === 1 ? undefined : String(p) })"
      />
    </div>
  </section>
</template>

<style scoped>
.toolbar {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
}
.filter {
  width: 180px;
}
.table-card {
  padding: var(--space-2) var(--space-3);
}
.link {
  color: var(--brand-primary);
  text-decoration: none;
}
.pager {
  display: flex;
  justify-content: flex-end;
  padding-top: var(--space-3);
}
@media (max-width: 639.98px) {
  .filter {
    width: calc(50% - var(--space-1));
  }
}
</style>
