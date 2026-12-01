<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import ProblemSelector, { type ProblemOption } from '@/components/selectors/ProblemSelector.vue'
import ContestSelector, { type ContestOption } from '@/components/selectors/ContestSelector.vue'
import SubmissionSelector, {
  type SubmissionOption,
} from '@/components/selectors/SubmissionSelector.vue'

const { t } = useI18n()

const submitting = ref(false)
const form = reactive({
  scope: 'submission' as 'submission' | 'problem' | 'contest',
  id: null as number | null,
})

const selectedProblem = ref<ProblemOption | null>(null)
const selectedContest = ref<ContestOption | null>(null)
const selectedSubmission = ref<SubmissionOption | null>(null)

watch(
  () => form.scope,
  () => {
    form.id = null
    selectedProblem.value = null
    selectedContest.value = null
    selectedSubmission.value = null
  },
)

function onProblemSelect(val: ProblemOption | ProblemOption[] | null) {
  selectedProblem.value = Array.isArray(val) ? (val[0] ?? null) : val
}

function onContestSelect(val: ContestOption | null) {
  selectedContest.value = val
}

function onSubmissionSelect(val: SubmissionOption | null) {
  selectedSubmission.value = val
}

async function handleRejudge() {
  const numId = form.id
  if (typeof numId !== 'number' || !Number.isInteger(numId) || numId <= 0) {
    ElMessage.warning(t('adminRejudge.hints.invalidId'))
    return
  }

  if (form.scope === 'problem' || form.scope === 'contest') {
    const title =
      form.scope === 'problem'
        ? (selectedProblem.value?.title ?? `#${numId}`)
        : (selectedContest.value?.title ?? `#${numId}`)
    const confirmMsg =
      form.scope === 'problem'
        ? t('adminRejudge.confirm.problemMessage', { id: numId, title })
        : t('adminRejudge.confirm.contestMessage', { id: numId, title })
    try {
      await ElMessageBox.confirm(confirmMsg, t('adminRejudge.confirm.title'), {
        type: 'warning',
        confirmButtonText: t('adminRejudge.confirm.confirmButton'),
        cancelButtonText: t('common.actions.cancel'),
      })
    } catch {
      return
    }
  }

  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/rejudge', {
      body: { scope: form.scope, id: numId },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminRejudge.hints.requestFailed'))
    ElMessage.success(t('adminRejudge.hints.success', { count: data.requeued_count }))
  } catch (e: unknown) {
    ElMessage.error(extractApiError(e, 'adminRejudge.hints.failed'))
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div>
    <h1 class="title">{{ t('adminRejudge.title') }}</h1>
    <p class="sub">{{ t('adminRejudge.subtitle') }}</p>

    <div class="surface-card panel">
      <el-form label-position="top" @submit.prevent="handleRejudge">
        <el-form-item :label="t('adminRejudge.form.scope')">
          <el-radio-group v-model="form.scope">
            <el-radio-button value="submission">
              {{ t('adminRejudge.scope.submission') }}
            </el-radio-button>
            <el-radio-button value="problem">
              {{ t('adminRejudge.scope.problem') }}
            </el-radio-button>
            <el-radio-button value="contest">
              {{ t('adminRejudge.scope.contest') }}
            </el-radio-button>
          </el-radio-group>
        </el-form-item>

        <el-form-item :label="t('adminRejudge.form.targetId')">
          <SubmissionSelector
            v-if="form.scope === 'submission'"
            v-model="form.id"
            @select="onSubmissionSelect"
          />
          <ProblemSelector
            v-else-if="form.scope === 'problem'"
            v-model="form.id"
            scope="admin"
            @select="onProblemSelect"
          />
          <ContestSelector
            v-else
            v-model="form.id"
            @select="onContestSelect"
          />
        </el-form-item>

        <div
          v-if="
            (form.scope === 'problem' && selectedProblem) ||
            (form.scope === 'contest' && selectedContest) ||
            (form.scope === 'submission' && selectedSubmission)
          "
          class="preview-card"
        >
          <div class="preview-label">{{ t('adminRejudge.preview.title') }}</div>

          <template v-if="form.scope === 'problem' && selectedProblem">
            <div class="preview-main">
              <span class="mono">#{{ selectedProblem.id }}</span>
              <strong>{{ selectedProblem.title }}</strong>
              <DifficultyBadge
                v-if="selectedProblem.difficulty !== undefined"
                :difficulty="selectedProblem.difficulty"
                compact
              />
              <el-tag
                v-if="selectedProblem.is_visible === false"
                size="small"
                type="info"
                effect="plain"
              >
                {{ t('common.selector.hiddenBadge') }}
              </el-tag>
            </div>
            <div
              v-if="
                selectedProblem.submission_count !== undefined &&
                selectedProblem.accepted_count !== undefined
              "
              class="preview-meta tabular-nums"
            >
              {{
                t('adminRejudge.preview.problemStats', {
                  submissions: selectedProblem.submission_count,
                  accepted: selectedProblem.accepted_count,
                })
              }}
            </div>
          </template>

          <template v-else-if="form.scope === 'contest' && selectedContest">
            <div class="preview-main">
              <span class="mono">#{{ selectedContest.id }}</span>
              <strong>{{ selectedContest.title }}</strong>
              <el-tag size="small" effect="plain">
                {{ selectedContest.scoring_rule.toUpperCase() }}
              </el-tag>
            </div>
            <div class="preview-meta tabular-nums">
              {{
                t('adminRejudge.preview.contestStats', {
                  count: selectedContest.problem_count,
                  start: formatDateTime(selectedContest.start_at),
                  end: formatDateTime(selectedContest.end_at),
                })
              }}
            </div>
          </template>

          <template v-else-if="form.scope === 'submission' && selectedSubmission">
            <div class="preview-main">
              <span class="mono">#{{ selectedSubmission.id }}</span>
              <ResultBadge
                :status="selectedSubmission.status"
                :result="selectedSubmission.result"
                compact
              />
              <strong>#{{ selectedSubmission.problem_id }} {{ selectedSubmission.problem_title }}</strong>
            </div>
            <div class="preview-meta tabular-nums">
              {{
                t('adminRejudge.preview.submissionMeta', {
                  nickname: selectedSubmission.nickname,
                  username: selectedSubmission.username,
                  language: selectedSubmission.language_name,
                  time: formatDateTime(selectedSubmission.queued_at),
                })
              }}
            </div>
          </template>
        </div>

        <el-button type="primary" native-type="submit" :loading="submitting" :disabled="!form.id">
          {{ t('adminRejudge.actions.submit') }}
        </el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: var(--fs-sm); color: var(--text-secondary); }
.panel { padding: 20px; max-width: 620px; }
.preview-card {
  margin-bottom: 16px;
  padding: 12px 14px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}
.preview-label {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
  margin-bottom: 6px;
}
.preview-main {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  font-size: var(--fs-sm);
  color: var(--text-primary);
}
.preview-meta {
  margin-top: 6px;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
