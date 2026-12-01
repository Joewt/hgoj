<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Search, View, Warning } from '@element-plus/icons-vue'
import { api, extractApiError, type PlagiarismMatchRow } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import { useAuthStore } from '@/stores/auth'
import ContestSelector, { type ContestOption } from '@/components/selectors/ContestSelector.vue'
import ProblemSelector from '@/components/selectors/ProblemSelector.vue'

const { t } = useI18n()
const auth = useAuthStore()

const loading = ref(false)
const items = ref<PlagiarismMatchRow[]>([])
const contestId = ref<number | null>(null)
const problemId = ref<number | null>(null)
const minSimilarity = ref<number>(75)
const initialContestOptions = ref<ContestOption[]>([])
const teacherNoContests = ref(false)

const compareVisible = ref(false)
const compareLoading = ref(false)
const activeMatch = ref<PlagiarismMatchRow | null>(null)
const leftSource = ref<string | null>('')
const rightSource = ref<string | null>('')

const clawbackVisible = ref(false)
const clawbackSubmitting = ref(false)
const clawbackRow = ref<PlagiarismMatchRow | null>(null)
const clawbackForm = reactive({
  user_id: 0,
  extra_penalty: 0,
  note: '',
})

const compareTitle = computed(() =>
  activeMatch.value
    ? t('adminPlagiarism.compare.titleWithSimilarity', { pct: activeMatch.value.similarity_pct })
    : t('adminPlagiarism.compare.title'),
)

async function fetchMatches() {
  if (!auth.isAdmin && contestId.value === null) {
    items.value = []
    return
  }
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/plagiarism', {
      params: {
        query: {
          contest_id: contestId.value ?? undefined,
          problem_id: problemId.value ?? undefined,
          min_similarity: minSimilarity.value,
          limit: 100,
        },
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'adminPlagiarism.hints.loadFailed'))
      return
    }
    items.value = data ?? []
  } finally {
    loading.value = false
  }
}

async function openCompare(row: PlagiarismMatchRow) {
  activeMatch.value = row
  leftSource.value = ''
  rightSource.value = ''
  compareVisible.value = true
  compareLoading.value = true
  try {
    const [aRes, bRes] = await Promise.all([
      api.GET('/api/v1/submissions/{id}/source', { params: { path: { id: row.submission_id } } }),
      api.GET('/api/v1/submissions/{id}/source', {
        params: { path: { id: row.matched_submission_id } },
      }),
    ])
    leftSource.value = aRes.data?.source ?? null
    rightSource.value = bRes.data?.source ?? null
  } finally {
    compareLoading.value = false
  }
}

function openClawback(row: PlagiarismMatchRow) {
  clawbackRow.value = row
  clawbackForm.user_id = row.user_id
  clawbackForm.extra_penalty = 0
  clawbackForm.note = t('adminPlagiarism.clawback.notePlaceholder', { pct: row.similarity_pct })
  clawbackVisible.value = true
}

async function handleClawbackSubmit() {
  if (!clawbackRow.value) return
  clawbackSubmitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/points/clawback/problem', {
      body: {
        user_id: clawbackForm.user_id,
        problem_id: clawbackRow.value.problem_id,
        extra_penalty: Math.max(0, Math.round(clawbackForm.extra_penalty)),
        note: clawbackForm.note.trim(),
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'adminPlagiarism.clawback.failed'))
    }
    ElMessage.success(
      t('adminPlagiarism.clawback.success', {
        balance: data.clawed_balance,
        lifetime: data.clawed_lifetime,
      }),
    )
    clawbackVisible.value = false
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminPlagiarism.clawback.failed'))
  } finally {
    clawbackSubmitting.value = false
  }
}

onMounted(async () => {
  if (auth.isAdmin) {
    await fetchMatches()
    return
  }
  // Teacher can only inspect plagiarism for their own contests; preload first page to avoid an initial 403
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/contests', {
      params: { query: { page: 1, page_size: 20 } },
    })
    const contests = (data?.items ?? []).map((c) => ({
      id: c.id,
      title: c.title,
      scoring_rule: c.scoring_rule,
      start_at: c.start_at,
      end_at: c.end_at,
      problem_count: c.problem_count,
      is_visible: c.is_visible,
    }))
    initialContestOptions.value = contests
    if (contests.length > 0) {
      contestId.value = contests[0].id
      await fetchMatches()
    } else {
      teacherNoContests.value = true
    }
  } finally {
    loading.value = false
  }
})
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminPlagiarism.title') }}</h1>
        <p class="sub">{{ t('adminPlagiarism.subtitle') }}</p>
      </div>
      <div class="filters">
        <div class="selector-wrap">
          <ContestSelector
            v-model="contestId"
            :initial-options="initialContestOptions"
            :clearable="auth.isAdmin"
            @change="fetchMatches"
          />
        </div>
        <div class="selector-wrap">
          <ProblemSelector
            v-model="problemId"
            :scope="auth.isAdmin ? 'admin' : 'public'"
            @change="fetchMatches"
          />
        </div>
        <el-input-number
          v-model="minSimilarity"
          :min="50"
          :max="100"
          :step="5"
          style="width: 112px"
          controls-position="right"
        />
        <el-button type="primary" :icon="Search" @click="fetchMatches">
          {{ t('common.actions.filter') }}
        </el-button>
      </div>
    </div>

    <div v-if="teacherNoContests" class="surface-card empty-hint">
      {{ t('adminPlagiarism.hints.teacherNoContests') }}
    </div>

    <div v-else-if="!auth.isAdmin && contestId === null" class="surface-card empty-hint">
      {{ t('adminPlagiarism.hints.teacherSelectContest') }}
    </div>

    <div v-else class="surface-card table-card">
      <div class="scroll-x">
      <el-table v-loading="loading" :data="items" class="w-full">
          <el-table-column :label="t('adminPlagiarism.columns.similarity')" width="100" align="center">
            <template #default="{ row }">
              <el-tag
                :type="row.similarity_pct >= 90 ? 'danger' : row.similarity_pct >= 80 ? 'warning' : 'info'"
                effect="dark"
                size="small"
              >
                {{ row.similarity_pct }}%
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminPlagiarism.columns.submission')" min-width="190">
            <template #default="{ row }">
              <span class="mono">#{{ row.submission_id }}</span>
              <span style="margin-left: 8px; font-weight: 600">{{ row.nickname }}</span>
              <span class="sub-id">@{{ row.username }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminPlagiarism.columns.matchedSubmission')" min-width="190">
            <template #default="{ row }">
              <span class="mono">#{{ row.matched_submission_id }}</span>
              <span style="margin-left: 8px; font-weight: 600">{{ row.matched_nickname }}</span>
              <span class="sub-id">@{{ row.matched_username }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminPlagiarism.columns.problemContest')" width="160">
            <template #default="{ row }">
              <span class="mono">P{{ row.problem_id }}</span>
              <span v-if="row.contest_id" class="mono sub-id"> / C{{ row.contest_id }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminPlagiarism.columns.detectedAt')" width="180">
            <template #default="{ row }">
              <span class="tabular-nums text-xs">
                {{ formatDateTime(row.created_at) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.actions')" :width="auth.isAdmin ? 220 : 120" align="right">
            <template #default="{ row }">
              <el-button size="small" type="primary" plain :icon="View" @click="openCompare(row)">
                {{ t('adminPlagiarism.actions.compare') }}
              </el-button>
              <el-button
                v-if="auth.isAdmin"
                size="small"
                type="danger"
                plain
                :icon="Warning"
                @click="openClawback(row)"
              >
                {{ t('adminPlagiarism.actions.clawback') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>

    <el-dialog v-model="compareVisible" :title="compareTitle" width="920px">
      <div v-loading="compareLoading" class="diff-grid">
        <div class="code-col">
          <div class="code-head">
            <span class="mono">#{{ activeMatch?.submission_id }}</span>
            <span>{{ activeMatch?.nickname }} (@{{ activeMatch?.username }})</span>
          </div>
          <pre class="code-pre mono">{{ leftSource ?? t('adminPlagiarism.compare.noSourcePermission') }}</pre>
        </div>
        <div class="code-col">
          <div class="code-head">
            <span class="mono">#{{ activeMatch?.matched_submission_id }}</span>
            <span>{{ activeMatch?.matched_nickname }} (@{{ activeMatch?.matched_username }})</span>
          </div>
          <pre class="code-pre mono">{{ rightSource ?? t('adminPlagiarism.compare.noSourcePermission') }}</pre>
        </div>
      </div>
    </el-dialog>

    <el-dialog
      v-model="clawbackVisible"
      :title="t('adminPlagiarism.clawback.title', { problemId: clawbackRow?.problem_id ?? '' })"
      width="480px"
    >
      <el-form v-if="clawbackRow" label-position="top">
        <el-form-item :label="t('adminPlagiarism.clawback.targetUser')">
          <el-radio-group v-model="clawbackForm.user_id" style="display: flex; flex-direction: column; align-items: flex-start; gap: 6px">
            <el-radio :value="clawbackRow.user_id">
              {{ clawbackRow.nickname }} (@{{ clawbackRow.username }}) · #{{ clawbackRow.submission_id }}
            </el-radio>
            <el-radio :value="clawbackRow.matched_user_id">
              {{ clawbackRow.matched_nickname }} (@{{ clawbackRow.matched_username }}) · #{{ clawbackRow.matched_submission_id }}
            </el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="t('adminPlagiarism.clawback.extraPenalty')">
          <el-input-number v-model="clawbackForm.extra_penalty" :min="0" :max="10000" style="width: 180px" />
        </el-form-item>
        <el-form-item :label="t('adminPlagiarism.clawback.note')">
          <el-input v-model="clawbackForm.note" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="clawbackVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="clawbackSubmitting" @click="handleClawbackSubmit">
          {{ t('adminPlagiarism.clawback.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; gap: 12px; margin-bottom: 18px; flex-wrap: wrap; }
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); }
.filters { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
.selector-wrap { width: 240px; }
.empty-hint { padding: 36px 20px; text-align: center; font-size: var(--fs-sm); color: var(--text-secondary); }
.table-card { overflow: hidden; }
.sub-id { margin-left: 6px; font-size: var(--fs-xs); color: var(--text-secondary); }
.diff-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
.code-col { border: 1px solid var(--border-default); border-radius: var(--radius-md); overflow: hidden; background: var(--bg-subtle); }
.code-head { padding: 8px 12px; border-bottom: 1px solid var(--border-default); display: flex; gap: 8px; font-size: var(--fs-xs); font-weight: 600; background: var(--bg-surface); }
.code-pre { margin: 0; padding: 12px; font-size: var(--fs-xs); line-height: 1.55; max-height: 460px; overflow: auto; white-space: pre; }
</style>
