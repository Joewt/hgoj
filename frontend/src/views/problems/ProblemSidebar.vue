<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Collection, Plus, StarFilled } from '@element-plus/icons-vue'
import type { ProblemBankRow, ProblemListSummary, ProblemStatsResponse } from '@/api/client'
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import { RATED_DIFFICULTIES, getDifficultyMeta } from '@/utils/difficulty'

const props = defineProps<{
  stats: ProblemStatsResponse | null
  banks: ProblemBankRow[]
  selectedBank: string
  myLists: ProblemListSummary[]
  isLoggedIn: boolean
}>()

const emit = defineEmits<{
  (e: 'toggle-difficulty', code: string): void
  (e: 'go-unsolved'): void
  (e: 'go-login'): void
  (e: 'open-create-list'): void
  (e: 'open-list', id: number): void
}>()

const { t } = useI18n()
const { bankName } = useCatalogLabels()

const progressPct = computed(() => {
  if (!props.stats || props.stats.total_problems === 0) return 0
  return Math.round((props.stats.solved_total / props.stats.total_problems) * 100)
})

const ringCircumference = 2 * Math.PI * 38
const ringDashOffset = computed(() => ringCircumference * (1 - progressPct.value / 100))

function statForDifficulty(diffVal: number) {
  return (
    props.stats?.by_difficulty.find((d) => d.difficulty === diffVal) ?? {
      difficulty: diffVal,
      total: 0,
      solved: 0,
      attempted: 0,
    }
  )
}
</script>

<template>
  <aside class="right-col">
    <div class="surface-card side-card">
      <div class="side-card-head">
        <h3>{{ isLoggedIn ? t('problem.sidebar.myProgress') : t('problem.sidebar.difficultyDistribution') }}</h3>
        <span v-if="selectedBank" class="scope-hint">
          {{ bankName(banks.find((b) => b.slug === selectedBank)) }}
        </span>
      </div>

      <div class="progress-overview">
        <div class="ring-wrap">
          <svg viewBox="0 0 92 92" class="progress-ring">
            <circle cx="46" cy="46" r="38" class="ring-bg" />
            <circle
              cx="46"
              cy="46"
              r="38"
              class="ring-fill"
              :stroke-dasharray="ringCircumference"
              :stroke-dashoffset="ringDashOffset"
            />
          </svg>
          <div class="ring-center tabular-nums">
            <div class="ring-num">{{ stats?.solved_total ?? 0 }}</div>
            <div class="ring-den">/ {{ stats?.total_problems ?? 0 }}</div>
          </div>
        </div>

        <div class="diff-bars">
          <div
            v-for="d in RATED_DIFFICULTIES"
            :key="d.code"
            class="diff-bar-item"
            @click="emit('toggle-difficulty', d.code)"
          >
            <div class="diff-bar-head">
              <span class="diff-label" :style="{ color: d.colorVar }">{{ t(d.labelKey) }}</span>
              <span class="diff-num tabular-nums">
                <template v-if="isLoggedIn">
                  <strong>{{ statForDifficulty(d.value).solved }}</strong>/{{ statForDifficulty(d.value).total }}
                </template>
                <template v-else>
                  {{ t('problem.sidebar.problemCount', { count: statForDifficulty(d.value).total }) }}
                </template>
              </span>
            </div>
            <div class="diff-track">
              <div
                class="diff-fill"
                :style="{
                  backgroundColor: d.colorVar,
                  width:
                    statForDifficulty(d.value).total > 0
                      ? `${Math.round((statForDifficulty(d.value).solved / statForDifficulty(d.value).total) * 100)}%`
                      : '0%',
                }"
              />
            </div>
          </div>
          <div
            v-if="statForDifficulty(0).total > 0"
            class="diff-bar-item"
            @click="emit('toggle-difficulty', 'unrated')"
          >
            <div class="diff-bar-head">
              <span class="diff-label" :style="{ color: getDifficultyMeta(0).colorVar }">
                {{ t('common.difficulty.unrated') }}
              </span>
              <span class="diff-num tabular-nums">
                <template v-if="isLoggedIn">
                  <strong>{{ statForDifficulty(0).solved }}</strong>/{{ statForDifficulty(0).total }}
                </template>
                <template v-else>
                  {{ t('problem.sidebar.problemCount', { count: statForDifficulty(0).total }) }}
                </template>
              </span>
            </div>
          </div>
        </div>
      </div>

      <div class="side-action">
        <el-button v-if="isLoggedIn" type="primary" plain class="w-full" @click="emit('go-unsolved')">
          {{ t('problem.sidebar.goUnsolved') }}
        </el-button>
        <el-button v-else type="primary" class="w-full" @click="emit('go-login')">
          {{ t('problem.sidebar.loginToTrack') }}
        </el-button>
      </div>
    </div>

    <div v-if="isLoggedIn" class="surface-card side-card">
      <div class="side-card-head">
        <h3>{{ t('problem.sidebar.myLists') }}</h3>
        <el-button size="small" text type="primary" :icon="Plus" @click="emit('open-create-list')">
          {{ t('problem.sidebar.newList') }}
        </el-button>
      </div>

      <div v-if="myLists.length === 0" class="empty-lists">
        {{ t('problem.sidebar.emptyLists') }}
      </div>
      <div v-else class="my-lists-items">
        <div
          v-for="ml in myLists"
          :key="ml.id"
          class="my-list-row"
          @click="emit('open-list', ml.id)"
        >
          <div class="my-list-left">
            <el-icon :color="ml.is_default_favorite ? 'var(--favorite)' : 'var(--brand-primary)'">
              <StarFilled v-if="ml.is_default_favorite" />
              <Collection v-else />
            </el-icon>
            <span class="my-list-title truncate">{{ ml.title }}</span>
          </div>
          <span class="my-list-count tabular-nums">
            {{ ml.solved_count }}/{{ ml.problem_count }}
          </span>
        </div>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.right-col {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.side-card {
  padding: var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.side-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.side-card-head h3 {
  margin: 0;
  font-size: var(--fs-md);
  font-weight: var(--fw-bold);
}

.scope-hint {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.progress-overview {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.ring-wrap {
  position: relative;
  width: 92px;
  height: 92px;
  flex-shrink: 0;
}

.progress-ring {
  width: 92px;
  height: 92px;
  transform: rotate(-90deg);
}

.ring-bg {
  fill: none;
  stroke: var(--bg-subtle);
  stroke-width: 7;
}

.ring-fill {
  fill: none;
  stroke: var(--verdict-ac);
  stroke-width: 7;
  stroke-linecap: round;
  transition: stroke-dashoffset var(--duration-slow) var(--ease-standard);
}

.ring-center {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  line-height: var(--lh-tight);
}

.ring-num {
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.ring-den {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}

.diff-bars {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.diff-bar-item {
  cursor: pointer;
}

.diff-bar-head {
  display: flex;
  justify-content: space-between;
  font-size: var(--fs-xs);
  margin-bottom: var(--space-1);
}

.diff-label {
  font-weight: var(--fw-semibold);
}

.diff-num {
  color: var(--text-secondary);
}

.diff-num strong {
  color: var(--text-primary);
}

.diff-track {
  height: 5px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  overflow: hidden;
}

.diff-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  transition: width var(--duration-base) var(--ease-standard);
}

.empty-lists {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.my-lists-items {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.my-list-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-standard);
}

.my-list-row:hover {
  background: var(--bg-active);
}

.my-list-left {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.my-list-title {
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
}

.my-list-count {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  flex-shrink: 0;
}
</style>
