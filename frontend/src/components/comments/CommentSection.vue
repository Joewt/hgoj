<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { InputInstance } from 'element-plus'
import {
  ChatDotRound,
  Delete,
  Edit,
  Flag,
  Lock,
  Top,
  Unlock,
  View,
  CaretTop,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CommentItem,
  type CommentListResponse,
  type CommentReportReason,
  type CommentSort,
  type CommentTargetType,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { formatDateTime } from '@/i18n/datetime'
import MarkdownView from '@/components/MarkdownView.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

const props = defineProps<{
  targetType: CommentTargetType
  targetId: number
}>()

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const listData = ref<CommentListResponse | null>(null)
const sort = ref<CommentSort>('hot')
const page = ref(1)
const pageSize = ref(15)
const togglingLock = ref(false)

// Composer focus + deep-link anchoring (#comment-{id})
const sectionRoot = ref<HTMLElement | null>(null)
const composerWrap = ref<HTMLElement | null>(null)
const composerInput = ref<InputInstance | null>(null)
const highlightedId = ref<number | null>(null)
const hashFocusPending = ref(false)
const HIGHLIGHT_MS = 2000
/** Deep links may point at an older topic: scan a bounded number of pages before giving up. */
const HASH_SCAN_MAX_PAGES = 5
let highlightTimer: number | null = null
let suppressPageWatcher = false
let pendingHashId: number | null = null

// Root composer
const newContent = ref('')
const newSpoiler = ref(false)
const composerMode = ref<'write' | 'preview'>('write')
const submitting = ref(false)

// Inline reply state
const replyingTo = ref<{ rootId: number; parentId: number; nickname: string } | null>(null)
const replyContent = ref('')
const replySpoiler = ref(false)
const submittingReply = ref(false)

// Inline edit state
const editingId = ref<number | null>(null)
const editContent = ref('')
const editSpoiler = ref(false)
const savingEdit = ref(false)

// Expanded spoilers & expanded replies
const revealedSpoilers = ref<Set<number>>(new Set())
const expandedReplies = ref<Record<number, { items: CommentItem[]; total: number; loading: boolean }>>({})

// Report dialog
const reportVisible = ref(false)
const reportTargetId = ref<number | null>(null)
const reporting = ref(false)
const reportForm = reactive<{ reason: CommentReportReason; detail: string }>({
  reason: 'spam',
  detail: '',
})

const reportReasons: CommentReportReason[] = [
  'spam',
  'abuse',
  'illegal',
  'spoiler',
  'off_topic',
  'other',
]

const isPermanentMute = computed(() => {
  const until = listData.value?.mute_until
  if (!until) return false
  return new Date(until).getUTCFullYear() >= 9000
})

/**
 * Target lock banner. The API only reports `locked_by_staff` for `global` channels,
 * but the problem/contest copy is additionally gated by target type so a global
 * channel can never surface problem- or contest-specific wording.
 */
const lockBanner = computed<{ type: 'warning' | 'info'; key: string } | null>(() => {
  const reason = listData.value?.lock_reason
  if (!reason) return null
  if (reason === 'locked_by_staff') return { type: 'warning', key: 'comments.banners.lockedByStaff' }
  if (reason === 'active_contest' && props.targetType === 'problem') {
    return { type: 'warning', key: 'comments.banners.lockedActiveContest' }
  }
  if (reason === 'contest_not_ended' && props.targetType === 'contest') {
    return { type: 'info', key: 'comments.banners.lockedContestNotEnded' }
  }
  return null
})

/** Active-contest anti-leak lock also hides the composer area (no comments are returned). */
const hideComposerArea = computed(
  () => props.targetType === 'problem' && listData.value?.lock_reason === 'active_contest',
)

async function fetchComments() {
  if (!props.targetId) return
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/comments', {
      params: {
        query: {
          target_type: props.targetType,
          target_id: props.targetId,
          sort: sort.value,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'comments.messages.loadFailed'))
      return
    }
    if (data) {
      listData.value = data
      expandedReplies.value = {}
      if (hashFocusPending.value) {
        hashFocusPending.value = false
        void focusHashTarget()
      }
    }
  } finally {
    loading.value = false
  }
}

async function handleSubmitRoot() {
  if (!newContent.value.trim()) {
    ElMessage.warning(t('comments.messages.emptyContent'))
    return
  }
  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/comments', {
      body: {
        target_type: props.targetType,
        target_id: props.targetId,
        content_md: newContent.value,
        contains_spoiler: newSpoiler.value,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'comments.messages.postFailed'))
    }
    newContent.value = ''
    newSpoiler.value = false
    composerMode.value = 'write'
    if (data.status === 'pending_review') {
      ElMessage.info(t('comments.messages.submittedForReview'))
    } else {
      ElMessage.success(t('comments.messages.posted'))
    }
    page.value = 1
    await fetchComments()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('comments.messages.postFailed'))
  } finally {
    submitting.value = false
  }
}

function startReply(rootId: number, target: CommentItem) {
  replyingTo.value = {
    rootId,
    parentId: target.id,
    nickname: target.author.nickname,
  }
  replyContent.value = ''
  replySpoiler.value = false
}

async function handleSubmitReply() {
  if (!replyingTo.value) return
  if (!replyContent.value.trim()) {
    ElMessage.warning(t('comments.messages.emptyContent'))
    return
  }
  submittingReply.value = true
  const rootId = replyingTo.value.rootId
  try {
    const { data, error } = await api.POST('/api/v1/comments', {
      body: {
        target_type: props.targetType,
        target_id: props.targetId,
        parent_id: replyingTo.value.parentId,
        content_md: replyContent.value,
        contains_spoiler: replySpoiler.value,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'comments.messages.postFailed'))
    }
    replyingTo.value = null
    replyContent.value = ''
    replySpoiler.value = false
    if (data.status === 'pending_review') {
      ElMessage.info(t('comments.messages.submittedForReview'))
    } else {
      ElMessage.success(t('comments.messages.replied'))
    }
    await fetchComments()
    if (expandedReplies.value[rootId]) {
      await loadAllReplies(rootId)
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('comments.messages.postFailed'))
  } finally {
    submittingReply.value = false
  }
}

async function loadAllReplies(rootId: number) {
  expandedReplies.value[rootId] = {
    items: expandedReplies.value[rootId]?.items ?? [],
    total: expandedReplies.value[rootId]?.total ?? 0,
    loading: true,
  }
  try {
    const { data, error } = await api.GET('/api/v1/comments/{id}/replies', {
      params: { path: { id: rootId }, query: { page: 1, page_size: 50 } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'comments.messages.loadFailed'))
      return
    }
    expandedReplies.value[rootId] = {
      items: data.items,
      total: data.total,
      loading: false,
    }
  } finally {
    if (expandedReplies.value[rootId]) {
      expandedReplies.value[rootId].loading = false
    }
  }
}

function getDisplayedReplies(root: CommentItem): CommentItem[] {
  return expandedReplies.value[root.id]?.items ?? root.replies
}

async function handleToggleLike(item: CommentItem) {
  if (!auth.isLoggedIn) {
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  const { data, error } = await api.POST('/api/v1/comments/{id}/like', {
    params: { path: { id: item.id } },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  item.liked_by_me = data.liked
  item.like_count = data.like_count
}

function startEdit(item: CommentItem) {
  editingId.value = item.id
  editContent.value = item.content_md
  editSpoiler.value = item.contains_spoiler
}

async function handleSaveEdit(item: CommentItem) {
  if (!editContent.value.trim()) {
    ElMessage.warning(t('comments.messages.emptyContent'))
    return
  }
  savingEdit.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/comments/{id}', {
      params: { path: { id: item.id } },
      body: {
        content_md: editContent.value,
        contains_spoiler: editSpoiler.value,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    }
    editingId.value = null
    if (data.status === 'pending_review') {
      ElMessage.info(t('comments.messages.submittedForReview'))
    } else {
      ElMessage.success(t('comments.messages.updated'))
    }
    await fetchComments()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    savingEdit.value = false
  }
}

async function handleDelete(item: CommentItem) {
  try {
    await ElMessageBox.confirm(t('comments.deleteConfirm.message'), t('comments.deleteConfirm.title'), {
      type: 'warning',
    })
    const { error } = await api.DELETE('/api/v1/comments/{id}', {
      params: { path: { id: item.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.deleteFailed'))
    ElMessage.success(t('comments.messages.deleted'))
    await fetchComments()
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('common.hints.deleteFailed'))
    }
  }
}

async function handleTogglePin(item: CommentItem) {
  const { data, error } = await api.POST('/api/v1/comments/{id}/pin', {
    params: { path: { id: item.id } },
    body: { pinned: !item.is_pinned },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t(data.is_pinned ? 'comments.messages.pinned' : 'comments.messages.unpinned'))
  await fetchComments()
}

async function handleToggleTargetLock() {
  if (!listData.value) return
  togglingLock.value = true
  try {
    const nextLocked = !listData.value.target_locked
    const { error } = await api.PATCH('/api/v1/comments/target-lock', {
      body: {
        target_type: props.targetType,
        target_id: props.targetId,
        locked: nextLocked,
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(t(nextLocked ? 'comments.messages.targetLocked' : 'comments.messages.targetUnlocked'))
    await fetchComments()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  } finally {
    togglingLock.value = false
  }
}

function openReportDialog(commentId: number) {
  if (!auth.isLoggedIn) {
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  reportTargetId.value = commentId
  reportForm.reason = 'spam'
  reportForm.detail = ''
  reportVisible.value = true
}

async function handleSubmitReport() {
  if (!reportTargetId.value) return
  reporting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/comments/{id}/report', {
      params: { path: { id: reportTargetId.value } },
      body: {
        reason: reportForm.reason,
        detail: reportForm.detail.trim(),
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'comments.messages.reportFailed'))
    }
    reportVisible.value = false
    ElMessage.success(
      t(data.auto_hidden ? 'comments.messages.reportedAutoHidden' : 'comments.messages.reported'),
    )
    if (data.auto_hidden) await fetchComments()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('comments.messages.reportFailed'))
  } finally {
    reporting.value = false
  }
}

function revealSpoiler(id: number) {
  const next = new Set(revealedSpoilers.value)
  next.add(id)
  revealedSpoilers.value = next
}

function isPlaceholderStatus(status: CommentItem['status']): boolean {
  return (
    status === 'deleted_by_author' ||
    status === 'deleted_by_admin' ||
    status === 'hidden_by_reports'
  )
}

function placeholderText(status: CommentItem['status']): string {
  if (status === 'deleted_by_author') return t('comments.placeholders.deletedByAuthor')
  if (status === 'deleted_by_admin') return t('comments.placeholders.deletedByAdmin')
  return t('comments.placeholders.hiddenByReports')
}

function parseCommentHash(hash: string): number | null {
  const match = /^#comment-(\d+)$/.exec(hash)
  if (!match) return null
  const id = Number(match[1])
  return Number.isSafeInteger(id) && id > 0 ? id : null
}

function currentCommentHash(): string {
  return route.hash || (typeof window === 'undefined' ? '' : window.location.hash)
}

function clearHighlightTimer() {
  if (highlightTimer !== null) {
    window.clearTimeout(highlightTimer)
    highlightTimer = null
  }
}

function scrollIntoView(el: HTMLElement | null, block: ScrollLogicalPosition = 'center') {
  // jsdom (unit tests) does not implement scrollIntoView; never let anchoring throw.
  if (el && typeof el.scrollIntoView === 'function') {
    el.scrollIntoView({ block, behavior: 'smooth' })
  }
}

async function highlightComment(commentId: number): Promise<boolean> {
  const el = sectionRoot.value?.querySelector<HTMLElement>(`#comment-${commentId}`)
  if (!el) return false
  scrollIntoView(el)
  highlightedId.value = commentId
  clearHighlightTimer()
  highlightTimer = window.setTimeout(() => {
    highlightedId.value = null
    highlightTimer = null
  }, HIGHLIGHT_MS)
  return true
}

/**
 * Locate a comment that is not on the current page. The public API has no
 * "get comment by id" endpoint, so this walks a bounded number of pages with the
 * active sort instead of unbounded full-corpus paging.
 */
async function findCommentPage(commentId: number): Promise<number | null> {
  if (!props.targetId) return null
  const total = listData.value?.total ?? 0
  const maxPage = Math.min(Math.ceil(total / pageSize.value), HASH_SCAN_MAX_PAGES)
  for (let candidate = 1; candidate <= maxPage; candidate += 1) {
    if (candidate === page.value) continue
    const { data } = await api.GET('/api/v1/comments', {
      params: {
        query: {
          target_type: props.targetType,
          target_id: props.targetId,
          sort: sort.value,
          page: candidate,
          page_size: pageSize.value,
        },
      },
    })
    const found = data?.items.some(
      (item) => item.id === commentId || item.replies.some((reply) => reply.id === commentId),
    )
    if (found) return candidate
  }
  return null
}

async function expandHiddenReplies() {
  const collapsible = (listData.value?.items ?? []).filter(
    (item) =>
      !expandedReplies.value[item.id] && item.reply_count > getDisplayedReplies(item).length,
  )
  if (collapsible.length === 0) return
  await Promise.allSettled(collapsible.map((item) => loadAllReplies(item.id)))
}

/**
 * Scroll to a single comment (root topic or reply floor) and flash it briefly.
 * Falls back to a bounded page scan and to expanding collapsed reply floors, so
 * deep links to older topics or nested replies still land. Returns whether the
 * comment was found.
 */
async function revealComment(commentId: number): Promise<boolean> {
  if (!Number.isSafeInteger(commentId) || commentId <= 0) return false
  await nextTick()
  if (await highlightComment(commentId)) return true
  const targetPage = await findCommentPage(commentId)
  if (targetPage && targetPage !== page.value) {
    suppressPageWatcher = true
    page.value = targetPage
    try {
      await fetchComments()
    } finally {
      suppressPageWatcher = false
    }
    await nextTick()
    if (await highlightComment(commentId)) return true
  }
  await expandHiddenReplies()
  await nextTick()
  return highlightComment(commentId)
}

/** Landing behaviour for deep links such as `/problems/1?tab=discussion#comment-123`. */
async function focusHashTarget(): Promise<void> {
  const commentId = parseCommentHash(currentCommentHash())
  if (!commentId) return
  // `route.hash`, the window `hashchange` event and parent pages can all request the
  // same anchor in one tick; reveal a given id only once at a time.
  if (pendingHashId === commentId) return
  pendingHashId = commentId
  try {
    await revealComment(commentId)
  } finally {
    if (pendingHashId === commentId) pendingHashId = null
  }
}

/**
 * Scroll to the root composer and focus the textarea. Used by parent pages
 * (e.g. the discussion plaza "post" button); silently no-ops when the composer
 * is not rendered (guest, muted, locked or insufficient growth level).
 */
async function focusComposer(): Promise<void> {
  if (!composerWrap.value) {
    scrollIntoView(sectionRoot.value, 'start')
    return
  }
  composerMode.value = 'write'
  await nextTick()
  scrollIntoView(composerWrap.value)
  if (composerInput.value) {
    composerInput.value.focus()
    return
  }
  composerWrap.value.querySelector<HTMLTextAreaElement>('textarea')?.focus()
}

function handleWindowHashChange() {
  hashFocusPending.value = true
  void focusHashTarget()
}

defineExpose({ focusComposer, revealComment })

watch([() => props.targetType, () => props.targetId], () => {
  page.value = 1
  // A target switch (e.g. another discussion channel) keeps the list anchor-free unless
  // the parent also updates the hash; stale anchors must not scan the new target.
  fetchComments()
})
watch(sort, () => {
  page.value = 1
  fetchComments()
})
watch(page, () => {
  if (!suppressPageWatcher) fetchComments()
})
watch(
  () => route.hash,
  () => {
    hashFocusPending.value = true
    void focusHashTarget()
  },
)

onMounted(() => {
  hashFocusPending.value = true
  window.addEventListener('hashchange', handleWindowHashChange)
  fetchComments()
})

onBeforeUnmount(() => {
  window.removeEventListener('hashchange', handleWindowHashChange)
  clearHighlightTimer()
})
</script>

<template>
  <div ref="sectionRoot" v-loading="loading" class="comment-section">
    <div class="cs-header">
      <div class="cs-title">
        <el-icon><ChatDotRound /></el-icon>
        <span>{{ t('comments.title', { count: listData?.total ?? 0 }) }}</span>
      </div>
      <div class="cs-tools">
        <el-radio-group v-model="sort" size="small">
          <el-radio-button value="hot">{{ t('comments.sort.hot') }}</el-radio-button>
          <el-radio-button value="newest">{{ t('comments.sort.newest') }}</el-radio-button>
          <el-radio-button value="oldest">{{ t('comments.sort.oldest') }}</el-radio-button>
        </el-radio-group>
        <el-button
          v-if="listData?.can_manage"
          size="small"
          plain
          :type="listData.target_locked ? 'success' : 'warning'"
          :icon="listData.target_locked ? Unlock : Lock"
          :loading="togglingLock"
          @click="handleToggleTargetLock"
        >
          {{ listData.target_locked ? t('comments.actions.unlockTarget') : t('comments.actions.lockTarget') }}
        </el-button>
      </div>
    </div>

    <!-- Global / Target / Account status banners -->
    <el-alert
      v-if="listData && !listData.enabled"
      type="info"
      :closable="false"
      :title="t('comments.banners.disabled')"
      class="cs-alert"
    />
    <el-alert
      v-else-if="lockBanner"
      :type="lockBanner.type"
      :closable="false"
      :title="t(lockBanner.key)"
      class="cs-alert"
    />
    <el-alert
      v-else-if="listData?.moderation_mode === 'readonly'"
      type="warning"
      :closable="false"
      :title="t('comments.banners.readonly')"
      class="cs-alert"
    />
    <el-alert
      v-else-if="listData?.moderation_mode === 'pre_moderate'"
      type="info"
      :closable="false"
      :title="t('comments.banners.preModerate')"
      class="cs-alert"
    />

    <!-- Composer or eligibility notice -->
    <template v-if="listData && listData.enabled && !hideComposerArea">
      <div v-if="!auth.isLoggedIn" class="cs-notice">
        <span>{{ t('comments.notices.loginToComment') }}</span>
        <el-button
          size="small"
          type="primary"
          plain
          @click="router.push({ path: '/login', query: { redirect: route.fullPath } })"
        >
          {{ t('nav.login') }}
        </el-button>
      </div>

      <div v-else-if="listData.mute_until" class="cs-notice cs-notice-danger">
        <div class="cluster">
          <strong>{{ t('comments.notices.mutedTitle') }}</strong>
          <span>
            {{
              isPermanentMute
                ? t('comments.notices.mutedPermanent')
                : t('comments.notices.mutedUntil', { time: formatDateTime(listData.mute_until) })
            }}
          </span>
          <span v-if="listData.mute_reason">
            ({{ listData.mute_reason }})
          </span>
        </div>
      </div>

      <div
        v-else-if="auth.isEmailRestricted && !listData.target_locked && listData.moderation_mode !== 'readonly'"
        class="cs-notice"
      >
        <span>{{ t('comments.notices.emailVerificationRequired') }}</span>
        <router-link to="/profile/security" class="cs-link">{{ t('profile.security.goVerify') }}</router-link>
      </div>

      <div
        v-else-if="!listData.can_comment && !listData.target_locked && listData.moderation_mode !== 'readonly'"
        class="cs-notice"
      >
        <span>
          {{
            t('comments.notices.pointsRequired', {
              required: listData.min_points_required,
              current: listData.user_lifetime_points,
            })
          }}
        </span>
        <router-link to="/profile" class="cs-link">{{ t('comments.notices.viewPoints') }}</router-link>
      </div>

      <div v-else-if="listData.can_comment" ref="composerWrap" class="cs-composer">
        <div class="composer-tabs">
          <button
            type="button"
            class="ctab"
            :class="{ active: composerMode === 'write' }"
            @click="composerMode = 'write'"
          >
            {{ t('comments.composer.write') }}
          </button>
          <button
            type="button"
            class="ctab"
            :class="{ active: composerMode === 'preview' }"
            @click="composerMode = 'preview'"
          >
            {{ t('comments.composer.preview') }}
          </button>
          <span class="composer-hint">{{ t('comments.composer.safetyHint') }}</span>
        </div>
        <el-input
          v-if="composerMode === 'write'"
          ref="composerInput"
          v-model="newContent"
          type="textarea"
          :rows="4"
          :maxlength="2000"
          show-word-limit
          :placeholder="t('comments.composer.placeholder')"
        />
        <div v-else class="preview-box">
          <MarkdownView v-if="newContent.trim()" :content="newContent" comment-mode />
          <span v-else class="empty-text">{{ t('comments.composer.emptyPreview') }}</span>
        </div>
        <div class="composer-footer">
          <el-checkbox v-model="newSpoiler">{{ t('comments.composer.containsSpoiler') }}</el-checkbox>
          <el-button type="primary" size="small" :loading="submitting" @click="handleSubmitRoot">
            {{ t('comments.composer.submit') }}
          </el-button>
        </div>
      </div>
    </template>

    <!-- Comments List -->
    <SkeletonBlock v-if="loading && !listData" preset="list" :rows="3" :loading="true" />
    <EmptyState
      v-else-if="listData && listData.items.length === 0 && !hideComposerArea"
      compact
      :title="t('comments.empty')"
      description=""
    />

    <div v-else-if="listData" class="cs-list">
      <article
        v-for="item in listData.items"
        :id="`comment-${item.id}`"
        :key="item.id"
        class="comment-card"
        :class="{ 'is-highlighted': highlightedId === item.id }"
      >
        <div class="c-meta">
          <div class="c-author">
            <router-link :to="`/users/${item.author.id}`" class="author-avatar">
              <UserAvatar
                :url="item.author.avatar_url"
                :username="item.author.username"
                :name="item.author.nickname"
                size="xs"
              />
            </router-link>
            <router-link :to="`/users/${item.author.id}`" class="author-link">
              {{ item.author.nickname }}
            </router-link>
            <GrowthLevelBadge :lifetime-points="item.author.lifetime_points" compact />
            <el-tag
              v-if="item.author.role !== 'user'"
              size="small"
              :type="item.author.role === 'admin' ? 'danger' : 'warning'"
              effect="plain"
            >
              {{ t(`common.role.${item.author.role}`) }}
            </el-tag>
            <el-tag v-if="item.author.solved_problem" size="small" type="success" effect="plain">
              {{ t('comments.badges.solved') }}
            </el-tag>
            <el-tag v-if="item.is_pinned" size="small" type="primary" effect="dark">
              {{ t('comments.badges.pinned') }}
            </el-tag>
            <el-tag v-if="item.status === 'pending_review'" size="small" type="warning" effect="plain">
              {{ t('comments.badges.pendingReview') }}
            </el-tag>
          </div>
          <span class="c-time tabular-nums">
            {{ formatDateTime(item.created_at) }}
            <span v-if="item.edited_at" class="edited-tag"> · {{ t('comments.badges.edited') }}</span>
          </span>
        </div>

        <!-- Body -->
        <div v-if="isPlaceholderStatus(item.status)" class="c-placeholder">
          {{ placeholderText(item.status) }}
        </div>
        <div v-else-if="editingId === item.id" class="inline-editor">
          <el-input v-model="editContent" type="textarea" :rows="3" :maxlength="2000" show-word-limit />
          <div class="composer-footer composer-footer-spaced">
            <el-checkbox v-model="editSpoiler">{{ t('comments.composer.containsSpoiler') }}</el-checkbox>
            <div class="cluster">
              <el-button size="small" @click="editingId = null">{{ t('common.actions.cancel') }}</el-button>
              <el-button size="small" type="primary" :loading="savingEdit" @click="handleSaveEdit(item)">
                {{ t('common.actions.save') }}
              </el-button>
            </div>
          </div>
        </div>
        <div v-else class="c-body">
          <div
            v-if="item.contains_spoiler && !revealedSpoilers.has(item.id)"
            class="spoiler-gate"
            @click="revealSpoiler(item.id)"
          >
            <el-icon><View /></el-icon>
            <span>{{ t('comments.spoiler.hiddenHint') }}</span>
          </div>
          <MarkdownView v-else :content="item.content_md" comment-mode />
        </div>

        <!-- Actions -->
        <div v-if="!isPlaceholderStatus(item.status)" class="c-actions">
          <button
            v-if="item.status === 'published'"
            type="button"
            class="act-btn"
            :class="{ liked: item.liked_by_me }"
            @click="handleToggleLike(item)"
          >
            <el-icon><CaretTop /></el-icon>
            <span class="tabular-nums">{{ item.like_count }}</span>
          </button>
          <button
            v-if="item.status === 'published' && listData.can_comment"
            type="button"
            class="act-btn"
            @click="startReply(item.id, item)"
          >
            <el-icon><ChatDotRound /></el-icon>
            <span>{{ t('comments.actions.reply') }}</span>
          </button>
          <button v-if="item.can_edit" type="button" class="act-btn" @click="startEdit(item)">
            <el-icon><Edit /></el-icon>
            <span>{{ t('common.actions.edit') }}</span>
          </button>
          <button v-if="item.can_delete" type="button" class="act-btn danger" @click="handleDelete(item)">
            <el-icon><Delete /></el-icon>
            <span>{{ t('common.actions.delete') }}</span>
          </button>
          <button
            v-if="listData.can_manage && item.status === 'published'"
            type="button"
            class="act-btn"
            @click="handleTogglePin(item)"
          >
            <el-icon><Top /></el-icon>
            <span>{{ item.is_pinned ? t('comments.actions.unpin') : t('comments.actions.pin') }}</span>
          </button>
          <button
            v-if="item.status === 'published' && auth.isLoggedIn && auth.user?.id !== item.author.id"
            type="button"
            class="act-btn"
            @click="openReportDialog(item.id)"
          >
            <el-icon><Flag /></el-icon>
            <span>{{ t('comments.actions.report') }}</span>
          </button>
        </div>

        <!-- Replies -->
        <div v-if="getDisplayedReplies(item).length > 0 || replyingTo?.rootId === item.id" class="replies-box">
          <div
            v-for="rep in getDisplayedReplies(item)"
            :id="`comment-${rep.id}`"
            :key="rep.id"
            class="reply-item"
            :class="{ 'is-highlighted': highlightedId === rep.id }"
          >
            <div class="c-meta">
              <div class="c-author">
                <router-link :to="`/users/${rep.author.id}`" class="author-avatar">
                  <UserAvatar
                    :url="rep.author.avatar_url"
                    :username="rep.author.username"
                    :name="rep.author.nickname"
                    size="xs"
                  />
                </router-link>
                <router-link :to="`/users/${rep.author.id}`" class="author-link">
                  {{ rep.author.nickname }}
                </router-link>
                <GrowthLevelBadge :lifetime-points="rep.author.lifetime_points" compact />
                <span v-if="rep.reply_to_nickname" class="reply-to">
                  {{ t('comments.replyTo', { name: rep.reply_to_nickname }) }}
                </span>
                <el-tag v-if="rep.status === 'pending_review'" size="small" type="warning" effect="plain">
                  {{ t('comments.badges.pendingReview') }}
                </el-tag>
              </div>
              <span class="c-time tabular-nums">{{ formatDateTime(rep.created_at) }}</span>
            </div>

            <div v-if="editingId === rep.id" class="inline-editor">
              <el-input v-model="editContent" type="textarea" :rows="2" :maxlength="2000" show-word-limit />
              <div class="composer-footer composer-footer-compact">
                <el-checkbox v-model="editSpoiler">{{ t('comments.composer.containsSpoiler') }}</el-checkbox>
                <div class="cluster">
                  <el-button size="small" @click="editingId = null">{{ t('common.actions.cancel') }}</el-button>
                  <el-button size="small" type="primary" :loading="savingEdit" @click="handleSaveEdit(rep)">
                    {{ t('common.actions.save') }}
                  </el-button>
                </div>
              </div>
            </div>
            <div v-else class="c-body reply-body">
              <div
                v-if="rep.contains_spoiler && !revealedSpoilers.has(rep.id)"
                class="spoiler-gate"
                @click="revealSpoiler(rep.id)"
              >
                <el-icon><View /></el-icon>
                <span>{{ t('comments.spoiler.hiddenHint') }}</span>
              </div>
              <MarkdownView v-else :content="rep.content_md" comment-mode />
            </div>

            <div class="c-actions">
              <button
                v-if="rep.status === 'published'"
                type="button"
                class="act-btn"
                :class="{ liked: rep.liked_by_me }"
                @click="handleToggleLike(rep)"
              >
                <el-icon><CaretTop /></el-icon>
                <span class="tabular-nums">{{ rep.like_count }}</span>
              </button>
              <button
                v-if="rep.status === 'published' && listData.can_comment"
                type="button"
                class="act-btn"
                @click="startReply(item.id, rep)"
              >
                <el-icon><ChatDotRound /></el-icon>
                <span>{{ t('comments.actions.reply') }}</span>
              </button>
              <button v-if="rep.can_edit" type="button" class="act-btn" @click="startEdit(rep)">
                <el-icon><Edit /></el-icon>
                <span>{{ t('common.actions.edit') }}</span>
              </button>
              <button v-if="rep.can_delete" type="button" class="act-btn danger" @click="handleDelete(rep)">
                <el-icon><Delete /></el-icon>
                <span>{{ t('common.actions.delete') }}</span>
              </button>
              <button
                v-if="rep.status === 'published' && auth.isLoggedIn && auth.user?.id !== rep.author.id"
                type="button"
                class="act-btn"
                @click="openReportDialog(rep.id)"
              >
                <el-icon><Flag /></el-icon>
                <span>{{ t('comments.actions.report') }}</span>
              </button>
            </div>
          </div>

          <div
            v-if="item.reply_count > getDisplayedReplies(item).length && !expandedReplies[item.id]"
            class="more-replies"
          >
            <el-button
              text
              size="small"
              type="primary"
              :loading="expandedReplies[item.id]?.loading"
              @click="loadAllReplies(item.id)"
            >
              {{ t('comments.actions.expandReplies', { count: item.reply_count }) }}
            </el-button>
          </div>

          <div v-if="replyingTo?.rootId === item.id" class="reply-composer">
            <div class="reply-composer-head">
              <span>{{ t('comments.replyTo', { name: replyingTo.nickname }) }}</span>
              <el-button text size="small" @click="replyingTo = null">{{ t('common.actions.cancel') }}</el-button>
            </div>
            <el-input
              v-model="replyContent"
              type="textarea"
              :rows="2"
              :maxlength="2000"
              show-word-limit
              :placeholder="t('comments.composer.replyPlaceholder')"
            />
            <div class="composer-footer composer-footer-compact">
              <el-checkbox v-model="replySpoiler">{{ t('comments.composer.containsSpoiler') }}</el-checkbox>
              <el-button type="primary" size="small" :loading="submittingReply" @click="handleSubmitReply">
                {{ t('comments.actions.reply') }}
              </el-button>
            </div>
          </div>
        </div>
      </article>
    </div>

    <div v-if="listData && listData.total > pageSize" class="cs-pager">
      <el-pagination
        v-model:current-page="page"
        :page-size="pageSize"
        :total="listData.total"
        layout="total, prev, pager, next"
        size="small"
        background
      />
    </div>

    <el-dialog v-model="reportVisible" :title="t('comments.report.title')" width="440px">
      <el-form label-position="top">
        <el-form-item :label="t('comments.report.reason')">
          <el-radio-group v-model="reportForm.reason" class="report-radios">
            <el-radio v-for="r in reportReasons" :key="r" :value="r">
              {{ t(`comments.report.reasons.${r}`) }}
            </el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="t('comments.report.detail')">
          <el-input
            v-model="reportForm.detail"
            type="textarea"
            :rows="3"
            :maxlength="500"
            show-word-limit
            :placeholder="t('comments.report.detailPlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="reportVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="reporting" @click="handleSubmitReport">
          {{ t('comments.report.submit') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.comment-section {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.cs-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.cs-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-md);
  font-weight: 700;
}
.cs-tools {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.cs-alert {
  margin: 0;
}
.cs-notice {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  padding: 10px 14px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.cs-notice-danger {
  border-color: var(--verdict-wa);
  color: var(--verdict-wa);
  background: var(--verdict-wa-bg);
}
.cs-link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 600;
}
.cs-composer {
  padding: 12px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.composer-tabs {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.ctab {
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-secondary);
  padding: 3px 10px;
  border-radius: var(--radius-sm);
  font-size: var(--fs-xs);
  font-weight: 600;
  cursor: pointer;
}
.ctab.active {
  background: var(--bg-surface);
  color: var(--text-primary);
  border-color: var(--border-default);
}
.composer-hint {
  margin-left: auto;
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}
.preview-box {
  min-height: 86px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  font-size: var(--fs-sm);
}
.empty-text {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.composer-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.composer-footer-spaced {
  margin-top: var(--space-2);
}
.composer-footer-compact {
  margin-top: 6px;
}
.cs-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.comment-card {
  padding: 14px;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  scroll-margin-top: calc(var(--nav-height) + var(--space-3));
  transition:
    background var(--duration-slow) var(--ease-standard),
    border-color var(--duration-slow) var(--ease-standard);
}
.comment-card.is-highlighted,
.reply-item.is-highlighted {
  border-color: var(--brand-primary);
  background: var(--bg-active);
  box-shadow: var(--focus-ring);
}
.c-meta {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin-bottom: 8px;
}
.c-author {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.author-avatar {
  display: inline-flex;
  flex: none;
  text-decoration: none;
}
.author-link {
  color: var(--text-primary);
  text-decoration: none;
  font-weight: 600;
  font-size: var(--fs-sm);
}
.author-link:hover {
  color: var(--brand-primary);
}
.c-time {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.edited-tag {
  font-style: italic;
}
.c-placeholder {
  font-size: var(--fs-sm);
  font-style: italic;
  color: var(--text-secondary);
  padding: 6px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
}
.c-body {
  font-size: var(--fs-sm);
  line-height: 1.65;
  word-break: break-word;
}
.spoiler-gate {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 8px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px dashed var(--border-default);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  cursor: pointer;
}
.spoiler-gate:hover {
  color: var(--brand-primary);
  border-color: var(--brand-primary);
}
.c-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin-top: 8px;
}
.act-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: none;
  background: transparent;
  padding: 2px 6px;
  border-radius: var(--radius-xs);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  cursor: pointer;
}
.act-btn:hover {
  background: var(--bg-subtle);
  color: var(--text-primary);
}
.act-btn.liked {
  color: var(--brand-primary);
  font-weight: 700;
}
.act-btn.danger:hover {
  color: var(--verdict-wa);
}
.replies-box {
  margin-top: 10px;
  padding-left: 14px;
  border-left: 2px solid var(--border-default);
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.reply-item {
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  scroll-margin-top: calc(var(--nav-height) + var(--space-3));
  transition:
    background var(--duration-slow) var(--ease-standard),
    border-color var(--duration-slow) var(--ease-standard);
}
.reply-to {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.reply-body {
  font-size: var(--fs-sm);
}
.more-replies {
  padding-left: 4px;
}
.reply-composer {
  padding: 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}
.reply-composer-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  margin-bottom: 6px;
}
.inline-editor {
  margin-top: 6px;
}
.cs-pager {
  display: flex;
  justify-content: flex-end;
  padding-top: 6px;
}
.report-radios {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
}
</style>
