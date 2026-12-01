<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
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
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const activeTab = ref<'practice' | 'rating'>(
  route.query.tab === 'rating' ? 'rating' : 'practice',
)

// Practice ranklist state
const practiceLoading = ref(false)
const practiceScope = ref<PracticeRankScope>('all')
const practiceSort = ref<PracticeRankSort>('solved')
const practiceQ = ref('')
const practiceSchool = ref('')
const practicePage = ref(1)
const practicePageSize = ref(50)
const practiceData = ref<PracticeRanklistResponse | null>(null)

// Rating ranklist state
const ratingLoading = ref(false)
const ratingQ = ref('')
const ratingSchool = ref('')
const ratingPage = ref(1)
const ratingPageSize = ref(50)
const ratingData = ref<RatingRanklistResponse | null>(null)

async function fetchPractice() {
  practiceLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/ranklist/practice', {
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
    if (data) practiceData.value = data
  } finally {
    practiceLoading.value = false
  }
}

async function fetchRating() {
  ratingLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/ranklist/rating', {
      params: {
        query: {
          q: ratingQ.value.trim() || undefined,
          school: ratingSchool.value || undefined,
          page: ratingPage.value,
          page_size: ratingPageSize.value,
        },
      },
    })
    if (data) ratingData.value = data
  } finally {
    ratingLoading.value = false
  }
}

function handlePracticeFilter() {
  practicePage.value = 1
  fetchPractice()
}

function handleRatingFilter() {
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
    <div class="head-row">
      <div>
        <h1 class="page-title">{{ t('ranklist.title') }}</h1>
        <p class="page-sub">{{ t('ranklist.subtitle') }}</p>
      </div>
    </div>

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
                style="width: 190px"
                @keyup.enter="handlePracticeFilter"
                @clear="handlePracticeFilter"
              />
              <el-select
                v-if="(practiceData?.schools.length ?? 0) > 0"
                v-model="practiceSchool"
                size="small"
                clearable
                :placeholder="t('ranklist.allSchools')"
                style="width: 160px"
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

          <el-table v-loading="practiceLoading" :data="practiceData?.items ?? []" style="width: 100%">
            <el-table-column :label="t('ranklist.columns.rank')" width="78" align="center">
              <template #default="{ row }">
                <span :class="['rank-pill', row.rank <= 3 ? `top-${row.rank}` : '']">{{ row.rank }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.user')" min-width="210">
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
            <el-table-column :label="t('ranklist.columns.solved')" width="96" align="right">
              <template #default="{ row }">
                <span class="num-strong tabular-nums">{{ row.solved_count }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.difficultyBreakdown')" min-width="190">
              <template #default="{ row }">
                <div class="diff-pills tabular-nums">
                  <span class="dp intro" :title="t('common.difficulty.intro')">{{ row.intro_count }}</span>
                  <span class="dp easy" :title="t('common.difficulty.easy')">{{ row.easy_count }}</span>
                  <span class="dp medium" :title="t('common.difficulty.medium')">{{ row.medium_count }}</span>
                  <span class="dp hard" :title="t('common.difficulty.hard')">{{ row.hard_count }}</span>
                </div>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.weightedScore')" width="110" align="right">
              <template #default="{ row }">
                <span class="mono tabular-nums">{{ row.weighted_score }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.submissions')" width="100" align="right">
              <template #default="{ row }">
                <span class="tabular-nums">{{ row.submission_count }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.acRate')" width="96" align="right">
              <template #default="{ row }">
                <span class="tabular-nums">{{ acRate(row.accepted_submissions, row.submission_count) }}</span>
              </template>
            </el-table-column>
          </el-table>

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
                style="width: 190px"
                @keyup.enter="handleRatingFilter"
                @clear="handleRatingFilter"
              />
              <el-select
                v-if="(ratingData?.schools.length ?? 0) > 0"
                v-model="ratingSchool"
                size="small"
                clearable
                :placeholder="t('ranklist.allSchools')"
                style="width: 160px"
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

          <el-table v-loading="ratingLoading" :data="ratingData?.items ?? []" style="width: 100%">
            <el-table-column :label="t('ranklist.columns.rank')" width="78" align="center">
              <template #default="{ row }">
                <span :class="['rank-pill', row.rank <= 3 ? `top-${row.rank}` : '']">{{ row.rank }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.user')" min-width="210">
              <template #default="{ row }">
                <div class="user-line">
                  <router-link :to="`/users/${row.user_id}`" class="user-link">{{ row.nickname }}</router-link>
                  <GrowthLevelBadge :lifetime-points="row.lifetime_points" compact />
                  <span class="sub-text">@{{ row.username }}</span>
                </div>
                <div v-if="row.school" class="school-text">{{ row.school }}</div>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.rating')" min-width="180">
              <template #default="{ row }">
                <RatingBadge :rating="row.rating" :rated-count="row.rated_contest_count" show-title />
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.maxRating')" width="110" align="right">
              <template #default="{ row }">
                <span class="mono tabular-nums">{{ row.max_rating }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.contests')" width="100" align="right">
              <template #default="{ row }">
                <span class="tabular-nums">{{ row.rated_contest_count }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('ranklist.columns.lastDelta')" width="110" align="right">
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
              <div class="empty-rating">{{ t('ranklist.ratingEmpty') }}</div>
            </template>
          </el-table>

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
.head-row { margin-bottom: 18px; }
.page-title { margin: 0; font-size: 22px; font-weight: 700; }
.page-sub { margin: 4px 0 0; font-size: 13.5px; color: var(--text-secondary); }
.board-card { padding: 14px 20px 20px; }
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
  font-size: 13px;
  color: var(--text-secondary);
}
.my-banner {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  padding: 10px 14px;
  margin-bottom: 14px;
  border-radius: 8px;
  background: var(--verdict-pe-bg);
  border: 1px solid var(--brand-primary);
  font-size: 13.5px;
}
.my-tag {
  font-size: 11.5px;
  font-weight: 700;
  padding: 2px 7px;
  border-radius: 6px;
  background: var(--brand-primary);
  color: #fff;
}
.my-pos { font-size: 16px; color: var(--brand-primary); }
.my-name { font-weight: 700; }
.my-meta { color: var(--text-secondary); }
.rank-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 28px;
  height: 24px;
  padding: 0 6px;
  border-radius: 999px;
  font-weight: 700;
  font-size: 13px;
}
.rank-pill.top-1 { background: var(--medal-gold-bg); color: var(--medal-gold); }
.rank-pill.top-2 { background: var(--medal-silver-bg); color: var(--medal-silver); }
.rank-pill.top-3 { background: var(--medal-bronze-bg); color: var(--medal-bronze); }
.user-line { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.user-link { color: var(--brand-primary); text-decoration: none; font-weight: 600; }
.sub-text { font-size: 12px; color: var(--text-secondary); }
.school-text { font-size: 12px; color: var(--text-secondary); margin-top: 2px; }
.num-strong { font-size: 15px; font-weight: 700; color: var(--verdict-ac); }
.diff-pills { display: inline-flex; align-items: center; gap: 5px; }
.dp {
  font-size: 11.5px;
  font-weight: 600;
  padding: 1px 7px;
  border-radius: 999px;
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
.empty-rating { padding: 24px 0; color: var(--text-secondary); font-size: 13.5px; }
.pager { padding-top: 14px; display: flex; justify-content: flex-end; }
</style>
