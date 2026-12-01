<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { School, User, Trophy, Calendar } from '@element-plus/icons-vue'
import type { PublicUserProfile } from '@/api/client'
import UserAvatar from '@/components/UserAvatar.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import RatingBadge from '@/components/RatingBadge.vue'
import { formatDate } from '@/i18n/datetime'

const props = defineProps<{
  profile: PublicUserProfile
  isSelf: boolean
}>()

const { t } = useI18n()

const LANG_ACCENTS = ['blue', 'amber', 'emerald', 'purple', 'cyan'] as const

const languages = computed(() => {
  const list = props.profile.language_stats
  const total = list.reduce((a, l) => a + l.accepted, 0)
  return list.slice(0, 3).map((l, i) => ({
    ...l,
    pct: total > 0 ? Math.round((l.accepted / total) * 100) : 0,
    accent: LANG_ACCENTS[i % LANG_ACCENTS.length],
  }))
})
</script>

<template>
  <aside class="home-aside" :aria-label="t('profile.home.asideLabel')">
    <div class="avatar-wrap">
      <UserAvatar
        :url="profile.avatar_url"
        :username="profile.username"
        :name="profile.nickname"
        size="fluid"
      />
    </div>
    <div class="identity">
      <h1 class="nickname">{{ profile.nickname }}</h1>
      <div class="username">{{ '@' }}{{ profile.username }}</div>
    </div>

    <div class="rest">
      <p v-if="profile.bio" class="bio">{{ profile.bio }}</p>
      <router-link v-if="isSelf" to="/profile/settings" class="edit-link">
        <el-button class="w-full">{{ t('profile.home.editProfile') }}</el-button>
      </router-link>

      <div class="badges">
        <GrowthLevelBadge :lifetime-points="profile.lifetime_points" show-title />
        <RatingBadge :rating="profile.rating" :rated-count="profile.rated_contest_count" show-title />
      </div>

      <ul class="meta">
        <li v-if="profile.school">
          <el-icon><School /></el-icon><span>{{ profile.school }}</span>
        </li>
        <li>
          <el-icon><User /></el-icon><span>{{ t(`common.role.${profile.role}`) }}</span>
        </li>
        <li v-if="profile.global_solved_rank != null || profile.global_rating_rank != null">
          <el-icon><Trophy /></el-icon>
          <span>
            <template v-if="profile.global_solved_rank != null">
              {{ t('profile.home.solvedRank', { rank: profile.global_solved_rank }) }}
            </template>
            <template v-if="profile.global_solved_rank != null && profile.global_rating_rank != null"> · </template>
            <template v-if="profile.global_rating_rank != null">
              {{ t('profile.home.ratingRank', { rank: profile.global_rating_rank }) }}
            </template>
          </span>
        </li>
        <li>
          <el-icon><Calendar /></el-icon>
          <span>{{ t('profile.home.joinedAt', { date: formatDate(profile.created_at) }) }}</span>
        </li>
      </ul>

      <div class="aside-section">
        <h3>{{ t('profile.home.languages') }}</h3>
        <template v-if="languages.length">
          <div class="lang-bar" aria-hidden="true">
            <i
              v-for="l in languages"
              :key="l.language_id"
              :class="`accent-bg-${l.accent}`"
              :style="{ flexGrow: l.accepted }"
            />
          </div>
          <div v-for="l in languages" :key="l.language_id" class="lang-row">
            <span class="lang-name"><i class="dot" :class="`accent-bg-${l.accent}`" />{{ l.name }}</span>
            <span class="muted tabular-nums">{{ l.pct }}%</span>
          </div>
        </template>
        <p v-else class="muted empty">{{ t('profile.home.noLanguages') }}</p>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.home-aside {
  position: sticky;
  top: calc(var(--nav-height) + var(--space-6));
  min-width: 0;
}
.avatar-wrap {
  max-width: 260px;
}
.avatar-wrap :deep(.user-avatar) {
  box-shadow: var(--shadow-xs);
}
.identity {
  margin-top: var(--space-4);
  min-width: 0;
}
.nickname {
  margin: 0;
  font-size: var(--fs-3xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
  word-break: break-word;
}
.username {
  font-size: var(--fs-xl);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
  word-break: break-all;
}
.bio {
  margin: var(--space-3) 0;
  font-size: var(--fs-md);
  line-height: var(--lh-normal);
  white-space: pre-wrap;
  word-break: break-word;
}
.edit-link {
  display: block;
  margin: var(--space-3) 0;
}
.badges {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin: var(--space-3) 0;
}
.meta {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: var(--space-4) 0 0;
  padding: 0;
  list-style: none;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.meta li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}
.meta .el-icon {
  flex: none;
}
.aside-section {
  margin-top: var(--space-5);
  padding-top: var(--space-4);
  border-top: 1px solid var(--border-default);
}
.aside-section h3 {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
}
.lang-bar {
  display: flex;
  gap: 2px;
  height: 8px;
  margin-bottom: var(--space-3);
  overflow: hidden;
  border-radius: var(--radius-pill);
}
.lang-bar i {
  display: block;
  flex-basis: 0;
  min-width: 4px;
}
.lang-row {
  display: flex;
  justify-content: space-between;
  margin-bottom: 6px;
  font-size: var(--fs-sm);
}
.lang-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}
.accent-bg-blue { background: var(--accent-blue); }
.accent-bg-amber { background: var(--accent-amber); }
.accent-bg-emerald { background: var(--accent-emerald); }
.accent-bg-purple { background: var(--accent-purple); }
.accent-bg-cyan { background: var(--accent-cyan); }
.muted {
  color: var(--text-secondary);
}
.empty {
  margin: 0;
  font-size: var(--fs-sm);
}
@media (max-width: 767.98px) {
  .home-aside {
    position: static;
    display: grid;
    grid-template-columns: 72px minmax(0, 1fr);
    column-gap: var(--space-4);
    align-items: center;
  }
  .avatar-wrap {
    width: 72px;
  }
  .identity {
    margin-top: 0;
  }
  .nickname {
    font-size: var(--fs-2xl);
  }
  .username {
    font-size: var(--fs-base);
  }
  .rest {
    grid-column: 1 / -1;
  }
  .meta {
    flex-direction: row;
    flex-wrap: wrap;
    gap: 6px var(--space-4);
  }
  .aside-section {
    display: none;
  }
}
</style>
