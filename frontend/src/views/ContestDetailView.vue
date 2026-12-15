<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter, type LocationQueryRaw } from 'vue-router'
import { Refresh, Lock } from '@element-plus/icons-vue'
import { ElMessage } from 'element-plus'
import {
  api,
  extractApiError,
  type ContestProblemRow,
  type ContestRow,
  type ScoreboardResponse,
  type SubmissionSummary,
  type VirtualRoundRow,
} from '@/api/client'
import MarkdownView from '@/components/MarkdownView.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import ContestScoreboardTable from '@/components/contest/ContestScoreboardTable.vue'
import ContestClarifications from '@/components/contest/ContestClarifications.vue'
import CommentSection from '@/components/comments/CommentSection.vue'
import { getBalloonColor } from '@/constants/contestPresets'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const contestId = computed(() => Number(route.params.id))

const loading = ref(true)
const boardLoading = ref(false)

const CONTEST_TABS = ['problems', 'scoreboard', 'submissions', 'clarifications', 'discussion'] as const
type ContestTab = (typeof CONTEST_TABS)[number]

/** 读取 ?tab=，未识别时回退到题目 Tab。 */
function normalizeTab(value: unknown): ContestTab {
  return typeof value === 'string' && (CONTEST_TABS as readonly string[]).includes(value)
    ? (value as ContestTab)
    : 'problems'
}

function commentIdFromHash(): number | null {
  const match = /^#comment-(\d+)$/.exec(route.hash)
  return match ? Number(match[1]) : null
}

// el-tabs 的 v-model 类型为 string，这里不额外收窄以保持模板类型兼容
const activeTab = ref<string>(normalizeTab(route.query.tab))
const commentSectionRef = ref<any>(null)
const contest = ref<ContestRow | null>(null)
const hasAccess = ref(true)
const canManage = ref(false)
const joinPassword = ref('')
const joining = ref(false)
const clockOffsetMs = ref(0)
const nowMs = ref(Date.now())
const problems = ref<ContestProblemRow[]>([])
const problemsBlocked = ref(false)
const scoreboard = ref<ScoreboardResponse | null>(null)
const submissions = ref<SubmissionSummary[]>([])
const virtualRound = ref<VirtualRoundRow | null>(null)
const clarificationPending = ref(0)

const boardQuery = ref<{ q: string; school: string; officialOnly: boolean; view: 'live' | 'frozen' }>({
  q: '',
  school: '',
  officialOnly: false,
  view: 'live',
})

let ticker: number | null = null

const virtualRoundId = computed(() => {
  const raw = route.query.virtual
  const id = typeof raw === 'string' ? Number(raw) : NaN
  return Number.isFinite(id) && id > 0 ? id : null
})

const effectiveStart = computed(() =>
  new Date(virtualRound.value?.start_at ?? contest.value?.start_at ?? 0).getTime(),
)
const effectiveEnd = computed(() =>
  new Date(virtualRound.value?.end_at ?? contest.value?.end_at ?? 0).getTime(),
)

const phase = computed(() => {
  if (!contest.value) return 'upcoming'
  const now = nowMs.value + clockOffsetMs.value
  const start = effectiveStart.value
  const end = effectiveEnd.value
  if (now < start) return 'upcoming'
  if (now <= end) return 'running'
  return 'ended'
})

const progressPct = computed(() => {
  if (!contest.value) return 0
  const now = nowMs.value + clockOffsetMs.value
  const start = effectiveStart.value
  const end = effectiveEnd.value
  if (now <= start) return 0
  if (now >= end) return 100
  return Math.round(((now - start) / (end - start)) * 100)
})

const countdownText = computed(() => {
  if (!contest.value) return ''
  const now = nowMs.value + clockOffsetMs.value
  const start = effectiveStart.value
  const end = effectiveEnd.value
  const diffSec = Math.max(0, Math.floor(((phase.value === 'upcoming' ? start : end) - now) / 1000))
  const h = Math.floor(diffSec / 3600)
  const m = Math.floor((diffSec % 3600) / 60)
  const sec = diffSec % 60
  const fmt = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  if (phase.value === 'upcoming') return t('contestDetail.countdown.toStart', { time: fmt })
  if (phase.value === 'running') return t('contestDetail.countdown.remaining', { time: fmt })
  return t('contestDetail.countdown.ended')
})

const scoringLabel = computed(() => {
  if (!contest.value) return ''
  if (contest.value.scoring_rule === 'leetcode') return 'LeetCode'
  return contest.value.scoring_rule.toUpperCase()
})

async function loadScoreboard(
  params?: { q: string; school: string; officialOnly: boolean; view: 'live' | 'frozen' },
) {
  if (params) boardQuery.value = params
  boardLoading.value = true
  try {
    const q = boardQuery.value
    const { data } = virtualRound.value
      ? await api.GET('/api/v1/contests/{id}/virtual/{round_id}/scoreboard', {
          params: {
            path: { id: contestId.value, round_id: virtualRound.value.id },
          },
        })
      : await api.GET('/api/v1/contests/{id}/scoreboard', {
      params: {
        path: { id: contestId.value },
        query: {
          q: q.q || undefined,
          school: q.school || undefined,
          official_only: q.officialOnly || undefined,
          view: canManage.value ? q.view : undefined,
        },
      },
    })
    if (data) scoreboard.value = data
  } finally {
    boardLoading.value = false
  }
}

async function loadSubmissions() {
  const { data } = await api.GET('/api/v1/contests/{id}/submissions', {
    params: {
      path: { id: contestId.value },
      query: {
        page: 1,
        page_size: 50,
        virtual_round_id: virtualRoundId.value ?? undefined,
      },
    },
  })
  if (data) submissions.value = data.items
}

async function handleJoin() {
  if (!joinPassword.value.trim()) {
    ElMessage.warning(t('contestDetail.join.passwordRequired'))
    return
  }
  joining.value = true
  try {
    const { error } = await api.POST('/api/v1/contests/{id}/join', {
      params: { path: { id: contestId.value } },
      body: { password: joinPassword.value },
    })
    if (error) {
      throw new Error(extractApiError(error, 'contestDetail.join.wrongPassword'))
    }
    ElMessage.success(t('contestDetail.join.success'))
    joinPassword.value = ''
    await loadAll()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('contestDetail.join.failed'))
  } finally {
    joining.value = false
  }
}

async function loadAll() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/contests/{id}', {
      params: {
        path: { id: contestId.value },
        query: { virtual_round_id: virtualRoundId.value ?? undefined },
      },
    })
    if (!data) {
      if (error) ElMessage.error(extractApiError(error, 'contestDetail.loadFailed'))
      return
    }
    contest.value = data.contest
    virtualRound.value = data.virtual_round ?? null
    if (virtualRound.value && (activeTab.value === 'discussion' || activeTab.value === 'clarifications')) {
      activeTab.value = 'problems'
    }
    if (virtualRound.value && !virtualRound.value.is_member && !route.query.tab) {
      activeTab.value = 'scoreboard'
    }
    hasAccess.value = data.has_access
    canManage.value = data.can_manage && !data.virtual_round
    clockOffsetMs.value = new Date(data.server_time).getTime() - Date.now()

    if (!data.has_access) {
      problems.value = []
      problemsBlocked.value = false
      scoreboard.value = null
      submissions.value = []
      return
    }

    const probRes = await api.GET('/api/v1/contests/{id}/problems', {
      params: { path: { id: contestId.value } },
    })
    if (probRes.data) {
      problems.value = probRes.data
      problemsBlocked.value = false
    } else {
      problemsBlocked.value = true
    }

    await Promise.all([loadScoreboard(), loadSubmissions()])
  } finally {
    loading.value = false
  }
}

async function revealHashComment() {
  const id = commentIdFromHash()
  if (!id || activeTab.value !== 'discussion') return
  await nextTick()
  await commentSectionRef.value?.revealComment?.(id)
}

// ?tab=discussion 深链：读取 + 监听 + 回写（保留其他查询参数）
watch(
  () => route.query.tab,
  (value) => {
    const next = normalizeTab(value)
    if (next === activeTab.value) return
    activeTab.value = next
  },
)

watch(activeTab, (tab) => {
  if (normalizeTab(route.query.tab) !== tab) {
    const query: LocationQueryRaw = { ...route.query }
    if (tab === 'discussion' || tab === 'clarifications') query.tab = tab
    else delete query.tab
    // 切回其他 Tab 时不再保留讨论楼层锚点
    void router.replace({ query, hash: tab === 'discussion' ? route.hash : '' })
  }
  if (tab === 'discussion') void revealHashComment()
  if (tab === 'clarifications') {
    const match = /^#c-(\d+)$/.exec(route.hash)
    if (match) {
      void nextTick(() => document.getElementById(`c-${match[1]}`)?.scrollIntoView({ block: 'center' }))
    }
  }
})

// 同一页面内点击其他楼层锚点时（URL hash 变化）重新定位并高亮
watch(
  () => route.hash,
  () => {
    void revealHashComment()
  },
)

watch([contestId, virtualRoundId], () => {
  void loadAll()
})

onMounted(() => {
  loadAll()
  ticker = window.setInterval(() => {
    nowMs.value = Date.now()
  }, 1000)
})

onBeforeUnmount(() => {
  if (ticker !== null) window.clearInterval(ticker)
})
</script>

<template>
  <div v-loading="loading" class="page-container">
    <template v-if="contest">
      <div class="surface-card header-card">
        <div class="head-top">
          <div>
            <div class="cluster">
              <h1 class="contest-title">
                {{ contest.title }}
                <el-tag v-if="virtualRound" size="small" type="warning">
                  {{ t('contestDetail.virtual.badge') }}
                </el-tag>
              </h1>
              <el-tag size="small">{{ scoringLabel }}</el-tag>
              <el-tag v-if="contest.is_rated" type="success" size="small" effect="plain">Rated</el-tag>
              <el-tag :type="phase === 'running' ? 'success' : phase === 'upcoming' ? 'warning' : 'info'" size="small">
                {{ phase === 'running' ? t('contestDetail.status.running') : phase === 'upcoming' ? t('contestDetail.status.upcoming') : t('contestDetail.status.ended') }}
              </el-tag>
              <el-tag v-if="contest.has_password" type="danger" size="small" effect="plain">{{ t('contestDetail.badges.private') }}</el-tag>
              <el-tag v-if="contest.freeze_minutes > 0" type="warning" size="small" effect="plain">
                {{ t('contestDetail.badges.freeze', { minutes: contest.freeze_minutes }) }}
              </el-tag>
              <el-tag v-if="contest.hide_other_submissions" type="info" size="small" effect="plain">
                {{ t('contestDetail.badges.examMode') }}
              </el-tag>
            </div>
            <p class="time-range tabular-nums">
              {{ formatDateTime(virtualRound?.start_at ?? contest.start_at) }} ~ {{ formatDateTime(virtualRound?.end_at ?? contest.end_at) }}
            </p>
          </div>
          <div class="countdown mono tabular-nums">{{ countdownText }}</div>
        </div>
        <el-progress :percentage="progressPct" :show-text="false" :stroke-width="6" />
        <div v-if="contest.description_md" class="desc-box">
          <MarkdownView :content="contest.description_md" />
        </div>
      </div>

      <div v-if="!hasAccess" class="surface-card lock-card">
        <el-icon :size="36" color="var(--brand-primary)"><Lock /></el-icon>
        <h2 class="lock-title">{{ t('contestDetail.lock.title') }}</h2>
        <p class="lock-desc">
          {{ t('contestDetail.lock.description') }}
        </p>
        <div class="lock-form">
          <el-input
            v-model="joinPassword"
            type="password"
            show-password
            :placeholder="t('contestDetail.lock.placeholder')"
            @keyup.enter="handleJoin"
          />
          <el-button type="primary" :loading="joining" @click="handleJoin">{{ t('contestDetail.lock.submit') }}</el-button>
        </div>
      </div>

      <div v-else class="surface-card tabs-card">
        <el-tabs v-model="activeTab">
          <el-tab-pane :label="t('contestDetail.tabs.problems')" name="problems">
            <div v-if="problemsBlocked" class="blocked-note">{{ t('contestDetail.problems.blocked') }}</div>
            <el-table
              v-else
              :data="problems" class="w-full"
              row-class-name="clickable-row"
              @row-click="(row: ContestProblemRow) => router.push({ path: `/contests/${contestId}/problems/${row.label}`, query: virtualRound?.is_member ? { virtual: String(virtualRound.id) } : {} })"
            >
              <el-table-column prop="label" :label="t('contestDetail.problems.label')" width="92" align="center">
                <template #default="{ row, $index }">
                  <span class="label-wrap">
                    <span
                      v-if="contest.rule_config.show_balloon"
                      class="balloon-dot"
                      :style="{ backgroundColor: getBalloonColor($index, row.balloon_color) }"
                    />
                    <span class="label-badge mono">{{ row.label }}</span>
                  </span>
                </template>
              </el-table-column>
              <el-table-column prop="title" :label="t('common.fields.problem')" />
              <el-table-column
                v-if="contest.scoring_rule !== 'acm'"
                :label="t('common.fields.score')"
                width="90"
                align="right"
              >
                <template #default="{ row }">
                  <span class="mono tabular-nums">{{ row.score }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('contestDetail.problems.acceptedSubmissions')" width="140" align="right">
                <template #default="{ row }">
                  <span class="tabular-nums">{{ row.accepted_count }} / {{ row.submission_count }}</span>
                </template>
              </el-table-column>
            </el-table>
          </el-tab-pane>

          <el-tab-pane :label="t('contestDetail.tabs.scoreboard')" name="scoreboard">
            <ContestScoreboardTable
              :contest="contest"
              :scoreboard="scoreboard"
              :can-manage="canManage"
              :loading="boardLoading"
              :virtual-round-id="virtualRoundId"
              @refresh="loadScoreboard"
              @contest-updated="loadAll"
            />
          </el-tab-pane>

          <el-tab-pane :label="t('contestDetail.tabs.submissions')" name="submissions">
            <div class="board-toolbar">
              <el-button size="small" :icon="Refresh" @click="loadSubmissions">{{ t('common.actions.refresh') }}</el-button>
            </div>
            <el-table
              :data="submissions" class="w-full"
              row-class-name="clickable-row"
              @row-click="(row: SubmissionSummary) => router.push(`/submissions/${row.id}`)"
            >
              <el-table-column prop="id" label="ID" width="90">
                <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
              </el-table-column>
              <el-table-column prop="nickname" :label="t('contestDetail.fields.contestant')" width="140" />
              <el-table-column prop="problem_title" :label="t('common.fields.problem')" />
              <el-table-column :label="t('common.fields.result')" width="180">
                <template #default="{ row }">
                  <ResultBadge :status="row.status" :result="row.result" :masked="row.is_masked" />
                </template>
              </el-table-column>
              <el-table-column prop="language_name" :label="t('common.fields.language')" width="100" />
              <el-table-column :label="t('common.fields.time')" width="90" align="right">
                <template #default="{ row }">{{ row.time_ms != null ? `${row.time_ms} ms` : '-' }}</template>
              </el-table-column>
            </el-table>
          </el-tab-pane>

          <el-tab-pane v-if="!virtualRound" name="clarifications">
            <template #label>
              <span class="tab-label">
                {{ t('contestDetail.tabs.clarifications') }}
                <el-badge
                  v-if="canManage && clarificationPending > 0"
                  :value="clarificationPending"
                  type="warning"
                />
              </span>
            </template>
            <ContestClarifications
              v-if="activeTab === 'clarifications'"
              :contest-id="contestId"
              :problems="problems"
              :can-manage="canManage"
              :contest-active="phase === 'running'"
              @pending-count="clarificationPending = $event"
            />
          </el-tab-pane>

          <el-tab-pane v-if="!virtualRound" :label="t('contestDetail.tabs.discussion')" name="discussion">
            <CommentSection
              v-if="activeTab === 'discussion'"
              ref="commentSectionRef"
              target-type="contest"
              :target-id="contestId"
            />
          </el-tab-pane>
        </el-tabs>
      </div>
    </template>
  </div>
</template>

<style scoped>
.header-card { padding: 20px 22px; margin-bottom: 18px; }
.head-top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; margin-bottom: 12px; flex-wrap: wrap; }
.contest-title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.time-range { margin: 6px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); }
.countdown { font-size: var(--fs-lg); font-weight: 700; color: var(--brand-primary); padding: 6px 12px; border-radius: var(--radius-md); background: var(--bg-subtle); }
.desc-box { margin-top: 14px; padding-top: 12px; border-top: 1px solid var(--border-default); }
.tabs-card { padding: 14px 20px 20px; }
.blocked-note { padding: 36px 0; text-align: center; color: var(--text-secondary); font-size: var(--fs-base); }
.label-wrap { display: inline-flex; align-items: center; gap: 6px; }
.balloon-dot { width: 9px; height: 9px; border-radius: 50%; display: inline-block; }
.tab-label { display: inline-flex; align-items: center; gap: 6px; }
.label-badge { font-weight: 700; padding: 2px 8px; border-radius: var(--radius-sm); background: var(--bg-subtle); }
.board-toolbar { display: flex; justify-content: space-between; align-items: center; gap: 10px; margin-bottom: 12px; }
.lock-card { padding: var(--space-12) var(--space-6); text-align: center; }
.lock-title { margin: var(--space-3) 0 var(--space-1); font-size: var(--fs-xl); }
.lock-desc { margin: 0 0 var(--space-4); font-size: var(--fs-sm); color: var(--text-secondary); }
.lock-form { display: flex; gap: 10px; max-width: 360px; margin: 0 auto; }
:deep(.clickable-row) { cursor: pointer; }
</style>
