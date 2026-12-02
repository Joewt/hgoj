<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { PublicUserProfile, UserRatingHistoryItem } from '@/api/client'
import RatingChart from '@/components/RatingChart.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { getRatingTier } from '@/constants/contestPresets'
import { formatDateTime } from '@/i18n/datetime'

const props = defineProps<{
  profile: PublicUserProfile
  history: UserRatingHistoryItem[]
}>()

const { t } = useI18n()
const rows = computed(() => [...props.history].reverse())
const summary = computed(() => {
  const p = props.profile
  return p.global_rating_rank != null
    ? t('profile.rating.summary', { rating: p.rating, max: p.max_rating, rank: p.global_rating_rank })
    : t('profile.rating.summaryNoRank', { rating: p.rating, max: p.max_rating })
})

function tierColor(r: number) {
  return getRatingTier(r, 1).color
}
</script>

<template>
  <div class="rating-tab">
    <EmptyState v-if="history.length === 0" :title="t('profile.rating.empty')" description="" />
    <template v-else>
      <div class="surface-card card">
        <div class="card-title">
          <span>{{ t('profile.rating.title', { count: history.length }) }}</span>
          <small class="tabular-nums">{{ summary }}</small>
        </div>
        <RatingChart :history="history" />
      </div>

      <div class="surface-card table-card scroll-x">
        <el-table :data="rows" size="small" class="w-full">
          <el-table-column :label="t('profile.rating.contest')" min-width="200">
            <template #default="{ row }">
              <router-link :to="`/contests/${row.contest_id}`" class="contest-link">{{ row.contest_title }}</router-link>
            </template>
          </el-table-column>
          <el-table-column :label="t('ranklist.columns.rank')" width="80" align="center">
            <template #default="{ row }"><span class="mono">#{{ row.rank }}</span></template>
          </el-table-column>
          <el-table-column :label="t('profile.rating.change')" width="170" align="right">
            <template #default="{ row }">
              <span class="mono tabular-nums">
                {{ row.old_rating }} →
                <b :style="{ color: tierColor(row.new_rating) }">{{ row.new_rating }}</b>
              </span>
              <span :class="['delta', row.delta >= 0 ? 'pos' : 'neg']">
                ({{ row.delta >= 0 ? `+${row.delta}` : row.delta }})
              </span>
            </template>
          </el-table-column>
          <el-table-column :label="t('profile.rating.time')" width="160">
            <template #default="{ row }">
              <span class="tabular-nums text-xs">{{ formatDateTime(row.calculated_at) }}</span>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </template>
  </div>
</template>

<style scoped>
.rating-tab {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.card {
  padding: var(--space-5);
}
.table-card {
  padding: var(--space-2) var(--space-3);
}
.card-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: var(--space-3);
  margin: 0 0 var(--space-3);
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
}
.card-title small {
  font-size: var(--fs-sm);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
}
.contest-link {
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.delta {
  margin-left: 6px;
  font-size: var(--fs-xs);
  font-weight: var(--fw-bold);
}
.pos { color: var(--verdict-ac); }
.neg { color: var(--verdict-wa); }
</style>
