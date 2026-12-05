<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter, type LocationQueryRaw } from 'vue-router'
import { ElMessage } from 'element-plus'
import { ChatDotRound, EditPen, Lock } from '@element-plus/icons-vue'
import { api, type DiscussionChannelItem } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { formatNumber } from '@/i18n/datetime'
import { localizedChannelDescription, localizedChannelName } from '@/utils/commentTargets'
import CommentSection from '@/components/comments/CommentSection.vue'
import DiscussionFeedList from './components/DiscussionFeedList.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

/**
 * CommentSection 对外暴露的方法（fe-core 实现）。
 * 这里只声明用得到的两个方法并做防御式可选调用，避免与其内部实现耦合。
 */
interface CommentSectionExposed {
  focusComposer?: () => Promise<void> | void
  revealComment?: (commentId: number) => Promise<boolean> | boolean
}

const ACCENTS = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan']

const { t, locale } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const channels = ref<DiscussionChannelItem[]>([])
const channelsLoading = ref(true)
const channelsError = ref(false)
const commentsEnabled = ref(true)
const activeSlug = ref<string | null>(null)
const commentSectionRef = ref<any>(null)

const isFeedView = computed(() => route.query.view === 'feed')

const activeChannel = computed<DiscussionChannelItem | null>(() => {
  if (!activeSlug.value) return null
  return channels.value.find((channel) => channel.slug === activeSlug.value) ?? null
})

const todayCount = computed(() =>
  channels.value.reduce((sum, channel) => sum + Number(channel.today_count ?? 0), 0),
)
const topicCount = computed(() =>
  channels.value.reduce((sum, channel) => sum + Number(channel.comment_count ?? 0), 0),
)

function accentClass(accent?: string | null): string {
  return accent && ACCENTS.includes(accent) ? accent : 'blue'
}

function channelName(channel: DiscussionChannelItem): string {
  return localizedChannelName(channel, locale.value)
}

function channelDescription(channel: DiscussionChannelItem): string {
  return localizedChannelDescription(channel, locale.value)
}

function queryChannelSlug(): string | null {
  const value = route.query.channel
  return typeof value === 'string' && value.length > 0 ? value : null
}

function matchedChannel(slug: string | null): DiscussionChannelItem | null {
  if (!slug) return null
  return channels.value.find((channel) => channel.slug === slug) ?? null
}

async function loadChannels() {
  channelsLoading.value = true
  channelsError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/discussion-channels')
    if (error || !data) {
      channelsError.value = true
      channels.value = []
      return
    }
    // 公开接口对所有角色只返回可见频道，这里仍做一次防御性过滤。
    channels.value = data.items.filter((channel) => channel.is_visible !== false)
    commentsEnabled.value = data.enabled
    resolveInitialSelection()
  } catch {
    channelsError.value = true
    channels.value = []
  } finally {
    channelsLoading.value = false
  }
}

/**
 * 首次进入按 URL query 选中频道；query 缺失或非法时回退到第一个可见频道，
 * 并把规范化后的 slug 写回地址栏（replace，不污染历史）。
 */
function resolveInitialSelection() {
  if (channels.value.length === 0) {
    activeSlug.value = null
    return
  }
  if (isFeedView.value) {
    activeSlug.value = null
    return
  }
  const requested = matchedChannel(queryChannelSlug())
  const target = requested ?? channels.value[0]
  activeSlug.value = target.slug
  if (queryChannelSlug() !== target.slug) {
    const query: LocationQueryRaw = { ...route.query, channel: target.slug }
    delete query.view
    void router.replace({ query, hash: route.hash })
  }
}

/** 响应浏览器前进/后退或外部链接带来的 query 变化。 */
function syncFromQuery() {
  if (channels.value.length === 0) return
  if (isFeedView.value) {
    activeSlug.value = null
    return
  }
  const target = matchedChannel(queryChannelSlug()) ?? channels.value[0]
  activeSlug.value = target.slug
}

async function selectChannel(slug: string) {
  if (activeSlug.value === slug && !isFeedView.value) return
  activeSlug.value = slug
  const query: LocationQueryRaw = { ...route.query, channel: slug }
  delete query.view
  // 切换频道时不保留指向旧频道楼层的锚点
  await router.replace({ query, hash: '' })
}

async function selectFeed() {
  activeSlug.value = null
  const query: LocationQueryRaw = { ...route.query }
  delete query.channel
  query.view = 'feed'
  // 动态流视图没有楼层锚点
  await router.replace({ query, hash: '' })
}

function commentIdFromHash(): number | null {
  const match = /^#comment-(\d+)$/.exec(route.hash)
  return match ? Number(match[1]) : null
}

async function revealHashComment() {
  const id = commentIdFromHash()
  if (!id || isFeedView.value) return
  await nextTick()
  await commentSectionRef.value?.revealComment?.(id)
}

/** Header「发布讨论」：聚焦当前频道发表框；在动态流视图时先切回默认频道。 */
async function focusComposer() {
  if (!commentsEnabled.value) {
    ElMessage.warning(t('discussions.messages.commentsDisabled'))
    return
  }
  if (isFeedView.value || !activeChannel.value) {
    const target = channels.value[0]
    if (!target) {
      ElMessage.warning(t('discussions.messages.noChannel'))
      return
    }
    await selectChannel(target.slug)
    await nextTick()
    await nextTick()
  }
  const section = commentSectionRef.value as CommentSectionExposed | null
  if (section?.focusComposer) {
    await section.focusComposer()
    return
  }
  // 兜底：讨论区尚未挂载时滚动到评论区容器
  document.querySelector('.comments-wrap')?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

watch(
  () => route.query.channel,
  () => {
    syncFromQuery()
    void revealHashComment()
  },
)

watch(
  () => route.query.view,
  () => {
    syncFromQuery()
    void revealHashComment()
  },
)

watch(
  () => route.hash,
  () => {
    void revealHashComment()
  },
)

watch(activeSlug, () => {
  void revealHashComment()
})

onMounted(() => {
  void loadChannels()
})
</script>

<template>
  <div class="page-container discussions-page">
    <section class="surface-card plaza-header">
      <div class="plaza-head-main">
        <h1 class="plaza-title">{{ t('discussions.title') }}</h1>
        <p class="plaza-subtitle">{{ t('discussions.subtitle') }}</p>
        <div class="kpi-strip tabular-nums">
          <div class="kpi-item">
            <span class="kpi-value tone-today">{{ formatNumber(todayCount) }}</span>
            <span class="kpi-label">{{ t('discussions.header.today') }}</span>
          </div>
          <span class="kpi-div" />
          <div class="kpi-item">
            <span class="kpi-value">{{ formatNumber(topicCount) }}</span>
            <span class="kpi-label">{{ t('discussions.header.topics') }}</span>
          </div>
          <span class="kpi-div" />
          <div class="kpi-item">
            <span class="kpi-value tone-channels">{{ channels.length }}</span>
            <span class="kpi-label">{{ t('discussions.header.channels') }}</span>
          </div>
        </div>
      </div>
      <div class="plaza-head-actions">
        <router-link v-if="auth.isLoggedIn" to="/profile/comments" class="ghost-link">
          <el-icon><ChatDotRound /></el-icon>
          <span>{{ t('discussions.header.myComments') }}</span>
        </router-link>
        <el-button type="primary" size="small" :icon="EditPen" @click="focusComposer">
          {{ t('discussions.header.compose') }}
        </el-button>
      </div>
    </section>

    <div class="plaza-grid">
      <aside class="plaza-sidebar">
        <div class="surface-card side-card">
          <div class="side-title">{{ t('discussions.channels.title') }}</div>
          <SkeletonBlock v-if="channelsLoading" preset="list" :rows="4" :loading="true" />
          <div v-else-if="channels.length === 0" class="side-empty">
            {{ t('discussions.channels.emptyTitle') }}
          </div>
          <div v-else class="channel-list">
            <button
              v-for="channel in channels"
              :key="channel.id"
              type="button"
              class="channel-btn"
              :class="{ active: !isFeedView && activeSlug === channel.slug }"
              @click="selectChannel(channel.slug)"
            >
              <span class="channel-head">
                <span class="channel-dot" :class="'accent-' + accentClass(channel.accent)" />
                <span class="channel-name">{{ channelName(channel) }}</span>
                <span v-if="channel.comments_locked" class="channel-lock" :title="t('discussions.channels.locked')">
                  <el-icon><Lock /></el-icon>
                </span>
              </span>
              <span class="channel-desc">{{ channelDescription(channel) }}</span>
              <span class="channel-meta tabular-nums">
                <span>{{ t('discussions.channels.topics', { count: channel.comment_count }) }}</span>
                <span class="channel-today">{{ t('discussions.channels.today', { count: channel.today_count }) }}</span>
              </span>
            </button>
          </div>

          <template v-if="!channelsLoading && !channelsError">
            <div class="side-divider" />
            <button
              type="button"
              class="channel-btn feed-entry"
              :class="{ active: isFeedView }"
              @click="selectFeed"
            >
              <span class="channel-head">
                <span class="channel-dot accent-cyan" />
                <span class="channel-name">{{ t('discussions.channels.feed') }}</span>
              </span>
              <span class="channel-desc">{{ t('discussions.channels.feedHint') }}</span>
            </button>
          </template>
        </div>

        <div class="surface-card rules-card">
          <h3 class="side-title">{{ t('discussions.rules.title') }}</h3>
          <ul class="rules-list">
            <li>{{ t('discussions.rules.points') }}</li>
            <li>{{ t('discussions.rules.markdown') }}</li>
            <li>{{ t('discussions.rules.contest') }}</li>
            <li>{{ t('discussions.rules.review') }}</li>
          </ul>
        </div>
      </aside>

      <section class="plaza-main">
        <SkeletonBlock
          v-if="channelsLoading"
          class="main-loading surface-card"
          preset="list"
          :rows="6"
          :loading="true"
        />
        <div v-else-if="channelsError" class="surface-card">
          <EmptyState
            variant="error"
            :title="t('discussions.channels.loadFailedTitle')"
            :description="t('discussions.channels.loadFailedDescription')"
            @retry="loadChannels"
          />
        </div>
        <DiscussionFeedList v-else-if="isFeedView" :channels="channels" />
        <div v-else-if="channels.length === 0" class="surface-card">
          <EmptyState
            :title="t('discussions.channels.emptyTitle')"
            :description="t('discussions.channels.emptyDescription')"
          />
        </div>
        <div v-else-if="!commentsEnabled" class="surface-card">
          <EmptyState
            variant="forbidden"
            :title="t('discussions.channels.commentsDisabledTitle')"
            :description="t('discussions.channels.commentsDisabledDescription')"
          >
            <template #actions>
              <el-button size="small" plain @click="selectFeed">
                {{ t('discussions.channels.feed') }}
              </el-button>
            </template>
          </EmptyState>
        </div>
        <template v-else-if="activeChannel">
          <div class="surface-card channel-banner" :class="'accent-' + accentClass(activeChannel.accent)">
            <div class="cb-head">
              <h2 class="cb-title">{{ channelName(activeChannel) }}</h2>
              <span class="cb-today tabular-nums">
                {{ t('discussions.channels.banner.today', { count: activeChannel.today_count }) }}
              </span>
              <span v-if="activeChannel.comments_locked" class="cb-lock">
                <el-icon><Lock /></el-icon>
                <span>{{ t('discussions.channels.banner.lockedBadge') }}</span>
              </span>
            </div>
            <p class="cb-desc">{{ channelDescription(activeChannel) }}</p>
            <p class="cb-meta tabular-nums">
              {{ t('discussions.channels.banner.topics', { count: activeChannel.comment_count }) }}
            </p>
          </div>
          <div class="surface-card comments-wrap">
            <CommentSection ref="commentSectionRef" target-type="global" :target-id="activeChannel.id" />
          </div>
        </template>
      </section>
    </div>
  </div>
</template>

<style scoped>
.discussions-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.plaza-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  flex-wrap: wrap;
  padding: var(--space-5) var(--space-6);
  background:
    linear-gradient(135deg, var(--accent-blue-bg), var(--accent-purple-bg) 60%, var(--accent-cyan-bg)),
    var(--bg-surface);
}

.plaza-head-main {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-width: 0;
}

.plaza-title {
  margin: 0;
  font-size: var(--fs-3xl);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.plaza-subtitle {
  margin: 0;
  max-width: 720px;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
}

.kpi-strip {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-top: var(--space-1);
}

.kpi-item {
  display: flex;
  align-items: baseline;
  gap: var(--space-1);
}

.kpi-value {
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.tone-today {
  color: var(--brand-primary);
}

.tone-channels {
  color: var(--accent-emerald);
}

.kpi-label {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}

.kpi-div {
  width: 1px;
  height: 22px;
  background: var(--border-default);
}

.plaza-head-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.ghost-link {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-pill);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  text-decoration: none;
}

.ghost-link:hover {
  border-color: var(--brand-primary);
  color: var(--brand-primary);
}

.plaza-grid {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr);
  gap: var(--space-4);
  align-items: start;
}

.plaza-sidebar,
.plaza-main {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  min-width: 0;
}

.side-card {
  padding: var(--space-3);
}

.side-title {
  margin: 0 0 var(--space-2);
  padding: 0 var(--space-1);
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-bold);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.side-empty {
  padding: var(--space-3) var(--space-2);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}

.channel-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.channel-btn {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  width: 100%;
  padding: var(--space-2);
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  background: transparent;
  color: inherit;
  font-family: inherit;
  text-align: left;
  cursor: pointer;
  transition:
    background var(--duration-fast) var(--ease-standard),
    border-color var(--duration-fast) var(--ease-standard);
}

.channel-btn:hover {
  background: var(--bg-hover);
}

.channel-btn.active {
  border-color: var(--border-default);
  background: var(--bg-subtle);
}

.channel-btn:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}

.channel-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.channel-dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: var(--radius-pill);
  background: var(--accent);
}

.channel-name {
  overflow: hidden;
  color: var(--text-primary);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.channel-lock {
  display: inline-flex;
  flex: none;
  align-items: center;
  color: var(--accent-amber);
  font-size: var(--fs-2xs);
}

.channel-desc {
  overflow: hidden;
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.channel-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--text-secondary);
  font-size: var(--fs-2xs);
}

.channel-today {
  color: var(--accent-emerald);
}

.side-divider {
  height: 1px;
  margin: var(--space-2) var(--space-1);
  background: var(--border-default);
}

.feed-entry .channel-desc {
  white-space: normal;
}

.rules-card {
  padding: var(--space-4);
}

.rules-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.rules-list li {
  position: relative;
  padding-left: var(--space-3);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  line-height: var(--lh-relaxed);
}

.rules-list li::before {
  position: absolute;
  top: 7px;
  left: 0;
  width: 4px;
  height: 4px;
  border-radius: var(--radius-pill);
  background: var(--border-strong);
  content: '';
}

.main-loading {
  padding: var(--space-4) var(--space-5);
}

.channel-banner {
  padding: var(--space-4) var(--space-5);
  border-left: 3px solid var(--accent);
}

.cb-head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.cb-title {
  margin: 0;
  font-size: var(--fs-xl);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.cb-today {
  color: var(--accent-emerald);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}

.cb-lock {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: 1px var(--space-2);
  border-radius: var(--radius-pill);
  background: var(--accent-amber-bg);
  color: var(--accent-amber);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
}

.cb-desc {
  margin: var(--space-2) 0 0;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
}

.cb-meta {
  margin: var(--space-1) 0 0;
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}

.comments-wrap {
  padding: var(--space-4) var(--space-5);
}

@media (max-width: 1023.98px) {
  .plaza-grid {
    grid-template-columns: 1fr;
  }

  .plaza-sidebar {
    gap: var(--space-2);
  }

  .side-card {
    padding: var(--space-2);
  }

  .side-title {
    display: none;
  }

  .channel-list {
    flex-direction: row;
    overflow-x: auto;
    gap: var(--space-2);
    padding-bottom: var(--space-1);
  }

  .channel-btn {
    flex: none;
    width: 220px;
    border-color: var(--border-default);
    background: var(--bg-surface);
  }

  .channel-btn.feed-entry {
    width: 180px;
  }

  .side-empty {
    padding: var(--space-2);
  }

  .rules-card {
    display: none;
  }
}

@media (max-width: 767.98px) {
  .plaza-header {
    padding: var(--space-4);
  }

  .plaza-title {
    font-size: var(--fs-2xl);
  }

  .plaza-head-actions {
    width: 100%;
  }

  .kpi-strip {
    flex-wrap: wrap;
  }

  .comments-wrap {
    padding: var(--space-3);
  }
}
</style>
