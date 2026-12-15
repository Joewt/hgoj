<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter, type LocationQueryRaw } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Promotion, VideoPlay } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CustomRunRow,
  type LanguageRow,
  type ProblemDetail,
  type ProblemListSummary,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useSubmissionEvents } from '@/composables/useSubmissionEvents'
import CodeEditor from '@/components/CodeEditor.vue'
import MarkdownEditor from '@/components/MarkdownEditor.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { loadHideTagsPref } from '@/utils/difficulty'
import {
  SPLIT_DEFAULT,
  SPLIT_MAX,
  SPLIT_MIN,
  clampSplitRatio,
  readSplitRatio,
  writeSplitRatio,
} from '@/utils/problemLayout'
import {
  DESKTOP_CHANNEL_NAME,
  isDesktop,
  openWorkbenchInDesktop,
  type DesktopSyncMessage,
} from '@/utils/desktop'
import { CODE_TEMPLATES } from '@/constants/codeTemplates'
import ProblemStatementPanel from './ProblemStatementPanel.vue'
import EditorToolbar from './EditorToolbar.vue'
import SubmissionResultDrawer from './SubmissionResultDrawer.vue'
import AddToListDialog from './AddToListDialog.vue'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const { t } = useI18n()
const { event: liveEvent, streaming, subscribe, stop } = useSubmissionEvents()

const contestId = computed(() => (route.params.contestId ? Number(route.params.contestId) : null))
const contestLabel = computed(() =>
  typeof route.params.label === 'string' ? route.params.label : null,
)
const virtualRoundId = computed(() => {
  const raw = route.query.virtual
  const id = typeof raw === 'string' ? Number(raw) : NaN
  return Number.isFinite(id) && id > 0 ? id : null
})
const homeworkId = computed(() => {
  const raw = route.query.homework
  const id = typeof raw === 'string' ? Number(raw) : NaN
  return Number.isFinite(id) && id > 0 ? id : null
})
const problemId = computed(() => (problem.value ? problem.value.id : Number(route.params.id || 0)))
const isPracticeEmailRestricted = computed(() => auth.isEmailRestricted && !contestId.value)
const inDesktop = computed(() => isDesktop())
let desktopSyncChannel: BroadcastChannel | null = null

const loading = ref(true)
const submitting = ref(false)
const askOpen = ref(false)
const askQuestion = ref('')
const asking = ref(false)
const problem = ref<ProblemDetail | null>(null)
const languages = ref<LanguageRow[]>([])
const selectedLangId = ref<number>(Number(localStorage.getItem('hgoj_last_lang') || 1))
const sourceCode = ref('')
const fontSize = ref(14)
const isSplitLayout = ref(true)

/** 读取 ?tab=solutions|discussion（仅练习题目有题解/讨论 Tab；比赛题目讨论区在比赛详情页）。 */
function tabFromQuery(): 'statement' | 'solutions' | 'discussion' {
  if (contestId.value) return 'statement'
  if (route.hash.startsWith('#solution-')) return 'solutions'
  if (route.hash.startsWith('#comment-')) return 'discussion'
  if (route.query.tab === 'solutions') return 'solutions'
  if (route.query.tab === 'discussion') return 'discussion'
  return 'statement'
}

const leftTab = ref<'statement' | 'solutions' | 'discussion'>(tabFromQuery())
const leftRatio = ref(readSplitRatio())
const workspaceRef = ref<HTMLElement | null>(null)
const showDrawer = ref(false)
const drawerTab = ref<'run' | 'submit'>('submit')
const customInput = ref('')
const runningCustom = ref(false)
const customRun = ref<CustomRunRow | null>(null)
const tagsRevealed = ref(!loadHideTagsPref())
const listDialogVisible = ref(false)
const loadingMyLists = ref(false)
const myEditableLists = ref<ProblemListSummary[]>([])
const memberListIds = ref<number[]>([])
let customPollTimer: number | null = null
let customEventSource: EventSource | null = null

const currentLang = computed(
  () => languages.value.find((l) => l.id === selectedLangId.value) ?? languages.value[0],
)

const liveStageHint = computed(() => {
  const ev = liveEvent.value
  if (!ev) return ''
  if (ev.stage === 'fetching_data') return t('problemDetail.live.fetchingData')
  if (ev.stage === 'compiling') return t('problemDetail.live.compiling')
  if (ev.stage === 'running_case') {
    const done = ev.completed_cases ?? ev.judge_detail.length
    const total = ev.total_cases ?? 0
    return total > 0
      ? t('problemDetail.live.runningCase', { done, total })
      : t('problemDetail.live.casesFinished', { done })
  }
  return ev.status === 'judging' ? t('problemDetail.live.judging') : t('problemDetail.live.waiting')
})

function draftKey(pid: number, langId: number) {
  return `hgoj_draft_${pid}_${langId}`
}

function loadDraftOrTemplate() {
  const code = currentLang.value?.code ?? 'cpp'
  const saved = localStorage.getItem(draftKey(problemId.value, selectedLangId.value))
  sourceCode.value = saved ?? CODE_TEMPLATES[code] ?? ''
}

function onCodeChange(val: string) {
  sourceCode.value = val
  localStorage.setItem(draftKey(problemId.value, selectedLangId.value), val)
}

function onLangChange(id: number) {
  selectedLangId.value = id
  localStorage.setItem('hgoj_last_lang', String(id))
  loadDraftOrTemplate()
}

function resetTemplate() {
  const code = currentLang.value?.code ?? 'cpp'
  sourceCode.value = CODE_TEMPLATES[code] ?? ''
  localStorage.removeItem(draftKey(problemId.value, selectedLangId.value))
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success(t('common.hints.copySuccess'))
  } catch {
    ElMessage.error(t('problemDetail.copy.failed'))
  }
}

async function toggleFavorite() {
  if (!problem.value) return
  if (!auth.isLoggedIn) {
    ElMessage.info(t('problemDetail.favorite.loginRequired'))
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  const target = !problem.value.is_favorited
  const { data, error } = target
    ? await api.POST('/api/v1/problems/{id}/favorite', {
        params: { path: { id: problem.value.id } },
      })
    : await api.DELETE('/api/v1/problems/{id}/favorite', {
        params: { path: { id: problem.value.id } },
      })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  problem.value.is_favorited = data.is_favorited
  ElMessage.success(
    t(data.is_favorited ? 'problemDetail.favorite.added' : 'problemDetail.favorite.removed'),
  )
}

async function openAddToListDialog() {
  if (!problem.value) return
  if (!auth.isLoggedIn) {
    ElMessage.info(t('problemDetail.lists.loginRequired'))
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  listDialogVisible.value = true
  loadingMyLists.value = true
  try {
    const [listsRes, memRes] = await Promise.all([
      api.GET('/api/v1/problem-lists', { params: { query: { mine: true } } }),
      api.GET('/api/v1/problems/{id}/lists', { params: { path: { id: problem.value.id } } }),
    ])
    if (listsRes.data) myEditableLists.value = listsRes.data
    if (memRes.data) memberListIds.value = memRes.data.list_ids
  } finally {
    loadingMyLists.value = false
  }
}

async function toggleListMembership(list: ProblemListSummary) {
  if (!problem.value) return
  const exists = memberListIds.value.includes(list.id)
  if (exists) {
    const { error } = await api.DELETE('/api/v1/problem-lists/{id}/items/{problem_id}', {
      params: { path: { id: list.id, problem_id: problem.value.id } },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'problemDetail.lists.removeFailed'))
      return
    }
    memberListIds.value = memberListIds.value.filter((x) => x !== list.id)
    if (list.is_default_favorite) problem.value.is_favorited = false
  } else {
    const { error } = await api.POST('/api/v1/problem-lists/{id}/items', {
      params: { path: { id: list.id } },
      body: { items: [{ problem_id: problem.value.id }] },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'problemDetail.lists.addFailed'))
      return
    }
    memberListIds.value = [...memberListIds.value, list.id]
    if (list.is_default_favorite) problem.value.is_favorited = true
  }
}

function stopCustomPoll() {
  if (customEventSource) {
    customEventSource.close()
    customEventSource = null
  }
  if (customPollTimer !== null) {
    window.clearInterval(customPollTimer)
    customPollTimer = null
  }
}

function fillSampleInput(input?: string, index?: number) {
  const firstSample =
    problem.value?.samples && problem.value.samples.length > 0
      ? problem.value.samples[0].input
      : (problem.value?.sample_input ?? '')
  customInput.value = input !== undefined ? input : firstSample
  drawerTab.value = 'run'
  showDrawer.value = true
  if (index !== undefined) {
    ElMessage.success(t('problemDetail.statement.filledIntoCustomRun', { index }))
  }
}

async function handleCustomRun() {
  if (!auth.isLoggedIn) {
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  if (!sourceCode.value.trim()) {
    ElMessage.warning(t('problemDetail.run.noCode'))
    return
  }
  stopCustomPoll()
  runningCustom.value = true
  drawerTab.value = 'run'
  showDrawer.value = true
  try {
    const { data, error } = await api.POST('/api/v1/runs', {
      body: {
        language_id: selectedLangId.value,
        source: sourceCode.value,
        input_text: customInput.value,
        contest_id: contestId.value ?? undefined,
        virtual_round_id: virtualRoundId.value ?? undefined,
        homework_id: homeworkId.value ?? undefined,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'problemDetail.run.requestFailed'))
    }
    const runId = data.id
    customRun.value = {
      id: runId,
      user_id: auth.user?.id ?? 0,
      language_id: selectedLangId.value,
      status: data.status,
      result: null,
      time_ms: null,
      memory_kb: null,
      stdout_text: null,
      stderr_text: null,
      compile_output: null,
      error_message: null,
      created_at: new Date().toISOString(),
      finished_at: null,
    }
    const startCustomFallbackPoll = () => {
      if (customPollTimer !== null) return
      let polls = 0
      customPollTimer = window.setInterval(async () => {
        polls += 1
        const res = await api.GET('/api/v1/runs/{id}', { params: { path: { id: runId } } })
        if (res.data) {
          customRun.value = res.data
          if (res.data.status === 'finished' || res.data.status === 'failed') {
            stopCustomPoll()
            runningCustom.value = false
          }
        }
        if (polls >= 60) {
          stopCustomPoll()
          runningCustom.value = false
        }
      }, 500)
    }

    if (typeof EventSource !== 'undefined') {
      const es = new EventSource(`/api/v1/runs/${runId}/events`, { withCredentials: true })
      customEventSource = es
      const applyRunEvent = (raw: string, terminal: boolean) => {
        try {
          const ev = JSON.parse(raw) as Partial<CustomRunRow> & { status: CustomRunRow['status'] }
          if (customRun.value) {
            customRun.value = {
              ...customRun.value,
              status: ev.status,
              result: ev.result ?? customRun.value.result,
              time_ms: ev.time_ms ?? customRun.value.time_ms,
              memory_kb: ev.memory_kb ?? customRun.value.memory_kb,
              stdout_text: ev.stdout_text ?? customRun.value.stdout_text,
              stderr_text: ev.stderr_text ?? customRun.value.stderr_text,
              compile_output: ev.compile_output ?? customRun.value.compile_output,
              error_message: ev.error_message ?? customRun.value.error_message,
            }
          }
          if (terminal || ev.status === 'finished' || ev.status === 'failed') {
            stopCustomPoll()
            runningCustom.value = false
          }
        } catch {
          // ignore
        }
      }
      es.addEventListener('status', (e: MessageEvent) => applyRunEvent(e.data, false))
      es.addEventListener('finished', (e: MessageEvent) => applyRunEvent(e.data, true))
      es.onerror = () => {
        es.close()
        customEventSource = null
        if (runningCustom.value) startCustomFallbackPoll()
      }
    } else {
      startCustomFallbackPoll()
    }
  } catch (e: unknown) {
    runningCustom.value = false
    ElMessage.error(e instanceof Error ? e.message : t('problemDetail.run.failed'))
  }
}

async function submitAskJury() {
  if (!contestId.value || !askQuestion.value.trim()) return
  asking.value = true
  try {
    const { error } = await api.POST('/api/v1/contests/{id}/clarifications', {
      params: { path: { id: contestId.value } },
      body: { question_md: askQuestion.value, label: contestLabel.value ?? undefined },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'problemDetail.askJury.failed'))
      return
    }
    askOpen.value = false
    askQuestion.value = ''
    ElMessage.success(t('problemDetail.askJury.sent'))
  } finally {
    asking.value = false
  }
}

async function handleSubmit() {
  if (!auth.isLoggedIn) {
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  if (!sourceCode.value.trim()) {
    ElMessage.warning(t('problemDetail.submit.noCode'))
    return
  }
  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/submissions', {
      body: {
        problem_id: problemId.value,
        contest_id: contestId.value ?? undefined,
        virtual_round_id: virtualRoundId.value ?? undefined,
        homework_id: homeworkId.value ?? undefined,
        language_id: selectedLangId.value,
        source: sourceCode.value,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'problemDetail.submit.failed'))
    }
    drawerTab.value = 'submit'
    showDrawer.value = true
    subscribe(data.id)
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('problemDetail.submit.failed'))
  } finally {
    submitting.value = false
  }
}

// Resizable split divider
let dragging = false
let dragStartX = 0
let dragStartRatio = readSplitRatio()

function setLeftRatio(value: number) {
  leftRatio.value = clampSplitRatio(value)
}

function startDrag(e: PointerEvent) {
  if (e.pointerType === 'mouse' && e.button !== 0) return
  dragging = true
  dragStartX = e.clientX
  dragStartRatio = leftRatio.value
  e.preventDefault()
  window.addEventListener('pointermove', onDrag)
  window.addEventListener('pointerup', stopDrag)
  window.addEventListener('pointercancel', stopDrag)
}

function onDrag(e: PointerEvent) {
  if (!dragging) return
  const rect = workspaceRef.value?.getBoundingClientRect()
  if (!rect || rect.width <= 0) return
  const pct = dragStartRatio + ((e.clientX - dragStartX) / rect.width) * 100
  setLeftRatio(pct)
}

function stopDrag() {
  if (dragging) {
    dragging = false
    writeSplitRatio(leftRatio.value)
  }
  window.removeEventListener('pointermove', onDrag)
  window.removeEventListener('pointerup', stopDrag)
  window.removeEventListener('pointercancel', stopDrag)
}

function onDividerKeydown(e: KeyboardEvent) {
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    e.preventDefault()
    setLeftRatio(leftRatio.value + (e.key === 'ArrowLeft' ? -2 : 2))
    writeSplitRatio(leftRatio.value)
    return
  }
  if (e.key === 'Enter' || e.key === ' ') {
    e.preventDefault()
    setLeftRatio(SPLIT_DEFAULT)
    writeSplitRatio(SPLIT_DEFAULT)
  }
}

async function loadProblem() {
  loading.value = true
  try {
    const [probData, langRes] = await Promise.all([
      contestId.value && contestLabel.value
        ? api
            .GET('/api/v1/contests/{id}/problems/{label}', {
              params: { path: { id: contestId.value, label: contestLabel.value } },
            })
            .then((r) => r.data?.problem ?? null)
        : api
            .GET('/api/v1/problems/{id}', {
              params: { path: { id: Number(route.params.id) } },
            })
            .then((r) => r.data ?? null),
      api.GET('/api/v1/languages'),
    ])
    if (probData) {
      problem.value = probData
      customInput.value = probData.sample_input || ''
    }
    if (langRes.data) {
      languages.value = langRes.data
      if (!languages.value.some((l) => l.id === selectedLangId.value) && languages.value.length > 0) {
        selectedLangId.value = languages.value[0].id
      }
    }
    loadDraftOrTemplate()
  } finally {
    loading.value = false
  }
}

// ?tab=solutions|discussion 与 #solution-/#comment- 深链：读取 + 监听 + 回写（保留其他查询参数）
watch(
  [() => route.query.tab, () => route.hash],
  () => {
    const next = tabFromQuery()
    if (next !== leftTab.value) leftTab.value = next
  },
)

function syncTabUrl() {
  const tab = leftTab.value
  const keepHash =
    (tab === 'solutions' && route.hash.startsWith('#solution-')) ||
    (tab === 'discussion' && route.hash.startsWith('#comment-'))
  const nextHash = keepHash ? route.hash : ''
  const expectedQueryTab = tab === 'statement' ? undefined : tab
  if (route.query.tab === expectedQueryTab && route.hash === nextHash) return
  const query: LocationQueryRaw = { ...route.query }
  if (expectedQueryTab) query.tab = expectedQueryTab
  else delete query.tab
  // 切换 Tab 时仅保留与目标 Tab 匹配的锚点，避免 #solution- / #comment- 相互卡死
  void router.replace({ query, hash: nextHash })
}

watch(leftTab, syncTabUrl)

const problemRouteKey = computed(() =>
  [route.params.contestId ?? '', route.params.label ?? '', route.params.id ?? ''].join('/'),
)

// 题目 / 比赛题目标识变化时重新拉取数据（组件被复用，不会自动重新挂载）；
// 仅 query/hash 变化（切 Tab、锚点）不会重置数据，避免讨论区被卸载。
watch(problemRouteKey, () => {
  problem.value = null
  leftTab.value = tabFromQuery()
  void loadProblem()
})

async function handleOpenWorkbench() {
  if (!problem.value) return
  try {
    await openWorkbenchInDesktop(
      contestId.value && contestLabel.value
        ? {
            kind: 'contest',
            contestId: contestId.value,
            label: contestLabel.value,
            title: `${contestLabel.value}. ${problem.value.title}`,
          }
        : {
            kind: 'problem',
            problemId: problem.value.id,
            title: `#${problem.value.id} ${problem.value.title}`,
          },
    )
  } catch (e: unknown) {
    const msg = typeof e === 'string' && e ? e : e instanceof Error ? e.message : t('workbench.openFailed')
    ElMessage.error(msg)
  }
}

onMounted(() => {
  syncTabUrl()
  void loadProblem()
  if (isDesktop() && typeof BroadcastChannel !== 'undefined') {
    try {
      desktopSyncChannel = new BroadcastChannel(DESKTOP_CHANNEL_NAME)
      desktopSyncChannel.onmessage = (ev: MessageEvent<DesktopSyncMessage>) => {
        const msg = ev.data
        if (msg?.type === 'submission_created' && msg.problemId === problemId.value) {
          drawerTab.value = 'submit'
          showDrawer.value = true
          subscribe(msg.submissionId)
        }
      }
    } catch {
      desktopSyncChannel = null
    }
  }
})

onBeforeUnmount(() => {
  stopDrag()
  stop()
  stopCustomPoll()
  desktopSyncChannel?.close()
  desktopSyncChannel = null
})
</script>

<template>
  <div ref="workspaceRef" class="problem-workspace" :class="{ stacked: !isSplitLayout }">
    <div v-if="loading" class="loading-shell">
      <SkeletonBlock preset="article" :rows="8" :loading="true" />
    </div>
    <template v-else-if="problem">
      <ProblemStatementPanel
        v-model:left-tab="leftTab"
        v-model:tags-revealed="tagsRevealed"
        :problem="problem"
        :languages="languages"
        :contest-id="contestId"
        :contest-label="contestLabel"
        :is-split-layout="isSplitLayout"
        :left-ratio="leftRatio"
        @toggle-layout="isSplitLayout = !isSplitLayout"
        @toggle-favorite="toggleFavorite"
        @open-add-to-list="openAddToListDialog"
        @copy="copyText"
        @fill-sample="fillSampleInput"
      />

      <div
        v-if="isSplitLayout"
        class="split-divider"
        role="separator"
        aria-orientation="vertical"
        :aria-valuemin="SPLIT_MIN"
        :aria-valuemax="SPLIT_MAX"
        :aria-valuenow="Math.round(leftRatio)"
        :aria-label="t('problemDetail.layout.splitDivider')"
        tabindex="0"
        @pointerdown="startDrag"
        @keydown="onDividerKeydown"
      />

      <section class="pane editor-pane">
        <EditorToolbar
          v-model:font-size="fontSize"
          :languages="languages"
          :selected-lang-id="selectedLangId"
          :is-logged-in="auth.isLoggedIn"
          :running-custom="runningCustom"
          :submitting="submitting"
          :show-workbench="inDesktop"
          @change-lang="onLangChange"
          @reset-template="resetTemplate"
          @open-custom-run="showDrawer = true; drawerTab = 'run'"
          @open-workbench="handleOpenWorkbench"
          @submit="handleSubmit"
        />

        <div v-if="contestId && contestLabel && !virtualRoundId && auth.isLoggedIn" class="ask-jury-bar">
          <el-button size="small" text type="primary" @click="askOpen = true">
            {{ t('problemDetail.askJury.open') }}
          </el-button>
        </div>

        <div v-if="isPracticeEmailRestricted" class="email-restrict-bar">
          <span>{{ t('problemDetail.emailVerificationRequired') }}</span>
          <router-link to="/profile/security" class="verify-link">
            {{ t('profile.security.goVerify') }} →
          </router-link>
        </div>

        <div class="editor-body">
          <CodeEditor
            :model-value="sourceCode"
            :language-code="currentLang?.code ?? 'cpp'"
            :font-size="fontSize"
            @update:model-value="onCodeChange"
            @submit="handleSubmit"
          />
        </div>

        <SubmissionResultDrawer
          v-if="showDrawer"
          v-model:drawer-tab="drawerTab"
          v-model:custom-input="customInput"
          :custom-run="customRun"
          :running-custom="runningCustom"
          :live-event="liveEvent"
          :streaming="streaming"
          :live-stage-hint="liveStageHint"
          @close="showDrawer = false"
          @fill-sample="fillSampleInput"
          @run-custom="handleCustomRun"
        />

        <!-- Mobile sticky action bar -->
        <div class="mobile-sticky-submit">
          <el-button
            size="small"
            plain
            :loading="runningCustom"
            @click="showDrawer = true; drawerTab = 'run'"
          >
            <el-icon class="btn-icon"><VideoPlay /></el-icon>
            {{ t('problemDetail.toolbar.customRun') }}
          </el-button>
          <el-button type="primary" size="small" :loading="submitting" @click="handleSubmit">
            <el-icon class="btn-icon"><Promotion /></el-icon>
            {{ auth.isLoggedIn ? t('problemDetail.toolbar.submit') : t('problemDetail.toolbar.submitLogin') }}
          </el-button>
        </div>
      </section>
    </template>

    <AddToListDialog
      v-model="listDialogVisible"
      :loading="loadingMyLists"
      :lists="myEditableLists"
      :member-list-ids="memberListIds"
      @toggle="toggleListMembership"
    />

    <el-dialog
      v-if="contestId && !virtualRoundId"
      v-model="askOpen"
      :title="t('problemDetail.askJury.title')"
      width="560px"
      destroy-on-close
    >
      <MarkdownEditor
        v-model="askQuestion"
        purpose="contest"
        :scope-id="contestId"
        :rows="5"
      />
      <template #footer>
        <el-button @click="askOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button
          type="primary"
          :loading="asking"
          :disabled="!askQuestion.trim()"
          @click="submitAskJury"
        >
          {{ t('problemDetail.askJury.submit') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.loading-shell {
  width: 100%;
  max-width: 1023.98px;
  margin: 0 auto;
  padding: var(--space-6) var(--space-5);
}

.problem-workspace { display: flex; height: calc(100vh - var(--nav-height)); overflow: hidden; }
.problem-workspace.stacked { display: block; height: auto; max-width: 1080px; margin: 0 auto; padding: var(--space-5); overflow: visible; }
.pane { display: flex; flex-direction: column; background: var(--bg-surface); min-width: 0; }
.stacked :deep(.statement-pane) { width: 100% !important; height: auto; border: 1px solid var(--border-default); border-radius: var(--radius-lg); margin-bottom: var(--space-5); }
.split-divider { width: 5px; cursor: col-resize; touch-action: none; background: transparent; flex-shrink: 0; transition: background var(--duration-fast) var(--ease-standard); }
.split-divider:hover { background: var(--brand-primary); }
.split-divider:focus-visible { outline: 2px solid var(--brand-primary); outline-offset: -2px; background: var(--brand-primary); }
.editor-pane { flex: 1; height: 100%; }
.stacked .editor-pane { height: clamp(520px, 62vh, 720px); border: 1px solid var(--border-default); border-radius: var(--radius-lg); overflow: hidden; }
.editor-body { flex: 1; min-height: 0; overflow: hidden; }
.ask-jury-bar { display: flex; justify-content: flex-end; padding: 4px 12px; }
.mobile-sticky-submit { display: none; }
.btn-icon { margin-right: var(--space-1); }
.email-restrict-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-4);
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.verify-link {
  flex: none;
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.verify-link:hover {
  text-decoration: underline;
}

@media (max-width: 1023.98px) {
  .problem-workspace { display: block; height: auto; padding: var(--space-3); overflow: visible; }
  .problem-workspace :deep(.statement-pane) { width: 100% !important; height: auto; border: 1px solid var(--border-default); border-radius: var(--radius-lg); margin-bottom: var(--space-4); }
  .split-divider { display: none; }
  .editor-pane { min-height: clamp(460px, 60vh, 620px); height: auto; border: 1px solid var(--border-default); border-radius: var(--radius-lg); overflow: hidden; }
  .editor-body { min-height: clamp(320px, 48vh, 460px); }
}

@media (max-width: 767.98px) {
  .editor-pane {
    min-height: clamp(420px, 58vh, 560px);
  }
  .mobile-sticky-submit {
    position: sticky; bottom: 0; z-index: var(--z-sticky); display: flex; justify-content: flex-end; gap: var(--space-2);
    padding: var(--space-2) var(--space-3); background: var(--bg-surface); border-top: 1px solid var(--border-default);
  }
}
</style>
