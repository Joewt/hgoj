<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { CaretTop, ChatDotRound, CircleCheck, WarningFilled } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CommentEligibility,
  type CommentStatus,
  type CommentTargetType,
  type MyCommentItem,
  type MyCommentStatusFilter,
  type MyCommentSummary,
  type ReceivedReplyItem,
} from '@/api/client'
import { formatDateTime, formatNumber } from '@/i18n/datetime'
import {
  commentTargetAccentColor,
  commentTargetCommentHref,
  commentTargetDisplayName,
  type CommentTargetRef,
} from '@/utils/commentTargets'
import MarkdownView from '@/components/MarkdownView.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import SectionHeader from '../SectionHeader.vue'

const { t } = useI18n()

type TabKey = 'mine' | 'replies'
type TargetFilter = 'all' | CommentTargetType
type TagTone = 'success' | 'warning' | 'info' | 'danger' | 'primary'

const PAGE_SIZE = 20
const ACCENT_NAMES = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan']

const tab = ref<TabKey>('mine')
const targetFilter = ref<TargetFilter>('all')
const statusFilter = ref<MyCommentStatusFilter>('all')
const keyword = ref('')
const q = ref('')
const page = ref(1)

const loading = ref(false)
const loadError = ref(false)
const items = ref<MyCommentItem[]>([])
const total = ref(0)
const summary = ref<MyCommentSummary | null>(null)
const eligibility = ref<CommentEligibility | null>(null)

const replies = ref<ReceivedReplyItem[]>([])
const repliesTotal = ref(0)
const repliesPage = ref(1)
const repliesLoading = ref(false)
const repliesError = ref(false)
const repliesLoaded = ref(false)

const expanded = ref<Set<number>>(new Set())

const editVisible = ref(false)
const editingId = ref<number | null>(null)
const editContent = ref('')
const editSpoiler = ref(false)
const savingEdit = ref(false)

const targetOptions: { value: TargetFilter; labelKey: string }[] = [
  { value: 'all', labelKey: 'profile.comments.filters.targetAll' },
  { value: 'global', labelKey: 'profile.comments.filters.targetGlobal' },
  { value: 'problem', labelKey: 'profile.comments.filters.targetProblem' },
  { value: 'contest', labelKey: 'profile.comments.filters.targetContest' },
]

const statusOptions: { value: MyCommentStatusFilter; labelKey: string }[] = [
  { value: 'all', labelKey: 'profile.comments.filters.statusAll' },
  { value: 'published', labelKey: 'profile.comments.status.published' },
  { value: 'pending', labelKey: 'profile.comments.status.pendingReview' },
  { value: 'hidden_or_deleted', labelKey: 'profile.comments.filters.hiddenOrDeleted' },
]

const STATUS_META: Record<CommentStatus, { labelKey: string; tone: TagTone }> = {
  published: { labelKey: 'profile.comments.status.published', tone: 'success' },
  pending_review: { labelKey: 'profile.comments.status.pendingReview', tone: 'warning' },
  hidden_by_reports: { labelKey: 'profile.comments.status.hiddenByReports', tone: 'warning' },
  deleted_by_author: { labelKey: 'profile.comments.status.deletedByAuthor', tone: 'danger' },
  deleted_by_admin: { labelKey: 'profile.comments.status.deletedByAdmin', tone: 'danger' },
}

function translate(key: string, named?: Record<string, unknown>): string {
  return named ? t(key, named) : t(key)
}

interface TargetSource {
  target_type: CommentTargetType
  target_id: number
  target_title?: string | null
  target_slug?: string | null
  target_accent?: string | null
  target_accessible?: boolean
}

function targetRef(item: TargetSource): CommentTargetRef {
  return {
    targetType: item.target_type,
    targetId: item.target_id,
    targetTitle: item.target_title ?? null,
    targetSlug: item.target_slug ?? null,
    targetAccent: item.target_accent ?? null,
    targetAccessible: item.target_accessible,
  }
}

function targetLabel(item: TargetSource): string {
  return commentTargetDisplayName(targetRef(item), translate, item.target_title ?? null)
}

/** 数据驱动的来源色标：仅使用频道 accent 白名单内的令牌，其余回退品牌色 / 弱背景。 */
function chipStyle(accessible: boolean | undefined, accent?: string | null) {
  if (accessible === false) {
    return { color: 'var(--text-tertiary)', background: 'var(--bg-subtle)' }
  }
  const color = commentTargetAccentColor(accent)
  const background = accent && ACCENT_NAMES.includes(accent) ? `var(--accent-${accent}-bg)` : 'var(--bg-subtle)'
  return { color, background }
}

function isHiddenOrDeleted(status: CommentStatus): boolean {
  return status !== 'published' && status !== 'pending_review'
}

function placeholderKey(status: CommentStatus): string {
  if (status === 'deleted_by_author') return 'comments.placeholders.deletedByAuthor'
  if (status === 'deleted_by_admin') return 'comments.placeholders.deletedByAdmin'
  return 'comments.placeholders.hiddenByReports'
}

function kindLabel(item: MyCommentItem): string {
  if (item.root_id === null || item.root_id === undefined) return t('profile.comments.kinds.root')
  if (item.reply_to_nickname) return t('profile.comments.kinds.reply', { name: item.reply_to_nickname })
  return t('profile.comments.kinds.replyGeneric')
}

function statusMeta(status: CommentStatus) {
  return STATUS_META[status] ?? STATUS_META.published
}

function needsExpand(item: MyCommentItem): boolean {
  if (isHiddenOrDeleted(item.status)) return false
  return item.content_md.length > 180 || item.content_md.split('\n').length > 3
}

function toggleExpand(id: number) {
  const next = new Set(expanded.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  expanded.value = next
}

function muteDeadlineText(until?: string | null): string {
  if (!until) return t('comments.eligibility.mutedPermanent')
  const date = new Date(until)
  if (Number.isNaN(date.getTime()) || date.getUTCFullYear() >= 9000) {
    return t('comments.eligibility.mutedPermanent')
  }
  return t('comments.eligibility.mutedUntil', { time: formatDateTime(until) })
}

interface EligibilityView {
  tone: 'ok' | 'warning' | 'danger' | 'info'
  title: string
  details: string[]
  link?: { to: string; label: string }
}

const eligibilityView = computed<EligibilityView | null>(() => {
  const e = eligibility.value
  if (!e) return null
  switch (e.reason) {
    case 'ok':
      return {
        tone: 'ok',
        title: t('comments.eligibility.okTitle'),
        details: [
          t('comments.eligibility.okDetail', {
            points: formatNumber(e.my_lifetime_points),
            required: formatNumber(e.min_points_required),
          }),
        ],
      }
    case 'muted': {
      const details: string[] = []
      if (e.mute_reason) details.push(t('comments.eligibility.muteReason', { reason: e.mute_reason }))
      details.push(muteDeadlineText(e.mute_until))
      return { tone: 'danger', title: t('comments.eligibility.mutedTitle'), details }
    }
    case 'points':
      return {
        tone: 'warning',
        title: t('comments.eligibility.pointsTitle'),
        details: [
          t('comments.eligibility.pointsDetail', {
            required: formatNumber(e.min_points_required),
            current: formatNumber(e.my_lifetime_points),
          }),
        ],
        link: { to: '/profile/points', label: t('comments.eligibility.viewPoints') },
      }
    case 'email_unverified':
      return {
        tone: 'warning',
        title: t('comments.eligibility.emailTitle'),
        details: [t('comments.eligibility.emailDetail')],
        link: { to: '/profile/settings', label: t('comments.eligibility.goSettings') },
      }
    case 'readonly':
      return {
        tone: 'info',
        title: t('comments.eligibility.readonlyTitle'),
        details: [t('comments.eligibility.readonlyDetail')],
      }
    case 'disabled':
      return {
        tone: 'info',
        title: t('comments.eligibility.disabledTitle'),
        details: [t('comments.eligibility.disabledDetail')],
      }
    default:
      return null
  }
})

const kpis = computed(() => [
  { key: 'mine', label: t('profile.comments.kpi.mine'), value: formatNumber(summary.value?.total_comments), tone: 'brand' },
  { key: 'likes', label: t('profile.comments.kpi.likes'), value: formatNumber(summary.value?.total_likes), tone: 'brand' },
  { key: 'replies', label: t('profile.comments.kpi.replies'), value: formatNumber(summary.value?.received_replies_count), tone: 'success' },
  { key: 'pending', label: t('profile.comments.kpi.pending'), value: formatNumber(summary.value?.pending_count), tone: 'warning' },
])

const hasFilters = computed(
  () => targetFilter.value !== 'all' || statusFilter.value !== 'all' || q.value.length > 0,
)

async function loadMine() {
  loading.value = true
  loadError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/comments/me', {
      params: {
        query: {
          target_type: targetFilter.value === 'all' ? undefined : targetFilter.value,
          status: statusFilter.value === 'all' ? undefined : statusFilter.value,
          q: q.value || undefined,
          page: page.value,
          page_size: PAGE_SIZE,
        },
      },
    })
    if (error || !data) {
      loadError.value = true
      ElMessage.error(extractApiError(error, 'profile.comments.errors.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
    summary.value = data.summary
    eligibility.value = data.eligibility
  } catch (e: unknown) {
    loadError.value = true
    ElMessage.error(e instanceof Error ? e.message : t('profile.comments.errors.loadFailed'))
  } finally {
    loading.value = false
  }
}

async function loadReplies() {
  repliesLoading.value = true
  repliesError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/comments/me/replies', {
      params: { query: { page: repliesPage.value, page_size: PAGE_SIZE } },
    })
    if (error || !data) {
      repliesError.value = true
      ElMessage.error(extractApiError(error, 'profile.comments.errors.repliesLoadFailed'))
      return
    }
    replies.value = data.items
    repliesTotal.value = data.total
    repliesLoaded.value = true
  } catch (e: unknown) {
    repliesError.value = true
    ElMessage.error(e instanceof Error ? e.message : t('profile.comments.errors.repliesLoadFailed'))
  } finally {
    repliesLoading.value = false
  }
}

function switchTab(next: TabKey) {
  if (tab.value === next) return
  tab.value = next
  if (next === 'replies' && !repliesLoaded.value) void loadReplies()
}

function selectTarget(value: TargetFilter) {
  if (targetFilter.value === value) return
  targetFilter.value = value
  page.value = 1
  void loadMine()
}

function onStatusChange() {
  page.value = 1
  void loadMine()
}

function applySearch() {
  q.value = keyword.value.trim().slice(0, 50)
  page.value = 1
  void loadMine()
}

function clearSearch() {
  keyword.value = ''
  q.value = ''
  page.value = 1
  void loadMine()
}

function changePage(next: number) {
  page.value = next
  void loadMine()
}

function changeRepliesPage(next: number) {
  repliesPage.value = next
  void loadReplies()
}

function openEdit(item: MyCommentItem) {
  editingId.value = item.id
  editContent.value = item.content_md
  editSpoiler.value = item.contains_spoiler
  editVisible.value = true
}

async function saveEdit() {
  const id = editingId.value
  if (!id) return
  if (!editContent.value.trim()) {
    ElMessage.warning(t('profile.comments.edit.contentRequired'))
    return
  }
  savingEdit.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/comments/{id}', {
      params: { path: { id } },
      body: { content_md: editContent.value, contains_spoiler: editSpoiler.value },
    })
    if (error || !data) throw new Error(extractApiError(error, 'profile.comments.edit.failed'))
    editVisible.value = false
    editingId.value = null
    if (data.status === 'pending_review') {
      ElMessage.info(t('comments.messages.submittedForReview'))
    } else {
      ElMessage.success(t('profile.comments.edit.success'))
    }
    await loadMine()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.comments.edit.failed'))
  } finally {
    savingEdit.value = false
  }
}

async function removeComment(item: MyCommentItem) {
  try {
    await ElMessageBox.confirm(
      t('profile.comments.delete.message'),
      t('profile.comments.delete.title'),
      { type: 'warning' },
    )
  } catch {
    return
  }
  try {
    const { error } = await api.DELETE('/api/v1/comments/{id}', { params: { path: { id: item.id } } })
    if (error) throw new Error(extractApiError(error, 'profile.comments.delete.failed'))
    ElMessage.success(t('profile.comments.delete.success'))
    if (items.value.length === 1 && page.value > 1) page.value -= 1
    if (repliesLoaded.value) void loadReplies()
    await loadMine()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.comments.delete.failed'))
  }
}

onMounted(() => {
  void loadMine()
})
</script>

<template>
  <section class="comments-section">
    <SectionHeader :title="t('profile.comments.title')" :description="t('profile.comments.subtitle')">
      <router-link to="/discussions" class="cs-head-link">
        <el-button type="primary">{{ t('profile.comments.goDiscussions') }}</el-button>
      </router-link>
    </SectionHeader>

    <div class="kpi-grid">
      <div v-for="kpi in kpis" :key="kpi.key" class="surface-card kpi-card">
        <span class="kpi-value tabular-nums" :class="`tone-${kpi.tone}`">{{ kpi.value }}</span>
        <span class="kpi-label">{{ kpi.label }}</span>
      </div>
    </div>

    <div v-if="eligibilityView" class="elig-bar" :class="`tone-${eligibilityView.tone}`">
      <el-icon class="elig-icon">
        <CircleCheck v-if="eligibilityView.tone === 'ok'" />
        <WarningFilled v-else />
      </el-icon>
      <div class="elig-body">
        <strong class="elig-title">{{ eligibilityView.title }}</strong>
        <div class="elig-details">
          <span v-for="(line, idx) in eligibilityView.details" :key="idx" class="elig-detail">{{ line }}</span>
        </div>
      </div>
      <router-link v-if="eligibilityView.link" :to="eligibilityView.link.to" class="elig-link">
        {{ eligibilityView.link.label }}
      </router-link>
    </div>

    <SectionCard :padded="false">
      <div class="tab-bar" role="tablist" :aria-label="t('profile.comments.tabs.label')">
        <button
          type="button"
          role="tab"
          class="tab-btn"
          :class="{ active: tab === 'mine' }"
          :aria-selected="tab === 'mine'"
          @click="switchTab('mine')"
        >
          {{ t('profile.comments.tabs.mine') }}
          <span class="tab-count tabular-nums">{{ formatNumber(summary?.total_comments) }}</span>
        </button>
        <button
          type="button"
          role="tab"
          class="tab-btn"
          :class="{ active: tab === 'replies' }"
          :aria-selected="tab === 'replies'"
          @click="switchTab('replies')"
        >
          {{ t('profile.comments.tabs.replies') }}
          <span class="tab-count tabular-nums">{{ formatNumber(summary?.received_replies_count) }}</span>
        </button>
      </div>

      <div v-show="tab === 'mine'" class="tab-panel" role="tabpanel">
        <div class="filter-bar">
          <div class="filter-pills" role="group" :aria-label="t('profile.comments.filters.targetLabel')">
            <button
              v-for="opt in targetOptions"
              :key="opt.value"
              type="button"
              class="filter-pill"
              :class="{ active: targetFilter === opt.value }"
              @click="selectTarget(opt.value)"
            >
              {{ t(opt.labelKey) }}
            </button>
          </div>
          <div class="filter-controls">
            <el-select
              v-model="statusFilter"
              class="status-select"
              size="small"
              :aria-label="t('profile.comments.filters.statusLabel')"
              @change="onStatusChange"
            >
              <el-option v-for="opt in statusOptions" :key="opt.value" :label="t(opt.labelKey)" :value="opt.value" />
            </el-select>
            <el-input
              v-model="keyword"
              class="search-input"
              size="small"
              clearable
              :maxlength="50"
              :placeholder="t('profile.comments.filters.searchPlaceholder')"
              :aria-label="t('profile.comments.filters.searchPlaceholder')"
              @keyup.enter="applySearch"
              @clear="clearSearch"
            />
          </div>
        </div>

        <SkeletonBlock v-if="loading && items.length === 0" preset="list" :rows="4" :loading="true" />
        <EmptyState
          v-else-if="loadError"
          variant="error"
          :title="t('profile.comments.errors.loadFailed')"
          description=""
          @retry="loadMine"
        />
        <EmptyState
          v-else-if="items.length === 0"
          compact
          :title="hasFilters ? t('profile.comments.empty.noResult') : t('profile.comments.empty.mine')"
          :description="hasFilters ? t('profile.comments.empty.noResultHint') : t('profile.comments.empty.mineHint')"
        />
        <div v-else class="comment-list">
          <article v-for="item in items" :key="item.id" class="comment-card">
            <header class="card-head">
              <div class="card-tags">
                <span class="target-chip" :style="chipStyle(item.target_accessible, item.target_accent)">
                  {{ targetLabel(item) }}
                </span>
                <span class="kind-tag">{{ kindLabel(item) }}</span>
                <span v-if="item.contains_spoiler" class="spoiler-badge">
                  {{ t('profile.comments.cards.spoilerBadge') }}
                </span>
                <el-tag size="small" :type="statusMeta(item.status).tone" effect="plain">
                  {{ t(statusMeta(item.status).labelKey) }}
                </el-tag>
                <el-tag v-if="item.is_pinned" size="small" type="primary" effect="dark">
                  {{ t('comments.badges.pinned') }}
                </el-tag>
              </div>
              <span class="card-time tabular-nums">
                {{ formatDateTime(item.created_at) }}
                <span v-if="item.edited_at" class="edited-tag">· {{ t('profile.comments.cards.edited') }}</span>
              </span>
            </header>

            <p v-if="isHiddenOrDeleted(item.status)" class="card-placeholder">
              {{ t(placeholderKey(item.status)) }}
            </p>
            <template v-else>
              <div v-if="expanded.has(item.id)" class="card-body">
                <MarkdownView :content="item.content_md" comment-mode />
              </div>
              <p v-else class="card-preview">{{ item.content_md }}</p>
              <button
                v-if="needsExpand(item)"
                type="button"
                class="expand-btn"
                @click="toggleExpand(item.id)"
              >
                {{
                  expanded.has(item.id)
                    ? t('profile.comments.actions.collapse')
                    : t('profile.comments.actions.expand')
                }}
              </button>
            </template>

            <div v-if="item.status === 'deleted_by_admin' && item.moderation_reason" class="moderation-reason">
              <el-icon><WarningFilled /></el-icon>
              <span>{{ t('profile.comments.cards.moderationReason', { reason: item.moderation_reason }) }}</span>
            </div>

            <footer class="card-foot">
              <div class="metrics">
                <span
                  class="metric tabular-nums"
                  :aria-label="t('profile.comments.cards.likeCount', { count: item.like_count })"
                >
                  <el-icon><CaretTop /></el-icon>
                  <span>{{ formatNumber(item.like_count) }}</span>
                </span>
                <span
                  class="metric tabular-nums"
                  :aria-label="t('profile.comments.cards.replyCount', { count: item.reply_count })"
                >
                  <el-icon><ChatDotRound /></el-icon>
                  <span>{{ formatNumber(item.reply_count) }}</span>
                </span>
              </div>
              <div class="card-actions">
                <router-link
                  v-if="item.target_accessible"
                  :to="commentTargetCommentHref(targetRef(item), item.id)"
                  class="act-link"
                >
                  {{ t('profile.comments.actions.viewTarget') }}
                </router-link>
                <span v-else class="act-link is-disabled">{{ t('comments.targets.hidden') }}</span>
                <el-button v-if="item.can_edit" size="small" plain @click="openEdit(item)">
                  {{ t('profile.comments.actions.edit') }}
                </el-button>
                <el-button
                  v-if="item.can_delete"
                  size="small"
                  plain
                  type="danger"
                  @click="removeComment(item)"
                >
                  {{ t('profile.comments.actions.delete') }}
                </el-button>
              </div>
            </footer>
          </article>
        </div>

        <div v-if="total > PAGE_SIZE" class="pager">
          <el-pagination
            :current-page="page"
            :page-size="PAGE_SIZE"
            :total="total"
            layout="prev, pager, next"
            background
            size="small"
            @current-change="changePage"
          />
        </div>
      </div>

      <div v-show="tab === 'replies'" class="tab-panel" role="tabpanel">
        <SkeletonBlock v-if="repliesLoading && replies.length === 0" preset="list" :rows="3" :loading="true" />
        <EmptyState
          v-else-if="repliesError"
          variant="error"
          :title="t('profile.comments.errors.repliesLoadFailed')"
          description=""
          @retry="loadReplies"
        />
        <EmptyState
          v-else-if="replies.length === 0"
          compact
          :title="t('profile.comments.replies.empty')"
          :description="t('profile.comments.replies.emptyHint')"
        />
        <div v-else class="reply-list">
          <article v-for="reply in replies" :key="reply.id" class="reply-card">
            <header class="reply-head">
              <UserAvatar
                :url="reply.author.avatar_url"
                :username="reply.author.username"
                :name="reply.author.nickname"
                size="sm"
              />
              <div class="reply-author">
                <router-link :to="`/users/${reply.author.id}`" class="author-link">
                  {{ reply.author.nickname }}
                </router-link>
                <GrowthLevelBadge :lifetime-points="reply.author.lifetime_points" compact />
                <el-tag
                  v-if="reply.author.role !== 'user'"
                  size="small"
                  :type="reply.author.role === 'admin' ? 'danger' : 'warning'"
                  effect="plain"
                >
                  {{ t(`common.role.${reply.author.role}`) }}
                </el-tag>
              </div>
              <span class="card-time tabular-nums">{{ formatDateTime(reply.created_at) }}</span>
            </header>

            <p class="reply-excerpt">
              <span v-if="reply.contains_spoiler">{{ t('profile.comments.replies.spoiler') }}</span>
              <span v-else>{{ reply.excerpt || t('profile.comments.replies.noExcerpt') }}</span>
            </p>

            <blockquote v-if="reply.quoted_excerpt" class="reply-quote">
              <span class="quote-label">{{ t('profile.comments.replies.quoteLabel') }}</span>
              <span class="quote-text">{{ reply.quoted_excerpt }}</span>
            </blockquote>

            <footer class="reply-foot">
              <span class="target-chip" :style="chipStyle(reply.target_accessible, reply.target_accent)">
                {{ targetLabel(reply) }}
              </span>
              <router-link
                v-if="reply.target_accessible"
                :to="commentTargetCommentHref(targetRef(reply), reply.id)"
                class="act-link"
              >
                {{ t('profile.comments.replies.goReply') }}
              </router-link>
              <span v-else class="act-link is-disabled">{{ t('profile.comments.replies.targetHidden') }}</span>
            </footer>
          </article>
        </div>

        <div v-if="repliesTotal > PAGE_SIZE" class="pager">
          <el-pagination
            :current-page="repliesPage"
            :page-size="PAGE_SIZE"
            :total="repliesTotal"
            layout="prev, pager, next"
            background
            size="small"
            @current-change="changeRepliesPage"
          />
        </div>
      </div>
    </SectionCard>

    <el-dialog
      v-model="editVisible"
      :title="t('profile.comments.edit.title')"
      width="640px"
      :close-on-click-modal="false"
    >
      <div class="edit-form">
        <label class="edit-label" for="profile-comment-edit">{{ t('profile.comments.edit.contentLabel') }}</label>
        <el-input
          id="profile-comment-edit"
          v-model="editContent"
          type="textarea"
          :rows="6"
          :maxlength="2000"
          show-word-limit
          :placeholder="t('profile.comments.edit.contentPlaceholder')"
        />
        <div class="edit-spoiler">
          <el-switch v-model="editSpoiler" />
          <span>{{ t('profile.comments.edit.spoilerLabel') }}</span>
        </div>
      </div>
      <template #footer>
        <el-button @click="editVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="savingEdit" @click="saveEdit">
          {{ t('profile.comments.edit.submit') }}
        </el-button>
      </template>
    </el-dialog>
  </section>
</template>

<style scoped>
.comments-section {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.cs-head-link {
  text-decoration: none;
}
.kpi-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--space-3);
}
.kpi-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4);
}
.kpi-value {
  font-size: var(--fs-3xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
  color: var(--text-primary);
}
.kpi-value.tone-brand {
  color: var(--brand-primary);
}
.kpi-value.tone-success {
  color: var(--verdict-ac);
}
.kpi-value.tone-warning {
  color: var(--verdict-tle);
}
.kpi-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.elig-bar {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
}
.elig-bar.tone-ok {
  border-color: var(--verdict-ac);
  background: var(--verdict-ac-bg);
}
.elig-bar.tone-warning {
  border-color: var(--verdict-tle);
  background: var(--verdict-tle-bg);
}
.elig-bar.tone-danger {
  border-color: var(--verdict-wa);
  background: var(--verdict-wa-bg);
}
.elig-icon {
  color: var(--text-secondary);
  margin-top: 2px;
}
.elig-bar.tone-ok .elig-icon {
  color: var(--verdict-ac);
}
.elig-bar.tone-warning .elig-icon {
  color: var(--verdict-tle);
}
.elig-bar.tone-danger .elig-icon {
  color: var(--verdict-wa);
}
.elig-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  min-width: 0;
}
.elig-title {
  font-size: var(--fs-sm);
  color: var(--text-primary);
}
.elig-details {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-3);
}
.elig-detail {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.elig-link {
  margin-left: auto;
  flex: none;
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--brand-primary);
  text-decoration: none;
}
.tab-bar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-4);
  border-bottom: 1px solid var(--border-default);
}
.tab-btn {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-3) var(--space-1);
  border: none;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-standard);
}
.tab-btn:hover {
  color: var(--text-primary);
}
.tab-btn.active {
  color: var(--brand-primary);
  border-bottom-color: var(--brand-primary);
}
.tab-count {
  padding: 0 var(--space-1);
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
}
.tab-panel {
  padding: var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.filter-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}
.filter-pills {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}
.filter-pill {
  padding: var(--space-1) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-pill);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-medium);
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-standard);
}
.filter-pill:hover {
  color: var(--text-primary);
  background: var(--bg-hover);
}
.filter-pill.active {
  border-color: transparent;
  background: var(--brand-primary);
  color: var(--text-on-brand);
}
.filter-controls {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.status-select {
  width: 160px;
}
.search-input {
  width: 220px;
}
.comment-list,
.reply-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.comment-card,
.reply-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
}
.card-head,
.reply-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.card-tags {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}
.target-chip {
  display: inline-flex;
  align-items: center;
  padding: 1px var(--space-2);
  border-radius: var(--radius-pill);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
}
.kind-tag {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}
.spoiler-badge {
  padding: 1px var(--space-2);
  border-radius: var(--radius-pill);
  border: 1px dashed var(--border-strong);
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}
.card-time {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.edited-tag {
  margin-left: var(--space-1);
  font-style: italic;
}
.card-preview {
  margin: 0;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
  white-space: pre-wrap;
  word-break: break-word;
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  color: var(--text-primary);
}
.card-body {
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  word-break: break-word;
}
.card-placeholder {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  font-style: italic;
}
.expand-btn {
  align-self: flex-start;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--brand-primary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  cursor: pointer;
}
.moderation-reason {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--verdict-wa-bg);
  color: var(--verdict-wa);
  font-size: var(--fs-xs);
}
.card-foot,
.reply-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.metrics {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.metric {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.card-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.act-link {
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--brand-primary);
  text-decoration: none;
}
.act-link.is-disabled {
  color: var(--text-tertiary);
  cursor: not-allowed;
}
.reply-author {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
  margin-right: auto;
}
.author-link {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
  text-decoration: none;
}
.author-link:hover {
  color: var(--brand-primary);
}
.reply-excerpt {
  margin: 0;
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  color: var(--text-primary);
  word-break: break-word;
}
.reply-quote {
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-2) var(--space-3);
  border-left: 2px solid var(--border-strong);
  border-radius: var(--radius-xs);
  background: var(--bg-subtle);
}
.quote-label {
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}
.quote-text {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  word-break: break-word;
}
.pager {
  display: flex;
  justify-content: flex-end;
}
.edit-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.edit-label {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}
.edit-spoiler {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
@media (max-width: 1023.98px) {
  .kpi-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 639.98px) {
  .status-select,
  .search-input {
    width: 100%;
  }
  .filter-controls {
    width: 100%;
  }
}
</style>
