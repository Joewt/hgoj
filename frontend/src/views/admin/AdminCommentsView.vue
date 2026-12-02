<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Check,
  Delete,
  Plus,
  Refresh,
  Search,
  MuteNotification,
  Warning,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminCommentItem,
  type AdminUserItem,
  type CommentConfig,
  type CommentStatus,
  type CommentTargetType,
  type MutedUserItem,
  type SensitiveWordAction,
  type SensitiveWordRow,
} from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()

const activeTab = ref<'queue' | 'all' | 'words' | 'config'>('queue')

// Queue tab (pending_review / hidden_by_reports / open reports)
const queueFilter = ref<'pending_review' | 'reported' | 'hidden_by_reports'>('pending_review')
const queueLoading = ref(false)
const queueItems = ref<AdminCommentItem[]>([])
const queueTotal = ref(0)
const queuePage = ref(1)
const queuePageSize = ref(20)

// All comments tab
const allLoading = ref(false)
const allItems = ref<AdminCommentItem[]>([])
const allTotal = ref(0)
const allPage = ref(1)
const allPageSize = ref(20)
const allQ = ref('')
const allStatus = ref<CommentStatus | ''>('')
const allTargetType = ref<CommentTargetType | ''>('')
const allIp = ref('')

// Moderation delete / penalty dialog
const modDialogVisible = ref(false)
const modSubmitting = ref(false)
const modTarget = ref<AdminCommentItem | null>(null)
const modForm = reactive({
  reason: '',
  mute_option: 'none' as 'none' | '24h' | '168h' | '720h' | 'permanent',
  penalty_points: 0,
})

// Batch cleanup dialog
const batchVisible = ref(false)
const batchSubmitting = ref(false)
const batchForm = reactive({
  client_ip: '',
  author_id: null as number | null,
  hours: 24,
  reason: '',
})

// Sensitive words & Mutes tab
const wordsLoading = ref(false)
const words = ref<SensitiveWordRow[]>([])
const wordSearch = ref('')
const wordDialogVisible = ref(false)
const wordSubmitting = ref(false)
const wordForm = reactive<{
  rawText: string
  action: SensitiveWordAction
  category: string
}>({
  rawText: '',
  action: 'block',
  category: 'general',
})

const mutesLoading = ref(false)
const mutedUsers = ref<MutedUserItem[]>([])
const muteDialogVisible = ref(false)
const muteSubmitting = ref(false)
const searchingUsers = ref(false)
const userOptions = ref<AdminUserItem[]>([])
const muteForm = reactive({
  user_id: null as number | null,
  duration: '24h' as '24h' | '168h' | '720h' | 'permanent',
  reason: '',
})

// Config tab
const configLoading = ref(false)
const savingConfig = ref(false)
const cfg = reactive<CommentConfig>({
  enabled: true,
  moderation_mode: 'auto',
  min_length: 2,
  max_length: 2000,
  max_lines: 40,
  max_links: 2,
  cooldown_seconds: 15,
  rate_limit_10m_user: 5,
  rate_limit_daily_user: 30,
  rate_limit_10m_ip: 15,
  daily_report_limit: 10,
  edit_window_minutes: 15,
  review_external_links: true,
  auto_hide_report_threshold: 3,
  lock_during_active_contest: true,
})

const allStatuses: CommentStatus[] = [
  'published',
  'pending_review',
  'hidden_by_reports',
  'deleted_by_author',
  'deleted_by_admin',
]

async function fetchQueue() {
  queueLoading.value = true
  try {
    const query =
      queueFilter.value === 'reported'
        ? { has_open_reports: true, page: queuePage.value, page_size: queuePageSize.value }
        : {
            status: queueFilter.value as CommentStatus,
            page: queuePage.value,
            page_size: queuePageSize.value,
          }
    const { data, error } = await api.GET('/api/v1/admin/comments', { params: { query } })
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    if (data) {
      queueItems.value = data.items
      queueTotal.value = data.total
    }
  } finally {
    queueLoading.value = false
  }
}

async function fetchAllComments() {
  allLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/comments', {
      params: {
        query: {
          q: allQ.value.trim() || undefined,
          status: allStatus.value || undefined,
          target_type: allTargetType.value || undefined,
          client_ip: allIp.value.trim() || undefined,
          page: allPage.value,
          page_size: allPageSize.value,
        },
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    if (data) {
      allItems.value = data.items
      allTotal.value = data.total
    }
  } finally {
    allLoading.value = false
  }
}

async function quickApprove(row: AdminCommentItem) {
  const { error } = await api.POST('/api/v1/admin/comments/{id}/moderate', {
    params: { path: { id: row.id } },
    body: { action: 'approve', reason: '', permanent_mute: false, penalty_points: 0 },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t('adminComments.messages.approved'))
  await refreshCurrentList()
}

async function quickDismissReports(row: AdminCommentItem) {
  const { error } = await api.POST('/api/v1/admin/comments/{id}/moderate', {
    params: { path: { id: row.id } },
    body: { action: 'dismiss_reports', reason: '', permanent_mute: false, penalty_points: 0 },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t('adminComments.messages.reportsDismissed'))
  await refreshCurrentList()
}

function openDeleteModal(row: AdminCommentItem) {
  modTarget.value = row
  modForm.reason = ''
  modForm.mute_option = 'none'
  modForm.penalty_points = 0
  modDialogVisible.value = true
}

async function handleModerateDelete() {
  if (!modTarget.value) return
  modSubmitting.value = true
  try {
    const muteHours =
      modForm.mute_option === '24h'
        ? 24
        : modForm.mute_option === '168h'
          ? 168
          : modForm.mute_option === '720h'
            ? 720
            : null
    const { error } = await api.POST('/api/v1/admin/comments/{id}/moderate', {
      params: { path: { id: modTarget.value.id } },
      body: {
        action: 'delete',
        reason: modForm.reason.trim(),
        mute_hours: muteHours,
        permanent_mute: modForm.mute_option === 'permanent',
        penalty_points: Math.max(0, Math.round(modForm.penalty_points)),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminComments.messages.deleted'))
    modDialogVisible.value = false
    await refreshCurrentList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    modSubmitting.value = false
  }
}

function openBatchCleanup(prefillIp = '', prefillAuthorId: number | null = null) {
  batchForm.client_ip = prefillIp
  batchForm.author_id = prefillAuthorId
  batchForm.hours = 24
  batchForm.reason = ''
  batchVisible.value = true
}

async function handleBatchCleanupSubmit() {
  if (!batchForm.client_ip.trim() && !batchForm.author_id) {
    ElMessage.warning(t('adminComments.batch.targetRequired'))
    return
  }
  batchSubmitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/comments/batch-delete', {
      body: {
        client_ip: batchForm.client_ip.trim() || null,
        author_id: batchForm.author_id || null,
        hours: Math.max(1, Math.round(batchForm.hours)),
        reason: batchForm.reason.trim(),
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminComments.batch.success', { count: data.deleted_count }))
    batchVisible.value = false
    await refreshCurrentList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    batchSubmitting.value = false
  }
}

async function fetchWordsAndMutes() {
  wordsLoading.value = true
  mutesLoading.value = true
  try {
    const [wRes, mRes] = await Promise.all([
      api.GET('/api/v1/admin/comments/sensitive-words', {
        params: { query: { q: wordSearch.value.trim() || undefined } },
      }),
      api.GET('/api/v1/admin/comments/mutes'),
    ])
    if (wRes.data) words.value = wRes.data
    if (mRes.data) mutedUsers.value = mRes.data
  } finally {
    wordsLoading.value = false
    mutesLoading.value = false
  }
}

function openAddWordsDialog() {
  wordForm.rawText = ''
  wordForm.action = 'block'
  wordForm.category = 'general'
  wordDialogVisible.value = true
}

async function handleAddWordsSubmit() {
  const list = wordForm.rawText
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean)
  if (list.length === 0) {
    ElMessage.warning(t('adminComments.words.emptyInput'))
    return
  }
  wordSubmitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/comments/sensitive-words', {
      body: {
        words: list,
        action: wordForm.action,
        category: wordForm.category.trim() || 'general',
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('adminComments.words.added', { count: data.upserted_count }))
    wordDialogVisible.value = false
    await fetchWordsAndMutes()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    wordSubmitting.value = false
  }
}

async function toggleWordEnabled(row: SensitiveWordRow, enabled: boolean) {
  const { error } = await api.PATCH('/api/v1/admin/comments/sensitive-words/{id}', {
    params: { path: { id: row.id } },
    body: { is_enabled: enabled },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.saveFailed'))
    return
  }
  row.is_enabled = enabled
}

async function changeWordAction(row: SensitiveWordRow, action: SensitiveWordAction) {
  const { error } = await api.PATCH('/api/v1/admin/comments/sensitive-words/{id}', {
    params: { path: { id: row.id } },
    body: { action },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.saveFailed'))
    return
  }
  row.action = action
}

async function handleDeleteWord(row: SensitiveWordRow) {
  const { error } = await api.DELETE('/api/v1/admin/comments/sensitive-words/{id}', {
    params: { path: { id: row.id } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.deleteFailed'))
    return
  }
  ElMessage.success(t('common.hints.deleteSuccess'))
  await fetchWordsAndMutes()
}

async function searchUsers(q: string) {
  searchingUsers.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/users', {
      params: { query: { q: q.trim() || undefined, page: 1, page_size: 20 } },
    })
    userOptions.value = data?.items ?? []
  } finally {
    searchingUsers.value = false
  }
}

function openMuteDialog() {
  muteForm.user_id = null
  muteForm.duration = '24h'
  muteForm.reason = ''
  muteDialogVisible.value = true
  searchUsers('')
}

async function handleMuteSubmit() {
  if (!muteForm.user_id) {
    ElMessage.warning(t('adminComments.mutes.selectUser'))
    return
  }
  muteSubmitting.value = true
  try {
    const hours =
      muteForm.duration === '24h'
        ? 24
        : muteForm.duration === '168h'
          ? 168
          : muteForm.duration === '720h'
            ? 720
            : null
    const { error } = await api.POST('/api/v1/admin/comments/mutes', {
      body: {
        user_id: muteForm.user_id,
        hours,
        permanent: muteForm.duration === 'permanent',
        reason: muteForm.reason.trim(),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('adminComments.mutes.mutedSuccess'))
    muteDialogVisible.value = false
    await fetchWordsAndMutes()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    muteSubmitting.value = false
  }
}

async function handleUnmute(row: MutedUserItem) {
  try {
    await ElMessageBox.confirm(
      t('adminComments.mutes.unmuteConfirm', { name: row.nickname }),
      t('adminComments.mutes.unmuteTitle'),
      { type: 'warning' },
    )
    const { error } = await api.POST('/api/v1/admin/comments/mutes/{user_id}/unmute', {
      params: { path: { user_id: row.user_id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminComments.mutes.unmutedSuccess'))
    await fetchWordsAndMutes()
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
    }
  }
}

async function fetchConfig() {
  configLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/comments/config')
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    if (data) Object.assign(cfg, data)
  } finally {
    configLoading.value = false
  }
}

async function handleSaveConfig() {
  savingConfig.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/comments/config', {
      body: { ...cfg },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    if (data) Object.assign(cfg, data)
    ElMessage.success(t('adminComments.messages.configSaved'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    savingConfig.value = false
  }
}

async function refreshCurrentList() {
  if (activeTab.value === 'queue') await fetchQueue()
  if (activeTab.value === 'all') await fetchAllComments()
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
    case 'deleted_by_author':
      return 'info'
  }
}

function isPermanentUntil(iso: string): boolean {
  return new Date(iso).getUTCFullYear() >= 9000
}

function applyQueueFilter() {
  if (queuePage.value === 1) {
    fetchQueue()
  } else {
    queuePage.value = 1
  }
}

function applyAllFilter() {
  if (allPage.value === 1) {
    fetchAllComments()
  } else {
    allPage.value = 1
  }
}

watch(queueFilter, applyQueueFilter)
watch(queuePage, fetchQueue)
watch([allStatus, allTargetType], applyAllFilter)
watch(allPage, fetchAllComments)
watch(activeTab, (tab) => {
  if (tab === 'queue') fetchQueue()
  if (tab === 'all') fetchAllComments()
  if (tab === 'words') fetchWordsAndMutes()
  if (tab === 'config') fetchConfig()
})

onMounted(fetchQueue)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminComments.title') }}</h1>
        <p class="sub">{{ t('adminComments.subtitle') }}</p>
      </div>
    </div>

    <div class="surface-card board-card">
      <el-tabs v-model="activeTab">
        <!-- Tab 1: Moderation & Reports Queue -->
        <el-tab-pane :label="t('adminComments.tabs.queue')" name="queue">
          <div class="filter-bar">
            <el-radio-group v-model="queueFilter" size="small">
              <el-radio-button value="pending_review">{{ t('adminComments.queue.pendingReview') }}</el-radio-button>
              <el-radio-button value="reported">{{ t('adminComments.queue.openReports') }}</el-radio-button>
              <el-radio-button value="hidden_by_reports">{{ t('adminComments.queue.hiddenByReports') }}</el-radio-button>
            </el-radio-group>
            <el-button size="small" :icon="Refresh" @click="fetchQueue">
              {{ t('common.actions.refresh') }}
            </el-button>
          </div>

          <div class="scroll-x">
          <el-table v-loading="queueLoading" :data="queueItems" class="w-full" size="small">
              <el-table-column :label="t('adminComments.columns.authorTarget')" min-width="180">
                <template #default="{ row }">
                  <div>
                    <router-link :to="`/users/${row.author_id}`" class="link">{{ row.author_nickname }}</router-link>
                    <span class="sub-id">@{{ row.author_username }}</span>
                  </div>
                  <div class="sub-line mono">
                    <router-link
                      :to="row.target_type === 'problem' ? `/problems/${row.target_id}` : `/contests/${row.target_id}`"
                      class="link"
                    >
                      {{ row.target_type === 'problem' ? `P${row.target_id}` : `C${row.target_id}` }}
                    </router-link>
                    <span v-if="row.client_ip"> · IP: {{ row.client_ip }}</span>
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.content')" min-width="300">
                <template #default="{ row }">
                  <div class="content-preview">{{ row.content_md }}</div>
                  <div v-if="row.matched_rules.length > 0" class="rule-tags">
                    <el-tag v-for="r in row.matched_rules" :key="r" size="small" type="warning" effect="plain">
                      {{ r }}
                    </el-tag>
                  </div>
                  <div v-if="row.open_reports.length > 0" class="reports-box">
                    <div v-for="rep in row.open_reports" :key="rep.id" class="report-line">
                      <el-tag size="small" type="danger" effect="plain">
                        {{ t(`comments.report.reasons.${rep.reason}`) }}
                      </el-tag>
                      <span>@{{ rep.reporter_username }}</span>
                      <span v-if="rep.detail" class="sub-id">{{ rep.detail }}</span>
                    </div>
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.status')" width="120">
                <template #default="{ row }">
                  <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
                    {{ t(`adminComments.statuses.${row.status}`) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.time')" width="150">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.actions')" width="260" align="right">
                <template #default="{ row }">
                  <el-button size="small" type="success" plain @click="quickApprove(row)">
                    {{ t('adminComments.actions.approve') }}
                  </el-button>
                  <el-button
                    v-if="row.open_report_count > 0"
                    size="small"
                    plain
                    @click="quickDismissReports(row)"
                  >
                    {{ t('adminComments.actions.dismissReports') }}
                  </el-button>
                  <el-button size="small" type="danger" plain @click="openDeleteModal(row)">
                    {{ t('adminComments.actions.deletePunish') }}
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

        <!-- Tab 2: All Comments & Batch Cleanup -->
        <el-tab-pane :label="t('adminComments.tabs.all')" name="all">
          <div class="filter-bar">
            <div class="filter-left">
              <el-input
                v-model="allQ"
                size="small"
                clearable
                :prefix-icon="Search"
                :placeholder="t('adminComments.filters.searchPlaceholder')"
                style="width: 210px"
                @keyup.enter="applyAllFilter"
                @clear="applyAllFilter"
              />
              <el-input
                v-model="allIp"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.ipPlaceholder')"
                style="width: 145px"
                @keyup.enter="applyAllFilter"
                @clear="applyAllFilter"
              />
              <el-select
                v-model="allTargetType"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.allTargets')"
                style="width: 120px"
              >
                <el-option value="problem" :label="t('adminComments.targets.problem')" />
                <el-option value="contest" :label="t('adminComments.targets.contest')" />
              </el-select>
              <el-select
                v-model="allStatus"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.allStatuses')"
                style="width: 140px"
              >
                <el-option
                  v-for="st in allStatuses"
                  :key="st"
                  :value="st"
                  :label="t(`adminComments.statuses.${st}`)"
                />
              </el-select>
              <el-button size="small" :icon="Refresh" @click="fetchAllComments">
                {{ t('common.actions.refresh') }}
              </el-button>
            </div>
            <el-button size="small" type="danger" plain :icon="Warning" @click="openBatchCleanup()">
              {{ t('adminComments.batch.openButton') }}
            </el-button>
          </div>

          <div class="scroll-x">
          <el-table v-loading="allLoading" :data="allItems" class="w-full" size="small">
              <el-table-column prop="id" label="#" width="70">
                <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.authorTarget')" min-width="180">
                <template #default="{ row }">
                  <div>
                    <router-link :to="`/users/${row.author_id}`" class="link">{{ row.author_nickname }}</router-link>
                    <span class="sub-id">@{{ row.author_username }}</span>
                  </div>
                  <div class="sub-line mono">
                    {{ row.target_type === 'problem' ? `P${row.target_id}` : `C${row.target_id}` }}
                    <span v-if="row.client_ip"> · {{ row.client_ip }}</span>
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.content')" min-width="280">
                <template #default="{ row }">
                  <div class="content-preview">{{ row.content_md }}</div>
                  <div v-if="row.moderation_reason" class="sub-line">
                    {{ t('adminComments.columns.modReason') }}: {{ row.moderation_reason }}
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.status')" width="120">
                <template #default="{ row }">
                  <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
                    {{ t(`adminComments.statuses.${row.status}`) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.time')" width="150">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.actions')" width="230" align="right">
                <template #default="{ row }">
                  <el-button
                    v-if="row.status !== 'published'"
                    size="small"
                    type="success"
                    plain
                    @click="quickApprove(row)"
                  >
                    {{ t('adminComments.actions.restore') }}
                  </el-button>
                  <el-button
                    v-if="row.status !== 'deleted_by_admin'"
                    size="small"
                    type="danger"
                    plain
                    @click="openDeleteModal(row)"
                  >
                    {{ t('adminComments.actions.deletePunish') }}
                  </el-button>
                  <el-button
                    v-if="row.client_ip"
                    size="small"
                    text
                    type="danger"
                    @click="openBatchCleanup(row.client_ip, null)"
                  >
                    {{ t('adminComments.actions.cleanIp') }}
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

        <!-- Tab 3: Sensitive Words & User Mutes -->
        <el-tab-pane :label="t('adminComments.tabs.wordsAndMutes')" name="words">
          <div class="split-2">
            <div class="panel-box">
              <div class="panel-head">
                <h3>{{ t('adminComments.words.title') }}</h3>
                <div class="cluster">
                  <el-input
                    v-model="wordSearch"
                    size="small"
                    clearable
                    :placeholder="t('adminComments.words.searchPlaceholder')"
                    style="width: 150px"
                    @keyup.enter="fetchWordsAndMutes"
                    @clear="fetchWordsAndMutes"
                  />
                  <el-button size="small" type="primary" :icon="Plus" @click="openAddWordsDialog">
                    {{ t('adminComments.words.addButton') }}
                  </el-button>
                </div>
              </div>
              <p class="panel-desc">{{ t('adminComments.words.desc') }}</p>
              <div class="scroll-x">
              <el-table v-loading="wordsLoading" :data="words" size="small" class="w-full">
                  <el-table-column prop="word" :label="t('adminComments.words.word')" min-width="120" />
                  <el-table-column :label="t('adminComments.words.action')" width="130">
                    <template #default="{ row }">
                      <el-select
                        :model-value="row.action"
                        size="small"
                        @change="(v: SensitiveWordAction) => changeWordAction(row, v)"
                      >
                        <el-option value="block" :label="t('adminComments.words.actions.block')" />
                        <el-option value="review" :label="t('adminComments.words.actions.review')" />
                        <el-option value="mask" :label="t('adminComments.words.actions.mask')" />
                      </el-select>
                    </template>
                  </el-table-column>
                  <el-table-column prop="category" :label="t('adminComments.words.category')" width="100" />
                  <el-table-column :label="t('adminComments.words.enabled')" width="70" align="center">
                    <template #default="{ row }">
                      <el-switch
                        :model-value="row.is_enabled"
                        size="small"
                        @change="(v: string | number | boolean) => toggleWordEnabled(row, Boolean(v))"
                      />
                    </template>
                  </el-table-column>
                  <el-table-column width="60" align="right">
                    <template #default="{ row }">
                      <el-button size="small" text type="danger" :icon="Delete" :title="t('common.actions.delete')" :aria-label="t('common.actions.delete')" @click="handleDeleteWord(row)" />
                    </template>
                  </el-table-column>
                </el-table>
              </div>
            </div>

            <div class="panel-box">
              <div class="panel-head">
                <h3>{{ t('adminComments.mutes.title') }}</h3>
                <el-button size="small" type="warning" plain :icon="MuteNotification" @click="openMuteDialog">
                  {{ t('adminComments.mutes.addButton') }}
                </el-button>
              </div>
              <div class="scroll-x">
              <el-table v-loading="mutesLoading" :data="mutedUsers" size="small" class="w-full">
                  <el-table-column :label="t('common.fields.user')" min-width="140">
                    <template #default="{ row }">
                      <strong>{{ row.nickname }}</strong>
                      <span class="sub-id">@{{ row.username }}</span>
                    </template>
                  </el-table-column>
                  <el-table-column :label="t('adminComments.mutes.until')" width="150">
                    <template #default="{ row }">
                      <span class="tabular-nums text-xs">
                        {{
                          isPermanentUntil(row.comment_muted_until)
                            ? t('adminComments.mutes.permanent')
                            : formatDateTime(row.comment_muted_until)
                        }}
                      </span>
                    </template>
                  </el-table-column>
                  <el-table-column prop="comment_mute_reason" :label="t('adminComments.mutes.reason')" min-width="120" show-overflow-tooltip />
                  <el-table-column width="90" align="right">
                    <template #default="{ row }">
                      <el-button size="small" type="success" text @click="handleUnmute(row)">
                        {{ t('adminComments.mutes.unmute') }}
                      </el-button>
                    </template>
                  </el-table-column>
                </el-table>
              </div>
            </div>
          </div>
        </el-tab-pane>

        <!-- Tab 4: Risk & Policy Config -->
        <el-tab-pane :label="t('adminComments.tabs.config')" name="config">
          <div v-loading="configLoading" class="config-wrap">
            <div class="enable-banner">
              <div>
                <div class="enable-title">{{ t('adminComments.config.enabled') }}</div>
                <div class="enable-hint">{{ t('adminComments.config.enabledHint') }}</div>
              </div>
              <el-switch v-model="cfg.enabled" />
            </div>

            <div class="section-block">
              <h3>{{ t('adminComments.config.modeTitle') }}</h3>
              <el-radio-group v-model="cfg.moderation_mode" class="mode-radios">
                <el-radio value="auto">{{ t('adminComments.config.modes.auto') }}</el-radio>
                <el-radio value="pre_moderate">{{ t('adminComments.config.modes.preModerate') }}</el-radio>
                <el-radio value="readonly">{{ t('adminComments.config.modes.readonly') }}</el-radio>
              </el-radio-group>
            </div>

            <div class="section-block">
              <h3>{{ t('adminComments.config.antiSpamTitle') }}</h3>
              <div class="grid-3">
                <el-form-item :label="t('adminComments.config.cooldownSeconds')">
                  <el-input-number v-model="cfg.cooldown_seconds" :min="0" :max="3600" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.rateLimit10mUser')">
                  <el-input-number v-model="cfg.rate_limit_10m_user" :min="1" :max="200" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.rateLimitDailyUser')">
                  <el-input-number v-model="cfg.rate_limit_daily_user" :min="1" :max="1000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.rateLimit10mIp')">
                  <el-input-number v-model="cfg.rate_limit_10m_ip" :min="1" :max="1000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.dailyReportLimit')">
                  <el-input-number v-model="cfg.daily_report_limit" :min="1" :max="200" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.autoHideThreshold')">
                  <el-input-number v-model="cfg.auto_hide_report_threshold" :min="0" :max="50" class="w-full" />
                </el-form-item>
              </div>
            </div>

            <div class="section-block">
              <h3>{{ t('adminComments.config.contentTitle') }}</h3>
              <div class="grid-3">
                <el-form-item :label="t('adminComments.config.minLength')">
                  <el-input-number v-model="cfg.min_length" :min="1" :max="200" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.maxLength')">
                  <el-input-number v-model="cfg.max_length" :min="50" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.maxLines')">
                  <el-input-number v-model="cfg.max_lines" :min="5" :max="200" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.maxLinks')">
                  <el-input-number v-model="cfg.max_links" :min="0" :max="20" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminComments.config.editWindowMinutes')">
                  <el-input-number v-model="cfg.edit_window_minutes" :min="0" :max="1440" class="w-full" />
                </el-form-item>
              </div>
              <div class="switches-row">
                <el-checkbox v-model="cfg.review_external_links">
                  {{ t('adminComments.config.reviewExternalLinks') }}
                </el-checkbox>
                <el-checkbox v-model="cfg.lock_during_active_contest">
                  {{ t('adminComments.config.lockDuringActiveContest') }}
                </el-checkbox>
              </div>
            </div>

            <div>
              <el-button type="primary" :icon="Check" :loading="savingConfig" @click="handleSaveConfig">
                {{ t('common.actions.saveChanges') }}
              </el-button>
            </div>
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>

    <!-- Moderate Delete + Mute + Points Penalty Dialog -->
    <el-dialog v-model="modDialogVisible" :title="t('adminComments.moderate.title')" width="480px">
      <el-form v-if="modTarget" label-position="top">
        <div class="quote-box">
          <strong>{{ modTarget.author_nickname }} (@{{ modTarget.author_username }})</strong>
          <div style="margin-top: 4px">{{ modTarget.content_md }}</div>
        </div>
        <el-form-item :label="t('adminComments.moderate.reason')">
          <el-input v-model="modForm.reason" :placeholder="t('adminComments.moderate.reasonPlaceholder')" />
        </el-form-item>
        <el-form-item :label="t('adminComments.moderate.mute')">
          <el-select v-model="modForm.mute_option" class="w-full">
            <el-option value="none" :label="t('adminComments.moderate.muteOptions.none')" />
            <el-option value="24h" :label="t('adminComments.moderate.muteOptions.d1')" />
            <el-option value="168h" :label="t('adminComments.moderate.muteOptions.d7')" />
            <el-option value="720h" :label="t('adminComments.moderate.muteOptions.d30')" />
            <el-option value="permanent" :label="t('adminComments.moderate.muteOptions.permanent')" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminComments.moderate.penaltyPoints')">
          <el-input-number v-model="modForm.penalty_points" :min="0" :max="10000" style="width: 180px" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="modDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="modSubmitting" @click="handleModerateDelete">
          {{ t('adminComments.moderate.confirmDelete') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Batch Cleanup Dialog -->
    <el-dialog v-model="batchVisible" :title="t('adminComments.batch.title')" width="460px">
      <el-form label-position="top">
        <el-form-item :label="t('adminComments.batch.clientIp')">
          <el-input v-model="batchForm.client_ip" placeholder="e.g. 203.0.113.10" />
        </el-form-item>
        <el-form-item :label="t('adminComments.batch.authorId')">
          <el-input-number v-model="batchForm.author_id" :min="1" :controls="false" class="w-full" />
        </el-form-item>
        <el-form-item :label="t('adminComments.batch.hours')">
          <el-input-number v-model="batchForm.hours" :min="1" :max="8760" style="width: 180px" />
        </el-form-item>
        <el-form-item :label="t('adminComments.batch.reason')">
          <el-input v-model="batchForm.reason" :placeholder="t('adminComments.batch.reasonPlaceholder')" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="batchVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="batchSubmitting" @click="handleBatchCleanupSubmit">
          {{ t('adminComments.batch.confirm') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Batch Add Sensitive Words Dialog -->
    <el-dialog v-model="wordDialogVisible" :title="t('adminComments.words.addTitle')" width="480px">
      <el-form label-position="top">
        <el-form-item :label="t('adminComments.words.wordsInput')">
          <el-input
            v-model="wordForm.rawText"
            type="textarea"
            :rows="6"
            :placeholder="t('adminComments.words.wordsPlaceholder')"
          />
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminComments.words.action')">
            <el-select v-model="wordForm.action" class="w-full">
              <el-option value="block" :label="t('adminComments.words.actions.block')" />
              <el-option value="review" :label="t('adminComments.words.actions.review')" />
              <el-option value="mask" :label="t('adminComments.words.actions.mask')" />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('adminComments.words.category')">
            <el-input v-model="wordForm.category" placeholder="general" />
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="wordDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="wordSubmitting" @click="handleAddWordsSubmit">
          {{ t('common.actions.confirm') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Mute User Dialog -->
    <el-dialog v-model="muteDialogVisible" :title="t('adminComments.mutes.addTitle')" width="460px">
      <el-form label-position="top">
        <el-form-item :label="t('common.fields.user')">
          <el-select
            v-model="muteForm.user_id"
            filterable
            remote
            clearable
            :remote-method="searchUsers"
            :loading="searchingUsers"
            :placeholder="t('adminComments.mutes.searchUser')" class="w-full"
          >
            <el-option
              v-for="u in userOptions"
              :key="u.id"
              :label="`${u.nickname} (@${u.username})`"
              :value="u.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminComments.mutes.duration')">
          <el-select v-model="muteForm.duration" class="w-full">
            <el-option value="24h" :label="t('adminComments.moderate.muteOptions.d1')" />
            <el-option value="168h" :label="t('adminComments.moderate.muteOptions.d7')" />
            <el-option value="720h" :label="t('adminComments.moderate.muteOptions.d30')" />
            <el-option value="permanent" :label="t('adminComments.moderate.muteOptions.permanent')" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminComments.mutes.reason')">
          <el-input v-model="muteForm.reason" :placeholder="t('adminComments.mutes.reasonPlaceholder')" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="muteDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="warning" :loading="muteSubmitting" @click="handleMuteSubmit">
          {{ t('common.actions.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; }
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); }
.board-card { padding: 14px 20px 20px; }
.filter-bar { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 14px; }
.filter-left { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.link { color: var(--brand-primary); text-decoration: none; font-weight: 600; }
.sub-id { margin-left: 5px; font-size: var(--fs-xs); color: var(--text-secondary); }
.sub-line { font-size: var(--fs-xs); color: var(--text-secondary); margin-top: 3px; }
.content-preview { font-size: var(--fs-sm); line-height: 1.5; white-space: pre-wrap; max-height: 110px; overflow: auto; }
.rule-tags { display: flex; gap: 4px; flex-wrap: wrap; margin-top: 6px; }
.reports-box { margin-top: 6px; padding-top: 6px; border-top: 1px dashed var(--border-default); display: flex; flex-direction: column; gap: 4px; }
.report-line { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; font-size: var(--fs-xs); }
.pager { padding-top: 14px; display: flex; justify-content: flex-end; }
.split-2 { display: grid; grid-template-columns: 1.25fr 1fr; gap: 16px; }
.panel-box { padding: 14px; border-radius: var(--radius-md); border: 1px solid var(--border-default); }
.panel-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; margin-bottom: 8px; }
.panel-head h3 { margin: 0; font-size: var(--fs-base); font-weight: 700; }
.panel-desc { margin: 0 0 10px; font-size: var(--fs-xs); color: var(--text-secondary); }
.config-wrap { display: flex; flex-direction: column; gap: 16px; }
.enable-banner {
  display: flex; justify-content: space-between; align-items: center; gap: 16px;
  padding: 14px 16px; border-radius: var(--radius-md); background: var(--bg-subtle); border: 1px solid var(--border-default);
}
.enable-title { font-size: var(--fs-base); font-weight: 700; }
.enable-hint { font-size: var(--fs-xs); color: var(--text-secondary); margin-top: 3px; }
.section-block { padding: 14px 16px; border-radius: var(--radius-md); border: 1px solid var(--border-default); }
.section-block h3 { margin: 0 0 12px; font-size: var(--fs-base); font-weight: 700; }
.mode-radios { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
.grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
.grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px 16px; }
.switches-row { display: flex; flex-direction: column; gap: 6px; margin-top: 8px; }
.quote-box {
  padding: 10px 12px; border-radius: var(--radius-sm); background: var(--bg-subtle); border: 1px solid var(--border-default);
  font-size: var(--fs-xs); margin-bottom: 12px; max-height: 120px; overflow: auto; white-space: pre-wrap;
}
@media (max-width: 1023.98px) {
  .split-2, .grid-3 { grid-template-columns: 1fr; }
}
</style>
