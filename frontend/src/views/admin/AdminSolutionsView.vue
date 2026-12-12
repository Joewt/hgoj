<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Check, Refresh, Search } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminSolutionDetail,
  type AdminSolutionItem,
  type AdminSolutionSummary,
  type CommentModerationMode,
  type CommentStatus,
  type SolutionConfig,
  type SolutionModerationAction,
} from '@/api/client'
import MarkdownView from '@/components/MarkdownView.vue'
import { formatDateTime, formatNumber } from '@/i18n/datetime'

const { t } = useI18n()

type TabName = 'queue' | 'all' | 'config'
const activeTab = ref<TabName>('queue')

const statusOptions: CommentStatus[] = [
  'published',
  'pending_review',
  'hidden_by_reports',
  'deleted_by_admin',
  'deleted_by_author',
]
const moderationModes: CommentModerationMode[] = ['auto', 'pre_moderate', 'readonly']

// Summary KPI
const summary = ref<AdminSolutionSummary | null>(null)

async function fetchSummary() {
  const { data } = await api.GET('/api/v1/admin/solutions/summary')
  if (data) summary.value = data
}

// Queue tab
const queueLoading = ref(false)
const queueItems = ref<AdminSolutionItem[]>([])
const queueTotal = ref(0)
const queuePage = ref(1)
const queuePageSize = 20

async function fetchQueue() {
  queueLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/solutions', {
      params: {
        query: {
          only_actionable: true,
          page: queuePage.value,
          page_size: queuePageSize,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    queueItems.value = data.items
    queueTotal.value = data.total
  } finally {
    queueLoading.value = false
  }
}

// All tab
const allLoading = ref(false)
const allItems = ref<AdminSolutionItem[]>([])
const allTotal = ref(0)
const allPage = ref(1)
const allPageSize = 20
const allQ = ref('')
const allStatus = ref<CommentStatus | ''>('')
const allFeaturedOnly = ref(false)

async function fetchAll() {
  allLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/solutions', {
      params: {
        query: {
          q: allQ.value.trim() || undefined,
          status: allStatus.value || undefined,
          featured_only: allFeaturedOnly.value || undefined,
          page: allPage.value,
          page_size: allPageSize,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    allItems.value = data.items
    allTotal.value = data.total
  } finally {
    allLoading.value = false
  }
}

function handleAllFilter() {
  if (allPage.value === 1) void fetchAll()
  else allPage.value = 1
}

// Detail drawer
const detailVisible = ref(false)
const detailLoading = ref(false)
const detail = ref<AdminSolutionDetail | null>(null)

async function openDetail(id: number) {
  detailVisible.value = true
  detailLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/solutions/{id}', {
      params: { path: { id } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      detailVisible.value = false
      return
    }
    detail.value = data
  } finally {
    detailLoading.value = false
  }
}

// Moderation actions
async function moderate(id: number, action: SolutionModerationAction, askReason = false) {
  let reason = ''
  if (askReason) {
    try {
      const res = await ElMessageBox.prompt(
        t('solutions.admin.actions.reasonPrompt'),
        t(`solutions.admin.actions.${action}`),
        {
          confirmButtonText: t('common.actions.confirm'),
          cancelButtonText: t('common.actions.cancel'),
        },
      )
      reason = res.value?.trim() ?? ''
    } catch {
      return
    }
  }
  const { error } = await api.POST('/api/v1/admin/solutions/{id}/moderate', {
    params: { path: { id } },
    body: { action, reason },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t('solutions.admin.actions.success'))
  await Promise.all([fetchSummary(), fetchQueue(), activeTab.value === 'all' ? fetchAll() : Promise.resolve()])
  if (detailVisible.value && detail.value?.item.id === id) {
    await openDetail(id)
  }
}

// Config tab
const configLoading = ref(false)
const savingConfig = ref(false)
const cfg = reactive<SolutionConfig>({
  enabled: true,
  moderation_mode: 'auto',
  require_ac_to_post: true,
  max_solutions_per_user_per_problem: 3,
  min_content_len: 20,
  max_content_len: 30000,
  max_lines: 600,
  max_links: 5,
  auto_hide_report_threshold: 3,
  tip_enabled: true,
  tip_min_amount: 1,
  tip_max_single: 100,
  tip_max_per_solution_per_user: 200,
  tip_daily_cap_per_user: 500,
})

async function fetchConfig() {
  configLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/solutions/config')
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    Object.assign(cfg, data)
  } finally {
    configLoading.value = false
  }
}

async function saveConfig() {
  savingConfig.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/solutions/config', {
      body: { ...cfg },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.saveFailed'))
      return
    }
    Object.assign(cfg, data)
    ElMessage.success(t('solutions.admin.config.saveSuccess'))
  } finally {
    savingConfig.value = false
  }
}

function refreshCurrent() {
  void fetchSummary()
  if (activeTab.value === 'queue') void fetchQueue()
  else if (activeTab.value === 'all') void fetchAll()
  else void fetchConfig()
}

function statusTagType(status: CommentStatus): 'success' | 'warning' | 'danger' | 'info' {
  switch (status) {
    case 'published':
      return 'success'
    case 'pending_review':
      return 'warning'
    case 'hidden_by_reports':
    case 'deleted_by_admin':
      return 'danger'
    default:
      return 'info'
  }
}

watch(queuePage, () => void fetchQueue())
watch(allPage, () => void fetchAll())
watch([allStatus, allFeaturedOnly], handleAllFilter)
watch(activeTab, (tab) => {
  if (tab === 'queue') void fetchQueue()
  else if (tab === 'all') void fetchAll()
  else if (tab === 'config') void fetchConfig()
})

onMounted(() => {
  void Promise.all([fetchSummary(), fetchQueue(), fetchConfig()])
})
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('solutions.admin.title') }}</h1>
        <p class="sub">{{ t('solutions.admin.subtitle') }}</p>
      </div>
      <el-button size="small" :icon="Refresh" @click="refreshCurrent">
        {{ t('common.actions.refresh') }}
      </el-button>
    </div>

    <div v-if="summary" class="kpi-grid tabular-nums">
      <div class="surface-card kpi-card">
        <span class="kpi-label">{{ t('solutions.admin.kpi.pending') }}</span>
        <span class="kpi-val warn">{{ formatNumber(summary.pending_review) }}</span>
      </div>
      <div class="surface-card kpi-card">
        <span class="kpi-label">{{ t('solutions.admin.kpi.hidden') }}</span>
        <span class="kpi-val danger">{{ formatNumber(summary.hidden_by_reports) }}</span>
      </div>
      <div class="surface-card kpi-card">
        <span class="kpi-label">{{ t('solutions.admin.kpi.openReports') }}</span>
        <span class="kpi-val danger">{{ formatNumber(summary.open_reports) }}</span>
      </div>
      <div class="surface-card kpi-card">
        <span class="kpi-label">{{ t('solutions.admin.kpi.published') }}</span>
        <span class="kpi-val">{{ formatNumber(summary.published_total) }}</span>
      </div>
      <div class="surface-card kpi-card">
        <span class="kpi-label">{{ t('solutions.admin.kpi.featured') }}</span>
        <span class="kpi-val success">{{ formatNumber(summary.featured_total) }}</span>
      </div>
      <div class="surface-card kpi-card">
        <span class="kpi-label">{{ t('solutions.admin.kpi.tipPoints') }}</span>
        <span class="kpi-val primary">{{ formatNumber(summary.total_tip_points) }}</span>
      </div>
    </div>

    <div class="surface-card board-card">
      <el-tabs v-model="activeTab">
        <el-tab-pane :label="t('solutions.admin.tabs.queue')" name="queue">
          <div class="scroll-x">
            <el-table v-loading="queueLoading" :data="queueItems" size="small" class="w-full">
              <el-table-column :label="t('solutions.admin.columns.solution')" min-width="260">
                <template #default="{ row }">
                  <div class="sol-cell">
                    <div class="sol-title-line">
                      <el-tag v-if="row.is_pinned" size="small" type="warning" effect="plain">
                        {{ t('solutions.pinnedBadge') }}
                      </el-tag>
                      <el-tag v-if="row.is_featured" size="small" type="success" effect="plain">
                        {{ t('solutions.featuredBadge') }}
                      </el-tag>
                      <span class="sol-title">{{ row.title }}</span>
                    </div>
                    <router-link :to="`/problems/${row.problem_id}`" class="problem-ref">
                      #{{ row.problem_id }} {{ row.problem_title }}
                    </router-link>
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.author')" width="150">
                <template #default="{ row }">
                  <router-link :to="`/users/${row.author_id}`" class="user-link">
                    {{ row.author_nickname }}
                  </router-link>
                  <div class="sub-id">@{{ row.author_username }}</div>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.status')" width="110">
                <template #default="{ row }">
                  <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
                    {{ t(`adminComments.statuses.${row.status}`) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.metrics')" width="140">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">
                    {{ row.like_count }} / {{ row.tip_points_total }} / {{ row.open_report_count }}
                  </span>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.createdAt')" width="155">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.actions')" width="230" fixed="right">
                <template #default="{ row }">
                  <el-button size="small" text type="primary" @click="openDetail(row.id)">
                    {{ t('solutions.admin.actions.detail') }}
                  </el-button>
                  <el-button
                    v-if="row.status === 'pending_review'"
                    size="small"
                    text
                    type="success"
                    @click="moderate(row.id, 'approve')"
                  >
                    {{ t('solutions.admin.actions.approve') }}
                  </el-button>
                  <el-button
                    v-else-if="row.status !== 'published'"
                    size="small"
                    text
                    type="success"
                    @click="moderate(row.id, 'restore')"
                  >
                    {{ t('solutions.admin.actions.restore') }}
                  </el-button>
                  <el-button
                    v-if="row.status !== 'deleted_by_admin'"
                    size="small"
                    text
                    type="danger"
                    @click="moderate(row.id, 'delete', true)"
                  >
                    {{ t('solutions.admin.actions.delete') }}
                  </el-button>
                </template>
              </el-table-column>
            </el-table>
          </div>
          <div class="pager">
            <el-pagination
              v-model:current-page="queuePage"
              :page-size="queuePageSize"
              :total="queueTotal"
              layout="total, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>

        <el-tab-pane :label="t('solutions.admin.tabs.all')" name="all">
          <div class="filter-bar">
            <el-input
              v-model="allQ"
              size="small"
              clearable
              :prefix-icon="Search"
              :placeholder="t('solutions.admin.filters.searchPlaceholder')"
              class="search-input"
              @keyup.enter="handleAllFilter"
              @clear="handleAllFilter"
            />
            <el-select
              v-model="allStatus"
              size="small"
              clearable
              :placeholder="t('solutions.admin.filters.statusPlaceholder')"
              class="status-select"
            >
              <el-option
                v-for="s in statusOptions"
                :key="s"
                :label="t(`adminComments.statuses.${s}`)"
                :value="s"
              />
            </el-select>
            <el-checkbox v-model="allFeaturedOnly" size="small">
              {{ t('solutions.admin.filters.featuredOnly') }}
            </el-checkbox>
          </div>

          <div class="scroll-x">
            <el-table v-loading="allLoading" :data="allItems" size="small" class="w-full">
              <el-table-column :label="t('solutions.admin.columns.solution')" min-width="260">
                <template #default="{ row }">
                  <div class="sol-cell">
                    <div class="sol-title-line">
                      <el-tag v-if="row.is_pinned" size="small" type="warning" effect="plain">
                        {{ t('solutions.pinnedBadge') }}
                      </el-tag>
                      <el-tag v-if="row.is_featured" size="small" type="success" effect="plain">
                        {{ t('solutions.featuredBadge') }}
                      </el-tag>
                      <span class="sol-title">{{ row.title }}</span>
                    </div>
                    <router-link :to="`/problems/${row.problem_id}`" class="problem-ref">
                      #{{ row.problem_id }} {{ row.problem_title }}
                    </router-link>
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.author')" width="150">
                <template #default="{ row }">
                  <router-link :to="`/users/${row.author_id}`" class="user-link">
                    {{ row.author_nickname }}
                  </router-link>
                  <div class="sub-id">@{{ row.author_username }}</div>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.status')" width="110">
                <template #default="{ row }">
                  <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
                    {{ t(`adminComments.statuses.${row.status}`) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.metrics')" width="140">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">
                    {{ row.like_count }} / {{ row.tip_points_total }} / {{ row.open_report_count }}
                  </span>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.createdAt')" width="155">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.admin.columns.actions')" width="300" fixed="right">
                <template #default="{ row }">
                  <el-button size="small" text type="primary" @click="openDetail(row.id)">
                    {{ t('solutions.admin.actions.detail') }}
                  </el-button>
                  <el-button
                    v-if="row.status === 'published'"
                    size="small"
                    text
                    @click="moderate(row.id, row.is_featured ? 'unfeature' : 'feature')"
                  >
                    {{ row.is_featured ? t('solutions.admin.actions.unfeature') : t('solutions.admin.actions.feature') }}
                  </el-button>
                  <el-button
                    v-if="row.status === 'published'"
                    size="small"
                    text
                    @click="moderate(row.id, row.is_pinned ? 'unpin' : 'pin')"
                  >
                    {{ row.is_pinned ? t('solutions.admin.actions.unpin') : t('solutions.admin.actions.pin') }}
                  </el-button>
                  <el-button
                    v-if="row.status !== 'published'"
                    size="small"
                    text
                    type="success"
                    @click="moderate(row.id, row.status === 'pending_review' ? 'approve' : 'restore')"
                  >
                    {{ row.status === 'pending_review' ? t('solutions.admin.actions.approve') : t('solutions.admin.actions.restore') }}
                  </el-button>
                  <el-button
                    v-if="row.status !== 'deleted_by_admin'"
                    size="small"
                    text
                    type="danger"
                    @click="moderate(row.id, 'delete', true)"
                  >
                    {{ t('solutions.admin.actions.delete') }}
                  </el-button>
                </template>
              </el-table-column>
            </el-table>
          </div>
          <div class="pager">
            <el-pagination
              v-model:current-page="allPage"
              :page-size="allPageSize"
              :total="allTotal"
              layout="total, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>

        <el-tab-pane :label="t('solutions.admin.tabs.config')" name="config">
          <div v-loading="configLoading" class="config-wrap">
            <div class="grid-3">
              <el-form-item :label="t('solutions.admin.config.enabled')">
                <el-switch v-model="cfg.enabled" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.requireAc')">
                <el-switch v-model="cfg.require_ac_to_post" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.moderationMode')">
                <el-select v-model="cfg.moderation_mode" class="w-full">
                  <el-option
                    v-for="mode in moderationModes"
                    :key="mode"
                    :label="t(`adminComments.kpi.modes.${mode}`)"
                    :value="mode"
                  />
                </el-select>
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.maxPerProblem')">
                <el-input-number v-model="cfg.max_solutions_per_user_per_problem" :min="1" :max="20" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.minLen')">
                <el-input-number v-model="cfg.min_content_len" :min="1" :max="5000" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.maxLen')">
                <el-input-number v-model="cfg.max_content_len" :min="100" :max="200000" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.maxLines')">
                <el-input-number v-model="cfg.max_lines" :min="0" :max="10000" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.maxLinks')">
                <el-input-number v-model="cfg.max_links" :min="0" :max="100" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.autoHideThreshold')">
                <el-input-number v-model="cfg.auto_hide_report_threshold" :min="1" :max="100" class="w-full" />
              </el-form-item>
            </div>

            <el-divider />

            <div class="grid-3">
              <el-form-item :label="t('solutions.admin.config.tipEnabled')">
                <el-switch v-model="cfg.tip_enabled" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.tipMin')">
                <el-input-number v-model="cfg.tip_min_amount" :min="1" :max="10000" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.tipMaxSingle')">
                <el-input-number v-model="cfg.tip_max_single" :min="1" :max="100000" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.tipMaxPerSolution')">
                <el-input-number v-model="cfg.tip_max_per_solution_per_user" :min="1" :max="100000" class="w-full" />
              </el-form-item>
              <el-form-item :label="t('solutions.admin.config.tipDailyCap')">
                <el-input-number v-model="cfg.tip_daily_cap_per_user" :min="1" :max="1000000" class="w-full" />
              </el-form-item>
            </div>

            <div>
              <el-button type="primary" :icon="Check" :loading="savingConfig" @click="saveConfig">
                {{ t('common.actions.saveChanges') }}
              </el-button>
            </div>
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>

    <el-drawer
      v-model="detailVisible"
      :title="detail ? t('solutions.admin.detail.title', { id: detail.item.id }) : ''"
      size="min(92vw, 760px)"
    >
      <div v-loading="detailLoading" class="drawer-body">
        <template v-if="detail">
          <div class="drawer-meta">
            <el-tag size="small" :type="statusTagType(detail.item.status)" effect="plain">
              {{ t(`adminComments.statuses.${detail.item.status}`) }}
            </el-tag>
            <span class="meta-chip">{{ t('solutions.admin.detail.clientIp') }}: {{ detail.client_ip || '-' }}</span>
            <span v-if="detail.matched_rules.length > 0" class="meta-chip danger">
              {{ t('solutions.admin.detail.matchedRules') }}: {{ detail.matched_rules.join(', ') }}
            </span>
          </div>

          <h2 class="drawer-title">{{ detail.item.title }}</h2>
          <p v-if="detail.item.summary" class="drawer-summary">{{ detail.item.summary }}</p>

          <div class="drawer-actions">
            <el-button
              v-if="detail.item.status !== 'published'"
              size="small"
              type="success"
              @click="moderate(detail.item.id, detail.item.status === 'pending_review' ? 'approve' : 'restore')"
            >
              {{ detail.item.status === 'pending_review' ? t('solutions.admin.actions.approve') : t('solutions.admin.actions.restore') }}
            </el-button>
            <el-button
              v-if="detail.item.status === 'published'"
              size="small"
              @click="moderate(detail.item.id, detail.item.is_featured ? 'unfeature' : 'feature')"
            >
              {{ detail.item.is_featured ? t('solutions.admin.actions.unfeature') : t('solutions.admin.actions.feature') }}
            </el-button>
            <el-button
              v-if="detail.item.status === 'published'"
              size="small"
              @click="moderate(detail.item.id, detail.item.is_pinned ? 'unpin' : 'pin')"
            >
              {{ detail.item.is_pinned ? t('solutions.admin.actions.unpin') : t('solutions.admin.actions.pin') }}
            </el-button>
            <el-button
              v-if="detail.item.status !== 'deleted_by_admin'"
              size="small"
              type="danger"
              plain
              @click="moderate(detail.item.id, 'delete', true)"
            >
              {{ t('solutions.admin.actions.delete') }}
            </el-button>
          </div>

          <div class="drawer-content">
            <MarkdownView :content="detail.content_md" />
          </div>

          <div class="drawer-reports">
            <h3>{{ t('solutions.admin.detail.reports', { count: detail.reports.length }) }}</h3>
            <p v-if="detail.reports.length === 0" class="empty-note">
              {{ t('solutions.admin.detail.noReports') }}
            </p>
            <el-table v-else :data="detail.reports" size="small" class="w-full">
              <el-table-column :label="t('common.fields.user')" width="140">
                <template #default="{ row }">
                  {{ row.reporter_nickname }} (@{{ row.reporter_username }})
                </template>
              </el-table-column>
              <el-table-column :label="t('solutions.report.reasonLabel')" width="140">
                <template #default="{ row }">
                  {{ t(`comments.report.reasons.${row.reason}`) }}
                </template>
              </el-table-column>
              <el-table-column prop="detail" :label="t('solutions.report.detailLabel')" min-width="160" />
              <el-table-column :label="t('solutions.admin.columns.status')" width="100">
                <template #default="{ row }">
                  {{ t(`adminComments.reportStatuses.${row.status}`) }}
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.time')" width="150">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
            </el-table>
          </div>
        </template>
      </div>
    </el-drawer>
  </div>
</template>

<style scoped>
.top-bar {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

.title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}

.sub {
  margin: var(--space-1) 0 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

.kpi-card {
  padding: var(--space-3) var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.kpi-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.kpi-val {
  font-size: var(--fs-xl);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.kpi-val.warn {
  color: var(--accent-amber);
}

.kpi-val.danger {
  color: var(--verdict-wa);
}

.kpi-val.success {
  color: var(--accent-emerald);
}

.kpi-val.primary {
  color: var(--brand-primary);
}

.board-card {
  padding: var(--space-4) var(--space-5);
}

.filter-bar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  margin-bottom: var(--space-3);
}

.search-input {
  width: 240px;
}

.status-select {
  width: 160px;
}

.sol-cell {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.sol-title-line {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

.sol-title {
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.problem-ref,
.user-link {
  font-size: var(--fs-xs);
  color: var(--brand-primary);
  text-decoration: none;
}

.sub-id {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.pager {
  display: flex;
  justify-content: flex-end;
  padding-top: var(--space-3);
}

.config-wrap {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.grid-3 {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-3) var(--space-4);
}

.drawer-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.drawer-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.meta-chip {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.meta-chip.danger {
  color: var(--verdict-wa);
}

.drawer-title {
  margin: 0;
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
}

.drawer-summary {
  margin: 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.drawer-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.drawer-content {
  padding: var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
}

.drawer-reports h3 {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
}

.empty-note {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

@media (max-width: 1023.98px) {
  .kpi-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .grid-3 {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
