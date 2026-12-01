<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { ElMessage } from 'element-plus'
import { CircleCheckFilled, Lock } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type MyPointsSummaryResponse,
  type PointLedgerItem,
  type PointReason,
  type PublicUserProfile,
  type UserRatingHistoryItem,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import RatingBadge from '@/components/RatingBadge.vue'
import RatingChart from '@/components/RatingChart.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const route = useRoute()
const auth = useAuthStore()
const loading = ref(true)
const saving = ref(false)
const profile = ref<PublicUserProfile | null>(null)
const ratingHistory = ref<UserRatingHistoryItem[]>([])

// Personal points summary & ledger (only fetched when viewing own profile)
const pointsSummary = ref<MyPointsSummaryResponse | null>(null)
const ledgerLoading = ref(false)
const ledgerItems = ref<PointLedgerItem[]>([])
const ledgerTotal = ref(0)
const ledgerPage = ref(1)
const ledgerPageSize = ref(15)

const targetUserId = computed(() => {
  if (route.params.id) return Number(route.params.id)
  return auth.user?.id ?? 0
})

const isMe = computed(() => auth.user !== null && auth.user.id === targetUserId.value)
const editForm = reactive({ nickname: '', school: '' })

const levelProgressPct = computed(() => {
  const s = pointsSummary.value
  if (!s) return 0
  const next = s.growth_level.next_level_points
  if (next == null) return 100
  const span = Math.max(1, next - s.growth_level.min_points)
  const done = Math.max(0, s.lifetime_points - s.growth_level.min_points)
  return Math.min(100, Math.round((done / span) * 100))
})

const levelDiffToNext = computed(() => {
  const s = pointsSummary.value
  if (!s || s.growth_level.next_level_points == null) return 0
  return Math.max(0, s.growth_level.next_level_points - s.lifetime_points)
})

const practiceCapPct = computed(() => {
  const s = pointsSummary.value
  if (!s || s.daily_practice_cap <= 0) return 0
  return Math.min(100, Math.round((s.today_practice_earned / s.daily_practice_cap) * 100))
})

async function loadMyLedger() {
  if (!isMe.value) return
  ledgerLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/points/ledger', {
      params: { query: { page: ledgerPage.value, page_size: ledgerPageSize.value } },
    })
    if (data) {
      ledgerItems.value = data.items
      ledgerTotal.value = data.total
    }
  } finally {
    ledgerLoading.value = false
  }
}

async function loadProfile() {
  if (!targetUserId.value) return
  loading.value = true
  pointsSummary.value = null
  ledgerItems.value = []
  ledgerTotal.value = 0
  ledgerPage.value = 1
  try {
    const [profRes, histRes] = await Promise.all([
      api.GET('/api/v1/users/{id}', {
        params: { path: { id: targetUserId.value } },
      }),
      api.GET('/api/v1/users/{id}/rating-history', {
        params: { path: { id: targetUserId.value } },
      }),
    ])
    if (profRes.data) {
      profile.value = profRes.data
      editForm.nickname = profRes.data.nickname
      editForm.school = profRes.data.school ?? ''
    }
    ratingHistory.value = histRes.data ?? []

    if (isMe.value) {
      const [sumRes] = await Promise.all([api.GET('/api/v1/points/me'), loadMyLedger()])
      if (sumRes.data) pointsSummary.value = sumRes.data
    }
  } finally {
    loading.value = false
  }
}

async function saveProfile() {
  saving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/users/me', {
      body: { nickname: editForm.nickname, school: editForm.school || null },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('profile.messages.updated'))
    await auth.fetchMe()
    await loadProfile()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

function reasonTagType(reason: PointReason): 'success' | 'warning' | 'danger' | 'info' | 'primary' {
  switch (reason) {
    case 'problem_first_ac':
    case 'daily_first_ac':
    case 'historical_backfill':
      return 'success'
    case 'contest_participation':
    case 'contest_medal':
      return 'warning'
    case 'admin_grant':
      return 'primary'
    case 'admin_spend':
      return 'info'
    case 'admin_penalty':
    case 'plagiarism_clawback':
    case 'contest_dq_clawback':
      return 'danger'
  }
}

function formatDelta(val: number): string {
  return val > 0 ? `+${val}` : String(val)
}

watch(ledgerPage, loadMyLedger)
watch(targetUserId, loadProfile)
onMounted(loadProfile)
</script>

<template>
  <div class="page-container">
    <div v-if="loading && !profile" class="surface-card profile-card">
      <SkeletonBlock preset="article" :rows="6" :loading="true" />
    </div>
    <template v-else-if="profile">
      <div class="surface-card profile-card">
        <div class="top-row">
          <div>
            <div class="cluster">
              <h1 class="name">{{ profile.nickname }}</h1>
              <GrowthLevelBadge :lifetime-points="profile.lifetime_points" show-title />
              <RatingBadge :rating="profile.rating" :rated-count="profile.rated_contest_count" show-title />
            </div>
            <p class="meta">
              @{{ profile.username }}
              <span v-if="profile.school"> · {{ profile.school }}</span>
              · <el-tag size="small" effect="plain">{{ t(`common.role.${profile.role}`) }}</el-tag>
              <span v-if="profile.global_solved_rank != null">
                · {{ t('profile.stats.globalRank', { rank: profile.global_solved_rank }) }}
              </span>
            </p>
          </div>
          <div class="stats tabular-nums">
            <div class="stat-box">
              <span class="num ac">{{ profile.solved_problem_ids.length }}</span>
              <span class="lbl">{{ t('profile.stats.solved') }}</span>
            </div>
            <div class="stat-box">
              <span class="num">{{ profile.accepted_submissions }}</span>
              <span class="lbl">{{ t('profile.stats.accepted') }}</span>
            </div>
            <div class="stat-box">
              <span class="num">{{ profile.total_submissions }}</span>
              <span class="lbl">{{ t('profile.stats.total') }}</span>
            </div>
            <div class="stat-box">
              <span class="num">{{ profile.lifetime_points }}</span>
              <span class="lbl">{{ t('points.lifetime') }}</span>
            </div>
            <div v-if="profile.points_balance != null" class="stat-box">
              <span class="num coin">{{ profile.points_balance }}</span>
              <span class="lbl">{{ t('points.balance') }}</span>
            </div>
            <div v-if="profile.rated_contest_count > 0" class="stat-box">
              <span class="num">{{ profile.max_rating }}</span>
              <span class="lbl">{{ t('profile.stats.maxRating') }}</span>
            </div>
          </div>
        </div>
      </div>

      <div v-if="isMe && pointsSummary" class="surface-card section-card">
        <div class="points-head">
          <h2>{{ t('points.sectionTitle') }}</h2>
          <div class="points-pills tabular-nums">
            <span class="coin-pill">{{ t('points.balance') }}: <strong>{{ pointsSummary.points_balance }}</strong></span>
            <span class="exp-pill">{{ t('points.lifetime') }}: <strong>{{ pointsSummary.lifetime_points }}</strong></span>
          </div>
        </div>

        <el-alert
          v-if="!pointsSummary.enabled"
          type="info"
          :closable="false"
          :title="t('points.disabledHint')"
          class="disabled-alert"
        />

        <div class="points-grid">
          <div class="points-subcard">
            <div class="subcard-head">
              <GrowthLevelBadge :lifetime-points="pointsSummary.lifetime_points" show-title />
              <span class="subcard-meta">
                {{
                  pointsSummary.growth_level.next_level_points != null
                    ? t('points.levelProgress', { diff: levelDiffToNext })
                    : t('points.maxLevelReached')
                }}
              </span>
            </div>
            <el-progress :percentage="levelProgressPct" :show-text="false" :stroke-width="8" />
          </div>

          <div class="points-subcard">
            <div class="subcard-head">
              <span class="subcard-title">{{ t('points.todayPractice') }}</span>
              <span class="mono tabular-nums subcard-val">
                {{ pointsSummary.today_practice_earned }} / {{ pointsSummary.daily_practice_cap }}
              </span>
            </div>
            <el-progress
              :percentage="practiceCapPct"
              :show-text="false"
              :stroke-width="8"
              :status="practiceCapPct >= 100 ? 'success' : undefined"
            />
          </div>

          <div class="points-subcard">
            <div class="subcard-head">
              <span class="subcard-title">{{ t('points.dailyBonus') }}</span>
              <el-tag :type="pointsSummary.daily_bonus_claimed ? 'success' : 'info'" size="small" effect="plain">
                {{
                  pointsSummary.daily_bonus_claimed
                    ? t('points.claimed')
                    : t('points.unclaimed', { bonus: pointsSummary.daily_first_ac_bonus })
                }}
              </el-tag>
            </div>
          </div>
        </div>

        <div class="cap-box">
          <div class="cap-title">{{ t('points.capabilities.title') }}</div>
          <div class="cap-list">
            <div class="cap-item" :class="{ unlocked: pointsSummary.capabilities.can_comment }">
              <el-icon><CircleCheckFilled v-if="pointsSummary.capabilities.can_comment" /><Lock v-else /></el-icon>
              <span>{{ t('points.capabilities.comment') }}</span>
              <el-tag
                size="small"
                :type="pointsSummary.capabilities.can_comment ? 'success' : 'info'"
                effect="plain"
              >
                {{
                  pointsSummary.capabilities.can_comment
                    ? t('points.capabilities.unlocked')
                    : t('points.capabilities.locked', { points: pointsSummary.capabilities.comment_min_points })
                }}
              </el-tag>
            </div>
            <div class="cap-item" :class="{ unlocked: pointsSummary.capabilities.can_post_solution }">
              <el-icon><CircleCheckFilled v-if="pointsSummary.capabilities.can_post_solution" /><Lock v-else /></el-icon>
              <span>{{ t('points.capabilities.solution') }}</span>
              <el-tag
                size="small"
                :type="pointsSummary.capabilities.can_post_solution ? 'success' : 'info'"
                effect="plain"
              >
                {{
                  pointsSummary.capabilities.can_post_solution
                    ? t('points.capabilities.unlocked')
                    : t('points.capabilities.locked', { points: pointsSummary.capabilities.solution_min_points })
                }}
              </el-tag>
            </div>
            <div class="cap-item" :class="{ unlocked: pointsSummary.capabilities.can_create_bounty }">
              <el-icon><CircleCheckFilled v-if="pointsSummary.capabilities.can_create_bounty" /><Lock v-else /></el-icon>
              <span>{{ t('points.capabilities.bounty') }}</span>
              <el-tag
                size="small"
                :type="pointsSummary.capabilities.can_create_bounty ? 'success' : 'info'"
                effect="plain"
              >
                {{
                  pointsSummary.capabilities.can_create_bounty
                    ? t('points.capabilities.unlocked')
                    : t('points.capabilities.locked', { points: pointsSummary.capabilities.bounty_min_points })
                }}
              </el-tag>
            </div>
          </div>
        </div>

        <h3 class="ledger-title">{{ t('points.ledgerTitle') }}</h3>
        <div class="scroll-x">
          <el-table v-loading="ledgerLoading" :data="ledgerItems" size="small" class="w-full">
            <el-table-column :label="t('points.columns.reason')" width="150">
              <template #default="{ row }">
                <el-tag size="small" :type="reasonTagType(row.reason)" effect="plain">
                  {{ t(`points.reasons.${row.reason}`) }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column :label="t('points.columns.deltaBalance')" width="100" align="right">
              <template #default="{ row }">
                <span :class="['mono tabular-nums delta', row.delta_balance > 0 ? 'pos' : row.delta_balance < 0 ? 'neg' : '']">
                  {{ formatDelta(row.delta_balance) }}
                </span>
              </template>
            </el-table-column>
            <el-table-column :label="t('points.columns.deltaLifetime')" width="100" align="right">
              <template #default="{ row }">
                <span :class="['mono tabular-nums delta', row.delta_lifetime > 0 ? 'pos' : row.delta_lifetime < 0 ? 'neg' : '']">
                  {{ formatDelta(row.delta_lifetime) }}
                </span>
              </template>
            </el-table-column>
            <el-table-column :label="t('points.columns.balanceAfter')" width="100" align="right">
              <template #default="{ row }">
                <span class="mono tabular-nums">{{ row.balance_after }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('points.columns.reference')" width="100">
              <template #default="{ row }">
                <router-link
                  v-if="row.ref_type === 'problem' && row.ref_id"
                  :to="`/problems/${row.ref_id}`"
                  class="contest-link mono"
                >
                  P{{ row.ref_id }}
                </router-link>
                <router-link
                  v-else-if="row.ref_type === 'contest' && row.ref_id"
                  :to="`/contests/${row.ref_id}`"
                  class="contest-link mono"
                >
                  C{{ row.ref_id }}
                </router-link>
                <span v-else class="empty">-</span>
              </template>
            </el-table-column>
            <el-table-column prop="note" :label="t('points.columns.note')" min-width="180" show-overflow-tooltip />
            <el-table-column :label="t('common.fields.time')" width="160">
              <template #default="{ row }">
                <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
              </template>
            </el-table-column>
            <template #empty>
              <EmptyState compact :title="t('points.ledgerEmpty')" description="" />
            </template>
          </el-table>
        </div>

        <div v-if="ledgerTotal > ledgerPageSize" class="pager">
          <el-pagination
            v-model:current-page="ledgerPage"
            :page-size="ledgerPageSize"
            :total="ledgerTotal"
            layout="total, prev, pager, next"
            background
            size="small"
          />
        </div>
      </div>

      <div v-if="ratingHistory.length > 0" class="surface-card section-card">
        <h2>{{ t('profile.rating.title', { count: ratingHistory.length }) }}</h2>
        <RatingChart :history="ratingHistory" />
        <div class="scroll-x rating-table-wrap">
          <el-table :data="[...ratingHistory].reverse()" size="small" class="w-full">
            <el-table-column :label="t('profile.rating.contest')" min-width="200">
              <template #default="{ row }">
                <router-link :to="`/contests/${row.contest_id}`" class="contest-link">
                  {{ row.contest_title }}
                </router-link>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.rank')" width="80" align="center">
              <template #default="{ row }"><span class="mono">#{{ row.rank }}</span></template>
            </el-table-column>
            <el-table-column :label="t('profile.rating.change')" width="150" align="right">
              <template #default="{ row }">
                <span class="mono tabular-nums">{{ row.old_rating }} → {{ row.new_rating }}</span>
                <span :class="['delta', row.delta >= 0 ? 'pos' : 'neg']">
                  ({{ row.delta >= 0 ? `+${row.delta}` : row.delta }})
                </span>
              </template>
            </el-table-column>
            <el-table-column :label="t('common.fields.time')" width="160">
              <template #default="{ row }">
                <span class="tabular-nums text-xs">{{ formatDateTime(row.calculated_at) }}</span>
              </template>
            </el-table-column>
          </el-table>
        </div>
      </div>

      <div class="surface-card section-card">
        <h2>{{ t('profile.solved.title', { count: profile.solved_problem_ids.length }) }}</h2>
        <EmptyState
          v-if="profile.solved_problem_ids.length === 0"
          compact
          :title="t('profile.solved.empty')"
          description=""
        />
        <div v-else class="solved-chips">
          <router-link
            v-for="pid in profile.solved_problem_ids"
            :key="pid"
            :to="`/problems/${pid}`"
            class="solved-chip mono"
          >
            #{{ pid }}
          </router-link>
        </div>
      </div>

      <div v-if="isMe" class="surface-card section-card edit-card">
        <h2>{{ t('profile.edit.title') }}</h2>
        <el-form label-position="top" @submit.prevent="saveProfile">
          <el-form-item :label="t('common.fields.nickname')">
            <el-input v-model="editForm.nickname" />
          </el-form-item>
          <el-form-item :label="t('common.fields.school')">
            <el-input v-model="editForm.school" />
          </el-form-item>
          <el-button type="primary" native-type="submit" :loading="saving">{{ t('common.actions.saveChanges') }}</el-button>
        </el-form>
      </div>
    </template>
  </div>
</template>

<style scoped>
.profile-card { padding: 22px; margin-bottom: 18px; }
.top-row { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
.name { margin: 0; font-size: var(--fs-3xl); font-weight: 700; }
.meta { margin: 6px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.stats { display: flex; gap: 22px; flex-wrap: wrap; }
.stat-box { display: flex; flex-direction: column; align-items: center; }
.stat-box .num { font-size: var(--fs-3xl); font-weight: 700; }
.stat-box .num.ac { color: var(--verdict-ac); }
.stat-box .num.coin { color: var(--points-coin); }
.stat-box .lbl { font-size: var(--fs-xs); color: var(--text-secondary); }
.section-card { padding: 20px; margin-bottom: 18px; }
.section-card h2 { margin: 0 0 12px; font-size: var(--fs-lg); font-weight: 700; }
.points-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 12px;
}
.points-head h2 { margin: 0; }
.points-pills { display: flex; gap: 8px; flex-wrap: wrap; font-size: var(--fs-sm); }
.coin-pill {
  padding: 3px 10px;
  border-radius: var(--radius-pill);
  background: var(--points-coin-bg);
  color: var(--points-coin);
}
.exp-pill {
  padding: 3px 10px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  color: var(--text-primary);
}
.points-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
  margin-bottom: 14px;
}
.points-subcard {
  padding: 12px 14px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 8px;
}
.subcard-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.subcard-title { font-size: var(--fs-sm); font-weight: 600; }
.subcard-meta { font-size: var(--fs-xs); color: var(--text-secondary); }
.subcard-val { font-size: var(--fs-sm); font-weight: 700; }
.cap-box {
  padding: 12px 14px;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  margin-bottom: 16px;
}
.cap-title { font-size: var(--fs-sm); font-weight: 600; margin-bottom: 8px; color: var(--text-secondary); }
.cap-list { display: flex; gap: 10px 20px; flex-wrap: wrap; }
.cap-item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.cap-item.unlocked { color: var(--text-primary); }
.cap-item.unlocked .el-icon { color: var(--verdict-ac); }
.ledger-title { margin: 0 0 10px; font-size: var(--fs-base); font-weight: 700; }
.pager { padding-top: 12px; display: flex; justify-content: flex-end; }
.contest-link { color: var(--brand-primary); text-decoration: none; font-weight: 600; }
.delta { margin-left: 6px; font-weight: 700; font-size: var(--fs-xs); }
.delta.pos { color: var(--verdict-ac); }
.delta.neg { color: var(--verdict-wa); }
.solved-chips { display: flex; flex-wrap: wrap; gap: 8px; }
.solved-chip {
  text-decoration: none;
  padding: 4px 10px;
  border-radius: var(--radius-sm);
  background: var(--verdict-ac-bg);
  color: var(--verdict-ac);
  font-size: var(--fs-sm);
  font-weight: 600;
}
.disabled-alert { margin-bottom: var(--space-3); }
.rating-table-wrap { margin-top: var(--space-3); }
.edit-card { max-width: 520px; }
.empty { font-size: var(--fs-sm); color: var(--text-secondary); }
@media (max-width: 767.98px) {
  .points-grid { grid-template-columns: 1fr; }
}
</style>
