<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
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
  type AdminCommentSort,
  type AdminCommentSummary,
  type AdminUserItem,
  type CommentConfig,
  type CommentStatus,
  type CommentTargetType,
  type DiscussionChannelItem,
  type MutedUserItem,
  type SensitiveWordAction,
  type SensitiveWordRow,
} from '@/api/client'
import AdminCommentDetailDrawer from './components/AdminCommentDetailDrawer.vue'
import AdminDiscussionChannelsTab from './components/AdminDiscussionChannelsTab.vue'
import { commentTargetDisplayName, commentTargetHref } from '@/utils/commentTargets'
import { formatDateTime, formatNumber } from '@/i18n/datetime'

const { t } = useI18n()

const MAX_BATCH = 100
const PAGE_SIZES = [20, 50, 100]

type TabName = 'queue' | 'all' | 'channels' | 'wordsAndMutes' | 'config'
type QueueFilter = 'actionable' | 'pending_review' | 'reported' | 'hidden_by_reports'

const activeTab = ref<TabName>('queue')

// ---------------------------------------------------------------------------
// Governance summary (KPI + deduplicated badges)
// ---------------------------------------------------------------------------
const summary = ref<AdminCommentSummary | null>(null)
const summaryLoading = ref(false)

const commentsEnabled = computed(() => summary.value?.enabled !== false)
const globalModeKey = computed(() => {
  const s = summary.value
  if (!s) return ''
  return s.enabled ? s.moderation_mode : 'disabled'
})

const queueBadge = computed(() => summary.value?.actionable_count ?? 0)
const mutedBadge = computed(() => summary.value?.muted_users_count ?? 0)

async function fetchSummary() {
  summaryLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/comments/summary')
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    summary.value = data
  } finally {
    summaryLoading.value = false
  }
}

function gotoQueue(filter: QueueFilter) {
  const wasQueue = activeTab.value === 'queue'
  queueFilter.value = filter
  if (wasQueue) applyQueueFilter()
  else activeTab.value = 'queue'
}

function gotoAllToday() {
  allQ.value = ''
  allIp.value = ''
  allStatus.value = ''
  allTargetType.value = ''
  allTargetId.value = null
  allChannelId.value = null
  allSort.value = 'newest'
  const wasAll = activeTab.value === 'all'
  if (wasAll) applyAllFilter()
  else activeTab.value = 'all'
}

// ---------------------------------------------------------------------------
// Queue tab (pending review / open reports / auto-collapsed / all actionable)
// ---------------------------------------------------------------------------
const queueFilter = ref<QueueFilter>('actionable')
const queueLoading = ref(false)
const queueItems = ref<AdminCommentItem[]>([])
const queueTotal = ref(0)
const queuePage = ref(1)
const queuePageSize = ref(20)
const queueSelected = ref<number[]>([])

async function fetchQueue() {
  queueLoading.value = true
  try {
    const query: {
      page: number
      page_size: number
      status?: CommentStatus
      has_open_reports?: boolean
      only_actionable?: boolean
    } = { page: queuePage.value, page_size: queuePageSize.value }
    if (queueFilter.value === 'actionable') query.only_actionable = true
    else if (queueFilter.value === 'reported') query.has_open_reports = true
    else query.status = queueFilter.value

    const { data, error } = await api.GET('/api/v1/admin/comments', { params: { query } })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    queueItems.value = data.items
    queueTotal.value = data.total
    queueSelected.value = []
  } finally {
    queueLoading.value = false
  }
}

function onQueueSelection(rows: AdminCommentItem[]) {
  queueSelected.value = rows.map((row) => row.id)
}

function applyQueueFilter() {
  if (queuePage.value === 1) void fetchQueue()
  else queuePage.value = 1
}

watch(queuePage, fetchQueue)
watch(queuePageSize, () => {
  if (queuePage.value === 1) void fetchQueue()
  else queuePage.value = 1
})

// ---------------------------------------------------------------------------
// All comments tab
// ---------------------------------------------------------------------------
const allLoading = ref(false)
const allItems = ref<AdminCommentItem[]>([])
const allTotal = ref(0)
const allPage = ref(1)
const allPageSize = ref(20)
const allQ = ref('')
const allIp = ref('')
const allStatus = ref<CommentStatus | ''>('')
const allTargetType = ref<CommentTargetType | ''>('')
const allTargetId = ref<number | null>(null)
const allChannelId = ref<number | null>(null)
const allSort = ref<AdminCommentSort>('newest')
const allSelected = ref<number[]>([])
const channels = ref<DiscussionChannelItem[]>([])

const allStatuses: CommentStatus[] = [
  'published',
  'pending_review',
  'hidden_by_reports',
  'deleted_by_author',
  'deleted_by_admin',
]

const allSorts: AdminCommentSort[] = ['newest', 'most_liked', 'most_reported']

const showChannelPicker = computed(() => allTargetType.value === 'global')

async function fetchChannels() {
  const { data } = await api.GET('/api/v1/admin/discussion-channels')
  if (data) channels.value = data.items
}

async function fetchAllComments() {
  allLoading.value = true
  try {
    const targetId =
      allTargetType.value === 'global' ? (allChannelId.value ?? undefined) : (allTargetId.value ?? undefined)
    const { data, error } = await api.GET('/api/v1/admin/comments', {
      params: {
        query: {
          q: allQ.value.trim() || undefined,
          status: allStatus.value || undefined,
          target_type: allTargetType.value || undefined,
          target_id: targetId,
          client_ip: allIp.value.trim() || undefined,
          sort: allSort.value,
          page: allPage.value,
          page_size: allPageSize.value,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    allItems.value = data.items
    allTotal.value = data.total
    allSelected.value = []
  } finally {
    allLoading.value = false
  }
}

function onAllSelection(rows: AdminCommentItem[]) {
  allSelected.value = rows.map((row) => row.id)
}

function onTargetTypeChange() {
  allTargetId.value = null
  allChannelId.value = null
  applyAllFilter()
}

function applyAllFilter() {
  if (allPage.value === 1) void fetchAllComments()
  else allPage.value = 1
}

watch(allPage, fetchAllComments)
watch(allPageSize, () => {
  if (allPage.value === 1) void fetchAllComments()
  else allPage.value = 1
})

// ---------------------------------------------------------------------------
// Batch moderation (queue + all tabs)
// ---------------------------------------------------------------------------
const batchDialog = reactive<{
  visible: boolean
  action: 'approve' | 'delete'
  context: 'queue' | 'all'
  reason: string
  submitting: boolean
}>({
  visible: false,
  action: 'approve',
  context: 'queue',
  reason: '',
  submitting: false,
})
const batchIds = ref<number[]>([])

function currentSelection(context: 'queue' | 'all'): number[] {
  return context === 'queue' ? queueSelected.value : allSelected.value
}

function openBatchModerate(action: 'approve' | 'delete', context: 'queue' | 'all') {
  const ids = [...new Set(currentSelection(context))]
  if (ids.length === 0) {
    ElMessage.warning(t('adminComments.selection.empty'))
    return
  }
  if (ids.length > MAX_BATCH) {
    ElMessage.warning(t('adminComments.selection.limitExceeded'))
    return
  }
  batchIds.value = ids
  batchDialog.action = action
  batchDialog.context = context
  batchDialog.reason = ''
  batchDialog.visible = true
}

async function submitBatchModerate() {
  const reason = batchDialog.reason.trim()
  if (batchDialog.action === 'delete' && !reason) {
    ElMessage.warning(t('adminComments.batchModerate.deleteReasonRequired'))
    return
  }
  batchDialog.submitting = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/comments/batch-moderate', {
      body: {
        comment_ids: batchIds.value,
        action: batchDialog.action,
        reason,
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(
      t(
        batchDialog.action === 'approve'
          ? 'adminComments.batchModerate.approveSuccess'
          : 'adminComments.batchModerate.deleteSuccess',
        {
          count:
            batchDialog.action === 'approve'
              ? formatNumber(data.approved_count)
              : formatNumber(data.deleted_count),
        },
      ),
    )
    batchDialog.visible = false
    await Promise.all([fetchSummary(), batchDialog.context === 'queue' ? fetchQueue() : fetchAllComments()])
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    batchDialog.submitting = false
  }
}

// ---------------------------------------------------------------------------
// Single-comment moderation
// ---------------------------------------------------------------------------
const modDialogVisible = ref(false)
const modSubmitting = ref(false)
const modTarget = ref<AdminCommentItem | null>(null)
const modForm = reactive({
  reason: '',
  mute_option: 'none' as 'none' | '24h' | '168h' | '720h' | 'permanent',
  penalty_points: 0,
})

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
  const reason = modForm.reason.trim()
  if (!reason) {
    ElMessage.warning(t('adminComments.moderate.reasonRequired'))
    return
  }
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
        reason,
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

async function togglePin(row: AdminCommentItem) {
  const { data, error } = await api.POST('/api/v1/comments/{id}/pin', {
    params: { path: { id: row.id } },
    body: { pinned: !row.is_pinned },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t(data.is_pinned ? 'comments.messages.pinned' : 'comments.messages.unpinned'))
  await refreshCurrentList()
}

// ---------------------------------------------------------------------------
// Edit comment (full body is only available via the detail endpoint)
// ---------------------------------------------------------------------------
const editVisible = ref(false)
const editLoading = ref(false)
const editSubmitting = ref(false)
const editId = ref<number | null>(null)
const editForm = reactive({ content_md: '', contains_spoiler: false })

async function openEdit(row: AdminCommentItem) {
  if (!commentsEnabled.value) {
    ElMessage.warning(t('adminComments.edit.closed'))
    return
  }
  editId.value = row.id
  editForm.content_md = ''
  editForm.contains_spoiler = row.contains_spoiler
  editVisible.value = true
  editLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/comments/{id}', {
      params: { path: { id: row.id } },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminComments.edit.loadFailed'))
    editForm.content_md = data.content_md
    editForm.contains_spoiler = data.contains_spoiler
  } catch (e: unknown) {
    editVisible.value = false
    ElMessage.error(e instanceof Error ? e.message : t('adminComments.edit.loadFailed'))
  } finally {
    editLoading.value = false
  }
}

async function submitEdit() {
  if (editId.value == null) return
  if (!editForm.content_md.trim()) {
    ElMessage.warning(t('adminComments.edit.empty'))
    return
  }
  editSubmitting.value = true
  try {
    const { error } = await api.PATCH('/api/v1/comments/{id}', {
      params: { path: { id: editId.value } },
      body: {
        content_md: editForm.content_md,
        contains_spoiler: editForm.contains_spoiler,
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('adminComments.edit.success'))
    editVisible.value = false
    await refreshCurrentList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    editSubmitting.value = false
  }
}

// ---------------------------------------------------------------------------
// Detail drawer
// ---------------------------------------------------------------------------
const drawerVisible = ref(false)
const drawerCommentId = ref<number | null>(null)

function openDetail(row: AdminCommentItem) {
  drawerCommentId.value = row.id
  drawerVisible.value = true
}

async function refreshAfterDrawer() {
  await Promise.all([fetchSummary(), refreshCurrentList()])
}

// ---------------------------------------------------------------------------
// Batch cleanup by IP / user (emergency tool, kept from previous version)
// ---------------------------------------------------------------------------
const batchCleanupVisible = ref(false)
const batchCleanupSubmitting = ref(false)
const batchCleanupForm = reactive({
  client_ip: '',
  author_id: null as number | null,
  hours: 24,
  reason: '',
})

function openBatchCleanup(prefillIp = '', prefillAuthorId: number | null = null) {
  batchCleanupForm.client_ip = prefillIp
  batchCleanupForm.author_id = prefillAuthorId
  batchCleanupForm.hours = 24
  batchCleanupForm.reason = ''
  batchCleanupVisible.value = true
}

async function handleBatchCleanupSubmit() {
  if (!batchCleanupForm.client_ip.trim() && !batchCleanupForm.author_id) {
    ElMessage.warning(t('adminComments.batch.targetRequired'))
    return
  }
  if (!batchCleanupForm.reason.trim()) {
    ElMessage.warning(t('adminComments.batch.reasonRequired'))
    return
  }
  batchCleanupSubmitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/comments/batch-delete', {
      body: {
        client_ip: batchCleanupForm.client_ip.trim() || null,
        author_id: batchCleanupForm.author_id || null,
        hours: Math.max(1, Math.round(batchCleanupForm.hours)),
        reason: batchCleanupForm.reason.trim(),
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminComments.batch.success', { count: formatNumber(data.deleted_count) }))
    batchCleanupVisible.value = false
    await Promise.all([fetchSummary(), refreshCurrentList()])
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    batchCleanupSubmitting.value = false
  }
}

// ---------------------------------------------------------------------------
// Sensitive words & mutes
// ---------------------------------------------------------------------------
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
  void searchUsers('')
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
    await Promise.all([fetchWordsAndMutes(), fetchSummary()])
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
    await Promise.all([fetchWordsAndMutes(), fetchSummary()])
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
    }
  }
}

// ---------------------------------------------------------------------------
// Risk & policy config
// ---------------------------------------------------------------------------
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
    await fetchSummary()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    savingConfig.value = false
  }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------
async function refreshCurrentList() {
  if (activeTab.value === 'queue') await fetchQueue()
  else if (activeTab.value === 'all') await fetchAllComments()
}

function targetRef(row: AdminCommentItem) {
  return {
    targetType: row.target_type,
    targetId: row.target_id,
    targetTitle: row.target_title,
    targetSlug: row.target_slug,
    targetAccessible: true,
  }
}

function translate(key: string, named?: Record<string, unknown>): string {
  return named ? t(key, named) : t(key)
}

function targetLabel(row: AdminCommentItem): string {
  return commentTargetDisplayName(
    targetRef(row),
    translate,
    row.target_type === 'global' ? row.target_title : null,
  )
}

function targetHref(row: AdminCommentItem): string {
  return commentTargetHref(targetRef(row))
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


function reportReasonLabel(reason: string): string {
  return t(`comments.report.reasons.${reason}`)
}

function statusLabel(status: CommentStatus): string {
  return t(`adminComments.statuses.${status}`)
}

function sortLabel(sort: AdminCommentSort): string {
  return t(`adminComments.filters.sorts.${sort}`)
}

const modeText = computed(() => {
  const key = globalModeKey.value
  if (!key) return '—'
  return t(`adminComments.kpi.modes.${key}`)
})

watch(activeTab, (tab) => {
  if (tab === 'queue') void fetchQueue()
  else if (tab === 'all') void fetchAllComments()
  else if (tab === 'wordsAndMutes') void fetchWordsAndMutes()
  else if (tab === 'config') void fetchConfig()
})

onMounted(() => {
  void fetchSummary()
  void fetchQueue()
  void fetchChannels()
})
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminComments.title') }}</h1>
        <p class="sub">{{ t('adminComments.subtitle') }}</p>
      </div>
      <el-button size="small" :icon="Refresh" :loading="summaryLoading" @click="fetchSummary">
        {{ t('common.actions.refresh') }}
      </el-button>
    </div>

    <div class="kpi-bar surface-card">
      <div class="kpi-head">
        <span class="kpi-caption">{{ t('adminComments.kpi.clickHint') }}</span>
      </div>
      <div class="kpi-grid">
        <button type="button" class="kpi-card" @click="gotoQueue('pending_review')">
          <span class="kpi-label">{{ t('adminComments.kpi.pendingReview') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(summary?.pending_review_count ?? 0) }}</span>
        </button>
        <button type="button" class="kpi-card" @click="gotoQueue('reported')">
          <span class="kpi-label">{{ t('adminComments.kpi.openReports') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(summary?.open_reports_count ?? 0) }}</span>
        </button>
        <button type="button" class="kpi-card" @click="gotoQueue('hidden_by_reports')">
          <span class="kpi-label">{{ t('adminComments.kpi.hiddenByReports') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(summary?.hidden_by_reports_count ?? 0) }}</span>
        </button>
        <button type="button" class="kpi-card" @click="gotoAllToday">
          <span class="kpi-label">{{ t('adminComments.kpi.todayComments') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(summary?.today_count ?? 0) }}</span>
        </button>
        <button type="button" class="kpi-card" @click="activeTab = 'wordsAndMutes'">
          <span class="kpi-label">{{ t('adminComments.kpi.mutedUsers') }}</span>
          <span class="kpi-value tabular-nums">{{ formatNumber(summary?.muted_users_count ?? 0) }}</span>
        </button>
        <button type="button" class="kpi-card" @click="activeTab = 'config'">
          <span class="kpi-label">{{ t('adminComments.kpi.globalMode') }}</span>
          <span class="kpi-value kpi-mode">{{ modeText }}</span>
        </button>
      </div>
    </div>

    <div class="surface-card board-card">
      <el-tabs v-model="activeTab">
        <!-- Tab 1: Moderation & Reports Queue -->
        <el-tab-pane name="queue" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminComments.tabs.queue') }}
              <el-badge v-if="queueBadge > 0" :value="queueBadge" type="danger" class="tab-badge" />
            </span>
          </template>

          <div class="filter-bar">
            <div class="filter-left">
              <el-radio-group v-model="queueFilter" size="small" @change="applyQueueFilter">
                <el-radio-button value="actionable">{{ t('adminComments.queue.onlyActionable') }}</el-radio-button>
                <el-radio-button value="pending_review">{{ t('adminComments.queue.pendingReview') }}</el-radio-button>
                <el-radio-button value="reported">{{ t('adminComments.queue.openReports') }}</el-radio-button>
                <el-radio-button value="hidden_by_reports">{{ t('adminComments.queue.hiddenByReports') }}</el-radio-button>
              </el-radio-group>
              <span v-if="queueFilter === 'actionable'" class="hint">{{ t('adminComments.queue.actionableHint') }}</span>
            </div>
            <el-button size="small" :icon="Refresh" @click="fetchQueue">
              {{ t('common.actions.refresh') }}
            </el-button>
          </div>

          <div class="bulk-bar">
            <span class="bulk-count">{{ t('adminComments.selection.selected', { count: queueSelected.length }) }}</span>
            <el-button
              size="small"
              type="success"
              plain
              :disabled="queueSelected.length === 0"
              @click="openBatchModerate('approve', 'queue')"
            >
              {{ t('adminComments.batchModerate.approveButton') }}
            </el-button>
            <el-button
              size="small"
              type="danger"
              plain
              :disabled="queueSelected.length === 0"
              @click="openBatchModerate('delete', 'queue')"
            >
              {{ t('adminComments.batchModerate.deleteButton') }}
            </el-button>
            <span class="bulk-hint">{{ t('adminComments.selection.crossPageHint') }}</span>
          </div>

          <div class="scroll-x">
            <el-table
              v-loading="queueLoading"
              :data="queueItems"
              class="w-full"
              size="small"
              @selection-change="onQueueSelection"
            >
              <el-table-column type="selection" width="44" />
              <el-table-column :label="t('adminComments.columns.authorTarget')" min-width="170">
                <template #default="{ row }">
                  <router-link :to="'/admin/users/' + row.author_id" class="link">
                    {{ row.author_nickname }}
                  </router-link>
                  <span class="sub-id">@{{ row.author_username }}</span>
                  <div class="sub-line mono">{{ row.client_ip || '—' }}</div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.target')" min-width="180">
                <template #default="{ row }">
                  <router-link :to="targetHref(row)" class="link">{{ targetLabel(row) }}</router-link>
                  <div class="sub-line mono">#{{ row.id }}<span v-if="row.reply_to_nickname"> · {{ row.reply_to_nickname }}</span></div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.content')" min-width="300">
                <template #default="{ row }">
                  <div v-if="row.contains_spoiler" class="content-preview spoiler">
                    {{ t('adminComments.columns.spoilerHint') }}
                  </div>
                  <div v-else class="content-preview">{{ row.content_excerpt }}</div>
                  <div v-if="row.matched_rules.length > 0" class="rule-tags">
                    <el-tag v-for="rule in row.matched_rules" :key="rule" size="small" type="warning" effect="plain">
                      {{ rule }}
                    </el-tag>
                  </div>
                  <div v-if="row.open_reports.length > 0" class="reports-box">
                    <div v-for="rep in row.open_reports" :key="rep.id" class="report-line">
                      <el-tag size="small" type="danger" effect="plain">{{ reportReasonLabel(rep.reason) }}</el-tag>
                      <span class="sub-id">@{{ rep.reporter_username }}</span>
                      <span v-if="rep.detail" class="sub-id">{{ rep.detail }}</span>
                    </div>
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.status')" width="110">
                <template #default="{ row }">
                  <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
                    {{ statusLabel(row.status) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.time')" width="150">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.actions')" width="250" align="right">
                <template #default="{ row }">
                  <div class="row-actions">
                    <el-button link size="small" @click="openDetail(row)">
                      {{ t('adminComments.actions.detail') }}
                    </el-button>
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
                  </div>
                </template>
              </el-table-column>
            </el-table>
          </div>

          <div class="pager">
            <el-pagination
              v-model:current-page="queuePage"
              v-model:page-size="queuePageSize"
              :page-sizes="PAGE_SIZES"
              :total="queueTotal"
              layout="total, sizes, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>

        <!-- Tab 2: All Comments -->
        <el-tab-pane name="all" lazy>
          <template #label>
            <span class="tab-label">{{ t('adminComments.tabs.all') }}</span>
          </template>

          <div class="filter-bar">
            <div class="filter-left">
              <el-input
                v-model="allQ"
                size="small"
                clearable
                :prefix-icon="Search"
                :placeholder="t('adminComments.filters.searchPlaceholder')"
                class="filter-search"
                @keyup.enter="applyAllFilter"
                @clear="applyAllFilter"
              />
              <el-input
                v-model="allIp"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.ipPlaceholder')"
                class="filter-ip"
                @keyup.enter="applyAllFilter"
                @clear="applyAllFilter"
              />
              <el-select
                v-model="allTargetType"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.allTargets')"
                class="filter-select"
                @change="onTargetTypeChange"
              >
                <el-option value="problem" :label="t('adminComments.targets.problem')" />
                <el-option value="contest" :label="t('adminComments.targets.contest')" />
                <el-option value="global" :label="t('adminComments.targets.global')" />
              </el-select>
              <el-select
                v-if="showChannelPicker"
                v-model="allChannelId"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.channelPlaceholder')"
                class="filter-select"
                @change="applyAllFilter"
              >
                <el-option v-for="ch in channels" :key="ch.id" :value="ch.id" :label="ch.name" />
              </el-select>
              <el-input-number
                v-else
                v-model="allTargetId"
                size="small"
                :min="1"
                :controls="false"
                :placeholder="t('adminComments.filters.targetIdPlaceholder')"
                class="filter-id"
                @change="applyAllFilter"
              />
              <el-select
                v-model="allStatus"
                size="small"
                clearable
                :placeholder="t('adminComments.filters.allStatuses')"
                class="filter-select"
                @change="applyAllFilter"
              >
                <el-option v-for="st in allStatuses" :key="st" :value="st" :label="statusLabel(st)" />
              </el-select>
              <el-select
                v-model="allSort"
                size="small"
                :placeholder="t('adminComments.filters.sort')"
                class="filter-select"
                @change="applyAllFilter"
              >
                <el-option v-for="sort in allSorts" :key="sort" :value="sort" :label="sortLabel(sort)" />
              </el-select>
              <el-button size="small" :icon="Refresh" @click="fetchAllComments">
                {{ t('common.actions.refresh') }}
              </el-button>
            </div>
            <el-button size="small" type="danger" plain :icon="Warning" @click="openBatchCleanup()">
              {{ t('adminComments.batch.openButton') }}
            </el-button>
          </div>

          <div class="bulk-bar">
            <span class="bulk-count">{{ t('adminComments.selection.selected', { count: allSelected.length }) }}</span>
            <el-button
              size="small"
              type="success"
              plain
              :disabled="allSelected.length === 0"
              @click="openBatchModerate('approve', 'all')"
            >
              {{ t('adminComments.batchModerate.approveRestoreButton') }}
            </el-button>
            <el-button
              size="small"
              type="danger"
              plain
              :disabled="allSelected.length === 0"
              @click="openBatchModerate('delete', 'all')"
            >
              {{ t('adminComments.batchModerate.deleteButton') }}
            </el-button>
            <span class="bulk-hint">{{ t('adminComments.selection.crossPageHint') }}</span>
          </div>

          <div class="scroll-x">
            <el-table
              v-loading="allLoading"
              :data="allItems"
              row-key="id"
              class="w-full"
              size="small"
              @selection-change="onAllSelection"
            >
              <el-table-column type="selection" width="44" />
              <el-table-column prop="id" label="#" width="70">
                <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.authorTarget')" min-width="150">
                <template #default="{ row }">
                  <router-link :to="'/admin/users/' + row.author_id" class="link">
                    {{ row.author_nickname }}
                  </router-link>
                  <span class="sub-id">@{{ row.author_username }}</span>
                  <div class="sub-line mono">{{ row.client_ip || '—' }}</div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.target')" min-width="170">
                <template #default="{ row }">
                  <router-link :to="targetHref(row)" class="link">{{ targetLabel(row) }}</router-link>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.content')" min-width="280">
                <template #default="{ row }">
                  <div v-if="row.contains_spoiler" class="content-preview spoiler">
                    {{ t('adminComments.columns.spoilerHint') }}
                  </div>
                  <div v-else class="content-preview">{{ row.content_excerpt }}</div>
                  <div v-if="row.moderation_reason" class="sub-line">
                    {{ t('adminComments.columns.modReason') }}: {{ row.moderation_reason }}
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminComments.columns.status')" width="110">
                <template #default="{ row }">
                  <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
                    {{ statusLabel(row.status) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.time')" width="150">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.actions')" width="320" align="right">
                <template #default="{ row }">
                  <div class="row-actions">
                    <el-button link size="small" @click="openDetail(row)">
                      {{ t('adminComments.actions.detail') }}
                    </el-button>
                    <el-button
                      v-if="row.status !== 'published'"
                      link
                      size="small"
                      type="success"
                      @click="quickApprove(row)"
                    >
                      {{ t('adminComments.actions.restore') }}
                    </el-button>
                    <el-button link size="small" :disabled="!commentsEnabled" @click="openEdit(row)">
                      {{ t('adminComments.actions.edit') }}
                    </el-button>
                    <el-button
                      v-if="row.root_id == null && row.status === 'published'"
                      link
                      size="small"
                      @click="togglePin(row)"
                    >
                      {{ row.is_pinned ? t('adminComments.actions.unpin') : t('adminComments.actions.pin') }}
                    </el-button>
                    <el-button
                      v-if="row.status !== 'deleted_by_admin'"
                      link
                      size="small"
                      type="danger"
                      @click="openDeleteModal(row)"
                    >
                      {{ t('adminComments.actions.deletePunish') }}
                    </el-button>
                    <el-button link size="small" type="danger" @click="openBatchCleanup(row.client_ip, null)">
                      {{ t('adminComments.actions.cleanIp') }}
                    </el-button>
                    <el-button link size="small" type="danger" @click="openBatchCleanup('', row.author_id)">
                      {{ t('adminComments.actions.cleanUser') }}
                    </el-button>
                  </div>
                </template>
              </el-table-column>
            </el-table>
          </div>

          <div class="pager">
            <el-pagination
              v-model:current-page="allPage"
              v-model:page-size="allPageSize"
              :page-sizes="PAGE_SIZES"
              :total="allTotal"
              layout="total, sizes, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>

        <!-- Tab 3: Discussion Channels -->
        <el-tab-pane name="channels" lazy>
          <template #label>
            <span class="tab-label">{{ t('adminComments.tabs.channels') }}</span>
          </template>
          <AdminDiscussionChannelsTab @changed="fetchSummary" />
        </el-tab-pane>

        <!-- Tab 4: Sensitive Words & User Mutes -->
        <el-tab-pane name="wordsAndMutes" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminComments.tabs.wordsAndMutes') }}
              <el-badge v-if="mutedBadge > 0" :value="mutedBadge" type="warning" class="tab-badge" />
            </span>
          </template>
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
                    class="filter-search-sm"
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
                      <el-button
                        size="small"
                        text
                        type="danger"
                        :icon="Delete"
                        :title="t('common.actions.delete')"
                        :aria-label="t('common.actions.delete')"
                        @click="handleDeleteWord(row)"
                      />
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
                      <div>
                        <router-link :to="'/admin/users/' + row.user_id" class="link small-link">
                          {{ t('adminComments.mutes.viewUser') }}
                        </router-link>
                      </div>
                    </template>
                  </el-table-column>
                  <el-table-column :label="t('adminComments.mutes.until')" width="150">
                    <template #default="{ row }">
                      <span class="tabular-nums text-xs">
                        {{ isPermanentUntil(row.comment_muted_until) ? t('adminComments.mutes.permanent') : formatDateTime(row.comment_muted_until) }}
                      </span>
                    </template>
                  </el-table-column>
                  <el-table-column
                    prop="comment_mute_reason"
                    :label="t('adminComments.mutes.reason')"
                    min-width="120"
                    show-overflow-tooltip
                  />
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

        <!-- Tab 5: Risk & Policy Config -->
        <el-tab-pane name="config" lazy>
          <template #label>
            <span class="tab-label">{{ t('adminComments.tabs.config') }}</span>
          </template>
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

    <AdminCommentDetailDrawer
      v-model="drawerVisible"
      :comment-id="drawerCommentId"
      :comment-config-enabled="commentsEnabled"
      @updated="refreshAfterDrawer"
    />

    <!-- Single comment: delete + mute + points penalty -->
    <el-dialog v-model="modDialogVisible" :title="t('adminComments.moderate.title')" width="480px">
      <el-form v-if="modTarget" label-position="top">
        <div class="quote-box">
          <strong>{{ modTarget.author_nickname }} (@{{ modTarget.author_username }})</strong>
          <div class="quote-content">{{ modTarget.content_excerpt }}</div>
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
          <el-input-number v-model="modForm.penalty_points" :min="0" :max="10000" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="modDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="modSubmitting" @click="handleModerateDelete">
          {{ t('adminComments.moderate.confirmDelete') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Batch moderate (approve / delete selected) -->
    <el-dialog
      v-model="batchDialog.visible"
      :title="batchDialog.action === 'approve' ? t('adminComments.batchModerate.approveTitle') : t('adminComments.batchModerate.deleteTitle')"
      width="480px"
    >
      <p class="dialog-hint">
        {{
          batchDialog.action === 'approve'
            ? t('adminComments.batchModerate.approveHint', { count: batchIds.length })
            : t('adminComments.batchModerate.deleteHint', { count: batchIds.length })
        }}
      </p>
      <el-form label-position="top">
        <el-form-item
          :label="batchDialog.action === 'approve' ? t('adminComments.batchModerate.approveReason') : t('adminComments.batchModerate.deleteReason')"
        >
          <el-input
            v-model="batchDialog.reason"
            type="textarea"
            :rows="3"
            :placeholder="
              batchDialog.action === 'approve'
                ? t('adminComments.batchModerate.approveReasonPlaceholder')
                : t('adminComments.batchModerate.deleteReasonPlaceholder')
            "
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="batchDialog.visible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button
          :type="batchDialog.action === 'approve' ? 'success' : 'danger'"
          :loading="batchDialog.submitting"
          @click="submitBatchModerate"
        >
          {{ t('adminComments.batchModerate.confirm') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Edit comment body (full text loaded from the detail endpoint) -->
    <el-dialog v-model="editVisible" :title="t('adminComments.edit.title')" width="560px">
      <div v-loading="editLoading">
        <el-form label-position="top">
          <el-form-item :label="t('adminComments.edit.content')">
            <el-input
              v-model="editForm.content_md"
              type="textarea"
              :rows="8"
              :placeholder="t('adminComments.edit.contentPlaceholder')"
            />
          </el-form-item>
          <el-checkbox v-model="editForm.contains_spoiler">
            {{ t('adminComments.edit.spoiler') }}
          </el-checkbox>
        </el-form>
      </div>
      <template #footer>
        <el-button @click="editVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="editSubmitting" @click="submitEdit">
          {{ t('adminComments.edit.submit') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Batch cleanup by IP / user -->
    <el-dialog v-model="batchCleanupVisible" :title="t('adminComments.batch.title')" width="460px">
      <el-form label-position="top">
        <el-form-item :label="t('adminComments.batch.clientIp')">
          <el-input
            v-model="batchCleanupForm.client_ip"
            :placeholder="t('adminComments.batch.clientIpPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('adminComments.batch.authorId')">
          <el-input-number v-model="batchCleanupForm.author_id" :min="1" :controls="false" class="w-full" />
        </el-form-item>
        <el-form-item :label="t('adminComments.batch.hours')">
          <el-input-number v-model="batchCleanupForm.hours" :min="1" :max="8760" />
        </el-form-item>
        <el-form-item :label="t('adminComments.batch.reason')">
          <el-input v-model="batchCleanupForm.reason" :placeholder="t('adminComments.batch.reasonPlaceholder')" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="batchCleanupVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="batchCleanupSubmitting" @click="handleBatchCleanupSubmit">
          {{ t('adminComments.batch.confirm') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- Batch add sensitive words -->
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

    <!-- Mute user -->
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
            :placeholder="t('adminComments.mutes.searchUser')"
            class="w-full"
          >
            <el-option
              v-for="u in userOptions"
              :key="u.id"
              :label="u.nickname + ' (@' + u.username + ')'"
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
.top-bar {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
  flex-wrap: wrap;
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
.kpi-bar {
  padding: var(--space-4) var(--space-5);
  margin-bottom: var(--space-4);
}
.kpi-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-2);
}
.kpi-caption {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.kpi-grid {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: var(--space-3);
}
.kpi-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--space-1);
  padding: var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  color: inherit;
  cursor: pointer;
  text-align: left;
  transition: border-color var(--duration-fast) var(--ease-standard), background var(--duration-fast) var(--ease-standard);
}
.kpi-card:hover {
  border-color: var(--brand-primary);
  background: var(--bg-hover);
}
.kpi-card:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}
.kpi-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.kpi-value {
  font-size: var(--fs-xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.kpi-mode {
  font-size: var(--fs-base);
}
.board-card {
  padding: var(--space-3) var(--space-5) var(--space-5);
}
.tab-label {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}
.tab-badge {
  margin-top: -2px;
}
.filter-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  margin-bottom: var(--space-3);
}
.filter-left {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.filter-search {
  width: 210px;
}
.filter-search-sm {
  width: 150px;
}
.filter-ip {
  width: 145px;
}
.filter-select {
  width: 140px;
}
.filter-id {
  width: 120px;
}
.hint {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.bulk-bar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  padding: var(--space-2) var(--space-3);
  margin-bottom: var(--space-3);
  border: 1px dashed var(--border-default);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
}
.bulk-count {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}
.bulk-hint {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-semibold);
}
.small-link {
  font-size: var(--fs-xs);
  font-weight: var(--fw-regular);
}
.sub-id {
  margin-left: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.sub-line {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  margin-top: var(--space-1);
}
.content-preview {
  font-size: var(--fs-sm);
  line-height: var(--lh-normal);
  white-space: pre-wrap;
  max-height: 110px;
  overflow: auto;
}
.content-preview.spoiler {
  color: var(--text-tertiary);
  font-style: italic;
}
.rule-tags {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
  margin-top: var(--space-1);
}
.reports-box {
  margin-top: var(--space-1);
  padding-top: var(--space-1);
  border-top: 1px dashed var(--border-default);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.report-line {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  font-size: var(--fs-xs);
}
.row-actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
  justify-content: flex-end;
}
.pager {
  padding-top: var(--space-3);
  display: flex;
  justify-content: flex-end;
}
.split-2 {
  display: grid;
  grid-template-columns: 1.25fr 1fr;
  gap: var(--space-4);
}
.panel-box {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
}
.panel-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  margin-bottom: var(--space-2);
}
.panel-head h3 {
  margin: 0;
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
}
.panel-desc {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.cluster {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.config-wrap {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.enable-banner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}
.enable-title {
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
}
.enable-hint {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  margin-top: var(--space-1);
}
.section-block {
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
}
.section-block h3 {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
}
.mode-radios {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--space-2);
}
.grid-2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-3);
}
.grid-3 {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-2) var(--space-4);
}
.switches-row {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin-top: var(--space-2);
}
.quote-box {
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  margin-bottom: var(--space-3);
  max-height: 120px;
  overflow: auto;
}
.quote-content {
  margin-top: var(--space-1);
  white-space: pre-wrap;
}
.dialog-hint {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: var(--lh-relaxed);
}
@media (max-width: 1023.98px) {
  .split-2,
  .grid-3 {
    grid-template-columns: 1fr;
  }
  .kpi-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 767.98px) {
  .grid-2,
  .kpi-grid {
    grid-template-columns: 1fr;
  }
  .filter-search,
  .filter-ip,
  .filter-select,
  .filter-id {
    width: 100%;
  }
}
</style>
