<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { CaretTop, ChatDotRound, Lock, Search } from '@element-plus/icons-vue'
import {
  api,
  type CommentFeedItem,
  type CommentFeedScope,
  type CommentFeedSort,
  type DiscussionChannelItem,
} from '@/api/client'
import { formatRelativeTime } from '@/i18n/datetime'
import {
  commentTargetCommentHref,
  commentTargetDisplayName,
  localizedChannelName,
  type CommentTargetRef,
} from '@/utils/commentTargets'
import UserAvatar from '@/components/UserAvatar.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

const props = defineProps<{
  /** 频道字典：用于把 global 目标本地化成「#频道名」并复用色标。 */
  channels: DiscussionChannelItem[]
}>()

const PAGE_SIZE = 20
const SEARCH_MAX = 50
const SEARCH_DEBOUNCE_MS = 300
const ACCENTS = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan']

const scopes: CommentFeedScope[] = ['all', 'global', 'problem', 'contest']
const sorts: CommentFeedSort[] = ['newest', 'hot']

const { t, locale } = useI18n()
const router = useRouter()

const scope = ref<CommentFeedScope>('all')
const sort = ref<CommentFeedSort>('newest')
const keywordInput = ref('')
const appliedKeyword = ref('')
const page = ref(1)
const total = ref(0)
const items = ref<CommentFeedItem[]>([])
const loading = ref(false)
const loadError = ref(false)

let debounceTimer: number | null = null

const channelBySlug = computed(() => {
  const map = new Map<string, DiscussionChannelItem>()
  for (const channel of props.channels) map.set(channel.slug, channel)
  return map
})

function translate(key: string, named?: Record<string, unknown>): string {
  return named ? t(key, named) : t(key)
}

function targetRef(item: CommentFeedItem): CommentTargetRef {
  return {
    targetType: item.target_type,
    targetId: item.target_id,
    targetTitle: item.target_title,
    targetSlug: item.target_slug,
    targetAccent: item.target_accent,
  }
}

function channelName(item: CommentFeedItem): string | null {
  if (item.target_type !== 'global' || !item.target_slug) return null
  const channel = channelBySlug.value.get(item.target_slug)
  return channel ? localizedChannelName(channel, locale.value) : null
}

function sourceLabel(item: CommentFeedItem): string {
  return commentTargetDisplayName(targetRef(item), translate, channelName(item))
}

/** 返回 utilities.css 的 accent 类名后缀；后端 accent 已受白名单约束。 */
function sourceAccent(item: CommentFeedItem): string {
  if (item.target_type === 'global' && item.target_accent && ACCENTS.includes(item.target_accent)) {
    return item.target_accent
  }
  return item.target_type === 'contest' ? 'purple' : 'blue'
}

function sourcePillClass(item: CommentFeedItem): string {
  return 'accent-' + sourceAccent(item)
}

function scopeLabel(value: CommentFeedScope): string {
  if (value === 'global') return t('discussions.feed.scopes.global')
  if (value === 'problem') return t('discussions.feed.scopes.problem')
  if (value === 'contest') return t('discussions.feed.scopes.contest')
  return t('discussions.feed.scopes.all')
}

function sortLabel(value: CommentFeedSort): string {
  return value === 'hot' ? t('discussions.feed.sorts.hot') : t('discussions.feed.sorts.newest')
}

function roleLabel(role: string): string {
  if (role === 'admin') return t('common.role.admin')
  if (role === 'teacher') return t('common.role.teacher')
  return t('common.role.user')
}

async function loadFeed() {
  loading.value = true
  loadError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/comments/feed', {
      params: {
        query: {
          scope: scope.value,
          sort: sort.value,
          q: appliedKeyword.value || undefined,
          page: page.value,
          page_size: PAGE_SIZE,
        },
      },
    })
    if (error || !data) {
      loadError.value = true
      items.value = []
      total.value = 0
      return
    }
    items.value = data.items
    total.value = data.total
  } catch {
    loadError.value = true
    items.value = []
    total.value = 0
  } finally {
    loading.value = false
  }
}

function reload(resetPage = true) {
  if (resetPage && page.value !== 1) {
    // 页码 watcher 会触发加载，避免重复请求
    page.value = 1
    return
  }
  void loadFeed()
}

function applyKeyword(value: string) {
  const next = value.trim().slice(0, SEARCH_MAX)
  keywordInput.value = next
  if (appliedKeyword.value === next) return
  appliedKeyword.value = next
  reload()
}

function onKeywordInput() {
  if (debounceTimer !== null) {
    window.clearTimeout(debounceTimer)
    debounceTimer = null
  }
  const value = keywordInput.value.trim()
  if (value.length === 0) {
    // 清空即时生效，无需等待防抖
    applyKeyword('')
    return
  }
  debounceTimer = window.setTimeout(() => {
    debounceTimer = null
    applyKeyword(value)
  }, SEARCH_DEBOUNCE_MS)
}

function onKeywordClear() {
  if (debounceTimer !== null) {
    window.clearTimeout(debounceTimer)
    debounceTimer = null
  }
  applyKeyword('')
}

function setScope(next: CommentFeedScope) {
  if (scope.value === next) return
  scope.value = next
  reload()
}

function resetFilters() {
  scope.value = 'all'
  sort.value = 'newest'
  keywordInput.value = ''
  appliedKeyword.value = ''
  reload()
}

function openItem(item: CommentFeedItem) {
  void router.push(commentTargetCommentHref(targetRef(item), item.id))
}

watch(page, () => {
  void loadFeed()
})

watch(sort, () => {
  reload()
})

onMounted(() => {
  void loadFeed()
})

onBeforeUnmount(() => {
  if (debounceTimer !== null) {
    window.clearTimeout(debounceTimer)
    debounceTimer = null
  }
})
</script>

<template>
  <div class="feed-panel">
    <div class="surface-card feed-toolbar">
      <div class="filter-chips" role="group" :aria-label="t('discussions.feed.scopeLabel')">
        <button
          v-for="value in scopes"
          :key="value"
          type="button"
          class="filter-chip"
          :class="{ active: scope === value }"
          @click="setScope(value)"
        >
          {{ scopeLabel(value) }}
        </button>
      </div>
      <div class="feed-actions">
        <el-input
          v-model="keywordInput"
          class="feed-search"
          size="small"
          clearable
          :maxlength="SEARCH_MAX"
          :placeholder="t('discussions.feed.searchPlaceholder')"
          @input="onKeywordInput"
          @clear="onKeywordClear"
        >
          <template #prefix>
            <el-icon><Search /></el-icon>
          </template>
        </el-input>
        <el-radio-group v-model="sort" size="small" :aria-label="t('discussions.feed.sortLabel')">
          <el-radio-button v-for="value in sorts" :key="value" :value="value">
            {{ sortLabel(value) }}
          </el-radio-button>
        </el-radio-group>
      </div>
    </div>

    <p v-if="sort === 'hot'" class="feed-hint">{{ t('discussions.feed.hotHint') }}</p>

    <SkeletonBlock v-if="loading" class="feed-loading" preset="list" :rows="4" :loading="true" />
    <div v-else-if="loadError" class="surface-card">
      <EmptyState
        variant="error"
        compact
        :title="t('discussions.feed.errorTitle')"
        :description="t('discussions.feed.errorDescription')"
        @retry="reload(false)"
      />
    </div>
    <div v-else-if="items.length === 0" class="surface-card">
      <EmptyState
        variant="no-result"
        compact
        :title="t('discussions.feed.emptyTitle')"
        :description="t('discussions.feed.emptyDescription')"
        @reset="resetFilters"
      />
    </div>
    <div v-else class="feed-list">
      <article
        v-for="item in items"
        :key="item.id"
        class="surface-card feed-card"
        role="link"
        tabindex="0"
        @click="openItem(item)"
        @keydown.enter.prevent="openItem(item)"
        @keydown.space.prevent="openItem(item)"
      >
        <div class="feed-top">
          <span class="source-pill" :class="sourcePillClass(item)">{{ sourceLabel(item) }}</span>
          <span class="feed-time tabular-nums">{{ formatRelativeTime(item.created_at) }}</span>
        </div>
        <p v-if="item.contains_spoiler" class="feed-excerpt is-spoiler">
          <el-icon><Lock /></el-icon>
          <span>{{ t('discussions.feed.spoiler') }}</span>
        </p>
        <p v-else class="feed-excerpt">{{ item.excerpt }}</p>
        <div class="feed-bottom">
          <span class="feed-author">
            <UserAvatar
              :url="item.author.avatar_url"
              :username="item.author.username"
              :name="item.author.nickname"
              size="xs"
            />
            <span class="feed-author-name">{{ item.author.nickname }}</span>
            <GrowthLevelBadge :lifetime-points="item.author.lifetime_points" compact />
            <el-tag
              v-if="item.author.role !== 'user'"
              size="small"
              :type="item.author.role === 'admin' ? 'danger' : 'warning'"
              effect="plain"
            >
              {{ roleLabel(item.author.role) }}
            </el-tag>
          </span>
          <span class="feed-stats tabular-nums">
            <span class="feed-stat" :title="t('discussions.feed.likes', { count: item.like_count })">
              <el-icon><CaretTop /></el-icon>{{ item.like_count }}
            </span>
            <span class="feed-stat" :title="t('discussions.feed.replies', { count: item.reply_count })">
              <el-icon><ChatDotRound /></el-icon>{{ item.reply_count }}
            </span>
          </span>
        </div>
      </article>
    </div>

    <div v-if="!loading && !loadError && total > PAGE_SIZE" class="feed-pager">
      <el-pagination
        v-model:current-page="page"
        :page-size="PAGE_SIZE"
        :total="total"
        layout="prev, pager, next"
        size="small"
        background
      />
    </div>
  </div>
</template>

<style scoped>
.feed-panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  min-width: 0;
}

.feed-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
  padding: var(--space-3) var(--space-4);
}

.filter-chips {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

.filter-chip {
  padding: var(--space-1) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-pill);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-family: inherit;
  font-size: var(--fs-xs);
  font-weight: var(--fw-medium);
  cursor: pointer;
  transition: all var(--duration-fast) var(--ease-standard);
}

.filter-chip:hover {
  border-color: var(--brand-primary);
  color: var(--brand-primary);
}

.filter-chip.active {
  border-color: var(--brand-primary);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
}

.feed-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.feed-search {
  width: 240px;
}

.feed-hint {
  margin: 0;
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}

.feed-loading {
  padding: var(--space-3) var(--space-4);
}

.feed-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.feed-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-4);
  cursor: pointer;
  transition:
    border-color var(--duration-fast) var(--ease-standard),
    background var(--duration-fast) var(--ease-standard);
}

.feed-card:hover {
  border-color: var(--border-strong);
  background: var(--bg-hover);
}

.feed-card:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: 2px;
}

.feed-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
}

.source-pill {
  display: inline-flex;
  align-items: center;
  max-width: 60%;
  overflow: hidden;
  padding: 1px var(--space-2);
  border-radius: var(--radius-pill);
  background: var(--accent-bg);
  color: var(--accent);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.feed-time {
  flex: none;
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}

.feed-excerpt {
  display: -webkit-box;
  overflow: hidden;
  margin: 0;
  color: var(--text-primary);
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  word-break: break-word;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.feed-excerpt.is-spoiler {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  color: var(--text-secondary);
  font-style: italic;
}

.feed-bottom {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.feed-author,
.feed-stats {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.feed-author-name {
  overflow: hidden;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.feed-stats {
  gap: var(--space-3);
  color: var(--text-tertiary);
  font-size: var(--fs-xs);
}

.feed-stat {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.feed-pager {
  display: flex;
  justify-content: flex-end;
  padding-top: var(--space-1);
}

@media (max-width: 767.98px) {
  .feed-search {
    width: 100%;
  }

  .feed-actions {
    width: 100%;
  }

  .filter-chip {
    padding: var(--space-1) var(--space-2);
  }
}
</style>
