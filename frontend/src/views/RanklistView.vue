<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { Refresh, Search } from '@element-plus/icons-vue'
import {
  api,
  type PracticeRankScope,
  type PracticeRankSort,
  type PracticeRanklistResponse,
  type RatingRanklistResponse,
} from '@/api/client'
import RatingBadge from '@/components/RatingBadge.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import PageHeader from '@/components/ui/PageHeader.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { useResponsiveColumns } from '@/composables/useResponsiveColumns'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const activeTab = ref<'practice' | 'rating'>(
  route.query.tab === 'rating' ? 'rating' : 'practice',
)

const practiceCols = useResponsiveColumns([
  { key: 'rank', priority: 'primary' },
  { key: 'user', priority: 'primary' },
  { key: 'solved', priority: 'primary' },
  { key: 'difficulty', priority: 'secondary' },
  { key: 'weighted', priority: 'secondary' },
  { key: 'submissions', priority: 'secondary' },
  { key: 'acRate', priority: 'primary' },
])

const ratingCols = useResponsiveColumns([
  { key: 'rank', priority: 'primary' },
  { key: 'user', priority: 'primary' },
  { key: 'rating', priority: 'primary' },
  { key: 'maxRating', priority: 'secondary' },
  { key: 'contests', priority: 'secondary' },
  { key: 'lastDelta', priority: 'primary' },
])

// Practice ranklist state
const practiceLoading = ref(false)
const practiceError = ref(false)
const practiceScope = ref<PracticeRankScope>('all')
const practiceSort = ref<PracticeRankSort>('solved')
const practiceQ = ref('')
const practiceSchool = ref('')
const practicePage = ref(1)
const practicePageSize = ref(50)
const practiceData = ref<PracticeRanklistResponse | null>(null)

// Rating ranklist state
const ratingLoading = ref(false)
const ratingError = ref(false)
const ratingQ = ref('')
const ratingSchool = ref('')
const ratingPage = ref(1)
const ratingPageSize = ref(50)
const ratingData = ref<RatingRanklistResponse | null>(null)

const hasPracticeFilters = computed(
  () => practiceScope.value !== 'all' || !!practiceQ.value.trim() || !!practiceSchool.value,
)
const hasRatingFilters = computed(
  () => !!ratingQ.value.trim() || !!ratingSchool.value,
)

async function fetchPractice() {
  practiceLoading.value = true
  practiceError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/ranklist/practice', {
      params: {
        query: {
          scope: practiceScope.value,
          sort: practiceSort.value,
          q: practiceQ.value.trim() || undefined,
          school: practiceSchool.value || undefined,
          page: practicePage.value,
          page_size: practicePageSize.value,
        },
      },
    })
    if (error || !data) {
      practiceError.value = true
      return
    }
    practiceData.value = data
  } catch {
    practiceError.value = true
  } finally {
    practiceLoading.value = false
  }
}

async function fetchRating() {
  ratingLoading.value = true
  ratingError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/ranklist/rating', {
      params: {
        query: {
          q: ratingQ.value.trim() || undefined,
          school: ratingSchool.value || undefined,
          page: ratingPage.value,
          page_size: ratingPageSize.value,
        },
      },
    })
    if (error || !data) {
      ratingError.value = true
      return
    }
    ratingData.value = data
  } catch {
    ratingError.value = true
  } finally {
    ratingLoading.value = false
  }
}

function handlePracticeFilter() {
  if (practicePage.value === 1) {
    fetchPractice()
  } else {
    practicePage.value = 1
  }
}

function handleRatingFilter() {
  if (ratingPage.value === 1) {
    fetchRating()
  } else {
    ratingPage.value = 1
  }
}

function resetPracticeFilters() {
  practiceScope.value = 'all'
  practiceQ.value = ''
  practiceSchool.value = ''
  practicePage.value = 1
  fetchPractice()
}

function resetRatingFilters() {
  ratingQ.value = ''
  ratingSchool.value = ''
  ratingPage.value = 1
  fetchRating()
}

function acRate(accepted: number, total: number): string {
  if (total <= 0) return '0.0%'
  return `${((accepted / total) * 100).toFixed(1)}%`
}

watch([practiceScope, practiceSort, practiceSchool], handlePracticeFilter)
watch(practicePage, fetchPractice)
watch(ratingSchool, handleRatingFilter)
watch(ratingPage, fetchRating)
watch(activeTab, (tab) => {
  router.replace({ query: { ...route.query, tab } })
  if (tab === 'rating' && !ratingData.value) fetchRating()
  if (tab === 'practice' && !practiceData.value) fetchPractice()
})

onMounted(() => {
  if (activeTab.value === 'rating') {
    fetchRating()
  } else {
    fetchPractice()
  }
})
</script>

<template>
  <div class="page-container">
    <PageHeader :title="t('ranklist.title')" :subtitle="t('ranklist.subtitle')" />

    <div class="surface-card board-card">
      <el-tabs v-model="activeTab">
        <el-tab-pane :label="t('ranklist.tabs.practice')" name="practice">
          <div class="filter-bar">
            <el-radio-group v-model="practiceScope" size="small">
              <el-radio-button value="all">{{ t('ranklist.scopes.all') }}</el-radio-button>
              <el-radio-button value="day">{{ t('ranklist.scopes.day') }}</el-radio-button>
              <el-radio-button value="week">{{ t('ranklist.scopes.week') }}</el-radio-button>
              <el-radio-button value="month">{{ t('ranklist.scopes.month') }}</el-radio-button>
              <el-radio-button value="year">{{ t('ranklist.scopes.year') }}</el-radio-button>
            </el-radio-group>

            <el-radio-group v-model="practiceSort" size="small">
              <el-radio-button value="solved">{{ t('ranklist.sorts.solved') }}</el-radio-button>
              <el-radio-button value="weighted">{{ t('ranklist.sorts.weighted') }}</el-radio-button>
            </el-radio-group>

            <div class="filter-right">
              <el-input
                v-model="practiceQ"
                size="small"
                clearable
                :prefix-icon="Search"
                :placeholder="t('ranklist.searchPlaceholder')"
                class="filter-search"
                @keyup.enter="handlePracticeFilter"
                @clear="handlePracticeFilter"
              />
              <el-select
                v-if="(practiceData?.schools.length ?? 0) > 0"
                v-model="practiceSchool"
                size="small"
                clearable
                :placeholder="t('ranklist.allSchools')"
                class="filter-school"
              >
                <el-option v-for="s in practiceData?.schools ?? []" :key="s" :label="s" :value="s" />
              </el-select>
              <el-button size="small" :icon="Refresh" @click="fetchPractice">{{ t('common.actions.refresh') }}</el-button>
            </div>
          </div>

          <div v-if="practiceData?.my_row" class="my-banner tabular-nums">
            <span class="my-tag">{{ t('ranklist.myRank') }}</span>
            <strong class="my-pos">#{{ practiceData.my_row.rank }}</strong>
            <span class="my-name">{{ practiceData.my_row.nickname }}</span>
            <span class="my-meta">
              {{ t('ranklist.columns.solved') }}: <strong>{{ practiceData.my_row.solved_count }}</strong> ·
              {{ t('ranklist.columns.weightedScore') }}: <strong>{{ practiceData.my_row.weighted_score }}</strong> ·
              {{ t('ranklist.columns.acRate') }}: <strong>{{ acRate(practiceData.my_row.accepted_submissions, practiceData.my_row.submission_count) }}</strong>
            </span>
          </div>

          <SkeletonBlock v-if="practiceLoading && !practiceData" preset="table" :rows="8" :loading="true" />
          <EmptyState
            v-else-if="practiceError && !practiceData"
            variant="error"
            @retry="fetchPractice"
          />
          <div v-else class="scroll-x">
            <el-table v-loading="practiceLoading" :data="practiceData?.items ?? []" class="w-full">
              <el-table-column :label="t('ranklist.columns.rank')" width="72" align="center" fixed="left">
                <template #default="{ row }">
                  <span :class="['rank-pill', row.rank <= 3 ? `top-${row.rank}` : '']">{{ row.rank }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('ranklist.columns.user')" min-width="190" fixed="left">
                <template #default="{ row }">
                  <div class="user-line">
                    <router-link :to="`/users/${row.user_id}`" class="user-link">{{ row.nickname }}</router-link>
                    <GrowthLevelBadge :lifetime-points="row.lifetime_points" compact />
                    <span class="sub-text">@{{ row.username }}</span>
                    <el-tag v-if="auth.user?.id === row.user_id" size="small" type="primary" effect="plain">
                      {{ t('ranklist.meBadge') }}
                    </el-tag>
                  </div>
                  <div v-if="row.school" class="school-text">{{ row.school }}</div>
                </template>
              </el-table-column>
              <el-table-column :label="t('ranklist.columns.solved')" width="88" align="right">
                <template #default="{ row }">
                  <span class="num-strong tabular-nums">{{ row.solved_count }}</span>
                </template>
              </el-table-column>
              <el-table-column
                v-if="practiceCols.isColumnVisible('difficulty')"
                :label="t('ranklist.columns.difficultyBreakdown')"
                min-width="190"
              >
                <template #default="{ row }">
                  <div class="diff-pills tabular-nums">
                    <span class="dp intro" :title="t('common.difficulty.intro')">{{ row.intro_count }}</span>
                    <span class="dp easy" :title="t('common.difficulty.easy')">{{ row.easy_count }}</span>
                    <span class="dp medium" :title="t('common.difficulty.medium')">{{ row.medium_count }}</span>
                    <span class="dp hard" :title="t('common.difficulty.hard')">{{ row.hard_count }}</span>
                  </div>
                </template>
              </el-table-column>
              <el-table-column
                v-if="practiceCols.isColumnVisible('weighted')"
                :label="t('ranklist.columns.weightedScore')"
                width="110"
                align="right"
              >
                <template #default="{ row }">
                  <span class="mono tabular-nums">{{ row.weighted_score }}</span>
                </template>
              </el-table-column>
              <el-table-column
                v-if="practiceCols.isColumnVisible('submissions')"
                :label="t('ranklist.columns.submissions')"
                width="100"
                align="right"
              >
                <template #default="{ row }">
                  <span class="tabular-nums">{{ row.submission_count }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('ranklist.columns.acRate')" width="90" align="right">
                <template #default="{ row }">
                  <span class="tabular-nums">{{ acRate(row.accepted_submissions, row.submission_count) }}</span>
                </template>
              </el-table-column>
              <template #empty>
                <EmptyState
                  compact
                  :variant="practiceError ? 'error' : hasPracticeFilters ? 'no-result' : 'empty'"
                  @retry="fetchPractice"
                  @reset="resetPracticeFilters"
                />
              </template>
            </el-table>
          </div>

          <div class="pager">
            <el-pagination
              v-model:current-page="practicePage"
              :page-size="practicePageSize"
              :total="practiceData?.total ?? 0"
              layout="total, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>

        <el-tab-pane :label="t('ranklist.tabs.rating')" name="rating">
          <div class="filter-bar">
            <div class="rating-hint">{{ t('ranklist.ratingHint') }}</div>
            <div class="filter-right">
              <el-input
                v-model="ratingQ"
                size="small"
                clearable
                :prefix-icon="Search"
                :placeholder="t('ranklist.searchPlaceholder')"
                class="filter-search"
                @keyup.enter="handleRatingFilter"
                @clear="handleRatingFilter"
              />
              <el-select
                v-if="(ratingData?.schools.length ?? 0) > 0"
                v-model="ratingSchool"
                size="small"
                clearable
                :placeholder="t('ranklist.allSchools')"
                class="filter-school"
              >
                <el-option v-for="s in ratingData?.schools ?? []" :key="s" :label="s" :value="s" />
              </el-select>
              <el-button size="small" :icon="Refresh" @click="fetchRating">{{ t('common.actions.refresh') }}</el-button>
            </div>
          </div>

          <div v-if="ratingData?.my_row" class="my-banner tabular-nums">
            <span class="my-tag">{{ t('ranklist.myRank') }}</span>
            <strong class="my-pos">#{{ ratingData.my_row.rank }}</strong>
            <span class="my-name">{{ ratingData.my_row.nickname }}</span>
            <RatingBadge :rating="ratingData.my_row.rating" :rated-count="ratingData.my_row.rated_contest_count" show-title />
            <span class="my-meta">
              {{ t('ranklist.columns.maxRating') }}: <strong>{{ ratingData.my_row.max_rating }}</strong> ·
              {{ t('ranklist.columns.contests') }}: <strong>{{ ratingData.my_row.rated_contest_count }}</strong>
            </span>
          </div>

          <SkeletonBlock v-if="ratingLoading && !ratingData" preset="table" :rows="8" :loading="true" />
          <EmptyState
            v-else-if="ratingError && !ratingData"
            variant="error"
            @retry="fetchRating"
          />
          <div v-else class="scroll-x">
            <el-table v-loading="ratingLoading" :data="ratingData?.items ?? []" class="w-full">
              <el-table-column :label="t('ranklist.columns.rank')" width="72" align="center" fixed="left">
                <template #default="{ row }">
                  <span :class="['rank-pill', row.rank <= 3 ? `top-${row.rank}` : '']">{{ row.rank }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('ranklist.columns.user')" min-width="190" fixed="left">
                <template #default="{ row }">
                  <div class="user-line">
                    <router-link :to="`/users/${row.user_id}`" class="user-link">{{ row.nickname }}</router-link>
                    <GrowthLevelBadge :lifetime-points="row.lifetime_points" compact />
                    <span class="sub-text">@{{ row.username }}</span>
                  </div>
                  <div v-if="row.school" class="school-text">{{ row.school }}</div>
                </template>
              </el-table-column>
              <el-table-column :label="t('ranklist.columns.rating')" min-width="170">
                <template #default="{ row }">
                  <RatingBadge :rating="row.rating" :rated-count="row.rated_contest_count" show-title />
                </template>
              </el-table-column>
              <el-table-column
                v-if="ratingCols.isColumnVisible('maxRating')"
                :label="t('ranklist.columns.maxRating')"
                width="110"
                align="right"
              >
                <template #default="{ row }">
                  <span class="mono tabular-nums">{{ row.max_rating }}</span>
                </template>
              </el-table-column>
              <el-table-column
                v-if="ratingCols.isColumnVisible('contests')"
                :label="t('ranklist.columns.contests')"
                width="100"
                align="right"
              >
                <template #default="{ row }">
                  <span class="tabular-nums">{{ row.rated_contest_count }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('ranklist.columns.lastDelta')" width="100" align="right">
                <template #default="{ row }">
                  <span
                    v-if="row.last_delta != null"
                    :class="['delta-val tabular-nums', row.last_delta >= 0 ? 'pos' : 'neg']"
                  >
                    {{ row.last_delta >= 0 ? `+${row.last_delta}` : row.last_delta }}
                  </span>
                  <span v-else class="sub-text">-</span>
                </template>
              </el-table-column>
              <template #empty>
                <EmptyState
                  compact
                  :variant="ratingError ? 'error' : hasRatingFilters ? 'no-result' : 'empty'"
                  :title="hasRatingFilters || ratingError ? undefined : t('ranklist.ratingEmpty')"
                  :description="hasRatingFilters || ratingError ? undefined : ''"
                  @retry="fetchRating"
                  @reset="resetRatingFilters"
                />
              </template>
            </el-table>
          </div>

          <div class="pager">
            <el-pagination
              v-model:current-page="ratingPage"
              :page-size="ratingPageSize"
              :total="ratingData?.total ?? 0"
              layout="total, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>
  </div>
</template>

<style scoped>
.board-card { padding: 14px 20px 20px; }
.filter-search { width: 190px; }
.filter-school { width: 160px; }
.filter-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.filter-right {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin-left: auto;
}
.rating-hint {
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.my-banner {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  padding: 10px 14px;
  margin-bottom: 14px;
  border-radius: var(--radius-md);
  background: var(--verdict-pe-bg);
  border: 1px solid var(--brand-primary);
  font-size: var(--fs-sm);
}
.my-tag {
  font-size: var(--fs-2xs);
  font-weight: 700;
  padding: 2px 7px;
  border-radius: var(--radius-sm);
  background: var(--brand-primary);
  color: var(--text-on-brand);
}
.my-pos { font-size: var(--fs-lg); color: var(--brand-primary); }
.my-name { font-weight: 700; }
.my-meta { color: var(--text-secondary); }
.rank-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 28px;
  height: 24px;
  padding: 0 6px;
  border-radius: var(--radius-pill);
  font-weight: 700;
  font-size: var(--fs-sm);
}
.rank-pill.top-1 { background: var(--medal-gold-bg); color: var(--medal-gold); }
.rank-pill.top-2 { background: var(--medal-silver-bg); color: var(--medal-silver); }
.rank-pill.top-3 { background: var(--medal-bronze-bg); color: var(--medal-bronze); }
.user-line { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.user-link { color: var(--brand-primary); text-decoration: none; font-weight: 600; }
.sub-text { font-size: var(--fs-xs); color: var(--text-secondary); }
.school-text { font-size: var(--fs-xs); color: var(--text-secondary); margin-top: 2px; }
.num-strong { font-size: var(--fs-md); font-weight: 700; color: var(--verdict-ac); }
.diff-pills { display: inline-flex; align-items: center; gap: 5px; }
.dp {
  font-size: var(--fs-2xs);
  font-weight: 600;
  padding: 1px 7px;
  border-radius: var(--radius-pill);
  min-width: 26px;
  text-align: center;
}
.dp.intro { background: var(--diff-intro-bg); color: var(--diff-intro); }
.dp.easy { background: var(--diff-easy-bg); color: var(--diff-easy); }
.dp.medium { background: var(--diff-medium-bg); color: var(--diff-medium); }
.dp.hard { background: var(--diff-hard-bg); color: var(--diff-hard); }
.delta-val { font-weight: 700; }
.delta-val.pos { color: var(--verdict-ac); }
.delta-val.neg { color: var(--verdict-wa); }
.empty-rating { padding: 24px 0; color: var(--text-secondary); font-size: var(--fs-sm); }
.pager { padding-top: 14px; display: flex; justify-content: flex-end; }
</style>
