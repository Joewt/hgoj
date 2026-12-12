<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Coin, Delete, Edit, Star, Warning } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CommentReportReason,
  type PublicSolutionConfig,
  type SolutionDetailView,
  type TipSolutionResult,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { formatDateTime } from '@/i18n/datetime'
import MarkdownView from '@/components/MarkdownView.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import SolutionTipDialog from './SolutionTipDialog.vue'

const props = defineProps<{
  modelValue: boolean
  problemId: number
  solutionId: number | null
  config: PublicSolutionConfig
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
  (e: 'edit', solution: SolutionDetailView): void
  (e: 'changed'): void
}>()

const { t } = useI18n()
const auth = useAuthStore()

const visible = computed({
  get: () => props.modelValue,
  set: (v: boolean) => emit('update:modelValue', v),
})

const loading = ref(false)
const detail = ref<SolutionDetailView | null>(null)
const liking = ref(false)
const tipDialogVisible = ref(false)
const reportDialogVisible = ref(false)
const reporting = ref(false)
const reportForm = reactive({
  reason: 'spam' as CommentReportReason,
  detail: '',
})

const REPORT_REASONS: CommentReportReason[] = [
  'spam',
  'abuse',
  'illegal',
  'spoiler',
  'off_topic',
  'other',
]

const isOwnSolution = computed(
  () => Boolean(auth.user && detail.value && auth.user.id === detail.value.author.id),
)

async function loadDetail() {
  if (!props.solutionId) return
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/solutions/{id}', {
      params: { path: { id: props.solutionId } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      visible.value = false
      return
    }
    if (data.problem_id !== props.problemId) {
      ElMessage.warning(t('solutions.anchorMismatch'))
      visible.value = false
      return
    }
    detail.value = data
  } finally {
    loading.value = false
  }
}

async function handleLike() {
  if (!detail.value) return
  if (!auth.isLoggedIn) {
    ElMessage.info(t('solutions.loginToPost'))
    return
  }
  liking.value = true
  try {
    const { data, error } = await api.POST('/api/v1/solutions/{id}/like', {
      params: { path: { id: detail.value.id } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
      return
    }
    detail.value.liked_by_me = data.liked
    detail.value.like_count = data.like_count
    emit('changed')
  } finally {
    liking.value = false
  }
}

function openTip() {
  if (!auth.isLoggedIn) {
    ElMessage.info(t('solutions.tip.loginRequired'))
    return
  }
  if (isOwnSolution.value) {
    ElMessage.warning(t('solutions.tip.selfDisabled'))
    return
  }
  tipDialogVisible.value = true
}

function onTipped(res: TipSolutionResult) {
  if (detail.value) {
    detail.value.tip_count = res.solution_tip_count
    detail.value.tip_user_count = res.solution_tip_user_count
    detail.value.tip_points_total = res.solution_tip_points_total
  }
  void loadDetail()
  emit('changed')
}

async function handleDelete() {
  if (!detail.value) return
  try {
    await ElMessageBox.confirm(t('solutions.detail.deleteConfirm'), t('common.actions.delete'), {
      type: 'warning',
    })
  } catch {
    return
  }
  const { error } = await api.DELETE('/api/v1/solutions/{id}', {
    params: { path: { id: detail.value.id } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t('solutions.detail.deleteSuccess'))
  visible.value = false
  emit('changed')
}

async function handleSubmitReport() {
  if (!detail.value) return
  reporting.value = true
  try {
    const { error } = await api.POST('/api/v1/solutions/{id}/report', {
      params: { path: { id: detail.value.id } },
      body: {
        reason: reportForm.reason,
        detail: reportForm.detail.trim(),
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
      return
    }
    ElMessage.success(t('solutions.report.success'))
    reportDialogVisible.value = false
    reportForm.detail = ''
    emit('changed')
  } finally {
    reporting.value = false
  }
}

watch(
  () => [props.modelValue, props.solutionId] as const,
  ([open, id]) => {
    if (open && id) {
      void loadDetail()
    }
  },
)
</script>

<template>
  <el-drawer
    v-model="visible"
    :title="detail?.title ?? t('solutions.tab')"
    size="680px"
    destroy-on-close
  >
    <div v-loading="loading" class="sol-detail-wrap">
      <template v-if="detail">
        <div class="sol-header">
          <div class="sol-badges">
            <el-tag v-if="detail.is_pinned" size="small" type="warning" effect="plain">
              {{ t('solutions.pinnedBadge') }}
            </el-tag>
            <el-tag v-if="detail.is_featured" size="small" type="success" effect="plain">
              {{ t('solutions.featuredBadge') }}
            </el-tag>
            <el-tag v-if="detail.status === 'pending_review'" size="small" type="info" effect="plain">
              {{ t('solutions.pendingBadge') }}
            </el-tag>
            <el-tag size="small" effect="plain">
              {{ detail.language_name ?? t('solutions.genericLanguage') }}
            </el-tag>
          </div>

          <div class="sol-author-row">
            <router-link :to="`/users/${detail.author.id}`" class="author-link">
              <UserAvatar
                :url="detail.author.avatar_url"
                :username="detail.author.username"
                :name="detail.author.nickname"
                size="sm"
              />
              <span class="author-name">{{ detail.author.nickname }}</span>
            </router-link>
            <span class="sol-time">{{ formatDateTime(detail.created_at) }}</span>
          </div>

          <p v-if="detail.summary" class="sol-summary">{{ detail.summary }}</p>

          <el-alert
            v-if="detail.moderation_reason"
            type="warning"
            :closable="false"
            show-icon
            :title="t('solutions.detail.moderationReason', { reason: detail.moderation_reason })"
            class="mod-alert"
          />
        </div>

        <div class="sol-body">
          <MarkdownView :content="detail.content_md" />
        </div>

        <div class="sol-actions-bar">
          <div class="sol-actions-left">
            <el-button
              size="small"
              :type="detail.liked_by_me ? 'primary' : 'default'"
              :plain="!detail.liked_by_me"
              :disabled="isOwnSolution"
              :loading="liking"
              @click="handleLike"
            >
              <el-icon class="btn-icon"><Star /></el-icon>
              {{ detail.liked_by_me ? t('solutions.detail.liked') : t('solutions.detail.like') }}
              ({{ detail.like_count }})
            </el-button>

            <el-button
              v-if="config.tip_enabled && detail.status === 'published'"
              size="small"
              type="warning"
              plain
              :disabled="isOwnSolution"
              @click="openTip"
            >
              <el-icon class="btn-icon"><Coin /></el-icon>
              {{ t('solutions.detail.tip') }}
              <span v-if="detail.tip_points_total > 0"> ({{ detail.tip_points_total }})</span>
            </el-button>
          </div>

          <div class="sol-actions-right">
            <el-button
              v-if="detail.can_edit"
              size="small"
              text
              @click="emit('edit', detail)"
            >
              <el-icon class="btn-icon"><Edit /></el-icon>
              {{ t('common.actions.edit') }}
            </el-button>
            <el-button
              v-if="detail.can_delete"
              size="small"
              text
              type="danger"
              @click="handleDelete"
            >
              <el-icon class="btn-icon"><Delete /></el-icon>
              {{ t('common.actions.delete') }}
            </el-button>
            <el-button
              v-if="auth.isLoggedIn && !isOwnSolution && detail.status === 'published'"
              size="small"
              text
              @click="reportDialogVisible = true"
            >
              <el-icon class="btn-icon"><Warning /></el-icon>
              {{ t('solutions.detail.report') }}
            </el-button>
          </div>
        </div>

        <div class="sol-tips-section">
          <div class="tips-header">
            <span class="tips-title">{{ t('solutions.detail.recentTips') }}</span>
            <span v-if="detail.tip_points_total > 0" class="tips-summary tabular-nums">
              {{
                t('solutions.stats.tipsSummary', {
                  points: detail.tip_points_total,
                  users: detail.tip_user_count,
                })
              }}
            </span>
          </div>
          <p v-if="detail.recent_tips.length === 0" class="tips-empty">
            {{ t('solutions.detail.noTips') }}
          </p>
          <div v-else class="tips-list">
            <div v-for="tip in detail.recent_tips" :key="tip.id" class="tip-row">
              <div class="tip-row-head">
                <span class="tip-author">{{ tip.tipper.nickname }}</span>
                <el-tag size="small" type="warning" effect="plain" class="tabular-nums">
                  +{{ tip.amount }}
                </el-tag>
                <span class="tip-time">{{ formatDateTime(tip.created_at) }}</span>
              </div>
              <p v-if="tip.message" class="tip-msg">{{ tip.message }}</p>
            </div>
          </div>
        </div>

        <SolutionTipDialog
          v-model="tipDialogVisible"
          :solution-id="detail.id"
          :solution-title="detail.title"
          :config="config"
          @tipped="onTipped"
        />

        <el-dialog
          v-model="reportDialogVisible"
          :title="t('solutions.report.title')"
          width="420px"
          append-to-body
        >
          <el-form label-position="top">
            <el-form-item :label="t('solutions.report.reasonLabel')">
              <el-select v-model="reportForm.reason" class="w-full">
                <el-option
                  v-for="r in REPORT_REASONS"
                  :key="r"
                  :label="t(`comments.report.reasons.${r}`)"
                  :value="r"
                />
              </el-select>
            </el-form-item>
            <el-form-item :label="t('solutions.report.detailLabel')">
              <el-input
                v-model="reportForm.detail"
                type="textarea"
                :rows="3"
                maxlength="500"
                :placeholder="t('solutions.report.detailPlaceholder')"
              />
            </el-form-item>
          </el-form>
          <template #footer>
            <el-button @click="reportDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
            <el-button type="danger" :loading="reporting" @click="handleSubmitReport">
              {{ t('solutions.report.submit') }}
            </el-button>
          </template>
        </el-dialog>
      </template>
    </div>
  </el-drawer>
</template>

<style scoped>
.sol-detail-wrap {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.sol-badges {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}

.sol-author-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}

.author-link {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  text-decoration: none;
  color: var(--text-primary);
  font-weight: var(--fw-semibold);
  font-size: var(--fs-sm);
}

.sol-time {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}

.sol-summary {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.mod-alert {
  margin-top: var(--space-2);
}

.sol-body {
  padding: var(--space-3) 0;
  border-top: 1px solid var(--border-default);
  border-bottom: 1px solid var(--border-default);
}

.sol-actions-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.sol-actions-left,
.sol-actions-right {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.btn-icon {
  margin-right: var(--space-1);
}

.sol-tips-section {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}

.tips-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-2);
}

.tips-title {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}

.tips-summary {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.tips-empty {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.tips-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.tip-row {
  padding: var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
}

.tip-row-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.tip-author {
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}

.tip-time {
  margin-left: auto;
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}

.tip-msg {
  margin: var(--space-1) 0 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.w-full {
  width: 100%;
}
</style>
