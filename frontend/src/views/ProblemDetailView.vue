<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import {
  CopyDocument,
  Promotion,
  Grid,
  Tickets,
  Close,
  VideoPlay,
  Star,
  StarFilled,
  Collection,
  View,
} from '@element-plus/icons-vue'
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
import MarkdownView from '@/components/MarkdownView.vue'
import CodeEditor from '@/components/CodeEditor.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import TestcaseGrid from '@/components/TestcaseGrid.vue'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import CommentSection from '@/components/comments/CommentSection.vue'
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import { loadHideTagsPref } from '@/utils/difficulty'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const { t } = useI18n()
const { bankName, tagName: tagLabel } = useCatalogLabels()
const { event: liveEvent, streaming, subscribe, stop } = useSubmissionEvents()

const contestId = computed(() =>
  route.params.contestId ? Number(route.params.contestId) : null,
)
const contestLabel = computed(() =>
  typeof route.params.label === 'string' ? route.params.label : null,
)
const problemId = computed(() =>
  problem.value ? problem.value.id : Number(route.params.id || 0),
)
const loading = ref(true)
const submitting = ref(false)
const problem = ref<ProblemDetail | null>(null)
const languages = ref<LanguageRow[]>([])
const selectedLangId = ref<number>(Number(localStorage.getItem('hgoj_last_lang') || 1))
const sourceCode = ref('')
const fontSize = ref(14)
const isSplitLayout = ref(true)
const leftTab = ref<'statement' | 'discussion'>('statement')
const leftRatio = ref(48)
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
      api.GET('/api/v1/problems/{id}/lists', {
        params: { path: { id: problem.value.id } },
      }),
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

const templates: Record<string, string> = {
  cpp: `#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);
    
    return 0;
}
`,
  c: `#include <stdio.h>

int main(void) {
    
    return 0;
}
`,
  java: `import java.util.*;

public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        
    }
}
`,
  python: `import sys

def solve():
    pass

if __name__ == "__main__":
    solve()
`,
  go: `package main

import "fmt"

func main() {
\tvar a, b int
\tfmt.Scan(&a, &b)
\tfmt.Println(a + b)
}
`,
}

const currentLang = computed(() =>
  languages.value.find((l) => l.id === selectedLangId.value) ?? languages.value[0],
)

function draftKey(pid: number, langId: number) {
  return `hgoj_draft_${pid}_${langId}`
}

function loadDraftOrTemplate() {
  const code = currentLang.value?.code ?? 'cpp'
  const saved = localStorage.getItem(draftKey(problemId.value, selectedLangId.value))
  sourceCode.value = saved ?? templates[code] ?? ''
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
  sourceCode.value = templates[code] ?? ''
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

function fillSampleInput() {
  customInput.value = problem.value?.sample_input ?? ''
  drawerTab.value = 'run'
  showDrawer.value = true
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
          const ev = JSON.parse(raw) as {
            status: CustomRunRow['status']
            result?: CustomRunRow['result']
            time_ms?: number | null
            memory_kb?: number | null
            stdout_text?: string | null
            stderr_text?: string | null
            compile_output?: string | null
            error_message?: string | null
          }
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
        if (runningCustom.value) {
          startCustomFallbackPoll()
        }
      }
    } else {
      startCustomFallbackPoll()
    }
  } catch (e: unknown) {
    runningCustom.value = false
    ElMessage.error(e instanceof Error ? e.message : t('problemDetail.run.failed'))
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
function startDrag() {
  dragging = true
  window.addEventListener('mousemove', onDrag)
  window.addEventListener('mouseup', stopDrag)
}
function onDrag(e: MouseEvent) {
  if (!dragging) return
  const pct = (e.clientX / window.innerWidth) * 100
  leftRatio.value = Math.min(70, Math.max(28, pct))
}
function stopDrag() {
  dragging = false
  window.removeEventListener('mousemove', onDrag)
  window.removeEventListener('mouseup', stopDrag)
}

onMounted(async () => {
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
})

onBeforeUnmount(() => {
  stopDrag()
  stop()
  stopCustomPoll()
})
</script>

<template>
  <div v-loading="loading" class="problem-workspace" :class="{ stacked: !isSplitLayout }">
    <template v-if="problem">
      <!-- Left: Problem Statement -->
      <section
        class="pane statement-pane"
        :style="isSplitLayout ? { width: `${leftRatio}%` } : undefined"
      >
        <div class="pane-header">
          <div class="title-group">
            <router-link v-if="contestId" :to="`/contests/${contestId}`" class="pid-pill mono" style="text-decoration: none">
              {{ t('problemDetail.header.contestLink', { id: contestId, label: contestLabel }) }}
            </router-link>
            <span v-else class="pid-pill mono">#{{ problem.id }}</span>
            <h1 class="problem-heading">{{ problem.title }}</h1>
          </div>
          <div class="header-actions">
            <template v-if="!contestId">
              <el-button
                size="small"
                text
                :title="
                  problem.is_favorited
                    ? t('problemDetail.favorite.remove')
                    : t('problemDetail.favorite.add')
                "
                @click="toggleFavorite"
              >
                <el-icon :color="problem.is_favorited ? '#f59e0b' : undefined">
                  <StarFilled v-if="problem.is_favorited" />
                  <Star v-else />
                </el-icon>
              </el-button>
              <el-button
                size="small"
                text
                :title="t('problemDetail.lists.addTo')"
                @click="openAddToListDialog"
              >
                <el-icon><Collection /></el-icon>
              </el-button>
            </template>
            <el-button
              size="small"
              text
              @click="isSplitLayout = !isSplitLayout"
              :title="isSplitLayout ? t('problemDetail.layout.stack') : t('problemDetail.layout.split')"
            >
              <el-icon><Tickets v-if="isSplitLayout" /><Grid v-else /></el-icon>
            </el-button>
          </div>
        </div>

        <div class="meta-pills tabular-nums">
          <DifficultyBadge v-if="!contestId" :difficulty="problem.difficulty" compact />
          <router-link
            v-if="!contestId && problem.bank"
            :to="{ path: '/problems', query: { bank: problem.bank.slug } }"
            class="meta-pill bank-link"
          >
            {{ bankName(problem.bank) }}
          </router-link>
          <span class="meta-pill">{{
            t('problemDetail.meta.timeLimit', { value: problem.time_limit_ms })
          }}</span>
          <span class="meta-pill">{{
            t('problemDetail.meta.memoryLimit', {
              value: Math.round(problem.memory_limit_kb / 1024),
            })
          }}</span>
          <span class="meta-pill">{{
            t('problemDetail.meta.accepted', {
              accepted: problem.accepted_count,
              total: problem.submission_count,
            })
          }}</span>
          <span v-if="problem.is_special_judge" class="meta-pill spj">{{
            t('problemDetail.meta.specialJudge')
          }}</span>
        </div>

        <div v-if="!contestId" class="left-pane-tabs">
          <button
            type="button"
            class="lp-tab"
            :class="{ active: leftTab === 'statement' }"
            @click="leftTab = 'statement'"
          >
            {{ t('problemDetail.tabs.statement') }}
          </button>
          <button
            type="button"
            class="lp-tab"
            :class="{ active: leftTab === 'discussion' }"
            @click="leftTab = 'discussion'"
          >
            {{ t('problemDetail.tabs.discussion') }}
          </button>
        </div>

        <div v-if="leftTab === 'discussion' && !contestId" class="statement-scroll">
          <CommentSection target-type="problem" :target-id="problem.id" />
        </div>

        <div v-else class="statement-scroll">
          <div v-if="problem.statement_md" class="section-block">
            <h2>{{ t('problemDetail.statement.description') }}</h2>
            <MarkdownView :content="problem.statement_md" />
          </div>

          <div v-if="problem.input_md" class="section-block">
            <h2>{{ t('problemDetail.statement.inputFormat') }}</h2>
            <MarkdownView :content="problem.input_md" />
          </div>

          <div v-if="problem.output_md" class="section-block">
            <h2>{{ t('problemDetail.statement.outputFormat') }}</h2>
            <MarkdownView :content="problem.output_md" />
          </div>

          <div v-if="problem.sample_input || problem.sample_output" class="section-block">
            <h2>{{ t('problemDetail.statement.samples') }}</h2>
            <div class="sample-grid">
              <div class="sample-box">
                <div class="sample-head">
                  <span>{{ t('problemDetail.statement.sampleInput') }}</span>
                  <el-button size="small" text @click="copyText(problem.sample_input)">
                    <el-icon><CopyDocument /></el-icon>
                  </el-button>
                </div>
                <pre class="sample-pre mono">{{ problem.sample_input }}</pre>
              </div>
              <div class="sample-box">
                <div class="sample-head">
                  <span>{{ t('problemDetail.statement.sampleOutput') }}</span>
                  <el-button size="small" text @click="copyText(problem.sample_output)">
                    <el-icon><CopyDocument /></el-icon>
                  </el-button>
                </div>
                <pre class="sample-pre mono">{{ problem.sample_output }}</pre>
              </div>
            </div>
          </div>

          <div v-if="problem.hint_md" class="section-block">
            <h2>{{ t('problemDetail.statement.hint') }}</h2>
            <MarkdownView :content="problem.hint_md" />
          </div>

          <div v-if="!contestId && problem.tags && problem.tags.length > 0" class="section-block tags-block">
            <div v-if="!tagsRevealed" class="tags-spoiler-row">
              <el-button size="small" plain @click="tagsRevealed = true">
                <el-icon style="margin-right: 4px"><View /></el-icon>
                {{ t('problemDetail.tags.reveal', { count: problem.tags.length }) }}
              </el-button>
            </div>
            <div v-else class="detail-tags-row">
              <span class="detail-tags-label">{{ t('problemDetail.tags.label') }}</span>
              <router-link
                v-for="tag in problem.tags"
                :key="tag.id"
                :to="{ path: '/problems', query: { tags: tag.slug } }"
                class="detail-tag-chip"
              >
                <span class="detail-tag-dot" :style="{ backgroundColor: tag.color }" />
                <span>{{ tagLabel(tag) }}</span>
              </router-link>
            </div>
          </div>

          <div v-if="problem.source" class="section-block source-line">
            {{ t('problemDetail.meta.source', { source: problem.source }) }}
          </div>
        </div>
      </section>

      <!-- Drag Divider -->
      <div v-if="isSplitLayout" class="split-divider" @mousedown="startDrag" />

      <!-- Right: Code Editor + Live Judge Result Drawer -->
      <section class="pane editor-pane">
        <div class="editor-toolbar">
          <div class="toolbar-left">
            <el-select
              :model-value="selectedLangId"
              size="small"
              style="width: 140px"
              @update:model-value="onLangChange"
            >
              <el-option
                v-for="lang in languages"
                :key="lang.id"
                :label="lang.name"
                :value="lang.id"
              />
            </el-select>
            <el-select v-model="fontSize" size="small" style="width: 82px">
              <el-option :value="13" label="13px" />
              <el-option :value="14" label="14px" />
              <el-option :value="16" label="16px" />
            </el-select>
            <el-button size="small" text @click="resetTemplate">{{
              t('problemDetail.toolbar.resetTemplate')
            }}</el-button>
          </div>

          <div class="toolbar-right" style="display: flex; align-items: center; gap: 8px">
            <el-button
              size="small"
              plain
              :loading="runningCustom"
              @click="showDrawer = true; drawerTab = 'run'"
            >
              <el-icon style="margin-right: 4px"><VideoPlay /></el-icon>
              {{ t('problemDetail.toolbar.customRun') }}
            </el-button>
            <el-button
              type="primary"
              size="small"
              :loading="submitting"
              @click="handleSubmit"
            >
              <el-icon style="margin-right: 4px"><Promotion /></el-icon>
              {{ auth.isLoggedIn ? t('problemDetail.toolbar.submit') : t('problemDetail.toolbar.submitLogin') }}
            </el-button>
          </div>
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

        <!-- Collapsible 2-Tab Drawer: Online Custom Run & Live SSE Submission Result -->
        <div v-if="showDrawer" class="result-drawer">
          <div class="drawer-head">
            <div class="drawer-title">
              <el-radio-group v-model="drawerTab" size="small">
                <el-radio-button value="run">{{
                  t('problemDetail.toolbar.customRun')
                }}</el-radio-button>
                <el-radio-button value="submit">{{
                  t('problemDetail.drawer.submitResult')
                }}</el-radio-button>
              </el-radio-group>
              <template v-if="drawerTab === 'submit' && liveEvent">
                <span class="mono" style="font-size: 13px; color: var(--text-secondary)">
                  #{{ liveEvent.id }}
                </span>
                <ResultBadge :status="liveEvent.status" :result="liveEvent.result" />
                <span v-if="liveEvent.time_ms != null" class="drawer-metric tabular-nums">
                  {{ liveEvent.time_ms }} ms · {{ Math.round((liveEvent.memory_kb ?? 0) / 1024) }} MB
                </span>
              </template>
              <template v-else-if="drawerTab === 'run' && customRun">
                <ResultBadge :status="customRun.status" :result="customRun.result" />
                <span v-if="customRun.time_ms != null" class="drawer-metric tabular-nums">
                  {{ customRun.time_ms }} ms · {{ Math.round((customRun.memory_kb ?? 0) / 1024) }} MB
                </span>
              </template>
            </div>
            <div class="drawer-actions">
              <router-link
                v-if="drawerTab === 'submit' && liveEvent"
                :to="`/submissions/${liveEvent.id}`"
                class="detail-link"
              >
                {{ t('problemDetail.drawer.viewDetail') }}
              </router-link>
              <el-button size="small" text circle @click="showDrawer = false">
                <el-icon><Close /></el-icon>
              </el-button>
            </div>
          </div>

          <div class="drawer-body">
            <!-- Tab 1: Online Custom Input Self-Test -->
            <template v-if="drawerTab === 'run'">
              <div class="custom-run-grid">
                <div class="custom-box">
                  <div class="custom-box-head">
                    <span>{{ t('problemDetail.customRun.inputLabel') }}</span>
                    <div style="display: flex; gap: 6px">
                      <el-button size="small" text @click="fillSampleInput">{{
                        t('problemDetail.customRun.fillSample')
                      }}</el-button>
                      <el-button
                        size="small"
                        type="success"
                        :loading="runningCustom"
                        @click="handleCustomRun"
                      >
                        {{ t('problemDetail.customRun.run') }}
                      </el-button>
                    </div>
                  </div>
                  <el-input
                    v-model="customInput"
                    type="textarea"
                    :rows="4"
                    :placeholder="t('problemDetail.customRun.inputPlaceholder')"
                    class="mono"
                  />
                </div>
                <div class="custom-box">
                  <div class="custom-box-head">
                    <span>{{ t('problemDetail.customRun.outputLabel') }}</span>
                  </div>
                  <div v-if="!customRun" class="judging-hint" style="padding: 12px 0">
                    {{ t('problemDetail.customRun.emptyHint') }}
                  </div>
                  <template v-else>
                    <p v-if="customRun.status === 'queued' || customRun.status === 'judging'" class="judging-hint">
                      {{ t('problemDetail.customRun.running') }}
                    </p>
                    <pre v-if="customRun.compile_output" class="diag-pre mono">{{ customRun.compile_output }}</pre>
                    <pre v-if="customRun.stdout_text != null" class="diag-pre mono">{{
                      customRun.stdout_text || t('problemDetail.customRun.emptyOutput')
                    }}</pre>
                    <pre v-if="customRun.stderr_text" class="diag-pre mono err-pre">{{ customRun.stderr_text }}</pre>
                    <p v-if="customRun.error_message" class="err-line">{{ customRun.error_message }}</p>
                  </template>
                </div>
              </div>
            </template>

            <!-- Tab 2: Live SSE Submission Result -->
            <template v-else>
              <div v-if="!liveEvent" class="judging-hint">{{
                t('problemDetail.drawer.notSubmitted')
              }}</div>
              <template v-else>
                <p v-if="streaming" class="judging-hint">{{ liveStageHint }}</p>
                <pre v-if="liveEvent.compile_output" class="diag-pre mono">{{ liveEvent.compile_output }}</pre>
                <pre v-if="liveEvent.runtime_output" class="diag-pre mono">{{ liveEvent.runtime_output }}</pre>
                <p v-if="liveEvent.error_message" class="err-line">{{ liveEvent.error_message }}</p>
                <TestcaseGrid v-if="liveEvent.judge_detail.length" :cases="liveEvent.judge_detail" />
              </template>
            </template>
          </div>
        </div>
      </section>
    </template>

    <el-dialog
      v-model="listDialogVisible"
      :title="t('problemDetail.listDialog.title')"
      width="420px"
    >
      <div v-loading="loadingMyLists" class="list-picker-body">
        <div v-if="myEditableLists.length === 0 && !loadingMyLists" class="empty-picker">
          {{ t('problemDetail.listDialog.empty') }}
        </div>
        <div
          v-for="lst in myEditableLists"
          :key="lst.id"
          class="picker-row"
          @click="toggleListMembership(lst)"
        >
          <el-checkbox
            :model-value="memberListIds.includes(lst.id)"
            @click.stop
            @change="toggleListMembership(lst)"
          >
            {{ lst.title }}
          </el-checkbox>
          <span class="picker-count tabular-nums">{{
            t('problemDetail.listDialog.problemCount', { count: lst.problem_count })
          }}</span>
        </div>
      </div>
      <template #footer>
        <el-button @click="router.push('/lists')">{{
          t('problemDetail.listDialog.manageAll')
        }}</el-button>
        <el-button type="primary" @click="listDialogVisible = false">{{
          t('problemDetail.listDialog.done')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.problem-workspace {
  display: flex;
  height: calc(100vh - 56px);
  overflow: hidden;
}

.problem-workspace.stacked {
  display: block;
  height: auto;
  max-width: 1080px;
  margin: 0 auto;
  padding: 20px;
  overflow: visible;
}

.pane {
  display: flex;
  flex-direction: column;
  background: var(--bg-surface);
  min-width: 0;
}

.statement-pane {
  height: 100%;
  border-right: 1px solid var(--border-default);
}

.stacked .statement-pane {
  width: 100% !important;
  height: auto;
  border: 1px solid var(--border-default);
  border-radius: 10px;
  margin-bottom: 18px;
}

.pane-header {
  padding: 16px 20px 10px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.title-group {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.pid-pill {
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 600;
}

.problem-heading {
  margin: 0;
  font-size: 19px;
  font-weight: 700;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meta-pills {
  padding: 0 20px 12px;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  border-bottom: 1px solid var(--border-default);
}

.meta-pill {
  font-size: 12px;
  color: var(--text-secondary);
  background: var(--bg-subtle);
  padding: 3px 9px;
  border-radius: 6px;
}

.meta-pill.spj {
  color: var(--verdict-tle);
  background: var(--verdict-tle-bg);
  font-weight: 600;
}

.header-actions {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.bank-link {
  text-decoration: none;
  color: var(--brand-primary);
  font-weight: 500;
}

.bank-link:hover {
  text-decoration: underline;
}

.detail-tags-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 7px;
}

.detail-tags-label {
  font-size: 13px;
  color: var(--text-secondary);
}

.detail-tag-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  color: var(--text-primary);
  font-size: 12px;
  text-decoration: none;
}

.detail-tag-chip:hover {
  border-color: var(--brand-primary);
  color: var(--brand-primary);
}

.detail-tag-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.list-picker-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-height: 80px;
}

.picker-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--bg-subtle);
  cursor: pointer;
}

.picker-count {
  font-size: 12px;
  color: var(--text-secondary);
}

.empty-picker {
  color: var(--text-secondary);
  font-size: 13px;
  padding: 16px 0;
  text-align: center;
}

.statement-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 16px 22px 32px;
}

.section-block {
  margin-bottom: 20px;
}

.section-block h2 {
  font-size: 15px;
  font-weight: 700;
  margin: 0 0 8px;
  color: var(--text-primary);
}

.sample-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 12px;
}

.sample-box {
  border: 1px solid var(--border-default);
  border-radius: 8px;
  overflow: hidden;
  background: var(--bg-subtle);
}

.sample-head {
  padding: 4px 10px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
  border-bottom: 1px solid var(--border-default);
}

.sample-pre {
  margin: 0;
  padding: 10px 12px;
  font-size: 13px;
  white-space: pre-wrap;
  word-break: break-all;
}

.source-line {
  font-size: 12.5px;
  color: var(--text-secondary);
}

.split-divider {
  width: 5px;
  cursor: col-resize;
  background: transparent;
  transition: background 0.15s;
}

.split-divider:hover {
  background: var(--brand-primary);
}

.editor-pane {
  flex: 1;
  height: 100%;
}

.stacked .editor-pane {
  border: 1px solid var(--border-default);
  border-radius: 10px;
  height: 580px;
  overflow: hidden;
}

.editor-toolbar {
  padding: 10px 14px;
  border-bottom: 1px solid var(--border-default);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.toolbar-left {
  display: flex;
  align-items: center;
  gap: 8px;
}

.editor-body {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.result-drawer {
  border-top: 1px solid var(--border-default);
  background: var(--bg-surface);
  max-height: 45%;
  display: flex;
  flex-direction: column;
}

.drawer-head {
  padding: 10px 14px;
  border-bottom: 1px solid var(--border-default);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.drawer-title {
  display: flex;
  align-items: center;
  gap: 10px;
}

.drawer-metric {
  font-size: 12.5px;
  color: var(--text-secondary);
}

.drawer-actions {
  display: flex;
  align-items: center;
  gap: 10px;
}

.detail-link {
  font-size: 12.5px;
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 500;
}

.drawer-body {
  padding: 12px 14px;
  overflow-y: auto;
}

.judging-hint {
  margin: 0 0 8px;
  font-size: 13px;
  color: var(--text-secondary);
}

.diag-pre {
  margin: 0 0 10px;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-size: 12.5px;
  white-space: pre-wrap;
  max-height: 180px;
  overflow-y: auto;
}

.err-line {
  color: var(--verdict-wa);
  font-size: 13px;
  margin: 0 0 8px;
}

.err-pre {
  border-color: var(--verdict-wa);
  color: var(--verdict-wa);
}

.custom-run-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}

.custom-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.custom-box-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-secondary);
}

.left-pane-tabs {
  display: flex;
  gap: 6px;
  padding: 6px 18px 0;
  border-bottom: 1px solid var(--border-default);
}

.lp-tab {
  border: none;
  background: transparent;
  padding: 7px 12px;
  font-size: 13px;
  font-weight: 600;
  color: var(--text-secondary);
  cursor: pointer;
  border-bottom: 2px solid transparent;
  margin-bottom: -1px;
}

.lp-tab:hover {
  color: var(--text-primary);
}

.lp-tab.active {
  color: var(--brand-primary);
  border-bottom-color: var(--brand-primary);
}

@media (max-width: 1024px) {
  .problem-workspace {
    display: block;
    height: auto;
    padding: 14px;
    overflow: visible;
  }
  .statement-pane {
    width: 100% !important;
    height: auto;
    border: 1px solid var(--border-default);
    border-radius: 10px;
    margin-bottom: 16px;
  }
  .split-divider {
    display: none;
  }
  .editor-pane {
    height: 540px;
    border: 1px solid var(--border-default);
    border-radius: 10px;
    overflow: hidden;
  }
}
</style>
