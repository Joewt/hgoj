<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  api,
  type PublicUserProfile,
  type SubmissionSummary,
  type UserActivityResponse,
  type UserRatingHistoryItem,
} from '@/api/client'
import DifficultyRing from '@/components/DifficultyRing.vue'
import ActivityHeatmap from '@/components/ActivityHeatmap.vue'
import RatingChart from '@/components/RatingChart.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { getRatingTier } from '@/constants/contestPresets'
import { formatRelativeTime } from '@/i18n/datetime'

const props = defineProps<{
  profile: PublicUserProfile
  ratingHistory: UserRatingHistoryItem[]
  activity: UserActivityResponse | null
  activityLoading: boolean
  activityYear: number | null
}>()

const emit = defineEmits<{
  (e: 'update:activityYear', value: number | null): void
  (e: 'goTab', tab: 'rating' | 'solved'): void
}>()

const { t } = useI18n()

const acceptRate = computed(() => {
  const p = props.profile
  return p.total_submissions > 0 ? ((p.accepted_submissions / p.total_submissions) * 100).toFixed(1) : '0.0'
})

const currentTier = computed(() => getRatingTier(props.profile.rating, props.profile.rated_contest_count))
const maxTier = computed(() => getRatingTier(props.profile.max_rating, props.profile.rated_contest_count))
const recentHistory = computed(() => props.ratingHistory.slice(-8))

const recentAc = ref<SubmissionSummary[]>([])
const recentLoading = ref(false)

async function loadRecentAc() {
  recentLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/submissions', {
      params: { query: { user_id: props.profile.id, result: 'accepted', page: 1, page_size: 20 } },
    })
    // De-duplicate by problem so the list shows distinct recently solved problems
    const seen = new Set<number>()
    recentAc.value = (data?.items ?? []).filter((s) => {
      if (seen.has(s.problem_id)) return false
      seen.add(s.problem_id)
      return true
    }).slice(0, 6)
  } finally {
    recentLoading.value = false
  }
}

watch(() => props.profile.id, loadRecentAc)
onMounted(loadRecentAc)
</script>

<template>
  <div class="overview">
    <div class="grid-2">
      <div class="surface-card card">
        <div class="card-title">
          <span>{{ t('profile.home.solveProgress') }}</span>
          <small v-if="profile.global_solved_rank != null">
            {{ t('profile.stats.globalRank', { rank: profile.global_solved_rank }) }}
          </small>
        </div>
        <DifficultyRing :stats="profile.problem_stats" />
      </div>

      <div class="surface-card card">
        <div class="card-title">{{ t('profile.home.submitStats') }}</div>
        <div class="kpis">
          <div class="kpi">
            <div class="k">{{ t('profile.stats.accepted') }}</div>
            <div class="v tabular-nums">{{ profile.accepted_submissions }}</div>
          </div>
          <div class="kpi">
            <div class="k">{{ t('profile.stats.total') }}</div>
            <div class="v tabular-nums">{{ profile.total_submissions }}</div>
          </div>
          <div class="kpi">
            <div class="k">{{ t('profile.stats.acceptRate') }}</div>
            <div class="v tabular-nums">{{ acceptRate }}<small>%</small></div>
          </div>
          <div class="kpi">
            <div class="k">{{ t('profile.stats.lifetime') }}</div>
            <div class="v tabular-nums">{{ profile.lifetime_points }}<small>Lv.{{ profile.growth_level.level }}</small></div>
          </div>
        </div>
      </div>
    </div>

    <div class="surface-card card">
      <ActivityHeatmap
        :data="activity"
        :loading="activityLoading"
        :year="activityYear"
        @update:year="(y) => emit('update:activityYear', y)"
      />
    </div>

    <div class="grid-2">
      <div class="surface-card card">
        <div class="card-title">
          <span>{{ t('profile.home.tabs.rating') }}</span>
          <a v-if="ratingHistory.length" href="#" class="view-all" @click.prevent="emit('goTab', 'rating')">
            {{ t('profile.home.viewAll') }} →
          </a>
        </div>
        <template v-if="ratingHistory.length">
          <div class="rating-head tabular-nums">
            <div>
              <div class="k">{{ t('profile.rating.current') }}</div>
              <div class="big" :style="{ color: currentTier.color }">{{ profile.rating }}</div>
            </div>
            <div>
              <div class="k">{{ t('profile.rating.max') }}</div>
              <div class="mid" :style="{ color: maxTier.color }">{{ profile.max_rating }}</div>
            </div>
            <div>
              <div class="k">{{ t('profile.rating.contests') }}</div>
              <div class="mid">{{ t('profile.rating.contestsCount', { count: profile.rated_contest_count }) }}</div>
            </div>
          </div>
          <RatingChart :history="recentHistory" />
        </template>
        <EmptyState v-else compact :title="t('profile.rating.empty')" description="" />
      </div>

      <div class="surface-card card">
        <div class="card-title">
          <span>{{ t('profile.home.recentAc') }}</span>
          <a v-if="profile.solved_problem_ids.length" href="#" class="view-all" @click.prevent="emit('goTab', 'solved')">
            {{ t('profile.home.viewAll') }} →
          </a>
        </div>
        <ul v-if="recentAc.length" v-loading="recentLoading" class="recent-list">
          <li v-for="s in recentAc" :key="s.id">
            <span class="pid mono">{{ s.problem_id }}</span>
            <router-link :to="`/problems/${s.problem_id}`" class="ptitle truncate">{{ s.problem_title }}</router-link>
            <span class="when">{{ formatRelativeTime(s.queued_at) }}</span>
          </li>
        </ul>
        <EmptyState v-else-if="!recentLoading" compact :title="t('profile.home.recentAcEmpty')" description="" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.overview {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.grid-2 {
  display: grid;
  grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
  gap: var(--space-4);
}
.card {
  padding: var(--space-5);
  min-width: 0;
}
.card-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin: 0 0 var(--space-4);
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
}
.card-title small {
  font-size: var(--fs-sm);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
}
.view-all {
  font-size: var(--fs-xs);
  font-weight: var(--fw-medium);
  color: var(--brand-primary);
  text-decoration: none;
}
.kpis {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-3);
}
.kpi {
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
}
.k {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.v {
  margin-top: 2px;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}
.v small {
  margin-left: var(--space-1);
  font-size: var(--fs-xs);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
}
.rating-head {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-6);
  align-items: flex-end;
  margin-bottom: var(--space-2);
}
.big {
  font-size: var(--fs-4xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.mid {
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
}
.recent-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.recent-list li {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: 10px var(--space-2);
  border-radius: var(--radius-md);
}
.recent-list li:nth-child(odd) {
  background: var(--bg-subtle);
}
.pid {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.ptitle {
  flex: 1;
  min-width: 0;
  color: var(--text-primary);
  font-weight: var(--fw-medium);
  text-decoration: none;
}
.ptitle:hover {
  color: var(--brand-primary);
}
.when {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
@media (max-width: 1023.98px) {
  .grid-2 {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
