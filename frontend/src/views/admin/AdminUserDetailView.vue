<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { ArrowLeft, Coin, Lock, Message, User } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminAdjustMode,
  type AdminPointLedgerItem,
  type AdminUserDetail,
  type PointReason,
  type ProblemListSummary,
  type SubmissionSummary,
  type UserActivityResponse,
} from '@/api/client'
import ActivityHeatmap from '@/components/ActivityHeatmap.vue'
import DifficultyRing from '@/components/DifficultyRing.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { useBreakpoint } from '@/composables/useBreakpoint'
import { formatDateTime, formatNumber } from '@/i18n/datetime'
import { useAuthStore } from '@/stores/auth'
import { formatDelta, reasonTagType } from '@/views/profile/usePointsProgress'
import AdminUserCommentsTab from './components/AdminUserCommentsTab.vue'
import UserPasskeysPanel from './components/UserPasskeysPanel.vue'

const { t } = useI18n()
const { isMobile } = useBreakpoint()
const descriptionsColumns = computed(() => (isMobile.value ? 1 : 2))
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const userId = computed(() => Number(route.params.id))
const loading = ref(true)
const loadError = ref('')
const detail = ref<AdminUserDetail | null>(null)
const activeTab = ref<'overview' | 'lists' | 'points' | 'passkeys' | 'submissions' | 'comments'>('overview')

const activity = ref<UserActivityResponse | null>(null)
const activityLoading = ref(false)
const activityYear = ref<number | null>(null)

const listsLoading = ref(false)
const listsLoaded = ref(false)
const listItems = ref<ProblemListSummary[]>([])
const listTotal = ref(0)
const listPage = ref(1)
const listPageSize = 15

const pointsLoading = ref(false)
const pointsLoaded = ref(false)
const pointItems = ref<AdminPointLedgerItem[]>([])
const pointTotal = ref(0)
const pointPage = ref(1)
const pointPageSize = 15
const pointReason = ref<PointReason | ''>('')

const submissionsLoading = ref(false)
const submissionsLoaded = ref(false)
const submissionItems = ref<SubmissionSummary[]>([])
const submissionTotal = ref(0)
const submissionPage = ref(1)
const submissionPageSize = 15

const adjustVisible = ref(false)
const adjusting = ref(false)
const adjustForm = reactive<{ mode: AdminAdjustMode; amount: number; note: string }>({
  mode: 'grant',
  amount: 10,
  note: '',
})

const editEmailDialogVisible = ref(false)
const editEmailSaving = ref(false)
const editEmailForm = reactive({ email: '', email_verified: false })

const reasonOptions: PointReason[] = [
  'problem_first_ac',
  'daily_first_ac',
  'contest_participation',
  'contest_medal',
  'email_verified',
  'historical_backfill',
  'admin_grant',
  'admin_spend',
  'admin_penalty',
  'plagiarism_clawback',
  'contest_dq_clawback',
]

const levelProgressPct = computed(() => {
  const d = detail.value
  if (!d) return 0
  const next = d.growth_level.next_level_points
  if (next == null) return 100
  const span = Math.max(1, next - d.growth_level.min_points)
  const done = Math.max(0, d.lifetime_points - d.growth_level.min_points)
  return Math.min(100, Math.round((done / span) * 100))
})

const levelDiffToNext = computed(() => {
  const d = detail.value
  if (!d || d.growth_level.next_level_points == null) return 0
  return Math.max(0, d.growth_level.next_level_points - d.lifetime_points)
})

const acceptRateText = computed(() => {
  const d = detail.value
  if (!d) return '0.0'
  return (d.accepted_rate * 100).toFixed(1)
})

const maxLanguageAccepted = computed(() => {
  const stats = detail.value?.language_stats ?? []
  return Math.max(1, ...stats.map((s) => s.accepted))
})

async function loadDetail() {
  loading.value = true
  loadError.value = ''
  try {
    const { data, error } = await api.GET('/api/v1/admin/users/{id}', {
      params: { path: { id: userId.value } },
    })
    if (error || !data) {
      loadError.value = extractApiError(error, 'adminUsers.detail.loadFailed')
      detail.value = null
      return
    }
    detail.value = data
  } finally {
    loading.value = false
  }
}

async function loadActivity() {
  if (!detail.value) return
  activityLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/users/{id}/activity', {
      params: {
        path: { id: userId.value },
        query: activityYear.value ? { year: activityYear.value } : {},
      },
    })
    activity.value = data ?? null
  } finally {
    activityLoading.value = false
  }
}

async function loadLists() {
  listsLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/users/{id}/problem-lists', {
      params: {
        path: { id: userId.value },
        query: { page: listPage.value, page_size: listPageSize },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    listItems.value = data.items
    listTotal.value = data.total
    listsLoaded.value = true
  } finally {
    listsLoading.value = false
  }
}

async function loadPoints() {
  pointsLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/points/ledger', {
      params: {
        query: {
          user_id: userId.value,
          reason: pointReason.value || undefined,
          page: pointPage.value,
          page_size: pointPageSize,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    pointItems.value = data.items
    pointTotal.value = data.total
    pointsLoaded.value = true
  } finally {
    pointsLoading.value = false
  }
}

async function loadSubmissions() {
  submissionsLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/submissions', {
      params: {
        query: {
          user_id: userId.value,
          page: submissionPage.value,
          page_size: submissionPageSize,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    submissionItems.value = data.items
    submissionTotal.value = data.total
    submissionsLoaded.value = true
  } finally {
    submissionsLoading.value = false
  }
}

function handleTabChange(tab: string | number) {
  if (tab === 'lists' && !listsLoaded.value) void loadLists()
  if (tab === 'points' && !pointsLoaded.value) void loadPoints()
  if (tab === 'submissions' && !submissionsLoaded.value) void loadSubmissions()
}

function goBack() {
  void router.push({ name: 'admin-users' })
}

function openAdjustDialog() {
  adjustForm.mode = 'grant'
  adjustForm.amount = 10
  adjustForm.note = ''
  adjustVisible.value = true
}

async function submitAdjust() {
  if (!detail.value) return
  if (adjustForm.note.trim().length < 2) {
    ElMessage.warning(t('adminUsers.detail.adjust.notePlaceholder'))
    return
  }
  adjusting.value = true
  try {
    const { error } = await api.POST('/api/v1/admin/points/adjust', {
      body: {
        user_id: detail.value.id,
        mode: adjustForm.mode,
        amount: Math.max(1, Math.round(adjustForm.amount)),
        note: adjustForm.note.trim(),
      },
    })
    if (error) throw new Error(extractApiError(error, 'adminUsers.detail.adjust.failed'))
    ElMessage.success(t('adminUsers.detail.adjust.success'))
    adjustVisible.value = false
    pointsLoaded.value = false
    if (pointPage.value !== 1) {
      pointPage.value = 1
      await loadDetail()
    } else {
      await Promise.all([loadPoints(), loadDetail()])
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.detail.adjust.failed'))
  } finally {
    adjusting.value = false
  }
}

function openEditEmailDialog() {
  if (!detail.value) return
  editEmailForm.email = detail.value.email
  editEmailForm.email_verified = false
  editEmailDialogVisible.value = true
}

async function handleSaveEmail() {
  if (!detail.value) return
  const targetId = detail.value.id
  const nextEmail = editEmailForm.email.trim()
  if (!nextEmail || !nextEmail.includes('@')) {
    ElMessage.warning(t('adminUsers.editEmail.invalidEmail'))
    return
  }
  editEmailSaving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/users/{id}', {
      params: { path: { id: targetId } },
      body: { email: nextEmail, email_verified: editEmailForm.email_verified },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'adminUsers.messages.emailFailed'))
    }
    editEmailDialogVisible.value = false
    ElMessage.success(t('adminUsers.messages.emailUpdated'))
    await loadDetail()
    if (auth.user?.id === targetId) {
      await auth.fetchMe()
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.messages.emailFailed'))
  } finally {
    editEmailSaving.value = false
  }
}

async function resetPassword() {
  if (!detail.value) return
  const target = detail.value
  try {
    await ElMessageBox.confirm(
      t('adminUsers.reset.message', { username: target.username }),
      t('adminUsers.actions.resetPassword'),
      { type: 'warning' },
    )
    const { data, error } = await api.POST('/api/v1/admin/users/{id}/reset-password', {
      params: { path: { id: target.id } },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminUsers.messages.resetFailed'))
    await ElMessageBox.alert(
      t('adminUsers.reset.tempPassword', { password: data.temporary_password }),
      t('adminUsers.reset.done'),
      { confirmButtonText: t('adminUsers.reset.copyAndClose') },
    )
    await navigator.clipboard.writeText(data.temporary_password).catch(() => {})
    ElMessage.success(t('adminUsers.messages.tempPasswordCopied'))
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  }
}

async function resetAvatar() {
  if (!detail.value) return
  const target = detail.value
  try {
    await ElMessageBox.confirm(
      t('adminUsers.resetAvatar.message', { username: target.username }),
      t('adminUsers.resetAvatar.title'),
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/admin/users/{id}/avatar', {
      params: { path: { id: target.id } },
    })
    if (error) throw new Error(extractApiError(error, 'adminUsers.messages.avatarResetFailed'))
    ElMessage.success(t('adminUsers.messages.avatarReset'))
    await loadDetail()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  }
}

function handlePasskeysChanged(payload: { userId: number; count: number }) {
  if (detail.value && detail.value.id === payload.userId) {
    detail.value.passkey_count = payload.count
  }
}

watch(listPage, () => {
  if (activeTab.value === 'lists') void loadLists()
})
watch(pointPage, () => {
  if (activeTab.value === 'points') void loadPoints()
})
watch(pointReason, () => {
  if (activeTab.value !== 'points') return
  if (pointPage.value === 1) void loadPoints()
  else pointPage.value = 1
})
watch(submissionPage, () => {
  if (activeTab.value === 'submissions') void loadSubmissions()
})
watch(activityYear, () => {
  if (detail.value?.id === userId.value) void loadActivity()
})
watch(
  () => route.params.id,
  () => {
    activeTab.value = 'overview'
    listsLoaded.value = false
    listItems.value = []
    listTotal.value = 0
    listPage.value = 1
    pointsLoaded.value = false
    pointItems.value = []
    pointTotal.value = 0
    pointPage.value = 1
    pointReason.value = ''
    submissionsLoaded.value = false
    submissionItems.value = []
    submissionTotal.value = 0
    submissionPage.value = 1
    activity.value = null
    activityYear.value = null
    void loadDetail().then(loadActivity)
  },
)

onMounted(() => {
  void loadDetail().then(loadActivity)
})
</script>

<template>
  <div v-loading="loading" class="detail-page">
    <div v-if="!loading && loadError" class="surface-card error-wrap">
      <EmptyState
        variant="error"
        :title="t('adminUsers.detail.notFound')"
        :description="loadError"
        @retry="loadDetail"
      />
    </div>

    <template v-else-if="detail">
      <div class="surface-card user-head">
        <UserAvatar :url="detail.avatar_url" :username="detail.username" :name="detail.nickname" size="lg" />
        <div class="head-main">
          <div class="head-title">
            <h1>{{ detail.nickname }}</h1>
            <span class="handle mono">@{{ detail.username }}</span>
            <el-tag size="small" effect="plain">{{ t(`adminUsers.roles.${detail.role}`) }}</el-tag>
            <el-tag size="small" effect="plain" :type="detail.is_active ? 'success' : 'danger'">
              {{ detail.is_active ? t('adminUsers.table.active') : t('adminUsers.filters.inactiveOnly') }}
            </el-tag>
            <el-tag size="small" effect="plain" :type="detail.email_verified ? 'success' : 'warning'">
              {{ detail.email_verified ? t('profile.settings.verified') : t('profile.settings.unverified') }}
            </el-tag>
            <el-tag v-if="detail.is_muted" size="small" type="danger" effect="plain">
              {{ t('adminUsers.table.muted') }}
            </el-tag>
          </div>
          <div class="head-meta">
            <span>{{ t('adminUsers.detail.header.joined', { time: formatDateTime(detail.created_at, false) }) }}</span>
            <span v-if="detail.last_login_at">
              {{ t('adminUsers.detail.header.lastLogin', { time: formatDateTime(detail.last_login_at, false) }) }}
            </span>
            <span v-else>{{ t('adminUsers.detail.header.neverLogin') }}</span>
            <span v-if="detail.school">{{ detail.school }}</span>
          </div>
        </div>
        <div class="head-actions">
          <el-button :icon="ArrowLeft" @click="goBack">{{ t('adminUsers.detail.back') }}</el-button>
          <el-button :icon="Message" @click="openEditEmailDialog">
            {{ t('adminUsers.actions.editEmail') }}
          </el-button>
          <el-button :icon="Lock" @click="resetPassword">
            {{ t('adminUsers.actions.resetPassword') }}
          </el-button>
          <el-button v-if="detail.avatar_is_custom" :icon="User" @click="resetAvatar">
            {{ t('adminUsers.actions.resetAvatar') }}
          </el-button>
        </div>
      </div>

      <el-alert
        v-if="detail.is_muted"
        type="warning"
        :closable="false"
        class="mute-alert"
        :title="
          t('adminUsers.detail.overview.muted', {
            reason: detail.comment_mute_reason || t('adminUsers.detail.overview.mutedNoReason'),
          })
        "
        :description="
          detail.comment_muted_until
            ? t('adminUsers.detail.overview.mutedUntil', {
                time: formatDateTime(detail.comment_muted_until, false),
              })
            : undefined
        "
      />

      <div class="surface-card tabs-card">
        <el-tabs v-model="activeTab" @tab-change="handleTabChange">
          <el-tab-pane :label="t('adminUsers.detail.tabs.overview')" name="overview">
            <div class="kpi-grid">
              <div class="kpi-card">
                <span class="kpi-label">{{ t('adminUsers.detail.overview.balance') }}</span>
                <span class="kpi-value tabular-nums">{{ formatNumber(detail.points_balance) }}</span>
              </div>
              <div class="kpi-card">
                <span class="kpi-label">{{ t('adminUsers.detail.overview.lifetime') }}</span>
                <span class="kpi-value tabular-nums">
                  {{ formatNumber(detail.lifetime_points) }}
                  <GrowthLevelBadge :lifetime-points="detail.lifetime_points" />
                </span>
              </div>
              <div class="kpi-card">
                <span class="kpi-label">{{ t('adminUsers.detail.overview.solved') }}</span>
                <span class="kpi-value tabular-nums">{{ formatNumber(detail.solved_problem_count) }}</span>
                <span class="kpi-hint tabular-nums">
                  {{ t('adminUsers.detail.overview.submissions') }}: {{ formatNumber(detail.total_submissions) }}
                  · {{ t('adminUsers.detail.overview.acceptRate') }}: {{ acceptRateText }}%
                </span>
              </div>
              <div class="kpi-card">
                <span class="kpi-label">{{ t('adminUsers.detail.overview.rating') }}</span>
                <span class="kpi-value tabular-nums">{{ formatNumber(detail.rating) }}</span>
                <span class="kpi-hint tabular-nums">
                  {{ t('adminUsers.detail.overview.maxRating') }}: {{ formatNumber(detail.max_rating) }}
                </span>
              </div>
            </div>

            <div class="grid-2 overview-row">
              <div class="surface-card inner-card">
                <div class="card-title">
                  <span>{{ t('adminUsers.detail.overview.level') }}</span>
                  <span class="muted-count">{{ t('adminUsers.detail.overview.ratedContests', { count: detail.rated_contest_count }) }}</span>
                </div>
                <div class="level-row">
                  <GrowthLevelBadge :lifetime-points="detail.lifetime_points" show-title />
                  <span class="muted">
                    {{
                      detail.growth_level.next_level_points != null
                        ? t('adminUsers.detail.overview.levelProgress', { diff: levelDiffToNext })
                        : t('adminUsers.detail.overview.maxLevel')
                    }}
                  </span>
                </div>
                <el-progress :percentage="levelProgressPct" :show-text="false" :stroke-width="8" />
                <div class="rank-row">
                  <span>
                    {{ t('adminUsers.detail.overview.solvedRank') }}:
                    <b class="tabular-nums">{{ detail.global_solved_rank ?? t('adminUsers.detail.overview.noRank') }}</b>
                  </span>
                  <span>
                    {{ t('adminUsers.detail.overview.ratingRank') }}:
                    <b class="tabular-nums">{{ detail.global_rating_rank ?? t('adminUsers.detail.overview.noRank') }}</b>
                  </span>
                </div>
              </div>

              <div class="surface-card inner-card">
                <div class="card-title">{{ t('adminUsers.detail.overview.profile') }}</div>
                <el-descriptions :column="descriptionsColumns" border size="small">
                  <el-descriptions-item :label="t('adminUsers.detail.overview.email')">
                    <span class="mono">{{ detail.email }}</span>
                  </el-descriptions-item>
                  <el-descriptions-item :label="t('adminUsers.detail.overview.school')">
                    {{ detail.school || t('adminUsers.detail.overview.noSchool') }}
                  </el-descriptions-item>
                  <el-descriptions-item :label="t('adminUsers.detail.overview.created')">
                    {{ formatDateTime(detail.created_at, false) }}
                  </el-descriptions-item>
                  <el-descriptions-item :label="t('adminUsers.detail.overview.lastLogin')">
                    {{ formatDateTime(detail.last_login_at, false) }}
                  </el-descriptions-item>
                  <el-descriptions-item :label="t('adminUsers.detail.overview.lists')">
                    <span class="tabular-nums">{{ detail.problem_list_count }}</span>
                  </el-descriptions-item>
                  <el-descriptions-item :label="t('adminUsers.detail.overview.passkeys')">
                    <span class="tabular-nums">{{ detail.passkey_count }}</span>
                  </el-descriptions-item>
                  <el-descriptions-item :label="t('adminUsers.detail.overview.bio')" :span="descriptionsColumns">
                    {{ detail.bio || t('adminUsers.detail.overview.noBio') }}
                  </el-descriptions-item>
                </el-descriptions>
              </div>
            </div>

            <div class="grid-2 overview-row">
              <div class="surface-card inner-card">
                <div class="card-title">{{ t('adminUsers.detail.overview.difficulty') }}</div>
                <DifficultyRing :stats="detail.problem_stats" />
              </div>
              <div class="surface-card inner-card">
                <div class="card-title">{{ t('adminUsers.detail.overview.languages') }}</div>
                <div v-if="detail.language_stats.length" class="lang-list">
                  <div v-for="lang in detail.language_stats" :key="lang.language_id" class="lang-row">
                    <span class="lang-name">{{ lang.name }}</span>
                    <span class="lang-bar">
                      <i :style="{ width: `${(lang.accepted / maxLanguageAccepted) * 100}%` }" />
                    </span>
                    <span class="lang-count tabular-nums">{{ lang.accepted }}</span>
                  </div>
                </div>
                <p v-else class="muted">{{ t('adminUsers.detail.overview.noLanguages') }}</p>
              </div>
            </div>

            <div class="surface-card inner-card overview-row">
              <ActivityHeatmap
                :data="activity"
                :loading="activityLoading"
                :year="activityYear"
                @update:year="(year: number | null) => (activityYear = year)"
              />
            </div>
          </el-tab-pane>

          <el-tab-pane :label="t('adminUsers.detail.tabs.lists')" name="lists" lazy>
            <div class="tab-toolbar">
              <span class="muted">
                {{ t('adminUsers.detail.lists.title') }} ·
                {{ formatNumber(listTotal) }}
              </span>
            </div>
            <div class="scroll-x">
              <el-table
                v-loading="listsLoading"
                :data="listItems"
                :empty-text="t('adminUsers.detail.lists.empty')"
                class="w-full"
              >
                <el-table-column :label="t('adminUsers.detail.lists.columns.title')" min-width="220">
                  <template #default="{ row }">
                    <router-link :to="`/lists/${row.id}`" class="primary-link">{{ row.title }}</router-link>
                    <div class="sub-line">{{ row.description }}</div>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.kind')" width="110">
                  <template #default="{ row }">{{ t(`lists.kind.${row.kind}`) }}</template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.visibility')" width="110">
                  <template #default="{ row }">{{ t(`lists.visibility.${row.visibility}`) }}</template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.problems')" width="90" align="center">
                  <template #default="{ row }"><span class="tabular-nums">{{ row.problem_count }}</span></template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.solved')" width="90" align="center">
                  <template #default="{ row }"><span class="tabular-nums">{{ row.solved_count }}</span></template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.featured')" width="90" align="center">
                  <template #default="{ row }">
                    <el-tag v-if="row.is_featured" size="small" type="success" effect="plain">
                      {{ t('common.actions.yes') }}
                    </el-tag>
                    <span v-else class="muted-count">—</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.updated')" width="156">
                  <template #default="{ row }">
                    <span class="text-xs tabular-nums muted-count">{{ formatDateTime(row.updated_at, false) }}</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.lists.columns.actions')" width="96" align="right">
                  <template #default="{ row }">
                    <el-button size="small" link type="primary" @click="$router.push(`/lists/${row.id}`)">
                      {{ t('adminUsers.detail.lists.open') }}
                    </el-button>
                  </template>
                </el-table-column>
              </el-table>
            </div>
            <div class="pager">
              <el-pagination
                v-model:current-page="listPage"
                :page-size="listPageSize"
                :total="listTotal"
                layout="total, prev, pager, next"
                background
              />
            </div>
          </el-tab-pane>

          <el-tab-pane :label="t('adminUsers.detail.tabs.points')" name="points" lazy>
            <div class="tab-toolbar">
              <el-select
                v-model="pointReason"
                clearable
                size="small"
                :placeholder="t('adminUsers.detail.points.allReasons')"
                class="reason-select"
              >
                <el-option
                  v-for="reason in reasonOptions"
                  :key="reason"
                  :label="t(`points.reasons.${reason}`)"
                  :value="reason"
                />
              </el-select>
              <el-button type="primary" size="small" :icon="Coin" @click="openAdjustDialog">
                {{ t('adminUsers.detail.points.adjust') }}
              </el-button>
            </div>
            <div class="scroll-x">
              <el-table
                v-loading="pointsLoading"
                :data="pointItems"
                :empty-text="t('adminUsers.detail.points.empty')"
                class="w-full"
                size="small"
              >
                <el-table-column :label="t('adminUsers.detail.points.columns.reason')" width="150">
                  <template #default="{ row }">
                    <el-tag size="small" :type="reasonTagType(row.reason)" effect="plain">
                      {{ t(`points.reasons.${row.reason}`) }}
                    </el-tag>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.delta')" width="100" align="right">
                  <template #default="{ row }">
                    <span class="mono tabular-nums">{{ formatDelta(row.delta_balance) }}</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.balanceAfter')" width="96" align="right">
                  <template #default="{ row }"><span class="mono tabular-nums">{{ row.balance_after }}</span></template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.lifetimeAfter')" width="96" align="right">
                  <template #default="{ row }"><span class="mono tabular-nums">{{ row.lifetime_after }}</span></template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.ref')" width="96">
                  <template #default="{ row }">
                    <router-link
                      v-if="row.ref_type === 'problem' && row.ref_id"
                      :to="`/problems/${row.ref_id}`"
                      class="primary-link mono"
                    >
                      P{{ row.ref_id }}
                    </router-link>
                    <router-link
                      v-else-if="row.ref_type === 'contest' && row.ref_id"
                      :to="`/contests/${row.ref_id}`"
                      class="primary-link mono"
                    >
                      C{{ row.ref_id }}
                    </router-link>
                    <span v-else class="muted-count">—</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.operator')" width="120">
                  <template #default="{ row }">
                    <span class="muted-count">{{ row.operator_username ? `@${row.operator_username}` : '—' }}</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.note')" min-width="180" show-overflow-tooltip>
                  <template #default="{ row }">{{ row.note }}</template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.points.columns.time')" width="156">
                  <template #default="{ row }">
                    <span class="text-xs tabular-nums muted-count">{{ formatDateTime(row.created_at) }}</span>
                  </template>
                </el-table-column>
              </el-table>
            </div>
            <div class="pager">
              <el-pagination
                v-model:current-page="pointPage"
                :page-size="pointPageSize"
                :total="pointTotal"
                layout="total, prev, pager, next"
                background
              />
            </div>
          </el-tab-pane>

          <el-tab-pane :label="t('adminUsers.detail.tabs.passkeys')" name="passkeys" lazy>
            <UserPasskeysPanel
              :key="detail.id"
              :user-id="detail.id"
              :username="detail.username"
              @changed="handlePasskeysChanged"
            />
          </el-tab-pane>

          <el-tab-pane :label="t('adminUsers.detail.tabs.submissions')" name="submissions" lazy>
            <div class="scroll-x">
              <el-table
                v-loading="submissionsLoading"
                :data="submissionItems"
                :empty-text="t('adminUsers.detail.submissions.empty')"
                class="w-full"
                size="small"
              >
                <el-table-column :label="t('adminUsers.detail.submissions.columns.id')" width="84">
                  <template #default="{ row }">
                    <router-link :to="`/submissions/${row.id}`" class="primary-link mono">#{{ row.id }}</router-link>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.submissions.columns.problem')" min-width="220">
                  <template #default="{ row }">
                    <router-link :to="`/problems/${row.problem_id}`" class="primary-link">{{ row.problem_title }}</router-link>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.submissions.columns.result')" width="120">
                  <template #default="{ row }">
                    <ResultBadge :status="row.status" :result="row.result" :masked="row.is_masked" compact />
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.submissions.columns.language')" width="120">
                  <template #default="{ row }">{{ row.language_name }}</template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.submissions.columns.time')" width="96" align="right">
                  <template #default="{ row }">
                    <span class="mono tabular-nums">{{ row.time_ms == null ? '—' : `${row.time_ms} ms` }}</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.submissions.columns.memory')" width="104" align="right">
                  <template #default="{ row }">
                    <span class="mono tabular-nums">{{ row.memory_kb == null ? '—' : `${row.memory_kb} KB` }}</span>
                  </template>
                </el-table-column>
                <el-table-column :label="t('adminUsers.detail.submissions.columns.when')" width="156">
                  <template #default="{ row }">
                    <span class="text-xs tabular-nums muted-count">{{ formatDateTime(row.queued_at) }}</span>
                  </template>
                </el-table-column>
              </el-table>
            </div>
            <div class="pager">
              <el-pagination
                v-model:current-page="submissionPage"
                :page-size="submissionPageSize"
                :total="submissionTotal"
                layout="total, prev, pager, next"
                background
              />
            </div>
          </el-tab-pane>

          <el-tab-pane :label="t('adminUsers.detail.tabs.comments')" name="comments" lazy>
            <AdminUserCommentsTab
              :key="detail.id"
              :user-id="detail.id"
              :user-name="detail.nickname"
              :is-muted="detail.is_muted"
              :muted-until="detail.comment_muted_until ?? null"
              :mute-reason="detail.comment_mute_reason"
              @mute-changed="loadDetail"
            />
          </el-tab-pane>

        </el-tabs>
      </div>

      <el-dialog v-model="adjustVisible" :title="t('adminUsers.detail.adjust.title')" width="520px">
        <el-form label-position="top">
          <el-form-item :label="t('adminUsers.detail.adjust.mode')">
            <el-radio-group v-model="adjustForm.mode" class="mode-group">
              <el-radio value="grant">{{ t('adminUsers.detail.adjust.grant') }}</el-radio>
              <el-radio value="spend">{{ t('adminUsers.detail.adjust.spend') }}</el-radio>
              <el-radio value="penalty">{{ t('adminUsers.detail.adjust.penalty') }}</el-radio>
            </el-radio-group>
          </el-form-item>
          <el-form-item :label="t('adminUsers.detail.adjust.amount')">
            <el-input-number v-model="adjustForm.amount" :min="1" :max="100000" />
          </el-form-item>
          <el-form-item :label="t('adminUsers.detail.adjust.note')">
            <el-input
              v-model="adjustForm.note"
              type="textarea"
              :rows="3"
              :placeholder="t('adminUsers.detail.adjust.notePlaceholder')"
            />
          </el-form-item>
        </el-form>
        <template #footer>
          <el-button @click="adjustVisible = false">{{ t('common.actions.cancel') }}</el-button>
          <el-button type="primary" :loading="adjusting" @click="submitAdjust">
            {{ t('common.actions.confirm') }}
          </el-button>
        </template>
      </el-dialog>

      <el-dialog v-model="editEmailDialogVisible" :title="t('adminUsers.editEmail.title')" width="460px">
        <el-form label-position="top" @submit.prevent="handleSaveEmail">
          <el-form-item :label="t('common.fields.username')">
            <span class="mono">{{ detail.username }}</span>
          </el-form-item>
          <el-form-item :label="t('adminUsers.editEmail.currentEmail')">
            <span class="muted">{{ detail.email }}</span>
          </el-form-item>
          <el-form-item :label="t('adminUsers.editEmail.newEmail')">
            <el-input
              v-model="editEmailForm.email"
              maxlength="128"
              :placeholder="t('adminUsers.editEmail.newEmailPlaceholder')"
            />
          </el-form-item>
          <el-form-item :label="t('adminUsers.editEmail.markVerified')">
            <el-switch v-model="editEmailForm.email_verified" />
            <div class="dialog-hint">{{ t('adminUsers.editEmail.markVerifiedHint') }}</div>
          </el-form-item>
        </el-form>
        <template #footer>
          <el-button @click="editEmailDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
          <el-button type="primary" :loading="editEmailSaving" @click="handleSaveEmail">
            {{ t('common.actions.saveChanges') }}
          </el-button>
        </template>
      </el-dialog>
    </template>
  </div>
</template>

<style scoped>
.detail-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.error-wrap {
  padding: var(--space-8) var(--space-4);
}
.user-head {
  display: flex;
  align-items: flex-start;
  gap: var(--space-4);
  padding: var(--space-5);
  flex-wrap: wrap;
}
.head-main {
  flex: 1 1 320px;
  min-width: 0;
}
.head-title {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.head-title h1 {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.handle {
  color: var(--text-secondary);
  font-size: var(--fs-sm);
}
.head-meta {
  display: flex;
  gap: var(--space-3);
  flex-wrap: wrap;
  margin-top: var(--space-2);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.head-actions {
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.mute-alert {
  border-radius: var(--radius-md);
}
.tabs-card {
  padding: var(--space-4) var(--space-5) var(--space-5);
}
.kpi-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}
.kpi-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
}
.kpi-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.kpi-value {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.kpi-hint {
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}
.overview-row {
  margin-bottom: var(--space-4);
}
.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-4);
}
.inner-card {
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
}
.card-title {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
}
.level-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-bottom: var(--space-2);
  flex-wrap: wrap;
}
.rank-row {
  display: flex;
  justify-content: space-between;
  gap: var(--space-3);
  margin-top: var(--space-3);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.muted {
  color: var(--text-secondary);
  font-size: var(--fs-sm);
}
.lang-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.lang-row {
  display: grid;
  grid-template-columns: 80px 1fr 56px;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--fs-sm);
}
.lang-name {
  color: var(--text-secondary);
}
.lang-bar {
  display: block;
  height: 8px;
  border-radius: var(--radius-pill);
  background: var(--bg-canvas);
  overflow: hidden;
}
.lang-bar i {
  display: block;
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--brand-primary);
}
.lang-count {
  text-align: right;
  color: var(--text-secondary);
}
.tab-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
  flex-wrap: wrap;
}
.reason-select {
  width: 220px;
}
.primary-link {
  color: var(--brand-primary);
  font-weight: var(--fw-medium);
  text-decoration: none;
}
.sub-line {
  margin-top: 2px;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pager {
  display: flex;
  justify-content: flex-end;
  padding-top: var(--space-3);
}
.mode-group {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--space-2);
}
.dialog-hint {
  width: 100%;
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}
.muted-count {
  color: var(--text-tertiary);
  font-size: var(--fs-xs);
}
@media (max-width: 1023.98px) {
  .kpi-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .grid-2 {
    grid-template-columns: 1fr;
  }
}
@media (max-width: 639.98px) {
  .kpi-grid {
    grid-template-columns: 1fr;
  }
  .head-actions {
    width: 100%;
  }
}
</style>