<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type AdminCommentDetail, type CommentReportItem } from '@/api/client'
import MarkdownView from '@/components/MarkdownView.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { commentTargetDisplayName, commentTargetHref } from '@/utils/commentTargets'
import { formatDateTime, formatNumber } from '@/i18n/datetime'

const props = withDefaults(
  defineProps<{
    modelValue: boolean
    commentId: number | null
    /** 全站评论区开关：关闭时禁止在抽屉内编辑正文 */
    commentConfigEnabled?: boolean
  }>(),
  { commentConfigEnabled: true },
)

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'updated'): void
}>()

const { t } = useI18n()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value),
})

const loading = ref(false)
const detail = ref<AdminCommentDetail | null>(null)
const loadError = ref('')
const notFound = ref(false)

const deleteVisible = ref(false)
const deleteSubmitting = ref(false)
const deleteForm = reactive({
  reason: '',
  mute_option: 'none' as 'none' | '24h' | '168h' | '720h' | 'permanent',
  penalty_points: 0,
})

const muteVisible = ref(false)
const muteSubmitting = ref(false)
const muteForm = reactive({
  duration: '24h' as '24h' | '168h' | '720h' | 'permanent',
  reason: '',
})

const pinSubmitting = ref(false)
const approveSubmitting = ref(false)

const editVisible = ref(false)
const editSubmitting = ref(false)
const editForm = reactive({ content_md: '', contains_spoiler: false })

const canPin = computed(
  () => !!detail.value && detail.value.root_id == null && detail.value.status === 'published',
)

function apiErrorCode(err: unknown): string {
  const e = err as { error?: { code?: string } } | null
  return e?.error?.code ?? ''
}

async function loadDetail() {
  const id = props.commentId
  if (!id) return
  loading.value = true
  loadError.value = ''
  notFound.value = false
  try {
    const { data, error } = await api.GET('/api/v1/admin/comments/{id}', {
      params: { path: { id } },
    })
    if (error || !data) {
      if (apiErrorCode(error) === 'not_found') {
        notFound.value = true
        detail.value = null
        return
      }
      loadError.value = error ? extractApiError(error, 'adminComments.drawer.loadFailed') : ''
      detail.value = null
      return
    }
    detail.value = data
  } finally {
    loading.value = false
  }
}

watch(
  () => [props.modelValue, props.commentId] as const,
  ([open]) => {
    if (open) void loadDetail()
  },
  { immediate: true },
)

function translate(key: string, named?: Record<string, unknown>): string {
  return named ? t(key, named) : t(key)
}

function targetLabel(item: AdminCommentDetail): string {
  return commentTargetDisplayName(
    {
      targetType: item.target_type,
      targetId: item.target_id,
      targetTitle: item.target_title,
      targetSlug: item.target_slug,
      targetAccessible: true,
    },
    translate,
    item.target_type === 'global' ? item.target_title : null,
  )
}

function targetHref(item: AdminCommentDetail): string {
  return commentTargetHref({
    targetType: item.target_type,
    targetId: item.target_id,
    targetTitle: item.target_title,
    targetSlug: item.target_slug,
  })
}

function reportStatusTagType(status: CommentReportItem['status']): 'success' | 'warning' | 'info' {
  if (status === 'resolved') return 'success'
  if (status === 'dismissed') return 'info'
  return 'warning'
}

async function submitApprove() {
  if (!detail.value) return
  approveSubmitting.value = true
  try {
    const { error } = await api.POST('/api/v1/admin/comments/{id}/moderate', {
      params: { path: { id: detail.value.id } },
      body: { action: 'approve', reason: '', permanent_mute: false, penalty_points: 0 },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t('adminComments.drawer.messages.approved'))
    emit('updated')
    await loadDetail()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    approveSubmitting.value = false
  }
}

function openDeleteDialog() {
  deleteForm.reason = ''
  deleteForm.mute_option = 'none'
  deleteForm.penalty_points = 0
  deleteVisible.value = true
}

async function submitDelete() {
  if (!detail.value) return
  const reason = deleteForm.reason.trim()
  if (!reason) {
    ElMessage.warning(t('adminComments.drawer.deleteDialog.reasonRequired'))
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
      params: { path: { id: detail.value.id } },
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
    ElMessage.success(t('adminComments.drawer.messages.deleted'))
    emit('updated')
    await loadDetail()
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
  if (!detail.value) return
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
        user_id: detail.value.author_id,
        hours,
        permanent: muteForm.duration === 'permanent',
        reason: muteForm.reason.trim(),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    muteVisible.value = false
    ElMessage.success(t('adminComments.drawer.messages.muted'))
    emit('updated')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    muteSubmitting.value = false
  }
}

function openEditDialog() {
  if (!props.commentConfigEnabled) {
    ElMessage.warning(t('adminComments.edit.closed'))
    return
  }
  if (!detail.value) return
  editForm.content_md = detail.value.content_md
  editForm.contains_spoiler = detail.value.contains_spoiler
  editVisible.value = true
}

async function submitEdit() {
  if (!detail.value) return
  if (!editForm.content_md.trim()) {
    ElMessage.warning(t('adminComments.edit.empty'))
    return
  }
  editSubmitting.value = true
  try {
    const { error } = await api.PATCH('/api/v1/comments/{id}', {
      params: { path: { id: detail.value.id } },
      body: {
        content_md: editForm.content_md,
        contains_spoiler: editForm.contains_spoiler,
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    editVisible.value = false
    ElMessage.success(t('adminComments.edit.success'))
    emit('updated')
    await loadDetail()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    editSubmitting.value = false
  }
}

async function togglePin() {
  if (!detail.value) return
  pinSubmitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/comments/{id}/pin', {
      params: { path: { id: detail.value.id } },
      body: { pinned: !detail.value.is_pinned },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(
      t(data.is_pinned ? 'adminComments.drawer.messages.pinned' : 'adminComments.drawer.messages.unpinned'),
    )
    emit('updated')
    await loadDetail()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    pinSubmitting.value = false
  }
}
</script>

<template>
  <el-drawer v-model="visible" :title="t('adminComments.drawer.title')" size="620px">
    <div v-loading="loading" class="drawer-body">
      <div v-if="notFound" class="state-wrap">
        <EmptyState
          variant="error"
          :title="t('adminComments.drawer.notFoundTitle')"
          :description="t('adminComments.drawer.notFoundDesc')"
        />
      </div>
      <EmptyState
        v-else-if="!loading && loadError"
        variant="error"
        :title="t('adminComments.drawer.loadFailed')"
        :description="loadError"
        @retry="loadDetail"
      />
      <template v-else-if="detail">
        <section class="block">
          <div class="block-head">
            <h3 class="block-title">{{ t('adminComments.drawer.content') }}</h3>
            <div class="tag-row">
              <el-tag v-if="detail.is_pinned" size="small" type="warning" effect="plain">
                {{ t('adminComments.actions.pin') }}
              </el-tag>
              <el-tag v-if="detail.contains_spoiler" size="small" type="info" effect="plain">
                {{ t('adminComments.columns.spoilerHint') }}
              </el-tag>
            </div>
          </div>
          <MarkdownView :content="detail.content_md" comment-mode />
        </section>

        <section class="block">
          <h3 class="block-title">{{ t('adminComments.drawer.context') }}</h3>
          <dl class="meta-grid">
            <dt>{{ t('adminComments.drawer.floorTopic') }}</dt>
            <dd>{{ detail.root_id == null ? t('adminComments.drawer.floorTopic') : t('adminComments.drawer.floorReply') }}</dd>
            <dt>{{ t('adminComments.drawer.target') }}</dt>
            <dd>
              <router-link :to="targetHref(detail)" class="link">{{ targetLabel(detail) }}</router-link>
            </dd>
            <dt>{{ t('adminComments.drawer.parent') }}</dt>
            <dd class="quote">{{ detail.parent_excerpt || t('adminComments.drawer.noParent') }}</dd>
          </dl>
        </section>

        <section class="block">
          <h3 class="block-title">{{ t('adminComments.drawer.author') }}</h3>
          <div class="author-row">
            <UserAvatar :username="detail.author_username" :name="detail.author_nickname" size="md" />
            <div class="author-main">
              <div class="author-name">{{ detail.author_nickname }}</div>
              <div class="muted">@{{ detail.author_username }}</div>
            </div>
            <el-tag size="small" effect="plain">{{ t(`common.role.${detail.author_role}`) }}</el-tag>
            <router-link :to="`/admin/users/${detail.author_id}`" class="link">
              {{ t('adminComments.drawer.viewUser') }}
            </router-link>
          </div>
        </section>

        <section class="block">
          <h3 class="block-title">{{ t('adminComments.drawer.risk') }}</h3>
          <dl class="meta-grid">
            <dt>{{ t('adminComments.drawer.ip') }}</dt>
            <dd class="mono">{{ detail.client_ip || '—' }}</dd>
            <dt>{{ t('adminComments.drawer.matchedRules') }}</dt>
            <dd>
              <div v-if="detail.matched_rules.length > 0" class="tag-row">
                <el-tag v-for="rule in detail.matched_rules" :key="rule" size="small" type="warning" effect="plain">
                  {{ rule }}
                </el-tag>
              </div>
              <span v-else class="muted">{{ t('adminComments.drawer.noMatchedRules') }}</span>
            </dd>
            <dt>{{ t('adminComments.drawer.created') }}</dt>
            <dd class="tabular-nums">{{ formatDateTime(detail.created_at) }}</dd>
            <dt>{{ t('adminComments.drawer.edited') }}</dt>
            <dd class="tabular-nums">{{ detail.edited_at ? formatDateTime(detail.edited_at) : '—' }}</dd>
          </dl>
          <p class="muted stats-line">
            {{
              t('adminComments.drawer.stats', {
                likes: formatNumber(detail.like_count),
                replies: formatNumber(detail.reply_count),
                reports: formatNumber(detail.report_count),
              })
            }}
          </p>
        </section>

        <section class="block">
          <h3 class="block-title">{{ t('adminComments.drawer.moderation') }}</h3>
          <dl v-if="detail.moderation_reason || detail.moderated_at" class="meta-grid">
            <dt>{{ t('adminComments.drawer.moderationReason') }}</dt>
            <dd>{{ detail.moderation_reason || '—' }}</dd>
            <dt>{{ t('adminComments.drawer.moderatedBy') }}</dt>
            <dd>{{ detail.moderated_by_nickname || '—' }}</dd>
            <dt>{{ t('adminComments.drawer.moderatedAt') }}</dt>
            <dd class="tabular-nums">{{ detail.moderated_at ? formatDateTime(detail.moderated_at) : '—' }}</dd>
          </dl>
          <p v-else class="muted">{{ t('adminComments.drawer.moderationEmpty') }}</p>
        </section>

        <section class="block">
          <h3 class="block-title">{{ t('adminComments.drawer.reports') }}</h3>
          <p v-if="detail.reports.length === 0" class="muted">{{ t('adminComments.drawer.reportsEmpty') }}</p>
          <ul v-else class="report-list">
            <li v-for="rep in detail.reports" :key="rep.id" class="report-item">
              <div class="report-head">
                <el-tag size="small" type="danger" effect="plain">
                  {{ t(`comments.report.reasons.${rep.reason}`) }}
                </el-tag>
                <el-tag size="small" :type="reportStatusTagType(rep.status)" effect="plain">
                  {{ t(`adminComments.reportStatuses.${rep.status}`) }}
                </el-tag>
                <span class="muted">
                  {{ t('adminComments.drawer.reportBy') }}: @{{ rep.reporter_username }} ({{ rep.reporter_nickname }})
                </span>
                <span class="muted tabular-nums">{{ formatDateTime(rep.created_at) }}</span>
              </div>
              <p v-if="rep.detail" class="report-detail">{{ rep.detail }}</p>
              <div v-if="rep.status !== 'open'" class="report-handled">
                <span v-if="rep.handled_by" class="muted">
                  {{ t('adminComments.drawer.handledBy') }}:
                  <router-link :to="`/admin/users/${rep.handled_by}`" class="link">#{{ rep.handled_by }}</router-link>
                </span>
                <span v-if="rep.handled_at" class="muted tabular-nums">
                  {{ t('adminComments.drawer.handledAt') }}: {{ formatDateTime(rep.handled_at) }}
                </span>
                <span v-if="rep.handled_note" class="muted">
                  {{ t('adminComments.drawer.handledNote') }}: {{ rep.handled_note }}
                </span>
              </div>
            </li>
          </ul>
        </section>
      </template>
    </div>

    <template v-if="detail && !notFound" #footer>
      <div class="drawer-footer">
        <el-button type="success" plain :loading="approveSubmitting" @click="submitApprove">
          {{ t('adminComments.actions.approve') }}
        </el-button>
        <el-button type="danger" plain @click="openDeleteDialog">
          {{ t('adminComments.actions.deletePunish') }}
        </el-button>
        <el-button type="warning" plain @click="openMuteDialog">
          {{ t('adminComments.drawer.muteDialog.title') }}
        </el-button>
        <el-button :disabled="!commentConfigEnabled" @click="openEditDialog">
          {{ t('adminComments.edit.title') }}
        </el-button>
        <el-button v-if="canPin" :loading="pinSubmitting" @click="togglePin">
          {{ detail.is_pinned ? t('adminComments.actions.unpin') : t('adminComments.actions.pin') }}
        </el-button>
        <el-button text @click="visible = false">{{ t('adminComments.drawer.close') }}</el-button>
      </div>
    </template>
  </el-drawer>

  <el-dialog v-model="deleteVisible" :title="t('adminComments.drawer.deleteDialog.title')" width="480px">
    <el-form label-position="top">
      <el-form-item :label="t('adminComments.drawer.deleteDialog.reason')">
        <el-input
          v-model="deleteForm.reason"
          type="textarea"
          :rows="3"
          :placeholder="t('adminComments.drawer.deleteDialog.reasonPlaceholder')"
        />
      </el-form-item>
      <el-form-item :label="t('adminComments.drawer.deleteDialog.mute')">
        <el-select v-model="deleteForm.mute_option" class="w-full">
          <el-option value="none" :label="t('adminComments.moderate.muteOptions.none')" />
          <el-option value="24h" :label="t('adminComments.moderate.muteOptions.d1')" />
          <el-option value="168h" :label="t('adminComments.moderate.muteOptions.d7')" />
          <el-option value="720h" :label="t('adminComments.moderate.muteOptions.d30')" />
          <el-option value="permanent" :label="t('adminComments.moderate.muteOptions.permanent')" />
        </el-select>
      </el-form-item>
      <el-form-item :label="t('adminComments.drawer.deleteDialog.penalty')">
        <el-input-number v-model="deleteForm.penalty_points" :min="0" :max="10000" />
      </el-form-item>
    </el-form>
    <template #footer>
      <el-button @click="deleteVisible = false">{{ t('common.actions.cancel') }}</el-button>
      <el-button type="danger" :loading="deleteSubmitting" @click="submitDelete">
        {{ t('adminComments.drawer.deleteDialog.confirm') }}
      </el-button>
    </template>
  </el-dialog>

  <el-dialog v-model="editVisible" :title="t('adminComments.edit.title')" width="560px">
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
    <template #footer>
      <el-button @click="editVisible = false">{{ t('common.actions.cancel') }}</el-button>
      <el-button type="primary" :loading="editSubmitting" @click="submitEdit">
        {{ t('adminComments.edit.submit') }}
      </el-button>
    </template>
  </el-dialog>

  <el-dialog v-model="muteVisible" :title="t('adminComments.drawer.muteDialog.title')" width="440px">
    <el-form label-position="top">
      <el-form-item :label="t('adminComments.drawer.muteDialog.duration')">
        <el-select v-model="muteForm.duration" class="w-full">
          <el-option value="24h" :label="t('adminComments.moderate.muteOptions.d1')" />
          <el-option value="168h" :label="t('adminComments.moderate.muteOptions.d7')" />
          <el-option value="720h" :label="t('adminComments.moderate.muteOptions.d30')" />
          <el-option value="permanent" :label="t('adminComments.moderate.muteOptions.permanent')" />
        </el-select>
      </el-form-item>
      <el-form-item :label="t('adminComments.drawer.muteDialog.reason')">
        <el-input
          v-model="muteForm.reason"
          :placeholder="t('adminComments.drawer.muteDialog.reasonPlaceholder')"
        />
      </el-form-item>
    </el-form>
    <template #footer>
      <el-button @click="muteVisible = false">{{ t('common.actions.cancel') }}</el-button>
      <el-button type="warning" :loading="muteSubmitting" @click="submitMute">
        {{ t('adminComments.drawer.muteDialog.confirm') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.drawer-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  min-height: 160px;
}
.state-wrap {
  padding: var(--space-6) 0;
}
.block {
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
}
.block-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.block-title {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
}
.block-head .block-title {
  margin-bottom: var(--space-3);
}
.meta-grid {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: var(--space-2) var(--space-4);
  margin: 0;
  font-size: var(--fs-sm);
}
.meta-grid dt {
  color: var(--text-secondary);
}
.meta-grid dd {
  margin: 0;
  min-width: 0;
  word-break: break-word;
}
.quote {
  padding: var(--space-2) var(--space-3);
  border-left: 2px solid var(--border-strong);
  background: var(--bg-subtle);
  border-radius: var(--radius-xs);
  color: var(--text-secondary);
  white-space: pre-wrap;
}
.author-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}
.author-main {
  min-width: 0;
}
.author-name {
  font-weight: var(--fw-semibold);
}
.muted {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.stats-line {
  margin: var(--space-3) 0 0;
}
.tag-row {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}
.link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-semibold);
}
.report-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.report-item {
  padding: var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
}
.report-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  font-size: var(--fs-xs);
}
.report-detail {
  margin: var(--space-2) 0 0;
  font-size: var(--fs-sm);
  white-space: pre-wrap;
}
.report-handled {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
  margin-top: var(--space-2);
  padding-top: var(--space-2);
  border-top: 1px dashed var(--border-default);
}
.drawer-footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-2);
  flex-wrap: wrap;
}
</style>
