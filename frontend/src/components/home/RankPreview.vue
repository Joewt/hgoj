<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { PracticeRanklistItem, RatingRanklistItem } from '@/api/client'
import type { RankTab } from '@/composables/useHomeDashboard'
import RatingBadge from '@/components/RatingBadge.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

const props = defineProps<{
  tab: RankTab
  practice: PracticeRanklistItem[]
  practiceMe: PracticeRanklistItem | null
  rating: RatingRanklistItem[]
  ratingMe: RatingRanklistItem | null
  loading: boolean
  error: boolean
  ratingLoading: boolean
  ratingError: boolean
}>()

const emit = defineEmits<{
  (e: 'update:tab', tab: RankTab): void
  (e: 'retry'): void
}>()

const { t } = useI18n()

const activeMe = computed(() =>
  props.tab === 'practice' ? props.practiceMe : props.ratingMe,
)

const isLoading = computed(() =>
  props.tab === 'practice' ? props.loading : props.ratingLoading,
)

const isError = computed(() =>
  props.tab === 'practice' ? props.error : props.ratingError,
)

const isEmpty = computed(() =>
  props.tab === 'practice' ? props.practice.length === 0 : props.rating.length === 0,
)

function rankClass(rank: number): string {
  if (rank === 1) return 'rank-1'
  if (rank === 2) return 'rank-2'
  if (rank === 3) return 'rank-3'
  return ''
}
</script>

<template>
  <SectionCard :title="t('home.rank.title')" :padded="false">
    <template #header-extra>
      <router-link class="card-link" to="/ranklist">{{ t('home.rank.viewAll') }} →</router-link>
    </template>

    <div class="tabs" role="tablist" :aria-label="t('home.rank.title')">
      <button
        type="button"
        role="tab"
        class="tab"
        :class="{ active: tab === 'practice' }"
        :aria-selected="tab === 'practice'"
        @click="emit('update:tab', 'practice')"
      >
        {{ t('home.rank.tabs.practice') }}
      </button>
      <button
        type="button"
        role="tab"
        class="tab"
        :class="{ active: tab === 'rating' }"
        :aria-selected="tab === 'rating'"
        @click="emit('update:tab', 'rating')"
      >
        {{ t('home.rank.tabs.rating') }}
      </button>
    </div>

    <SkeletonBlock v-if="isLoading" class="card-pad" preset="list" :rows="5" :loading="true" />
    <div v-else-if="isError" class="card-pad">
      <EmptyState variant="error" compact @retry="emit('retry')" />
    </div>
    <div v-else-if="isEmpty" class="card-pad">
      <EmptyState compact :title="t('home.rank.empty')" description="" />
    </div>
    <div v-else class="rank-list">
      <template v-if="tab === 'practice'">
        <router-link
          v-for="item in practice"
          :key="item.user_id"
          :to="`/users/${item.user_id}`"
          class="rank-row"
        >
          <span class="rank-badge" :class="rankClass(item.rank)">{{ item.rank }}</span>
          <span class="rank-person">
            <span class="rank-name">{{ item.nickname }}</span>
            <span v-if="item.school" class="rank-school">{{ item.school }}</span>
          </span>
          <span class="rank-metric tabular-nums">
            {{ item.solved_count }}<small>{{ t('home.rank.unit.solved') }}</small>
          </span>
        </router-link>
      </template>
      <template v-else>
        <router-link
          v-for="item in rating"
          :key="item.user_id"
          :to="`/users/${item.user_id}`"
          class="rank-row"
        >
          <span class="rank-badge" :class="rankClass(item.rank)">{{ item.rank }}</span>
          <span class="rank-person">
            <span class="rank-name">{{ item.nickname }}</span>
            <span v-if="item.school" class="rank-school">{{ item.school }}</span>
          </span>
          <RatingBadge :rating="item.rating" :rated-count="item.rated_contest_count" />
        </router-link>
      </template>
    </div>

    <template v-if="activeMe" #footer>
      <span class="my-rank">{{ t('home.rank.myRank', { rank: activeMe.rank }) }}</span>
    </template>
  </SectionCard>
</template>

<style scoped>
.card-pad {
  padding: var(--space-4) var(--space-5);
}

.card-link {
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  text-decoration: none;
  white-space: nowrap;
}

.card-link:hover {
  color: var(--brand-primary);
}

.tabs {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: 0 var(--space-5);
  border-bottom: 1px solid var(--border-default);
}

.tab {
  position: relative;
  padding: 10px 0;
  border: none;
  background: transparent;
  color: var(--text-secondary);
  font-family: inherit;
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  cursor: pointer;
}

.tab.active {
  color: var(--brand-primary);
}

.tab.active::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: -1px;
  height: 2px;
  border-radius: var(--radius-xs);
  background: var(--brand-primary);
}

.tab:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -4px;
}

.rank-row {
  display: grid;
  grid-template-columns: 24px minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-3);
  height: 52px;
  padding: 0 var(--space-5);
  border-bottom: 1px solid var(--border-default);
  color: inherit;
  text-decoration: none;
  transition: background var(--duration-fast) var(--ease-standard);
}

.rank-row:last-child {
  border-bottom: none;
}

.rank-row:hover {
  background: var(--bg-hover);
}

.rank-row:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}

.rank-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-bold);
}

.rank-1 {
  color: var(--medal-gold);
  background: var(--medal-gold-bg);
}

.rank-2 {
  color: var(--medal-silver);
  background: var(--medal-silver-bg);
}

.rank-3 {
  color: var(--medal-bronze);
  background: var(--medal-bronze-bg);
}

.rank-person {
  display: flex;
  flex-direction: column;
  min-width: 0;
  line-height: var(--lh-tight);
}

.rank-name {
  overflow: hidden;
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rank-school {
  overflow: hidden;
  margin-top: 2px;
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rank-metric {
  color: var(--text-primary);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  white-space: nowrap;
}

.rank-metric small {
  margin-left: 2px;
  color: var(--text-secondary);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-regular);
}

.my-rank {
  display: inline-flex;
  align-items: center;
  padding: 2px 10px;
  border-radius: var(--radius-pill);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}
</style>
