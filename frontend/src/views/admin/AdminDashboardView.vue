<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ChatDotRound,
  Coin,
  Monitor,
  Refresh,
  Setting,
  User,
} from '@element-plus/icons-vue'
import { api, extractApiError, type AdminOverviewResponse } from '@/api/client'
import { GROWTH_LEVEL_TIERS } from '@/constants/pointsLevels'
import { formatDateTime, formatNumber } from '@/i18n/datetime'
import EmptyState from '@/components/ui/EmptyState.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import AdminTrendChart from './components/AdminTrendChart.vue'

const { t } = useI18n()

const loading = ref(true)
const loadError = ref('')
const overview = ref<AdminOverviewResponse | null>(null)

const acceptanceRate = computed(() => {
  const o = overview.value
  if (!o) return '0.0'
  return (o.judging.today_acceptance_rate * 100).toFixed(1)
})

const maxLevelUsers = computed(() => {
  const buckets = overview.value?.level_distribution ?? []
  return Math.max(1, ...buckets.map((b) => b.users))
})

const quickLinks = computed(() => [
  { to: '/admin/users', label: t('adminDashboard.quick.users'), icon: User },
  { to: '/admin/points', label: t('adminDashboard.quick.points'), icon: Coin },
  { to: '/admin/comments', label: t('adminDashboard.quick.comments'), icon: ChatDotRound },
  { to: '/admin/judges', label: t('adminDashboard.quick.judges'), icon: Monitor },
  { to: '/admin/settings', label: t('adminDashboard.quick.settings'), icon: Setting },
])

const trendTotals = computed(() => {
  const trend = overview.value?.trend ?? []
  return {
    submissions: trend.reduce((sum, d) => sum + d.submissions, 0),
    accepted: trend.reduce((sum, d) => sum + d.accepted, 0),
    registrations: trend.reduce((sum, d) => sum + d.registrations, 0),
  }
})

function roleLabel(role: 'user' | 'teacher' | 'admin') {
  if (role === 'teacher') return t('adminUsers.roles.teacher')
  if (role === 'admin') return t('adminUsers.roles.admin')
  return t('adminUsers.roles.user')
}

function levelMeta(level: number) {
  return GROWTH_LEVEL_TIERS[level] ?? GROWTH_LEVEL_TIERS[0]!
}

function levelWidth(users: number): string {
  return `${Math.round((users / maxLevelUsers.value) * 100)}%`
}

async function loadOverview() {
  loading.value = true
  loadError.value = ''
  try {
    const { data, error } = await api.GET('/api/v1/admin/overview')
    if (error || !data) {
      loadError.value = extractApiError(error, 'adminDashboard.loadFailed')
      overview.value = null
      return
    }
    overview.value = data
  } finally {
    loading.value = false
  }
}

onMounted(loadOverview)
</script>

<template>
  <div v-loading="loading" class="dashboard-page">
    <header class="dash-head">
      <div>
        <h1 class="dash-title">{{ t('adminDashboard.title') }}</h1>
        <p class="dash-sub">{{ t('adminDashboard.subtitle') }}</p>
      </div>
      <div class="dash-head-right">
        <span v-if="overview" class="updated-at tabular-nums">
          {{ t('adminDashboard.updatedAt', { time: formatDateTime(overview.generated_at, false) }) }}
        </span>
        <el-button :icon="Refresh" :loading="loading" @click="loadOverview">
          {{ t('adminDashboard.refresh') }}
        </el-button>
      </div>
    </header>

    <div v-if="loadError" class="surface-card error-wrap">
      <EmptyState
        variant="error"
        :title="t('adminDashboard.loadFailed')"
        :description="loadError"
        @retry="loadOverview"
      />
    </div>

    <template v-else-if="overview">
      <div class="kpi-grid">
        <div class="kpi-card">
          <span class="kpi-label">{{ t('adminDashboard.kpis.totalUsers') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(overview.users.total) }}</span>
          <span class="kpi-hint">+{{ formatNumber(overview.users.new_today) }} {{ t('adminDashboard.kpis.newToday') }}</span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">{{ t('adminDashboard.kpis.todaySubmissions') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(overview.judging.today_submissions) }}</span>
          <span class="kpi-hint">{{ t('adminDashboard.judging.todayAccepted') }}: {{ formatNumber(overview.judging.today_accepted) }}</span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">{{ t('adminDashboard.kpis.acceptanceRate') }}</span>
          <span class="kpi-value tabular-nums tone-success">{{ acceptanceRate }}<small>%</small></span>
          <span class="kpi-hint">{{ formatNumber(overview.judging.today_accepted) }} / {{ formatNumber(overview.judging.today_submissions) }}</span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">{{ t('adminDashboard.kpis.visibleProblems') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(overview.content.visible_problems) }}</span>
          <span class="kpi-hint">{{ t('adminDashboard.content.hiddenProblems') }}: {{ formatNumber(overview.content.hidden_problems) }}</span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">{{ t('adminDashboard.kpis.queueDepth') }}</span>
          <span class="kpi-value tabular-nums" :class="{ 'tone-warning': overview.judging.queued > 0 }">{{ formatNumber(overview.judging.queued) }}</span>
          <span class="kpi-hint">{{ t('adminDashboard.judging.judging') }}: {{ formatNumber(overview.judging.judging) }}</span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">{{ t('adminDashboard.users.active7d') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(overview.users.active_7d) }}</span>
          <span class="kpi-hint">{{ t('adminDashboard.users.passkeyUsers') }}: {{ formatNumber(overview.users.passkey_users) }}</span>
        </div>
      </div>

      <div class="dash-grid">
        <SectionCard :title="t('adminDashboard.trend.title')" class="span-2">
          <AdminTrendChart :data="overview.trend" />
          <div class="trend-totals">
            <div class="trend-total">
              <span>{{ t('adminDashboard.trend.submissions') }}</span>
              <b class="tabular-nums">{{ formatNumber(trendTotals.submissions) }}</b>
            </div>
            <div class="trend-total">
              <span>{{ t('adminDashboard.trend.accepted') }}</span>
              <b class="tabular-nums tone-success">{{ formatNumber(trendTotals.accepted) }}</b>
            </div>
            <div class="trend-total">
              <span>{{ t('adminDashboard.trend.registrations') }}</span>
              <b class="tabular-nums tone-warning">{{ formatNumber(trendTotals.registrations) }}</b>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('adminDashboard.points.title')">
          <div class="metric-list">
            <div class="metric-row">
              <span>{{ t('adminDashboard.points.totalBalance') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.points.total_balance) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.points.totalLifetime') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.points.total_lifetime) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.points.todayEarned') }}</span>
              <b class="tabular-nums tone-success">+{{ formatNumber(overview.points.today_earned) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.points.todaySpent') }}</span>
              <b class="tabular-nums tone-danger">-{{ formatNumber(overview.points.today_spent) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.points.ledgerToday') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.points.ledger_entries_today) }}</b>
            </div>
          </div>
          <div class="dist-title">{{ t('adminDashboard.points.levelDistribution') }}</div>
          <div class="level-dist">
            <div v-for="bucket in overview.level_distribution" :key="bucket.level" class="level-row">
              <span class="level-label" :style="{ color: levelMeta(bucket.level).color }">Lv.{{ bucket.level }}</span>
              <span class="level-track">
                <i :style="{ width: levelWidth(bucket.users), background: levelMeta(bucket.level).color }" />
              </span>
              <span class="level-count tabular-nums">{{ formatNumber(bucket.users) }}</span>
            </div>
          </div>
        </SectionCard>
      </div>

      <div class="dash-grid-2">
        <SectionCard :title="t('adminDashboard.users.title')">
          <div class="metric-list">
            <div class="metric-row">
              <span>{{ t('adminDashboard.kpis.newToday') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.users.new_today) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.new7d') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.users.new_7d) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.new30d') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.users.new_30d) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.active7d') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.users.active_7d) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.active30d') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.users.active_30d) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.disabled') }}</span>
              <b class="tabular-nums" :class="{ 'tone-danger': overview.users.disabled > 0 }">
                {{ formatNumber(overview.users.disabled) }}
              </b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.emailUnverified') }}</span>
              <b class="tabular-nums" :class="{ 'tone-warning': overview.users.email_unverified > 0 }">
                {{ formatNumber(overview.users.email_unverified) }}
              </b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.muted') }}</span>
              <b class="tabular-nums" :class="{ 'tone-danger': overview.users.muted > 0 }">
                {{ formatNumber(overview.users.muted) }}
              </b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.users.passkeyUsers') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.users.passkey_users) }}</b>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('adminDashboard.content.title')">
          <div class="metric-list">
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.totalLists') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.content.total_lists) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.personalLists') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.content.personal_lists) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.publicLists') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.content.public_lists) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.ongoingContests') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.content.contests_ongoing) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.upcomingContests') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.content.contests_upcoming) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.pendingComments') }}</span>
              <b class="tabular-nums tone-warning">{{ formatNumber(overview.content.comments_pending) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.openReports') }}</span>
              <b class="tabular-nums tone-danger">{{ formatNumber(overview.content.comments_open_reports) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.content.commentsToday') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.content.comments_today) }}</b>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('adminDashboard.judging.title')">
          <div class="metric-list">
            <div class="metric-row">
              <span>{{ t('adminDashboard.judging.queued') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.judging.queued) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.judging.judging') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.judging.judging) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.judging.nodes') }}</span>
              <b class="tabular-nums">{{ t('adminDashboard.judging.nodesValue', { online: overview.judging.nodes_online, total: overview.judging.nodes_total }) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.judging.oldestQueue') }}</span>
              <b class="tabular-nums">{{ t('adminDashboard.judging.seconds', { count: overview.judging.oldest_queue_secs }) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.judging.todaySubmissions') }}</span>
              <b class="tabular-nums">{{ formatNumber(overview.judging.today_submissions) }}</b>
            </div>
            <div class="metric-row">
              <span>{{ t('adminDashboard.judging.acceptanceRate') }}</span>
              <b class="tabular-nums">{{ acceptanceRate }}%</b>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('adminDashboard.quick.title')">
          <div class="quick-list">
            <router-link v-for="link in quickLinks" :key="link.to" :to="link.to" class="quick-item">
              <span class="quick-main">
                <el-icon><component :is="link.icon" /></el-icon>
                <span>{{ link.label }}</span>
              </span>
              <el-icon class="quick-arrow"><ArrowRight /></el-icon>
            </router-link>
          </div>
        </SectionCard>
      </div>

      <SectionCard :title="t('adminDashboard.recentUsers.title')" :padded="false">
        <template #header-extra>
          <router-link to="/admin/users" class="card-link">
            {{ t('adminDashboard.recentUsers.viewAll') }} →
          </router-link>
        </template>
        <div class="scroll-x">
          <el-table :data="overview.recent_users" :empty-text="t('adminDashboard.recentUsers.empty')" class="w-full">
            <el-table-column prop="id" label="#" width="80">
              <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
            </el-table-column>
            <el-table-column :label="t('adminUsers.table.user')" min-width="220">
              <template #default="{ row }">
                <router-link :to="'/admin/users/' + row.id" class="user-link">{{ row.nickname }}</router-link>
                <span class="user-handle mono">@{{ row.username }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('common.fields.role')" width="110">
              <template #default="{ row }">
                <el-tag size="small" effect="plain">{{ roleLabel(row.role) }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column :label="t('adminUsers.detail.overview.school')" min-width="160">
              <template #default="{ row }">{{ row.school || t('adminDashboard.recentUsers.noSchool') }}</template>
            </el-table-column>
            <el-table-column :label="t('adminUsers.detail.overview.created')" width="180">
              <template #default="{ row }">
                <span class="text-xs tabular-nums muted-count">{{ formatDateTime(row.created_at, false) }}</span>
              </template>
            </el-table-column>
          </el-table>
        </div>
      </SectionCard>
    </template>
  </div>
</template>

<style scoped>
.dashboard-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.dash-head {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--space-3);
  flex-wrap: wrap;
}
.dash-title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.dash-sub {
  margin: var(--space-1) 0 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.dash-head-right {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}
.updated-at {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.error-wrap {
  padding: var(--space-8) var(--space-4);
}
.kpi-grid {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: var(--space-3);
}
.kpi-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-lg);
  background: var(--bg-surface);
  box-shadow: var(--shadow-xs);
  min-width: 0;
}
.kpi-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.kpi-value {
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.kpi-value small {
  margin-left: 2px;
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  color: var(--text-secondary);
}
.kpi-hint {
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tone-success { color: var(--verdict-ac); }
.tone-warning { color: var(--verdict-tle); }
.tone-danger { color: var(--verdict-wa); }
.dash-grid {
  display: grid;
  grid-template-columns: minmax(0, 2fr) minmax(280px, 1fr);
  gap: var(--space-4);
}
.dash-grid-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-4);
}
.span-2 { min-width: 0; }
.trend-totals {
  display: flex;
  gap: var(--space-6);
  flex-wrap: wrap;
  margin-top: var(--space-3);
  padding-top: var(--space-3);
  border-top: 1px solid var(--border-default);
}
.trend-total {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.trend-total b {
  font-size: var(--fs-lg);
  color: var(--text-primary);
}
.metric-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.metric-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-3);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.metric-row b {
  color: var(--text-primary);
  font-weight: var(--fw-semibold);
}
.dist-title {
  margin: var(--space-4) 0 var(--space-2);
  padding-top: var(--space-3);
  border-top: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.level-dist {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.level-row {
  display: grid;
  grid-template-columns: 42px 1fr 48px;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--fs-xs);
}
.level-label {
  font-weight: var(--fw-semibold);
}
.level-track {
  display: block;
  height: 8px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  overflow: hidden;
}
.level-track i {
  display: block;
  height: 100%;
  border-radius: var(--radius-pill);
}
.level-count {
  text-align: right;
  color: var(--text-secondary);
}
.quick-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.quick-item {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  color: var(--text-primary);
  text-decoration: none;
  font-size: var(--fs-sm);
}
.quick-item:hover {
  background: var(--bg-subtle);
}
.quick-main {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}
.quick-arrow {
  color: var(--text-tertiary);
}
.card-link {
  color: var(--brand-primary);
  font-size: var(--fs-sm);
  text-decoration: none;
}
.user-link {
  color: var(--text-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.user-handle {
  margin-left: var(--space-2);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.muted-count {
  color: var(--text-tertiary);
  font-size: var(--fs-xs);
}
@media (max-width: 1279.98px) {
  .kpi-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
@media (max-width: 1023.98px) {
  .dash-grid {
    grid-template-columns: 1fr;
  }
}
@media (max-width: 767.98px) {
  .kpi-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .dash-grid-2 {
    grid-template-columns: 1fr;
  }
}
@media (max-width: 639.98px) {
  .kpi-grid {
    grid-template-columns: 1fr;
  }
}
</style>