<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  api,
  type MyPointsSummaryResponse,
  type ProblemSummary,
  type SubmissionSummary,
  type UserActivityResponse,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { formatDate, formatRelativeTime } from '@/i18n/datetime'
import SectionHeader from '../SectionHeader.vue'
import CapabilityList from '../CapabilityList.vue'
import { usePointsProgress } from '../usePointsProgress'

const { t } = useI18n()
const auth = useAuthStore()

const summary = ref<MyPointsSummaryResponse | null>(null)
const activity = ref<UserActivityResponse | null>(null)
const todo = ref<ProblemSummary[]>([])
const recent = ref<SubmissionSummary[]>([])
const loading = ref(true)

const { levelProgressPct, levelDiffToNext, practiceCapPct } = usePointsProgress(summary)

const greeting = computed(() => {
  const h = new Date().getHours()
  const name = auth.user?.nickname ?? ''
  if (h < 12) return t('profile.dashboard.greeting.morning', { name })
  if (h < 18) return t('profile.dashboard.greeting.afternoon', { name })
  return t('profile.dashboard.greeting.evening', { name })
})

async function load() {
  const uid = auth.user?.id
  if (!uid) return
  loading.value = true
  try {
    const [sumRes, actRes, todoRes, subRes] = await Promise.all([
      api.GET('/api/v1/points/me'),
      api.GET('/api/v1/users/{id}/activity', { params: { path: { id: uid }, query: {} } }),
      api.GET('/api/v1/problems', { params: { query: { status: 'attempted', page: 1, page_size: 5 } } }),
      api.GET('/api/v1/submissions', { params: { query: { user_id: uid, page: 1, page_size: 5 } } }),
    ])
    summary.value = sumRes.data ?? null
    activity.value = actRes.data ?? null
    todo.value = todoRes.data?.items ?? []
    recent.value = subRes.data?.items ?? []
  } finally {
    loading.value = false
  }
}

onMounted(load)
</script>

<template>
  <section>
    <SectionHeader :title="greeting" :description="formatDate(new Date())" />

    <el-alert
      v-if="auth.user && !auth.user.email_verified"
      type="warning"
      :closable="false"
      show-icon
      class="unverified-alert"
    >
      <template #title>
        <span>{{ t('profile.security.unverifiedBanner') }}</span>
        <router-link to="/profile/security" class="verify-link">
          {{ t('profile.security.goVerify') }} →
        </router-link>
      </template>
    </el-alert>

    <div v-loading="loading && !summary" class="kpi-grid">
      <div class="surface-card kpi">
        <div class="k">{{ t('profile.dashboard.balance') }}</div>
        <div class="v coin tabular-nums">{{ summary?.points_balance ?? auth.user?.points_balance ?? 0 }}</div>
        <router-link to="/profile/points" class="kpi-link">{{ t('profile.dashboard.viewLedger') }} →</router-link>
      </div>
      <div class="surface-card kpi">
        <div class="k">{{ t('points.lifetime') }}</div>
        <div class="v tabular-nums">
          {{ summary?.lifetime_points ?? auth.user?.lifetime_points ?? 0 }}
          <small v-if="summary">Lv.{{ summary.growth_level.level }} {{ t(`points.levels.${summary.growth_level.code}`) }}</small>
        </div>
        <el-progress :percentage="levelProgressPct" :show-text="false" :stroke-width="6" />
      </div>
      <div class="surface-card kpi">
        <div class="k">{{ t('profile.dashboard.todayPractice') }}</div>
        <div class="v tabular-nums">
          {{ summary?.today_practice_earned ?? 0 }}
          <small>/ {{ summary?.daily_practice_cap ?? 0 }}</small>
        </div>
        <el-progress
          :percentage="practiceCapPct"
          :show-text="false"
          :stroke-width="6"
          status="success"
        />
      </div>
      <div class="surface-card kpi">
        <div class="k">{{ t('profile.dashboard.streak') }}</div>
        <div class="v tabular-nums">
          {{ t('profile.dashboard.streakDays', { count: activity?.current_streak ?? 0 }) }}
        </div>
        <el-tag v-if="summary" size="small" effect="plain" :type="summary.daily_bonus_claimed ? 'success' : 'info'">
          {{
            summary.daily_bonus_claimed
              ? t('profile.dashboard.dailyBonusClaimed')
              : t('profile.dashboard.dailyBonusPending', { bonus: summary.daily_first_ac_bonus })
          }}
        </el-tag>
      </div>
    </div>

    <div class="grid-2">
      <div class="surface-card card">
        <div class="card-title">
          <span>{{ t('profile.dashboard.todo') }}</span>
          <small>{{ t('profile.dashboard.todoHint') }}</small>
        </div>
        <ul v-if="todo.length" class="rows">
          <li v-for="p in todo" :key="p.id">
            <span class="mono pid">{{ p.id }}</span>
            <router-link :to="`/problems/${p.id}`" class="row-title truncate">{{ p.title }}</router-link>
            <DifficultyBadge :difficulty="p.difficulty" compact />
          </li>
        </ul>
        <EmptyState v-else-if="!loading" compact :title="t('profile.dashboard.todoEmpty')" description="" />
      </div>

      <div class="surface-card card">
        <div class="card-title">
          <span>{{ t('profile.dashboard.capabilities') }}</span>
          <small>{{ t('profile.dashboard.capabilitiesHint') }}</small>
        </div>
        <template v-if="summary">
          <CapabilityList :capabilities="summary.capabilities" />
          <p v-if="summary.growth_level.next_level_points != null" class="hint tabular-nums">
            {{ t('profile.dashboard.nextLevel', { diff: levelDiffToNext }) }}
          </p>
        </template>
      </div>
    </div>

    <div class="surface-card card">
      <div class="card-title">
        <span>{{ t('profile.dashboard.recentSubs') }}</span>
        <router-link to="/profile/submissions" class="kpi-link">{{ t('profile.dashboard.allSubs') }} →</router-link>
      </div>
      <ul v-if="recent.length" class="rows">
        <li v-for="s in recent" :key="s.id">
          <router-link :to="`/submissions/${s.id}`" class="mono pid">#{{ s.id }}</router-link>
          <router-link :to="`/problems/${s.problem_id}`" class="row-title truncate">
            {{ s.problem_id }} {{ s.problem_title }}
          </router-link>
          <ResultBadge :status="s.status" :result="s.result" :masked="s.is_masked" compact />
          <span class="when hide-sm">{{ s.language_name }}</span>
          <span class="when">{{ formatRelativeTime(s.queued_at) }}</span>
        </li>
      </ul>
      <EmptyState v-else-if="!loading" compact :title="t('profile.submissions.empty')" description="" />
    </div>
  </section>
</template>

<style scoped>
.kpi-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}
.unverified-alert {
  margin-bottom: var(--space-4);
}
.verify-link {
  margin-left: var(--space-2);
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.verify-link:hover {
  text-decoration: underline;
}
.kpi {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-4);
  min-width: 0;
}
.k {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.v {
  font-size: var(--fs-3xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.v small {
  font-size: var(--fs-sm);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
}
.v.coin {
  color: var(--points-coin);
}
.kpi .el-tag {
  align-self: flex-start;
}
.kpi-link {
  font-size: var(--fs-xs);
  font-weight: var(--fw-medium);
  color: var(--brand-primary);
  text-decoration: none;
}
.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-4);
  margin-bottom: var(--space-4);
}
.card {
  padding: var(--space-4) var(--space-5);
  min-width: 0;
}
.card-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
}
.card-title small {
  font-size: var(--fs-xs);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
}
.rows {
  margin: 0;
  padding: 0;
  list-style: none;
}
.rows li {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--border-default);
  font-size: var(--fs-sm);
}
.rows li:last-child {
  border-bottom: 0;
}
.pid {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  text-decoration: none;
}
.row-title {
  flex: 1;
  min-width: 0;
  color: var(--text-primary);
  text-decoration: none;
}
.row-title:hover {
  color: var(--brand-primary);
}
.when {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.hint {
  margin: var(--space-3) 0 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
@media (max-width: 1023.98px) {
  .kpi-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .grid-2 {
    grid-template-columns: minmax(0, 1fr);
  }
}
@media (max-width: 639.98px) {
  .v {
    font-size: var(--fs-2xl);
  }
  .hide-sm {
    display: none;
  }
}
</style>
