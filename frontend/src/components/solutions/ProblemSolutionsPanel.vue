<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Coin, EditPen, Star } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type LanguageRow,
  type PublicSolutionConfig,
  type SolutionDetailView,
  type SolutionEligibility,
  type SolutionSort,
  type SolutionSummaryView,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { formatDateTime } from '@/i18n/datetime'
import UserAvatar from '@/components/UserAvatar.vue'
import SolutionEditorDialog from './SolutionEditorDialog.vue'
import SolutionDetailDrawer from './SolutionDetailDrawer.vue'

const props = defineProps<{
  problemId: number
  languages: LanguageRow[]
}>()

const { t } = useI18n()
const auth = useAuthStore()

const loading = ref(false)
const blockedByContest = ref(false)
const solutionsLocked = ref(false)
const items = ref<SolutionSummaryView[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = 10
const selectedLangId = ref<number | undefined>(undefined)
const featuredOnly = ref(false)
const sortBy = ref<SolutionSort>('recommended')
const eligibility = ref<SolutionEligibility | null>(null)
const config = ref<PublicSolutionConfig>({
  enabled: true,
  moderation_mode: 'auto',
  require_ac_to_post: true,
  max_solutions_per_user_per_problem: 3,
  min_content_len: 20,
  max_content_len: 30000,
  tip_enabled: true,
  tip_min_amount: 1,
  tip_max_single: 100,
  tip_max_per_solution_per_user: 200,
  tip_daily_cap_per_user: 500,
})

const editorVisible = ref(false)
const editingSolution = ref<SolutionDetailView | null>(null)
const drawerVisible = ref(false)
const activeSolutionId = ref<number | null>(null)

const eligibilityMessage = computed(() => {
  const e = eligibility.value
  if (!e || e.can_post) return ''
  switch (e.reason) {
    case 'insufficient_points':
      return t('solutions.eligibility.insufficient_points', {
        min: e.min_points_required,
        current: e.my_lifetime_points,
      })
    case 'limit_reached':
      return t('solutions.eligibility.limit_reached', { max: e.max_solutions_per_problem })
    default:
      return t(`solutions.eligibility.${e.reason}`)
  }
})

async function fetchSolutions() {
  loading.value = true
  blockedByContest.value = false
  try {
    const { data, error } = await api.GET('/api/v1/problems/{id}/solutions', {
      params: {
        path: { id: props.problemId },
        query: {
          language_id: selectedLangId.value,
          featured_only: featuredOnly.value || undefined,
          sort: sortBy.value,
          page: page.value,
          page_size: pageSize,
        },
      },
    })
    if (error || !data) {
      const errCode = (error as { error?: { code?: string } } | undefined)?.error?.code
      if (errCode === 'problem_in_active_contest') {
        blockedByContest.value = true
        items.value = []
        total.value = 0
        return
      }
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
    solutionsLocked.value = data.solutions_locked
    config.value = data.config
    eligibility.value = data.eligibility ?? null
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editingSolution.value = null
  editorVisible.value = true
}

function openDetail(id: number) {
  activeSolutionId.value = id
  drawerVisible.value = true
}

function handleEditFromDrawer(sol: SolutionDetailView) {
  drawerVisible.value = false
  editingSolution.value = sol
  editorVisible.value = true
}

function onSaved(sol: SolutionDetailView) {
  void fetchSolutions()
  openDetail(sol.id)
}

function revealSolution(id: number) {
  openDetail(id)
}

defineExpose({ revealSolution })

watch([selectedLangId, featuredOnly, sortBy], () => {
  page.value = 1
  void fetchSolutions()
})

watch(
  () => props.problemId,
  () => {
    page.value = 1
    void fetchSolutions()
  },
)

onMounted(() => {
  void fetchSolutions()
})
</script>

<template>
  <div class="solutions-panel">
    <el-alert
      v-if="!config.enabled"
      type="info"
      :closable="false"
      show-icon
      :title="t('solutions.disabledHint')"
    />

    <el-alert
      v-else-if="blockedByContest"
      type="warning"
      :closable="false"
      show-icon
      :title="t('solutions.activeContestHint')"
    />

    <template v-else>
      <div class="solutions-toolbar">
        <div class="toolbar-filters">
          <el-select
            v-model="selectedLangId"
            size="small"
            clearable
            :placeholder="t('solutions.allLanguages')"
            class="lang-select"
          >
            <el-option
              v-for="lang in languages"
              :key="lang.id"
              :label="lang.name"
              :value="lang.id"
            />
          </el-select>

          <el-select v-model="sortBy" size="small" class="sort-select">
            <el-option value="recommended" :label="t('solutions.sort.recommended')" />
            <el-option value="newest" :label="t('solutions.sort.newest')" />
            <el-option value="most_liked" :label="t('solutions.sort.most_liked')" />
            <el-option value="most_tipped" :label="t('solutions.sort.most_tipped')" />
          </el-select>

          <el-checkbox v-model="featuredOnly" size="small">
            {{ t('solutions.featuredOnly') }}
          </el-checkbox>
        </div>

        <el-button
          v-if="auth.isLoggedIn && eligibility?.can_post"
          size="small"
          type="primary"
          @click="openCreate"
        >
          <el-icon class="btn-icon"><EditPen /></el-icon>
          {{ t('solutions.publishButton') }}
        </el-button>
      </div>

      <el-alert
        v-if="solutionsLocked"
        type="info"
        :closable="false"
        show-icon
        :title="t('solutions.lockedHint')"
        class="status-banner"
      />
      <el-alert
        v-else-if="!auth.isLoggedIn"
        type="info"
        :closable="false"
        show-icon
        :title="t('solutions.loginToPost')"
        class="status-banner"
      />
      <el-alert
        v-else-if="eligibility && !eligibility.can_post"
        type="info"
        :closable="false"
        show-icon
        :title="eligibilityMessage"
        class="status-banner"
      />

      <div v-loading="loading" class="solutions-list">
        <div v-if="!loading && items.length === 0" class="solutions-empty">
          <p class="empty-title">{{ t('solutions.empty') }}</p>
          <p class="empty-hint">{{ t('solutions.emptyHint') }}</p>
        </div>

        <article
          v-for="item in items"
          :key="item.id"
          class="solution-card"
          @click="openDetail(item.id)"
        >
          <div class="card-head">
            <div class="card-badges">
              <el-tag v-if="item.is_pinned" size="small" type="warning" effect="plain">
                {{ t('solutions.pinnedBadge') }}
              </el-tag>
              <el-tag v-if="item.is_featured" size="small" type="success" effect="plain">
                {{ t('solutions.featuredBadge') }}
              </el-tag>
              <el-tag v-if="item.status === 'pending_review'" size="small" type="info" effect="plain">
                {{ t('solutions.pendingBadge') }}
              </el-tag>
              <el-tag size="small" effect="plain">
                {{ item.language_name ?? t('solutions.genericLanguage') }}
              </el-tag>
            </div>
            <span class="card-time">{{ formatDateTime(item.created_at) }}</span>
          </div>

          <h3 class="card-title">{{ item.title }}</h3>
          <p v-if="item.summary" class="card-summary">{{ item.summary }}</p>
          <p v-else-if="item.excerpt" class="card-excerpt">{{ item.excerpt }}</p>

          <div class="card-footer">
            <div class="card-author">
              <UserAvatar
                :url="item.author.avatar_url"
                :username="item.author.username"
                :name="item.author.nickname"
                size="xs"
              />
              <span>{{ item.author.nickname }}</span>
            </div>
            <div class="card-metrics tabular-nums">
              <span class="metric-item">
                <el-icon><Star /></el-icon>
                {{ item.like_count }}
              </span>
              <span v-if="item.tip_points_total > 0" class="metric-item tip-metric">
                <el-icon><Coin /></el-icon>
                {{ item.tip_points_total }}
              </span>
            </div>
          </div>
        </article>
      </div>

      <div v-if="total > pageSize" class="solutions-pager">
        <el-pagination
          v-model:current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          small
          @current-change="fetchSolutions"
        />
      </div>

      <SolutionEditorDialog
        v-model="editorVisible"
        :problem-id="problemId"
        :languages="languages"
        :min-content-len="config.min_content_len"
        :editing-solution="editingSolution"
        @saved="onSaved"
      />

      <SolutionDetailDrawer
        v-model="drawerVisible"
        :problem-id="problemId"
        :solution-id="activeSolutionId"
        :config="config"
        @edit="handleEditFromDrawer"
        @changed="fetchSolutions"
      />
    </template>
  </div>
</template>

<style scoped>
.solutions-panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.solutions-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.toolbar-filters {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.lang-select {
  width: 132px;
}

.sort-select {
  width: 120px;
}

.btn-icon {
  margin-right: var(--space-1);
}

.status-banner {
  margin-bottom: var(--space-1);
}

.solutions-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.solutions-empty {
  padding: var(--space-8) var(--space-4);
  text-align: center;
  border-radius: var(--radius-md);
  border: 1px dashed var(--border-default);
}

.empty-title {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.empty-hint {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.solution-card {
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  cursor: pointer;
  transition: border-color var(--duration-fast) var(--ease-standard),
    background var(--duration-fast) var(--ease-standard);
}

.solution-card:hover {
  border-color: var(--brand-primary);
  background: var(--bg-subtle);
}

.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}

.card-badges {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}

.card-time {
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}

.card-title {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.card-summary,
.card-excerpt {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.card-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
}

.card-author {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.card-metrics {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.metric-item {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.tip-metric {
  color: var(--points-coin);
  font-weight: var(--fw-semibold);
}

.solutions-pager {
  display: flex;
  justify-content: flex-end;
}
</style>
