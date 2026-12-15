<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type ClarificationRow, type ContestProblemRow } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useContestClarifications } from '@/composables/useContestClarifications'
import MarkdownEditor from '@/components/MarkdownEditor.vue'
import MarkdownView from '@/components/MarkdownView.vue'
import { formatDateTime } from '@/i18n/datetime'

const props = defineProps<{
  contestId: number
  problems: ContestProblemRow[]
  canManage: boolean
  contestActive: boolean
}>()

const emit = defineEmits<{ (e: 'pending-count', count: number): void }>()

const { t } = useI18n()
const auth = useAuthStore()
const { items, pendingCount, loading, connected, load, subscribe, stop } =
  useContestClarifications()

const question = ref('')
const questionProblemId = ref<number | null>(null)
const submitting = ref(false)
const replyDrafts = reactive<Record<number, string>>({})
const replyingTo = ref<number | null>(null)
const saving = ref<number | null>(null)

const myId = computed(() => auth.user?.id ?? null)

watch(pendingCount, (count) => emit('pending-count', count), { immediate: true })
watch(
  [() => props.contestId, () => auth.isLoggedIn],
  ([id, loggedIn]) => {
    if (!id) return
    if (loggedIn) {
      subscribe(id)
    } else {
      stop()
      void load(id)
    }
  },
  { immediate: true },
)

function stopFeed() {
  stop()
}

defineExpose({ stop: stopFeed })

async function ask() {
  if (!question.value.trim()) return
  submitting.value = true
  try {
    const { error } = await api.POST('/api/v1/contests/{id}/clarifications', {
      params: { path: { id: props.contestId } },
      body: {
        question_md: question.value,
        problem_id: questionProblemId.value,
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'contestDetail.clarifications.askFailed'))
      return
    }
    question.value = ''
    questionProblemId.value = null
    ElMessage.success(t('contestDetail.clarifications.asked'))
    await load(props.contestId)
  } finally {
    submitting.value = false
  }
}

async function answer(row: ClarificationRow) {
  const draft = (replyDrafts[row.id] ?? '').trim()
  if (!draft) return
  saving.value = row.id
  try {
    const { error } = await api.PATCH('/api/v1/contests/{id}/clarifications/{cid}', {
      params: { path: { id: props.contestId, cid: row.id } },
      body: { answer_md: draft },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'contestDetail.clarifications.answerFailed'))
      return
    }
    replyDrafts[row.id] = ''
    replyingTo.value = null
    await load(props.contestId)
  } finally {
    saving.value = null
  }
}

async function togglePrivate(row: ClarificationRow) {
  saving.value = row.id
  try {
    const { error } = await api.PATCH('/api/v1/contests/{id}/clarifications/{cid}', {
      params: { path: { id: props.contestId, cid: row.id } },
      body: { is_private: !row.is_private },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'contestDetail.clarifications.updateFailed'))
      return
    }
    await load(props.contestId)
  } finally {
    saving.value = null
  }
}

async function withdraw(row: ClarificationRow) {
  saving.value = row.id
  try {
    const { error } = await api.PATCH('/api/v1/contests/{id}/clarifications/{cid}', {
      params: { path: { id: props.contestId, cid: row.id } },
      body: { withdraw: true },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'contestDetail.clarifications.withdrawFailed'))
      return
    }
    await load(props.contestId)
  } finally {
    saving.value = null
  }
}
</script>

<template>
  <div class="clarifications">
    <div class="feed-status">
      <span class="text-sm text-secondary">
        {{ connected ? t('contestDetail.clarifications.live') : t('contestDetail.clarifications.polling') }}
      </span>
      <span v-if="canManage" class="pending">
        {{ t('contestDetail.clarifications.pending', { count: pendingCount }) }}
      </span>
    </div>

    <div v-if="contestActive && auth.isLoggedIn" class="ask-box surface-card">
      <h4>{{ t('contestDetail.clarifications.askTitle') }}</h4>
      <el-select
        v-model="questionProblemId"
        clearable
        :placeholder="t('contestDetail.clarifications.problemOptional')"
        class="problem-select"
      >
        <el-option
          v-for="p in problems"
          :key="p.problem_id"
          :label="`${p.label} · ${p.title}`"
          :value="p.problem_id"
        />
      </el-select>
      <MarkdownEditor v-model="question" purpose="contest" :scope-id="contestId" :rows="4" />
      <div class="ask-actions">
        <el-button type="primary" :loading="submitting" :disabled="!question.trim()" @click="ask">
          {{ t('contestDetail.clarifications.submit') }}
        </el-button>
      </div>
    </div>
    <div v-else class="closed-note">{{ t('contestDetail.clarifications.closed') }}</div>

    <div v-loading="loading" class="threads">
      <div v-if="!items.length" class="empty">{{ t('contestDetail.clarifications.empty') }}</div>
      <article v-for="row in items" :id="`c-${row.id}`" :key="row.id" class="thread">
        <header class="thread-head">
          <span class="who">{{ row.asker_nickname }} (@{{ row.asker_username }})</span>
          <span v-if="row.label" class="label mono">{{ row.label }}</span>
          <el-tag v-if="row.is_private" size="small" type="warning">
            {{ t('contestDetail.clarifications.private') }}
          </el-tag>
          <span class="time text-secondary">{{ formatDateTime(row.created_at) }}</span>
        </header>
        <MarkdownView :content="row.question_md" class="question" />

        <div v-if="row.answer_md" class="answer">
          <div class="answer-head">
            <strong>{{ t('contestDetail.clarifications.answerLabel') }}</strong>
            <span v-if="row.answered_by_username" class="text-secondary">
              @{{ row.answered_by_username }}
            </span>
          </div>
          <MarkdownView :content="row.answer_md" />
        </div>

        <div v-if="canManage" class="manage-row">
          <el-button
            v-if="replyingTo !== row.id"
            size="small"
            @click="replyingTo = row.id; replyDrafts[row.id] = row.answer_md ?? ''"
          >
            {{ row.answer_md ? t('contestDetail.clarifications.reanswer') : t('contestDetail.clarifications.answer') }}
          </el-button>
          <el-button
            size="small"
            :loading="saving === row.id"
            @click="togglePrivate(row)"
          >
            {{ row.is_private ? t('contestDetail.clarifications.makePublic') : t('contestDetail.clarifications.makePrivate') }}
          </el-button>
        </div>
        <div v-if="canManage && replyingTo === row.id" class="reply-box">
          <MarkdownEditor
            v-model="replyDrafts[row.id]"
            purpose="contest"
            :scope-id="contestId"
            :rows="4"
          />
          <div class="ask-actions">
            <el-button size="small" @click="replyingTo = null">
              {{ t('common.actions.cancel') }}
            </el-button>
            <el-button
              size="small"
              type="primary"
              :loading="saving === row.id"
              @click="answer(row)"
            >
              {{ t('contestDetail.clarifications.submitAnswer') }}
            </el-button>
          </div>
        </div>

        <div
          v-if="!canManage && contestActive && row.asker_id === myId && !row.answer_md"
          class="manage-row"
        >
          <el-button size="small" text type="danger" :loading="saving === row.id" @click="withdraw(row)">
            {{ t('contestDetail.clarifications.withdraw') }}
          </el-button>
        </div>
      </article>
    </div>
  </div>
</template>

<style scoped>
.clarifications { display: flex; flex-direction: column; gap: var(--space-4); }
.feed-status { display: flex; gap: var(--space-4); align-items: center; }
.pending { font-size: var(--fs-sm); color: var(--accent-amber); font-weight: 600; }
.ask-box { padding: var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); }
.ask-box h4 { margin: 0; font-size: var(--fs-md); }
.problem-select { max-width: 360px; }
.ask-actions { display: flex; justify-content: flex-end; gap: var(--space-2); }
.closed-note { padding: var(--space-3); color: var(--text-secondary); font-size: var(--fs-sm); }
.threads { display: flex; flex-direction: column; gap: var(--space-3); }
.empty { text-align: center; padding: var(--space-8) 0; color: var(--text-secondary); }
.thread { border: 1px solid var(--border-default); border-radius: var(--radius-lg); padding: var(--space-4); }
.thread-head { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.who { font-weight: 600; }
.label { padding: 1px 6px; border-radius: var(--radius-sm); background: var(--bg-subtle); }
.time { margin-left: auto; font-size: var(--fs-xs); }
.question { margin-top: var(--space-2); }
.answer {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border-left: 3px solid var(--brand-primary);
  background: var(--bg-subtle);
  border-radius: var(--radius-md);
}
.answer-head { display: flex; gap: var(--space-2); align-items: center; margin-bottom: var(--space-2); }
.manage-row { margin-top: var(--space-3); display: flex; gap: var(--space-2); }
.reply-box { margin-top: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
</style>
