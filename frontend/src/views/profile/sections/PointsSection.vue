<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  type MyPointsSummaryResponse,
  type PointLedgerItem,
} from '@/api/client'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { formatDateTime } from '@/i18n/datetime'
import SectionHeader from '../SectionHeader.vue'
import CapabilityList from '../CapabilityList.vue'
import { formatDelta, reasonTagType, usePointsProgress } from '../usePointsProgress'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()

const summary = ref<MyPointsSummaryResponse | null>(null)
const summaryLoading = ref(true)
const ledgerLoading = ref(false)
const ledgerItems = ref<PointLedgerItem[]>([])
const ledgerTotal = ref(0)
const pageSize = 15

const page = computed(() => {
  const n = Number(route.query.page)
  return Number.isInteger(n) && n > 0 ? n : 1
})

const { levelProgressPct, levelDiffToNext, practiceCapPct } = usePointsProgress(summary)

async function loadSummary() {
  summaryLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/points/me')
    summary.value = data ?? null
  } finally {
    summaryLoading.value = false
  }
}

async function loadLedger() {
  ledgerLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/points/ledger', {
      params: { query: { page: page.value, page_size: pageSize } },
    })
    if (data) {
      ledgerItems.value = data.items
      ledgerTotal.value = data.total
    }
  } finally {
    ledgerLoading.value = false
  }
}

function onPage(p: number) {
  router.replace({ query: { ...route.query, page: p === 1 ? undefined : String(p) } })
}

watch(
  () => (route.name === 'profile-points' ? page.value : null),
  (p) => {
    if (p !== null) loadLedger()
  },
  { immediate: true },
)
loadSummary()
</script>

<template>
  <section>
    <SectionHeader :title="t('profile.menu.points')">
      <template v-if="summary">
        <span class="coin-pill tabular-nums">{{ t('points.balance') }} {{ summary.points_balance }}</span>
        <span class="exp-pill tabular-nums">{{ t('points.lifetime') }} {{ summary.lifetime_points }}</span>
      </template>
    </SectionHeader>

    <SkeletonBlock v-if="summaryLoading && !summary" preset="card" :rows="2" :loading="true" />
    <template v-else-if="summary">
      <el-alert
        v-if="!summary.enabled"
        type="info"
        :closable="false"
        :title="t('points.disabledHint')"
        class="disabled-alert"
      />

      <div class="grid-3">
        <div class="surface-card sub">
          <div class="sub-head">
            <GrowthLevelBadge :lifetime-points="summary.lifetime_points" show-title />
            <span class="sub-meta">
              {{
                summary.growth_level.next_level_points != null
                  ? t('points.levelProgress', { diff: levelDiffToNext })
                  : t('points.maxLevelReached')
              }}
            </span>
          </div>
          <el-progress :percentage="levelProgressPct" :show-text="false" :stroke-width="8" />
        </div>
        <div class="surface-card sub">
          <div class="sub-head">
            <span class="sub-title">{{ t('points.todayPractice') }}</span>
            <span class="mono tabular-nums sub-val">
              {{ summary.today_practice_earned }} / {{ summary.daily_practice_cap }}
            </span>
          </div>
          <el-progress
            :percentage="practiceCapPct"
            :show-text="false"
            :stroke-width="8"
            :status="practiceCapPct >= 100 ? 'success' : undefined"
          />
        </div>
        <div class="surface-card sub">
          <div class="sub-head">
            <span class="sub-title">{{ t('points.dailyBonus') }}</span>
            <el-tag :type="summary.daily_bonus_claimed ? 'success' : 'info'" size="small" effect="plain">
              {{
                summary.daily_bonus_claimed
                  ? t('points.claimed')
                  : t('points.unclaimed', { bonus: summary.daily_first_ac_bonus })
              }}
            </el-tag>
          </div>
        </div>
      </div>

      <div class="surface-card block">
        <h3 class="block-title">{{ t('points.capabilities.title') }}</h3>
        <CapabilityList :capabilities="summary.capabilities" />
      </div>
    </template>

    <div class="surface-card block">
      <h3 class="block-title">{{ t('points.ledgerTitle') }}</h3>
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
              <router-link v-if="row.ref_type === 'problem' && row.ref_id" :to="`/problems/${row.ref_id}`" class="ref-link mono">
                P{{ row.ref_id }}
              </router-link>
              <router-link v-else-if="row.ref_type === 'contest' && row.ref_id" :to="`/contests/${row.ref_id}`" class="ref-link mono">
                C{{ row.ref_id }}
              </router-link>
              <span v-else class="muted">-</span>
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
      <div v-if="ledgerTotal > pageSize" class="pager">
        <el-pagination
          :current-page="page"
          :page-size="pageSize"
          :total="ledgerTotal"
          layout="total, prev, pager, next"
          background
          size="small"
          @current-change="onPage"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.coin-pill,
.exp-pill {
  padding: 3px 10px;
  border-radius: var(--radius-pill);
  font-size: var(--fs-sm);
}
.coin-pill {
  background: var(--points-coin-bg);
  color: var(--points-coin);
}
.exp-pill {
  background: var(--bg-subtle);
  color: var(--text-primary);
}
.disabled-alert {
  margin-bottom: var(--space-4);
}
.grid-3 {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}
.sub {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-4);
}
.sub-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
}
.sub-title {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}
.sub-meta {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.sub-val {
  font-size: var(--fs-sm);
  font-weight: var(--fw-bold);
}
.block {
  padding: var(--space-4) var(--space-5);
  margin-bottom: var(--space-4);
}
.block-title {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
}
.delta.pos { color: var(--verdict-ac); font-weight: var(--fw-bold); }
.delta.neg { color: var(--verdict-wa); font-weight: var(--fw-bold); }
.ref-link {
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.muted {
  color: var(--text-secondary);
}
.pager {
  display: flex;
  justify-content: flex-end;
  padding-top: var(--space-3);
}
@media (max-width: 1023.98px) {
  .grid-3 {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
