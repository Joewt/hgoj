<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { CaretTop, ChatDotRound } from '@element-plus/icons-vue'
import type { CommentFeedItem } from '@/api/client'
import { formatRelativeTime } from '@/i18n/datetime'
import {
  commentTargetAccentColor,
  commentTargetCommentHref,
  commentTargetDisplayName,
  type CommentTargetRef,
} from '@/utils/commentTargets'
import SectionCard from '@/components/ui/SectionCard.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'

const props = withDefaults(
  defineProps<{
    items: CommentFeedItem[]
    loading: boolean
    /** comments_enabled = false 时整卡隐藏（由首页聚合接口下发）。 */
    enabled?: boolean
  }>(),
  { enabled: true },
)

const { t } = useI18n()
const router = useRouter()

/** 适配 commentTargets 的 camelCase 目标引用（feed 数据为 snake_case）。 */
function targetRef(item: CommentFeedItem): CommentTargetRef {
  return {
    targetType: item.target_type,
    targetId: item.target_id,
    targetTitle: item.target_title,
    targetSlug: item.target_slug,
    targetAccent: item.target_accent,
  }
}

function translate(key: string, named?: Record<string, unknown>): string {
  return named ? t(key, named) : t(key)
}

function sourceLabel(item: CommentFeedItem): string {
  // 首页没有频道字典；global 动态的 target_title 即频道名（后端 COALESCE(dc.name)），
  // 用它渲染「#频道名」，缺失时回退为「讨论广场」。
  if (item.target_type === 'global' && item.target_title) {
    return t('comments.targets.channelTag', { name: item.target_title })
  }
  return commentTargetDisplayName(targetRef(item), translate)
}

/** 首页没有频道字典，仅使用动态流自带的 accent（后端白名单内）；其余按目标类型取品牌色。 */
function sourceAccent(item: CommentFeedItem): string {
  if (item.target_type === 'global') return commentTargetAccentColor(item.target_accent)
  return item.target_type === 'contest' ? 'var(--accent-purple)' : 'var(--accent-blue)'
}

function openItem(item: CommentFeedItem) {
  void router.push(commentTargetCommentHref(targetRef(item), item.id))
}
</script>

<template>
  <SectionCard v-if="props.enabled" class="recent-discussions" :title="t('home.discussions.title')" :padded="false">
    <template #header-extra>
      <router-link class="card-link" to="/discussions">
        {{ t('home.discussions.viewAll') }} →
      </router-link>
    </template>

    <SkeletonBlock v-if="loading && items.length === 0" class="card-pad" preset="list" :rows="4" :loading="true" />
    <div v-else-if="items.length === 0" class="card-pad">
      <EmptyState compact :title="t('home.discussions.empty')" :description="t('home.discussions.emptyHint')" />
    </div>
    <div v-else class="rd-list">
      <article
        v-for="item in items"
        :key="item.id"
        class="rd-row"
        role="link"
        tabindex="0"
        @click="openItem(item)"
        @keydown.enter.prevent="openItem(item)"
        @keydown.space.prevent="openItem(item)"
      >
        <div class="rd-main">
          <div class="rd-line1">
            <!-- style-allow: accent 由后端白名单色标驱动 -->
            <span class="rd-source" :style="{ color: sourceAccent(item) }">{{ sourceLabel(item) }}</span>
            <span v-if="item.contains_spoiler" class="rd-excerpt is-spoiler">
              {{ t('home.discussions.spoiler') }}
            </span>
            <span v-else class="rd-excerpt">{{ item.excerpt }}</span>
          </div>
          <div class="rd-line2">
            <UserAvatar
              :url="item.author.avatar_url"
              :username="item.author.username"
              :name="item.author.nickname"
              size="xs"
            />
            <span class="rd-author">{{ item.author.nickname }}</span>
            <GrowthLevelBadge :lifetime-points="item.author.lifetime_points" compact />
            <span class="rd-dot">·</span>
            <span class="rd-time tabular-nums">{{ formatRelativeTime(item.created_at) }}</span>
          </div>
        </div>
        <div class="rd-stats tabular-nums">
          <span class="rd-stat" :title="t('discussions.feed.likes', { count: item.like_count })">
            <el-icon><CaretTop /></el-icon>{{ item.like_count }}
          </span>
          <span class="rd-stat" :title="t('discussions.feed.replies', { count: item.reply_count })">
            <el-icon><ChatDotRound /></el-icon>{{ item.reply_count }}
          </span>
        </div>
      </article>
    </div>
  </SectionCard>
</template>

<style scoped>
.card-pad {
  padding: var(--space-4) var(--space-5);
}

.card-link {
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  text-decoration: none;
  white-space: nowrap;
}

.card-link:hover {
  color: var(--brand-primary);
}

.rd-list {
  display: flex;
  flex-direction: column;
}

.rd-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-5);
  border-bottom: 1px solid var(--border-default);
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-standard);
}

.rd-row:last-child {
  border-bottom: none;
}

.rd-row:hover {
  background: var(--bg-hover);
}

.rd-row:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}

.rd-main {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  min-width: 0;
}

.rd-line1 {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.rd-source {
  flex: none;
  max-width: 180px;
  overflow: hidden;
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rd-excerpt {
  overflow: hidden;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rd-excerpt.is-spoiler {
  color: var(--text-tertiary);
  font-style: italic;
}

.rd-line2 {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}

.rd-author {
  overflow: hidden;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rd-time {
  color: var(--text-tertiary);
  white-space: nowrap;
}

.rd-stats {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--space-3);
  color: var(--text-tertiary);
  font-size: var(--fs-xs);
}

.rd-stat {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

@media (max-width: 767.98px) {
  .rd-row {
    padding: var(--space-2) var(--space-3);
  }

  .rd-source {
    max-width: 96px;
  }
}
</style>
