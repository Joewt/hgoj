<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Download,
  Lock,
  Refresh,
  Search,
  Star,
  Unlock,
  WarningFilled,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ContestRow,
  type ScoreboardProblemCell,
  type ScoreboardResponse,
  type ScoreboardRow,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { formatDurationHms, formatScore, getBalloonColor } from '@/constants/contestPresets'
import ContestRuleSummaryBar from './ContestRuleSummaryBar.vue'
import ScoreboardCellDrawer from './ScoreboardCellDrawer.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

const props = defineProps<{
  contest: ContestRow
  scoreboard: ScoreboardResponse | null
  canManage: boolean
  loading?: boolean
  virtualRoundId?: number | null
}>()

const emit = defineEmits<{
  (e: 'refresh', params: { q: string; school: string; officialOnly: boolean; view: 'live' | 'frozen' }): void
  (e: 'contest-updated'): void
}>()

const { t } = useI18n()
const auth = useAuthStore()

const searchQ = ref('')
const selectedSchool = ref('')
const officialOnly = ref(false)
const managerView = ref<'live' | 'frozen'>('live')
const autoRefreshSec = ref<number>(0)
const togglingFreeze = ref(false)
const highlightedUserId = ref<number | null>(null)

const drawerOpen = ref(false)
const drawerUserId = ref<number | null>(null)
const drawerUserDisplay = ref('')
const drawerProblemId = ref<number | null>(null)
const drawerProblemLabel = ref('')

let refreshTimer: number | null = null

const useSeconds = computed(
  () => (props.scoreboard?.rule_config.time_precision ?? props.contest.rule_config.time_precision) === 'second',
)

const hasResultFilter = computed(() => !!searchQ.value.trim() || !!selectedSchool.value)

const emptyTitle = computed(() =>
  hasResultFilter.value
    ? t('contestDetail.scoreboard.emptyNoMatch')
    : t('contestDetail.scoreboard.empty'),
)

const summaryCount = computed(() =>
  hasResultFilter.value
    ? (props.scoreboard?.rows.length ?? 0)
    : (props.scoreboard?.total_official_count ?? 0),
)

const canDrillDown = computed(() => {
  if (props.canManage) return true
  if (props.contest.hide_other_submissions) return false
  return true
})

function triggerRefresh() {
  emit('refresh', {
    q: searchQ.value.trim(),
    school: selectedSchool.value,
    officialOnly: officialOnly.value,
    view: managerView.value,
  })
}

watch([selectedSchool, officialOnly, managerView], triggerRefresh)

watch(autoRefreshSec, (sec) => {
  if (refreshTimer !== null) {
    window.clearInterval(refreshTimer)
    refreshTimer = null
  }
  if (sec > 0) {
    refreshTimer = window.setInterval(triggerRefresh, sec * 1000)
  }
})

onBeforeUnmount(() => {
  if (refreshTimer !== null) window.clearInterval(refreshTimer)
})

function exportCsv() {
  const qs = new URLSearchParams()
  if (searchQ.value.trim()) qs.set('q', searchQ.value.trim())
  if (selectedSchool.value) qs.set('school', selectedSchool.value)
  if (officialOnly.value) qs.set('official_only', 'true')
  if (props.canManage && managerView.value === 'frozen') qs.set('view', 'frozen')
  const suffix = qs.toString() ? `?${qs.toString()}` : ''
  window.open(`/api/v1/contests/${props.contest.id}/scoreboard/export${suffix}`, '_blank')
}

async function handleToggleUnfreeze(unfreeze: boolean) {
  togglingFreeze.value = true
  try {
    const endpoint = unfreeze
      ? '/api/v1/admin/contests/{id}/unfreeze'
      : '/api/v1/admin/contests/{id}/refreeze'
    const { error } = await api.POST(endpoint, {
      params: { path: { id: props.contest.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(
      unfreeze
        ? t('contestDetail.scoreboard.unfrozenSuccess')
        : t('contestDetail.scoreboard.refrozenSuccess'),
    )
    emit('contest-updated')
    triggerRefresh()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    togglingFreeze.value = false
  }
}

async function quickToggleStar(row: ScoreboardRow) {
  try {
    const { error } = await api.PUT('/api/v1/admin/contests/{id}/participants/{user_id}', {
      params: { path: { id: props.contest.id, user_id: row.user_id } },
      body: {
        is_starred: !row.is_starred,
        is_disqualified: row.is_disqualified,
        remark: row.remark ?? '',
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('common.hints.operationSuccess'))
    triggerRefresh()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  }
}

async function quickToggleDq(row: ScoreboardRow) {
  try {
    const nextDq = !row.is_disqualified
    let remark = row.remark ?? ''
    if (nextDq) {
      const promptRes = await ElMessageBox.prompt(
        t('contestDetail.scoreboard.dqPrompt', { user: row.nickname }),
        t('contestDetail.scoreboard.dqTitle'),
        { inputValue: remark, confirmButtonText: t('common.actions.confirm'), cancelButtonText: t('common.actions.cancel') },
      )
      remark = promptRes.value ?? ''
    }
    const { error } = await api.PUT('/api/v1/admin/contests/{id}/participants/{user_id}', {
      params: { path: { id: props.contest.id, user_id: row.user_id } },
      body: {
        is_starred: row.is_starred,
        is_disqualified: nextDq,
        remark,
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('common.hints.operationSuccess'))
    triggerRefresh()
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
    }
  }
}

function jumpToMe() {
  const uid = props.scoreboard?.my_row?.user_id
  if (!uid) return
  const el = document.getElementById(`sb-row-${uid}`)
  if (el) {
    el.scrollIntoView({ behavior: 'smooth', block: 'center' })
    highlightedUserId.value = uid
    window.setTimeout(() => {
      if (highlightedUserId.value === uid) highlightedUserId.value = null
    }, 2200)
  }
}

function openCellDrawer(row: ScoreboardRow, cell: ScoreboardProblemCell) {
  if (!cell.attempt_count && !cell.pending_attempts && !cell.solved && !cell.wrong_attempts) return
  const isOwner = auth.user?.id === row.user_id
  if (!canDrillDown.value && !isOwner) return
  drawerUserId.value = row.user_id
  drawerUserDisplay.value = `${row.nickname} (@${row.username})`
  drawerProblemId.value = cell.problem_id
  drawerProblemLabel.value = cell.label
  drawerOpen.value = true
}

function formatPenaltyMetric(row: ScoreboardRow): string {
  if (!props.scoreboard) return '0'
  if (props.scoreboard.scoring_rule === 'leetcode' || useSeconds.value) {
    return formatDurationHms(row.penalty_sec)
  }
  return String(row.penalty_min)
}

function formatCellTime(cell: ScoreboardProblemCell): string {
  if (useSeconds.value || props.scoreboard?.scoring_rule === 'leetcode') {
    return formatDurationHms(cell.ac_time_sec)
  }
  return `${cell.ac_time_min ?? 0}m`
}

function cellClass(cell: ScoreboardProblemCell): string[] {
  const classes = ['prob-cell']
  const rule = props.scoreboard?.scoring_rule
  if (cell.attempt_count > 0 || cell.pending_attempts > 0 || cell.solved || cell.wrong_attempts > 0) {
    classes.push('has-data')
  }
  if (rule === 'oi') {
    if (cell.pending_attempts > 0 && cell.score == null) {
      classes.push('pending')
    } else if (cell.first_blood) {
      classes.push('fb')
    } else if (cell.solved) {
      classes.push('ac')
    } else if (cell.score != null) {
      const ratio = cell.max_score > 0 ? cell.score / cell.max_score : 0
      if (ratio >= 0.7) classes.push('partial-high')
      else if (ratio > 0) classes.push('partial-mid')
      else classes.push('partial-low')
    }
    return classes
  }
  if (cell.first_blood) classes.push('fb')
  else if (cell.solved) classes.push('ac')
  else if (cell.pending_attempts > 0) classes.push('pending')
  else if (cell.wrong_attempts > 0) classes.push('wa')
  return classes
}

function rankText(row: ScoreboardRow): string {
  if (row.is_disqualified) return 'DQ'
  if (row.is_starred) return '*'
  return String(row.rank)
}
</script>

<template>
  <div v-loading="loading">
    <ContestRuleSummaryBar
      :contest="contest"
      :medal-cutoffs="scoreboard?.medal_cutoffs"
      :is-frozen="scoreboard?.is_frozen"
    />

    <div class="board-toolbar">
      <div class="toolbar-left">
        <el-input
          v-model="searchQ"
          size="small"
          clearable
          :prefix-icon="Search"
          :placeholder="t('contestDetail.scoreboard.searchPlaceholder')"
          class="sb-search"
          @keyup.enter="triggerRefresh"
          @clear="triggerRefresh"
        />
        <el-select
          v-if="contest.rule_config.show_school && (scoreboard?.schools.length ?? 0) > 0"
          v-model="selectedSchool"
          size="small"
          clearable
          :placeholder="t('contestDetail.scoreboard.allSchools')"
          class="sb-school"
        >
          <el-option v-for="s in scoreboard?.schools ?? []" :key="s" :label="s" :value="s" />
        </el-select>
        <el-checkbox v-model="officialOnly" size="small">
          {{ t('contestDetail.scoreboard.officialOnly') }}
        </el-checkbox>
      </div>

      <div class="toolbar-right">
        <el-radio-group v-if="canManage && contest.freeze_minutes > 0" v-model="managerView" size="small">
          <el-radio-button value="live">{{ t('contestDetail.scoreboard.viewLive') }}</el-radio-button>
          <el-radio-button value="frozen">{{ t('contestDetail.scoreboard.viewFrozen') }}</el-radio-button>
        </el-radio-group>

        <template v-if="canManage && contest.freeze_minutes > 0">
          <el-button
            v-if="!contest.unfrozen_at"
            size="small"
            type="warning"
            plain
            :icon="Unlock"
            :loading="togglingFreeze"
            @click="handleToggleUnfreeze(true)"
          >
            {{ t('contestDetail.scoreboard.unfreezeNow') }}
          </el-button>
          <el-button
            v-else
            size="small"
            plain
            :icon="Lock"
            :loading="togglingFreeze"
            @click="handleToggleUnfreeze(false)"
          >
            {{ t('contestDetail.scoreboard.refreezeNow') }}
          </el-button>
        </template>

        <el-select v-model="autoRefreshSec" size="small" class="sb-refresh">
          <el-option :value="0" :label="t('contestDetail.scoreboard.autoRefreshOff')" />
          <el-option :value="15" :label="t('contestDetail.scoreboard.autoRefreshSec', { sec: 15 })" />
          <el-option :value="30" :label="t('contestDetail.scoreboard.autoRefreshSec', { sec: 30 })" />
          <el-option :value="60" :label="t('contestDetail.scoreboard.autoRefreshSec', { sec: 60 })" />
        </el-select>
        <el-button size="small" :icon="Download" @click="exportCsv">{{ t('contestDetail.scoreboard.exportCsv') }}</el-button>
        <el-button size="small" :icon="Refresh" @click="triggerRefresh">{{ t('contestDetail.scoreboard.refresh') }}</el-button>
      </div>
    </div>

    <el-alert
      v-if="scoreboard?.is_frozen"
      :title="t('contestDetail.scoreboard.frozen')"
      type="warning"
      :closable="false"
      show-icon
      class="frozen-alert"
    />

    <SkeletonBlock v-if="loading && !scoreboard" preset="table" :rows="6" :loading="true" />

    <EmptyState
      v-else-if="scoreboard?.scoreboard_hidden"
      variant="forbidden"
      :title="t('contestDetail.scoreboard.oiHiddenTitle')"
      :description="t('contestDetail.scoreboard.oiHiddenDesc')"
    />

    <template v-else-if="scoreboard">
      <div v-if="scoreboard.my_row" class="my-rank-banner tabular-nums">
        <div class="my-rank-info">
          <span class="my-tag">{{ t('contestDetail.scoreboard.myRank') }}</span>
          <strong class="my-pos">#{{ rankText(scoreboard.my_row) }}</strong>
          <span v-if="scoreboard.my_row.medal" :class="['medal-chip', scoreboard.my_row.medal]">
            {{ t(`contestDetail.medals.${scoreboard.my_row.medal}`) }}
          </span>
          <span class="my-name">{{ scoreboard.my_row.nickname }}</span>
          <span class="my-metric">
            <template v-if="scoreboard.scoring_rule === 'acm'">
              {{ t('contestDetail.scoreboard.solved') }}: <strong>{{ scoreboard.my_row.solved_count }}</strong> ·
              {{ t('contestDetail.scoreboard.penalty') }}: <strong>{{ formatPenaltyMetric(scoreboard.my_row) }}</strong>
            </template>
            <template v-else-if="scoreboard.scoring_rule === 'leetcode'">
              {{ t('contestDetail.scoreboard.totalScore') }}: <strong>{{ formatScore(scoreboard.my_row.total_score) }}</strong> ·
              {{ t('contestDetail.scoreboard.finishTime') }}: <strong>{{ formatPenaltyMetric(scoreboard.my_row) }}</strong>
            </template>
            <template v-else>
              {{ t('contestDetail.scoreboard.totalScore') }}: <strong>{{ formatScore(scoreboard.my_row.total_score) }}</strong> ·
              {{ t('contestDetail.scoreboard.solved') }}: <strong>{{ scoreboard.my_row.solved_count }}</strong>
            </template>
          </span>
        </div>
        <el-button size="small" plain @click="jumpToMe">{{ t('contestDetail.scoreboard.locateMe') }}</el-button>
      </div>

      <div class="board-scroll scroll-x">
        <table class="board-table tabular-nums">
          <thead>
            <tr>
              <th class="col-rank sticky-col sticky-rank">{{ t('contestDetail.scoreboard.rank') }}</th>
              <th class="left col-user sticky-col sticky-user">{{ t('contestDetail.fields.contestant') }}</th>
              <th class="col-score">
                {{ scoreboard.scoring_rule === 'acm' ? t('contestDetail.scoreboard.solved') : t('contestDetail.scoreboard.totalScore') }}
              </th>
              <th class="col-penalty">
                {{
                  scoreboard.scoring_rule === 'acm'
                    ? (useSeconds ? t('contestDetail.scoreboard.penaltyTime') : t('contestDetail.scoreboard.penalty'))
                    : scoreboard.scoring_rule === 'leetcode'
                      ? t('contestDetail.scoreboard.finishTime')
                      : t('contestDetail.scoreboard.solved')
                }}
              </th>
              <th
                v-for="(p, idx) in scoreboard.problems"
                :key="p.label"
                class="prob-th"
                :title="`${p.label}. ${p.title}`"
              >
                <div class="prob-head-inner">
                  <span
                    v-if="scoreboard.rule_config.show_balloon"
                    class="balloon-dot"
                    :style="{ backgroundColor: getBalloonColor(idx, p.balloon_color) }"
                  />
                  <span class="mono">{{ p.label }}</span>
                </div>
                <div v-if="scoreboard.scoring_rule !== 'acm'" class="prob-weight">{{ p.score }}pt</div>
              </th>
              <th v-if="canManage && scoreboard.is_manager_live_view" class="col-actions">
                {{ t('common.fields.actions') }}
              </th>
            </tr>
            <tr v-if="scoreboard.problem_stats.length > 0" class="stats-row">
              <td colspan="2" class="left stats-label sticky-col sticky-rank">
                {{ t('contestDetail.scoreboard.problemStatsSummary', { count: summaryCount }) }}
              </td>
              <td colspan="2" class="stats-spacer" />
              <td v-for="st in scoreboard.problem_stats" :key="st.problem_id" class="stat-cell">
                <div class="stat-ac">{{ st.ac_count }} / {{ st.attempted_count }}</div>
                <div class="stat-pct">
                  {{ st.attempted_count > 0 ? `${Math.round((st.ac_count / st.attempted_count) * 100)}%` : '-' }}
                </div>
              </td>
              <td v-if="canManage && scoreboard.is_manager_live_view" />
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="row in scoreboard.rows"
              :id="`sb-row-${row.user_id}`"
              :key="row.user_id"
              :class="{
                'is-me': auth.user?.id === row.user_id,
                'is-starred': row.is_starred,
                'is-dq': row.is_disqualified,
                'is-highlighted': highlightedUserId === row.user_id,
              }"
            >
              <td :class="['rank-cell sticky-col sticky-rank', row.medal ? `medal-${row.medal}` : '']">
                <span class="rank-num">{{ rankText(row) }}</span>
                <span v-if="row.medal" :class="['medal-dot', row.medal]" :title="t(`contestDetail.medals.${row.medal}`)" />
              </td>
              <td class="left col-user sticky-col sticky-user">
                <div class="user-cell">
                  <router-link :to="`/users/${row.user_id}`" class="user-link">{{ row.nickname }}</router-link>
                  <el-tag v-if="row.is_starred" size="small" type="info" effect="plain">*</el-tag>
                  <el-tag v-if="row.is_disqualified" size="small" type="danger" effect="dark">DQ</el-tag>
                </div>
                <div class="sub-line">
                  <span class="sub-user">@{{ row.username }}</span>
                  <span v-if="scoreboard.rule_config.show_school && row.school" class="sub-school"> · {{ row.school }}</span>
                  <span v-if="row.remark" class="sub-remark"> · {{ row.remark }}</span>
                </div>
              </td>
              <td class="bold-cell">
                {{ scoreboard.scoring_rule === 'acm' ? row.solved_count : formatScore(row.total_score) }}
              </td>
              <td class="mono metric-cell">
                <template v-if="scoreboard.scoring_rule === 'oi'">{{ row.solved_count }}</template>
                <template v-else>{{ formatPenaltyMetric(row) }}</template>
              </td>
              <td
                v-for="cell in row.problems"
                :key="cell.label"
                :class="cellClass(cell)"
                @click="openCellDrawer(row, cell)"
              >
                <template v-if="scoreboard.scoring_rule === 'oi'">
                  <div v-if="cell.score != null" class="oi-score">{{ formatScore(cell.score) }}</div>
                  <div v-if="cell.pending_attempts > 0" class="pending-mark">{{ cell.pending_attempts }}?</div>
                  <span v-else-if="cell.score == null">-</span>
                </template>
                <template v-else>
                  <template v-if="cell.solved">
                    <div class="ac-mark">
                      <span v-if="cell.first_blood" class="fb-star">★</span>
                      +{{ cell.wrong_attempts > 0 ? cell.wrong_attempts : '' }}
                    </div>
                    <div class="ac-time">{{ formatCellTime(cell) }}</div>
                  </template>
                  <template v-else-if="cell.pending_attempts > 0">
                    <div class="pending-mark">
                      {{ cell.wrong_attempts > 0 ? `-${cell.wrong_attempts} ` : '' }}{{ cell.pending_attempts }}?
                    </div>
                  </template>
                  <template v-else-if="cell.wrong_attempts > 0">
                    -{{ cell.wrong_attempts }}
                  </template>
                </template>
              </td>
              <td v-if="canManage && scoreboard.is_manager_live_view" class="mgr-actions">
                <el-button
                  size="small"
                  text
                  :type="row.is_starred ? 'warning' : undefined"
                  :icon="Star"
                  :title="row.is_starred ? t('contestDetail.scoreboard.unstar') : t('contestDetail.scoreboard.star')"
                  :aria-label="row.is_starred ? t('contestDetail.scoreboard.unstar') : t('contestDetail.scoreboard.star')"
                  @click="quickToggleStar(row)"
                />
                <el-button
                  size="small"
                  text
                  :type="row.is_disqualified ? 'danger' : undefined"
                  :icon="WarningFilled"
                  :title="row.is_disqualified ? t('contestDetail.scoreboard.undq') : t('contestDetail.scoreboard.dq')"
                  :aria-label="row.is_disqualified ? t('contestDetail.scoreboard.undq') : t('contestDetail.scoreboard.dq')"
                  @click="quickToggleDq(row)"
                />
              </td>
            </tr>
            <tr v-if="scoreboard.rows.length === 0">
              <td
                :colspan="scoreboard.problems.length + (canManage && scoreboard.is_manager_live_view ? 5 : 4)"
                class="empty-row"
              >
                <EmptyState compact :title="emptyTitle" description="" />
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </template>

    <ScoreboardCellDrawer
      v-model="drawerOpen"
      :contest-id="contest.id"
      :user-id="drawerUserId"
      :user-display="drawerUserDisplay"
      :problem-id="drawerProblemId"
      :problem-label="drawerProblemLabel"
      :virtual-round-id="virtualRoundId"
    />
  </div>
</template>

<style scoped>
.board-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin-bottom: 12px;
}
.toolbar-left,
.toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.my-rank-banner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
  padding: 10px 14px;
  margin-bottom: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--scoreboard-me-bg);
  border: 1px solid var(--brand-primary);
}
.my-rank-info {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  font-size: var(--fs-sm);
}
.my-tag {
  font-size: var(--fs-2xs);
  font-weight: var(--fw-bold);
  padding: 2px 7px;
  border-radius: var(--radius-sm);
  background: var(--brand-primary);
  color: var(--text-on-brand);
}
.my-pos {
  font-size: var(--fs-lg);
  color: var(--brand-primary);
}
.my-name {
  font-weight: var(--fw-bold);
}
.my-metric {
  color: var(--text-secondary);
}
.medal-chip {
  font-size: var(--fs-2xs);
  font-weight: var(--fw-bold);
  padding: 2px 6px;
  border-radius: var(--radius-pill);
}
.medal-chip.gold { color: var(--medal-gold); background: var(--medal-gold-bg); }
.medal-chip.silver { color: var(--medal-silver); background: var(--medal-silver-bg); }
.medal-chip.bronze { color: var(--medal-bronze); background: var(--medal-bronze-bg); }
.sb-search {
  width: 190px;
}
.sb-school {
  width: 160px;
}
.sb-refresh {
  width: 112px;
}
.frozen-alert {
  margin-bottom: var(--space-3);
}
.board-scroll {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
}
.board-table {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  font-size: var(--fs-sm);
}
.board-table th,
.board-table td {
  border-right: 1px solid var(--border-default);
  border-bottom: 1px solid var(--border-default);
  padding: 7px 9px;
  text-align: center;
  background: var(--bg-surface);
}
.board-table th:last-child,
.board-table td:last-child {
  border-right: none;
}
.board-table tbody tr:last-child td {
  border-bottom: none;
}
.board-table th {
  background: var(--bg-subtle);
  font-weight: var(--fw-semibold);
}
.board-table .left {
  text-align: left;
}
.col-rank {
  width: 64px;
  min-width: 64px;
  max-width: 64px;
}
.col-user {
  min-width: 185px;
}
.col-score {
  width: 82px;
}
.col-penalty {
  width: 96px;
}
.col-actions {
  width: 86px;
}
.sticky-col {
  position: sticky;
  z-index: var(--z-sticky);
}
thead .sticky-col {
  z-index: calc(var(--z-sticky) + 2);
}
.sticky-rank {
  left: 0;
}
.sticky-user {
  left: 64px;
  border-right-color: var(--border-strong);
  box-shadow: var(--shadow-xs);
}
.stats-spacer {
  background: var(--bg-canvas);
}
.prob-head-inner {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.balloon-dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  display: inline-block;
  flex-shrink: 0;
}
.prob-weight {
  font-size: var(--fs-2xs);
  font-weight: 500;
  color: var(--text-secondary);
}
.stats-row td {
  background: var(--bg-canvas);
  padding: 5px 6px;
}
.stats-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  font-weight: 600;
}
.stat-ac {
  font-size: var(--fs-2xs);
  font-weight: 600;
}
.stat-pct {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}
.rank-cell {
  font-weight: var(--fw-bold);
}
.rank-cell.medal-gold {
  border-left: 4px solid var(--medal-gold);
  background: var(--medal-gold-bg);
  color: var(--medal-gold);
}
.rank-cell.medal-silver {
  border-left: 4px solid var(--medal-silver);
  background: var(--medal-silver-bg);
  color: var(--medal-silver);
}
.rank-cell.medal-bronze {
  border-left: 4px solid var(--medal-bronze);
  background: var(--medal-bronze-bg);
  color: var(--medal-bronze);
}
.medal-dot {
  display: inline-block;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  margin-left: 4px;
  vertical-align: middle;
}
.medal-dot.gold { background: var(--medal-gold); }
.medal-dot.silver { background: var(--medal-silver); }
.medal-dot.bronze { background: var(--medal-bronze); }

.user-cell {
  display: flex;
  align-items: center;
  gap: 6px;
}
.user-link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 600;
}
.sub-line {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
  margin-top: 1px;
}
.sub-remark {
  color: var(--verdict-wa);
}
.bold-cell {
  font-weight: 700;
  font-size: var(--fs-base);
}
.metric-cell {
  font-size: var(--fs-xs);
}
.prob-cell {
  min-width: 68px;
}
.prob-cell.has-data {
  cursor: pointer;
}
.prob-cell.has-data:hover {
  filter: brightness(0.95);
}
.prob-cell.ac { background: var(--verdict-ac-bg); color: var(--verdict-ac); font-weight: 700; }
.prob-cell.fb { background: var(--verdict-ac); color: var(--text-on-brand); font-weight: 700; }
.prob-cell.wa { background: var(--verdict-wa-bg); color: var(--verdict-wa); font-weight: 600; }
.prob-cell.pending { background: var(--cell-frozen-bg); color: var(--cell-frozen); font-weight: 700; }
.prob-cell.partial-high { background: var(--cell-partial-high-bg); color: var(--cell-partial-high); font-weight: 700; }
.prob-cell.partial-mid { background: var(--cell-partial-mid-bg); color: var(--cell-partial-mid); font-weight: 700; }
.prob-cell.partial-low { background: var(--cell-partial-low-bg); color: var(--cell-partial-low); font-weight: 600; }
.fb-star {
  font-size: var(--fs-2xs);
  margin-right: 1px;
}
.ac-time {
  font-size: var(--fs-2xs);
  font-weight: 500;
  opacity: 0.88;
}
.pending-mark {
  font-size: var(--fs-xs);
}
.oi-score {
  font-size: var(--fs-sm);
}
tr.is-me td.sticky-col {
  background: var(--scoreboard-me-bg);
}
tr.is-me td.rank-cell.medal-gold { background: var(--medal-gold-bg); }
tr.is-me td.rank-cell.medal-silver { background: var(--medal-silver-bg); }
tr.is-me td.rank-cell.medal-bronze { background: var(--medal-bronze-bg); }
tr.is-starred {
  opacity: 0.88;
}
tr.is-dq {
  opacity: 0.55;
  text-decoration: line-through;
}
tr.is-highlighted td {
  background: var(--scoreboard-highlight-bg);
}
tr.is-highlighted {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}
.mgr-actions {
  white-space: nowrap;
}
.empty-row {
  padding: 0;
  color: var(--text-secondary);
}
@media (max-width: 767.98px) {
  .sb-search,
  .sb-school {
    width: 100%;
  }
  .col-user {
    min-width: 150px;
  }
}
</style>
