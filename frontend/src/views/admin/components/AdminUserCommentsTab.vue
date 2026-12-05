<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Refresh } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminCommentItem,
  type CommentStatus,
  type CommentTargetType,
} from '@/api/client'
import AdminCommentDetailDrawer from './AdminCommentDetailDrawer.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import {
  commentTargetDisplayName,
  commentTargetHref,
} from '@/utils/commentTargets'
import { formatDateTime } from '@/i18n/datetime'

const props = withDefaults(
  defineProps<{
    userId: number
    userName?: string
    isMuted?: boolean
    mutedUntil?: string | null
    muteReason?: string
  }>(),
  { userName: '', isMuted: false, mutedUntil: null, muteReason: '' },
)

const emit = defineEmits<{ (e: 'mute-changed'): void }>()
const { t } = useI18n()

const PAGE_SIZES = [20, 50, 100]

const loading = ref(false)
const loadFailed = ref(false)
const items = ref<AdminCommentItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const statusFilter = ref<CommentStatus | ''>('')
const targetFilter = ref<CommentTargetType | ''>('')
const commentConfigEnabled = ref(true)

const drawerVisible = ref(false)
const drawerCommentId = ref<number | null>(null)

const muteVisible = ref(false)
const muteSubmitting = ref(false)
const muteForm = reactive({
  duration: '24h' as '24h' | '168h' | '720h' | 'permanent',
  reason: '',
})

const cleanupVisible = ref(false)
const cleanupSubmitting = ref(false)
const cleanupForm = reactive({ hours: 24, reason: '' })

const deleteVisible = ref(false)
const deleteSubmitting = ref(false)
const deleteTarget = ref<AdminCommentItem | null>(null)
const deleteForm = reactive({
  reason: '',
  mute_option: 'none' as 'none' | '24h' | '168h' | '720h' | 'permanent',
  penalty_points: 0,
})

const statuses: CommentStatus[] = [
  'published',
  'pending_review',
  'hidden_by_reports',
  'deleted_by_author',
  'deleted_by_admin',
]

const mutedPermanently = computed(() => {
  if (!props.mutedUntil) return false
  return new Date(props.mutedUntil).getUTCFullYear() >= 9000
})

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

async function loadComments() {
  loading.value = true
  loadFailed.value = false
  try {
    const { data, error } = await api.GET('/api/v1/admin/comments', {
      params: {
        query: {
          author_id: props.userId,
          status: statusFilter.value || undefined,
          target_type: targetFilter.value || undefined,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (error || !data) {
      loadFailed.value = true
      ElMessage.error(extractApiError(error, 'adminUsers.detail.comments.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
  } finally {
    loading.value = false
  }
}

async function loadCommentConfig() {
  const { data } = await api.GET('/api/v1/admin/comments/config')
  if (data) commentConfigEnabled.value = data.enabled
}

onMounted(() => {
  void loadComments()
  void loadCommentConfig()
})

function applyFilter() {
  if (page.value === 1) void loadComments()
  else page.value = 1
}

watch([statusFilter, targetFilter], applyFilter)
watch(page, loadComments)
watch(pageSize, () => {
  if (page.value === 1) void loadComments()
  else page.value = 1
})

function openDetail(row: AdminCommentItem) {
  drawerCommentId.value = row.id
  drawerVisible.value = true
}

async function refreshAll() {
  await loadComments()
}

async function handleDrawerUpdated() {
  await loadComments()
  // the drawer can mute or penalise the author; refresh the parent's user 360 state
  emit('mute-changed')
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
  await refreshAll()
}

function openDelete(row: AdminCommentItem) {
  deleteTarget.value = row
  deleteForm.reason = ''
  deleteForm.mute_option = 'none'
  deleteForm.penalty_points = 0
  deleteVisible.value = true
}

async function submitDelete() {
  if (!deleteTarget.value) return
  const reason = deleteForm.reason.trim()
  if (!reason) {
    ElMessage.warning(t('adminComments.moderate.reasonRequired'))
    return
  }
  deleteSubmitting.value = true
  try {
    const muteHours =
      deleteForm.mute_option === '24h'
        ? 24
        : deleteForm.mute_option === '168h'
          ? 168
          : deleteForm.mute_option === '720h'
            ? 720
            : null
    const { error } = await api.POST('/api/v1/admin/comments/{id}/moderate', {
      params: { path: { id: deleteTarget.value.id } },
      body: {
        action: 'delete',
        reason,
        mute_hours: muteHours,
        permanent_mute: deleteForm.mute_option === 'permanent',
        penalty_points: Math.max(0, Math.round(deleteForm.penalty_points)),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    deleteVisible.value = false
    ElMessage.success(t('adminComments.messages.deleted'))
    await refreshAll()
    emit('mute-changed')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    deleteSubmitting.value = false
  }
}

function openMuteDialog() {
  muteForm.duration = '24h'
  muteForm.reason = ''
  muteVisible.value = true
}

async function submitMute() {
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
        user_id: props.userId,
        hours,
        permanent: muteForm.duration === 'permanent',
        reason: muteForm.reason.trim(),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    muteVisible.value = false
    ElMessage.success(t('adminUsers.detail.comments.muteSuccess'))
    emit('mute-changed')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    muteSubmitting.value = false
  }
}

async function handleUnmute() {
  try {
    await ElMessageBox.confirm(
      t('adminUsers.detail.comments.unmuteConfirm', { name: props.userName || '#' + props.userId }),
      t('adminComments.mutes.unmuteTitle'),
      { type: 'warning' },
    )
    const { error } = await api.POST('/api/v1/admin/comments/mutes/{user_id}/unmute', {
      params: { path: { user_id: props.userId } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminUsers.detail.comments.unmuted'))
    emit('mute-changed')
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
    }
  }
}

function openCleanup() {
  cleanupForm.hours = 24
  cleanupForm.reason = ''
  cleanupVisible.value = true
}

async function submitCleanup() {
  const reason = cleanupForm.reason.trim()
  if (!reason) {
    ElMessage.warning(t('adminUsers.detail.comments.cleanupReasonRequired'))
    return
  }
  cleanupSubmitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/comments/batch-delete', {
      body: {
        author_id: props.userId,
        hours: Math.max(1, Math.round(cleanupForm.hours)),
        reason,
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminUsers.detail.comments.cleanupSuccess', { count: data.deleted_count }))
    cleanupVisible.value = false
    await refreshAll()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    cleanupSubmitting.value = false
  }
}
</script>

<template>
  <div class="user-comments">
    <div class="mute-bar" :class="isMuted ? 'is-muted' : 'is-open'">
      <div class="mute-main">
        <span class="mute-title">
          <el-tag size="small" :type="isMuted ? 'danger' : 'success'" effect="plain">
            {{ isMuted ? t('adminUsers.detail.comments.muted') : t('adminUsers.detail.comments.notMuted') }}
          </el-tag>
        </span>
        <span v-if="isMuted" class="muted-line">
          {{ mutedPermanently ? t('adminUsers.detail.comments.permanent') : t('adminUsers.detail.comments.mutedUntil', { time: formatDateTime(mutedUntil) }) }}
          · {{ t('adminUsers.detail.comments.mutedReason', { reason: muteReason || t('adminUsers.detail.comments.noReason') }) }}
        </span>
      </div>
      <div class="mute-actions">
        <el-button v-if="isMuted" size="small" type="success" plain @click="handleUnmute">
          {{ t('adminUsers.detail.comments.unmute') }}
        </el-button>
        <el-button v-else size="small" type="warning" plain @click="openMuteDialog">
          {{ t('adminUsers.detail.comments.quickMute') }}
        </el-button>
        <el-button size="small" type="danger" plain @click="openCleanup">
          {{ t('adminUsers.detail.comments.cleanup') }}
        </el-button>
      </div>
    </div>

    <div class="filter-bar">
      <el-select
        v-model="statusFilter"
        size="small"
        clearable
        :placeholder="t('adminUsers.detail.comments.statusFilter')"
        class="filter-select"
      >
        <el-option v-for="st in statuses" :key="st" :value="st" :label="t(`adminComments.statuses.${st}`)" />
      </el-select>
      <el-select
        v-model="targetFilter"
        size="small"
        clearable
        :placeholder="t('adminUsers.detail.comments.targetFilter')"
        class="filter-select"
      >
        <el-option value="problem" :label="t('adminComments.targets.problem')" />
        <el-option value="contest" :label="t('adminComments.targets.contest')" />
        <el-option value="global" :label="t('adminComments.targets.global')" />
      </el-select>
      <el-button size="small" :icon="Refresh" @click="loadComments">
        {{ t('common.actions.refresh') }}
      </el-button>
      <span class="muted total-hint">{{ total }}</span>
    </div>

    <EmptyState
      v-if="loadFailed && !loading && items.length === 0"
      variant="error"
      :title="t('adminUsers.detail.comments.loadFailed')"
      @retry="loadComments"
    />

    <div v-else class="scroll-x">
      <el-table
        v-loading="loading"
        :data="items"
        :empty-text="t('adminUsers.detail.comments.empty')"
        class="w-full"
        size="small"
      >
        <el-table-column :label="t('adminComments.columns.content')" min-width="280">
          <template #default="{ row }">
            <div v-if="row.contains_spoiler" class="muted">{{ t('adminComments.columns.spoilerHint') }}</div>
            <div v-else class="content-preview">{{ row.content_excerpt }}</div>
            <div v-if="row.parent_excerpt" class="muted parent-line">{{ row.parent_excerpt }}</div>
            <div v-if="row.matched_rules.length > 0" class="tag-row">
              <el-tag v-for="rule in row.matched_rules" :key="rule" size="small" type="warning" effect="plain">
                {{ rule }}
              </el-tag>
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminUsers.detail.comments.columns.target')" min-width="160">
          <template #default="{ row }">
            <router-link :to="commentTargetHref(targetRef(row))" class="link">
              {{ targetLabel(row) }}
            </router-link>
            <div class="muted mono">#{{ row.id }}</div>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.columns.status')" width="110">
          <template #default="{ row }">
            <el-tag size="small" :type="statusTagType(row.status)" effect="plain">
              {{ t(`adminComments.statuses.${row.status}`) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.drawer.ip')" width="130">
          <template #default="{ row }"><span class="mono">{{ row.client_ip || '—' }}</span></template>
        </el-table-column>
        <el-table-column :label="t('adminUsers.detail.comments.columns.stats')" width="130" align="right">
          <template #default="{ row }">
            <span class="tabular-nums">{{ row.like_count }} / {{ row.reply_count }} / {{ row.report_count }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('common.fields.time')" width="156">
          <template #default="{ row }">
            <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminUsers.detail.comments.columns.actions')" width="170" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button link size="small" @click="openDetail(row)">
                {{ t('adminUsers.detail.comments.actions.detail') }}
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
              <el-button
                v-if="row.status !== 'deleted_by_admin'"
                link
                size="small"
                type="danger"
                @click="openDelete(row)"
              >
                {{ t('adminUsers.detail.comments.actions.delete') }}
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <div class="pager">
      <el-pagination
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :page-sizes="PAGE_SIZES"
        :total="total"
        layout="total, sizes, prev, pager, next"
        background
      />
    </div>

    <AdminCommentDetailDrawer
      v-model="drawerVisible"
      :comment-id="drawerCommentId"
      :comment-config-enabled="commentConfigEnabled"
      @updated="handleDrawerUpdated"
    />

    <el-dialog v-model="deleteVisible" :title="t('adminComments.moderate.title')" width="480px">
      <el-form v-if="deleteTarget" label-position="top">
        <div class="quote-box">{{ deleteTarget.content_excerpt }}</div>
        <el-form-item :label="t('adminComments.moderate.reason')">
          <el-input v-model="deleteForm.reason" :placeholder="t('adminComments.moderate.reasonPlaceholder')" />
        </el-form-item>
        <el-form-item :label="t('adminComments.moderate.mute')">
          <el-select v-model="deleteForm.mute_option" class="w-full">
            <el-option value="none" :label="t('adminComments.moderate.muteOptions.none')" />
            <el-option value="24h" :label="t('adminComments.moderate.muteOptions.d1')" />
            <el-option value="168h" :label="t('adminComments.moderate.muteOptions.d7')" />
            <el-option value="720h" :label="t('adminComments.moderate.muteOptions.d30')" />
            <el-option value="permanent" :label="t('adminComments.moderate.muteOptions.permanent')" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminComments.moderate.penaltyPoints')">
          <el-input-number v-model="deleteForm.penalty_points" :min="0" :max="10000" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="deleteVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="deleteSubmitting" @click="submitDelete">
          {{ t('adminComments.moderate.confirmDelete') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="muteVisible" :title="t('adminUsers.detail.comments.muteTitle')" width="440px">
      <el-form label-position="top">
        <el-form-item :label="t('adminUsers.detail.comments.muteDuration')">
          <el-select v-model="muteForm.duration" class="w-full">
            <el-option value="24h" :label="t('adminComments.moderate.muteOptions.d1')" />
            <el-option value="168h" :label="t('adminComments.moderate.muteOptions.d7')" />
            <el-option value="720h" :label="t('adminComments.moderate.muteOptions.d30')" />
            <el-option value="permanent" :label="t('adminComments.moderate.muteOptions.permanent')" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminUsers.detail.comments.muteReason')">
          <el-input v-model="muteForm.reason" :placeholder="t('adminUsers.detail.comments.muteReasonPlaceholder')" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="muteVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="warning" :loading="muteSubmitting" @click="submitMute">
          {{ t('adminUsers.detail.comments.muteConfirm') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="cleanupVisible" :title="t('adminUsers.detail.comments.cleanupTitle')" width="440px">
      <el-form label-position="top">
        <el-form-item :label="t('adminUsers.detail.comments.cleanupHours')">
          <el-input-number v-model="cleanupForm.hours" :min="1" :max="8760" />
        </el-form-item>
        <el-form-item :label="t('adminUsers.detail.comments.cleanupReason')">
          <el-input
            v-model="cleanupForm.reason"
            :placeholder="t('adminUsers.detail.comments.cleanupReasonPlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="cleanupVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="cleanupSubmitting" @click="submitCleanup">
          {{ t('adminUsers.detail.comments.cleanupConfirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.user-comments {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.mute-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
}
.mute-main {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  min-width: 0;
}
.muted-line {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.mute-actions {
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.filter-bar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.filter-select {
  width: 140px;
}
.total-hint {
  margin-left: auto;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.content-preview {
  font-size: var(--fs-sm);
  line-height: var(--lh-normal);
  white-space: pre-wrap;
  max-height: 96px;
  overflow: auto;
}
.parent-line {
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
}
.muted {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.tag-row {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
  margin-top: var(--space-1);
}
.row-actions {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
  justify-content: flex-end;
}
.link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-semibold);
}
.pager {
  display: flex;
  justify-content: flex-end;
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
  white-space: pre-wrap;
}
</style>
