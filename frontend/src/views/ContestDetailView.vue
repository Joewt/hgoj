<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Refresh, Download, Lock } from '@element-plus/icons-vue'
import { ElMessage } from 'element-plus'
import {
  api,
  extractApiError,
  type ContestProblemRow,
  type ContestRow,
  type ScoreboardResponse,
  type SubmissionSummary,
} from '@/api/client'
import MarkdownView from '@/components/MarkdownView.vue'
import ResultBadge from '@/components/ResultBadge.vue'

const route = useRoute()
const router = useRouter()
const contestId = computed(() => Number(route.params.id))

const loading = ref(true)
const activeTab = ref('problems')
const contest = ref<ContestRow | null>(null)
const hasAccess = ref(true)
const canManage = ref(false)
const joinPassword = ref('')
const joining = ref(false)
const clockOffsetMs = ref(0)
const nowMs = ref(Date.now())
const problems = ref<ContestProblemRow[]>([])
const problemsBlockedMsg = ref('')
const scoreboard = ref<ScoreboardResponse | null>(null)
const submissions = ref<SubmissionSummary[]>([])

let ticker: number | null = null

const phase = computed(() => {
  if (!contest.value) return 'upcoming'
  const t = nowMs.value + clockOffsetMs.value
  const s = new Date(contest.value.start_at).getTime()
  const e = new Date(contest.value.end_at).getTime()
  if (t < s) return 'upcoming'
  if (t <= e) return 'running'
  return 'ended'
})

const progressPct = computed(() => {
  if (!contest.value) return 0
  const t = nowMs.value + clockOffsetMs.value
  const s = new Date(contest.value.start_at).getTime()
  const e = new Date(contest.value.end_at).getTime()
  if (t <= s) return 0
  if (t >= e) return 100
  return Math.round(((t - s) / (e - s)) * 100)
})

const countdownText = computed(() => {
  if (!contest.value) return ''
  const t = nowMs.value + clockOffsetMs.value
  const s = new Date(contest.value.start_at).getTime()
  const e = new Date(contest.value.end_at).getTime()
  const diffSec = Math.max(0, Math.floor(((phase.value === 'upcoming' ? s : e) - t) / 1000))
  const h = Math.floor(diffSec / 3600)
  const m = Math.floor((diffSec % 3600) / 60)
  const sec = diffSec % 60
  const fmt = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  if (phase.value === 'upcoming') return `距离开始 ${fmt}`
  if (phase.value === 'running') return `剩余时间 ${fmt}`
  return '比赛已结束'
})

async function loadScoreboard() {
  const { data } = await api.GET('/api/v1/contests/{id}/scoreboard', {
    params: { path: { id: contestId.value } },
  })
  if (data) scoreboard.value = data
}

async function loadSubmissions() {
  const { data } = await api.GET('/api/v1/contests/{id}/submissions', {
    params: { path: { id: contestId.value }, query: { page: 1, page_size: 50 } },
  })
  if (data) submissions.value = data.items
}

async function handleJoin() {
  if (!joinPassword.value.trim()) {
    ElMessage.warning('请输入参赛密码')
    return
  }
  joining.value = true
  try {
    const { error } = await api.POST('/api/v1/contests/{id}/join', {
      params: { path: { id: contestId.value } },
      body: { password: joinPassword.value },
    })
    if (error) {
      throw new Error(extractApiError(error, '参赛密码不正确'))
    }
    ElMessage.success('验证通过，已进入比赛')
    joinPassword.value = ''
    await loadAll()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '进入比赛失败')
  } finally {
    joining.value = false
  }
}

function exportScoreboardCsv() {
  window.open(`/api/v1/contests/${contestId.value}/scoreboard/export`, '_blank')
}

async function loadAll() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/contests/{id}', {
      params: { path: { id: contestId.value } },
    })
    if (!data) return
    contest.value = data.contest
    hasAccess.value = data.has_access
    canManage.value = data.can_manage
    clockOffsetMs.value = new Date(data.server_time).getTime() - Date.now()

    if (!data.has_access) {
      problems.value = []
      scoreboard.value = null
      submissions.value = []
      return
    }

    const probRes = await api.GET('/api/v1/contests/{id}/problems', {
      params: { path: { id: contestId.value } },
    })
    if (probRes.data) {
      problems.value = probRes.data
      problemsBlockedMsg.value = ''
    } else {
      problemsBlockedMsg.value = '比赛尚未开始，题目将在开赛后自动开放'
    }

    await Promise.all([loadScoreboard(), loadSubmissions()])
  } finally {
    loading.value = false
  }
}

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
            <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap">
              <h1 class="contest-title">{{ contest.title }}</h1>
              <el-tag size="small">{{ contest.scoring_rule.toUpperCase() }}</el-tag>
              <el-tag :type="phase === 'running' ? 'success' : phase === 'upcoming' ? 'warning' : 'info'" size="small">
                {{ phase === 'running' ? '进行中' : phase === 'upcoming' ? '未开始' : '已结束' }}
              </el-tag>
              <el-tag v-if="contest.has_password" type="danger" size="small" effect="plain">私有比赛</el-tag>
              <el-tag v-if="contest.freeze_minutes > 0" type="warning" size="small" effect="plain">
                赛末封榜 {{ contest.freeze_minutes }} 分钟
              </el-tag>
              <el-tag v-if="contest.hide_other_submissions" type="info" size="small" effect="plain">
                考试防窥模式
              </el-tag>
            </div>
            <p class="time-range tabular-nums">
              {{ new Date(contest.start_at).toLocaleString() }} ~ {{ new Date(contest.end_at).toLocaleString() }}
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
        <h2 style="margin: 12px 0 6px; font-size: 18px">该比赛需要参赛密码</h2>
        <p style="margin: 0 0 18px; font-size: 13.5px; color: var(--text-secondary)">
          请输入管理员或授课教师提供的参赛密码以解锁赛题与提交权限。
        </p>
        <div class="lock-form">
          <el-input
            v-model="joinPassword"
            type="password"
            show-password
            placeholder="请输入参赛密码"
            @keyup.enter="handleJoin"
          />
          <el-button type="primary" :loading="joining" @click="handleJoin">解锁进入</el-button>
        </div>
      </div>

      <div v-else class="surface-card tabs-card">
        <el-tabs v-model="activeTab">
          <el-tab-pane label="题目列表" name="problems">
            <div v-if="problemsBlockedMsg" class="blocked-note">{{ problemsBlockedMsg }}</div>
            <el-table
              v-else
              :data="problems"
              style="width: 100%"
              row-class-name="clickable-row"
              @row-click="(row: ContestProblemRow) => router.push(`/contests/${contestId}/problems/${row.label}`)"
            >
              <el-table-column prop="label" label="编号" width="80" align="center">
                <template #default="{ row }">
                  <span class="label-badge mono">{{ row.label }}</span>
                </template>
              </el-table-column>
              <el-table-column prop="title" label="题目" />
              <el-table-column label="通过 / 提交" width="140" align="right">
                <template #default="{ row }">
                  <span class="tabular-nums">{{ row.accepted_count }} / {{ row.submission_count }}</span>
                </template>
              </el-table-column>
            </el-table>
          </el-tab-pane>

          <el-tab-pane label="实时排行榜" name="scoreboard">
            <div class="board-toolbar">
              <el-tag v-if="scoreboard?.is_frozen" type="warning" effect="dark" size="small">
                当前榜单已封榜（仅显示封榜前提交）
              </el-tag>
              <div style="display: flex; gap: 8px; margin-left: auto">
                <el-button size="small" :icon="Download" @click="exportScoreboardCsv">导出 CSV</el-button>
                <el-button size="small" :icon="Refresh" @click="loadScoreboard">刷新榜单</el-button>
              </div>
            </div>
            <div v-if="scoreboard" class="board-scroll">
              <table class="board-table tabular-nums">
                <thead>
                  <tr>
                    <th>排名</th>
                    <th class="left">选手</th>
                    <th>{{ scoreboard.scoring_rule === 'acm' ? '解题' : '总分' }}</th>
                    <th v-if="scoreboard.scoring_rule === 'acm'">罚时 (分)</th>
                    <th v-for="p in scoreboard.problems" :key="p.label" class="mono">{{ p.label }}</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="row in scoreboard.rows" :key="row.user_id">
                    <td class="rank-cell">{{ row.rank }}</td>
                    <td class="left">
                      <router-link :to="`/users/${row.user_id}`" class="user-link">
                        {{ row.nickname }}
                      </router-link>
                      <span class="sub-user">@{{ row.username }}</span>
                    </td>
                    <td class="bold-cell">
                      {{ scoreboard.scoring_rule === 'acm' ? row.solved_count : row.total_score.toFixed(1) }}
                    </td>
                    <td v-if="scoreboard.scoring_rule === 'acm'">{{ row.penalty_min }}</td>
                    <td
                      v-for="cell in row.problems"
                      :key="cell.label"
                      :class="[
                        'prob-cell',
                        cell.first_blood ? 'fb' : cell.solved ? 'ac' : cell.wrong_attempts > 0 ? 'wa' : '',
                      ]"
                    >
                      <template v-if="scoreboard.scoring_rule === 'acm'">
                        <template v-if="cell.solved">
                          <div class="ac-mark">+{{ cell.wrong_attempts > 0 ? cell.wrong_attempts : '' }}</div>
                          <div class="ac-time">{{ cell.ac_time_min }}m</div>
                        </template>
                        <template v-else-if="cell.wrong_attempts > 0">
                          -{{ cell.wrong_attempts }}
                        </template>
                      </template>
                      <template v-else>
                        {{ cell.score != null ? cell.score.toFixed(0) : '-' }}
                      </template>
                    </td>
                  </tr>
                  <tr v-if="scoreboard.rows.length === 0">
                    <td :colspan="scoreboard.problems.length + 4" class="empty-row">暂无评测提交</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </el-tab-pane>

          <el-tab-pane label="赛内提交" name="submissions">
            <div class="board-toolbar">
              <el-button size="small" :icon="Refresh" @click="loadSubmissions">刷新</el-button>
            </div>
            <el-table
              :data="submissions"
              style="width: 100%"
              row-class-name="clickable-row"
              @row-click="(row: SubmissionSummary) => router.push(`/submissions/${row.id}`)"
            >
              <el-table-column prop="id" label="ID" width="90">
                <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
              </el-table-column>
              <el-table-column prop="nickname" label="选手" width="140" />
              <el-table-column prop="problem_title" label="题目" />
              <el-table-column label="结果" width="180">
                <template #default="{ row }">
                  <ResultBadge :status="row.status" :result="row.result" />
                </template>
              </el-table-column>
              <el-table-column prop="language_name" label="语言" width="100" />
              <el-table-column label="耗时" width="90" align="right">
                <template #default="{ row }">{{ row.time_ms != null ? `${row.time_ms} ms` : '-' }}</template>
              </el-table-column>
            </el-table>
          </el-tab-pane>
        </el-tabs>
      </div>
    </template>
  </div>
</template>

<style scoped>
.header-card { padding: 20px 22px; margin-bottom: 18px; }
.head-top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; margin-bottom: 12px; flex-wrap: wrap; }
.contest-title { margin: 0; font-size: 21px; font-weight: 700; }
.time-range { margin: 6px 0 0; font-size: 13px; color: var(--text-secondary); }
.countdown { font-size: 16px; font-weight: 700; color: var(--brand-primary); padding: 6px 12px; border-radius: 8px; background: var(--bg-subtle); }
.desc-box { margin-top: 14px; padding-top: 12px; border-top: 1px solid var(--border-default); }
.tabs-card { padding: 14px 20px 20px; }
.blocked-note { padding: 36px 0; text-align: center; color: var(--text-secondary); font-size: 14px; }
.label-badge { font-weight: 700; padding: 2px 8px; border-radius: 6px; background: var(--bg-subtle); }
.board-toolbar { display: flex; justify-content: space-between; align-items: center; gap: 10px; margin-bottom: 12px; }
.lock-card { padding: 48px 24px; text-align: center; }
.lock-form { display: flex; gap: 10px; max-width: 360px; margin: 0 auto; }
.board-scroll { overflow-x: auto; }
.board-table { width: 100%; border-collapse: collapse; font-size: 13.5px; }
.board-table th, .board-table td { border: 1px solid var(--border-default); padding: 8px 10px; text-align: center; }
.board-table th { background: var(--bg-subtle); font-weight: 600; }
.board-table .left { text-align: left; }
.rank-cell { font-weight: 700; width: 60px; }
.bold-cell { font-weight: 700; }
.user-link { color: var(--brand-primary); text-decoration: none; font-weight: 600; }
.sub-user { margin-left: 6px; font-size: 12px; color: var(--text-secondary); }
.prob-cell { min-width: 68px; }
.prob-cell.ac { background: var(--verdict-ac-bg); color: var(--verdict-ac); font-weight: 700; }
.prob-cell.fb { background: var(--verdict-ac); color: #fff; font-weight: 700; }
.prob-cell.wa { background: var(--verdict-wa-bg); color: var(--verdict-wa); font-weight: 600; }
.ac-time { font-size: 11px; font-weight: 500; opacity: 0.85; }
.empty-row { padding: 24px; color: var(--text-secondary); }
:deep(.clickable-row) { cursor: pointer; }
</style>
