<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { ElMessage } from 'element-plus'
import { CopyDocument, Refresh } from '@element-plus/icons-vue'
import { api, extractApiError, type SubmissionDetail } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useSubmissionEvents } from '@/composables/useSubmissionEvents'
import ResultBadge from '@/components/ResultBadge.vue'
import TestcaseGrid from '@/components/TestcaseGrid.vue'
import CodeEditor from '@/components/CodeEditor.vue'

const { t } = useI18n()
const route = useRoute()
const auth = useAuthStore()
const { event: liveEvent, streaming, subscribe } = useSubmissionEvents()

const subId = computed(() => Number(route.params.id))
const loading = ref(true)
const detail = ref<SubmissionDetail | null>(null)
const source = ref<string | null>(null)
const rejudging = ref(false)

const displayedStatus = computed(() => liveEvent.value?.status ?? detail.value?.status ?? 'queued')
const displayedCases = computed(() => {
  if (streaming.value && liveEvent.value?.judge_detail.length) {
    return liveEvent.value.judge_detail
  }
  return detail.value?.judge_detail ?? []
})
const liveProgressText = computed(() => {
  const ev = liveEvent.value
  if (!streaming.value || !ev) return ''
  if (ev.stage === 'fetching_data') return t('submission.progress.fetchingData')
  if (ev.stage === 'compiling') return t('submission.progress.compiling')
  if (ev.stage === 'running_case') {
    const done = ev.completed_cases ?? ev.judge_detail.length
    const total = ev.total_cases ?? 0
    return total > 0
      ? t('submission.progress.runningCase', { done, total })
      : t('submission.progress.casesDone', { done })
  }
  return ev.status === 'judging' ? t('submission.progress.judging') : t('submission.progress.queued')
})
const liveProgressPct = computed(() => {
  const ev = liveEvent.value
  if (!ev || !ev.total_cases || ev.total_cases <= 0) return 0
  return Math.min(100, Math.round(((ev.completed_cases ?? 0) / ev.total_cases) * 100))
})

async function loadAll() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/submissions/{id}', {
      params: { path: { id: subId.value } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'submission.hints.loadFailed'))
      return
    }
    detail.value = data

    if (data.can_view_source) {
      const srcRes = await api.GET('/api/v1/submissions/{id}/source', {
        params: { path: { id: subId.value } },
      })
      source.value = srcRes.data?.source ?? null
    }

    if (data.status === 'queued' || data.status === 'judging') {
      subscribe(data.id, () => {
        loadAll()
      })
    }
  } finally {
    loading.value = false
  }
}

async function handleRejudge() {
  rejudging.value = true
  try {
    const { error } = await api.POST('/api/v1/admin/rejudge', {
      body: { scope: 'submission', id: subId.value },
    })
    if (error) throw new Error(extractApiError(error, 'submission.hints.rejudgeFailed'))
    ElMessage.success(t('submission.hints.rejudgeQueued'))
    await loadAll()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('submission.hints.rejudgeFailed'))
  } finally {
    rejudging.value = false
  }
}

async function copySource() {
  if (!source.value) return
  await navigator.clipboard.writeText(source.value)
  ElMessage.success(t('submission.hints.sourceCopied'))
}

onMounted(loadAll)
</script>

<template>
  <div v-loading="loading" class="page-container">
    <template v-if="detail">
      <div class="surface-card summary-card">
        <div class="summary-top">
          <div class="summary-left">
            <span class="mono sub-id">#{{ detail.id }}</span>
            <ResultBadge :status="displayedStatus" :result="detail.result" :masked="detail.is_masked" />
            <router-link :to="`/problems/${detail.problem_id}`" class="prob-link">
              #{{ detail.problem_id }} {{ detail.problem_title }}
            </router-link>
          </div>
          <el-button
            v-if="auth.isAdmin"
            size="small"
            :icon="Refresh"
            :loading="rejudging"
            @click="handleRejudge"
          >
            {{ t('submission.actions.rejudge') }}
          </el-button>
        </div>

        <div class="metrics-row tabular-nums">
          <div class="metric-item">
            <span class="label">{{ t('submission.metrics.submitter') }}</span>
            <span class="val">{{ detail.nickname }} ({{ detail.username }})</span>
          </div>
          <div class="metric-item">
            <span class="label">{{ t('common.fields.language') }}</span>
            <span class="val">{{ detail.language_name }}</span>
          </div>
          <div class="metric-item">
            <span class="label">{{ t('common.fields.time') }}</span>
            <span class="val">{{ detail.time_ms != null ? `${detail.time_ms} ms` : '-' }}</span>
          </div>
          <div class="metric-item">
            <span class="label">{{ t('common.fields.memory') }}</span>
            <span class="val">
              {{ detail.memory_kb != null ? `${(detail.memory_kb / 1024).toFixed(2)} MB` : '-' }}
            </span>
          </div>
          <div class="metric-item">
            <span class="label">{{ t('submission.metrics.codeLength') }}</span>
            <span class="val">{{ detail.code_length }} B</span>
          </div>
          <div v-if="detail.score != null" class="metric-item">
            <span class="label">{{ t('submission.subtasks.score') }}</span>
            <span class="val tabular-nums">
              {{ Number.isInteger(detail.score) ? detail.score : detail.score.toFixed(2) }}
              / {{ detail.score_max ?? '-' }}
            </span>
          </div>
        </div>
      </div>

      <div v-if="detail.compile_output" class="surface-card panel">
        <h3>{{ t('submission.compileOutput.title') }}</h3>
        <pre class="diag-box mono">{{ detail.compile_output }}</pre>
      </div>

      <div v-if="detail.runtime_output || detail.error_message" class="surface-card panel">
        <h3>{{ t('submission.runtimeDiagnostics.title') }}</h3>
        <pre v-if="detail.runtime_output" class="diag-box mono">{{ detail.runtime_output }}</pre>
        <p v-if="detail.error_message" class="err-text">{{ detail.error_message }}</p>
      </div>

      <div v-if="streaming && liveProgressText" class="surface-card panel">
        <div class="panel-head">
          <h3>{{ t('submission.progress.title') }}</h3>
          <span class="text-sm text-secondary">{{ liveProgressText }}</span>
        </div>
        <el-progress
          :percentage="liveProgressPct || 15"
          :indeterminate="liveProgressPct === 0"
          :stroke-width="8"
          :show-text="liveProgressPct > 0"
        />
      </div>

      <div v-if="displayedCases.length" class="surface-card panel">
        <h3>{{ t('submission.testcases.title', { count: displayedCases.length }) }}</h3>
        <TestcaseGrid :cases="displayedCases" :subtasks="detail.subtask_scores" />
      </div>

      <div v-if="source !== null" class="surface-card panel">
        <div class="panel-head">
          <h3>{{ t('submission.source.title') }}</h3>
          <el-button size="small" text :icon="CopyDocument" @click="copySource">{{ t('common.actions.copy') }}</el-button>
        </div>
        <div class="readonly-editor">
          <CodeEditor :model-value="source" :language-code="detail.language_code" read-only />
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.summary-card {
  padding: 20px;
  margin-bottom: 18px;
}

.summary-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
  flex-wrap: wrap;
}

.summary-left {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}

.sub-id {
  font-size: var(--fs-xl);
  font-weight: 700;
}

.prob-link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 600;
  font-size: var(--fs-md);
}

.metrics-row {
  display: flex;
  flex-wrap: wrap;
  gap: 24px;
  padding-top: 14px;
  border-top: 1px solid var(--border-default);
}

.metric-item {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.metric-item .label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.metric-item .val {
  font-size: var(--fs-base);
  font-weight: 600;
}

.panel {
  padding: 18px 20px;
  margin-bottom: 18px;
}

.panel h3 {
  margin: 0 0 12px;
  font-size: var(--fs-md);
  font-weight: 700;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
}

.panel-head h3 {
  margin: 0;
}

.diag-box {
  margin: 0;
  padding: 12px 14px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-size: var(--fs-sm);
  white-space: pre-wrap;
  overflow-x: auto;
}

.err-text {
  color: var(--verdict-wa);
  margin: 8px 0 0;
  font-size: var(--fs-sm);
}

.readonly-editor {
  height: 360px;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  overflow: hidden;
}
</style>
