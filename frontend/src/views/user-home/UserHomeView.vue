<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  type PublicUserProfile,
  type UserActivityResponse,
  type UserRatingHistoryItem,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import UserHomeAside from './UserHomeAside.vue'
import OverviewTab from './tabs/OverviewTab.vue'
import RatingTab from './tabs/RatingTab.vue'
import SolvedTab from './tabs/SolvedTab.vue'

type TabKey = 'overview' | 'rating' | 'solved'
const TABS: TabKey[] = ['overview', 'rating', 'solved']

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const userId = computed(() => Number(route.params.id))
const isSelf = computed(() => auth.user?.id === userId.value)

const loading = ref(true)
const notFound = ref(false)
const profile = ref<PublicUserProfile | null>(null)
const ratingHistory = ref<UserRatingHistoryItem[]>([])
const activity = ref<UserActivityResponse | null>(null)
const activityLoading = ref(false)
const activityYear = ref<number | null>(null)

const tab = computed<TabKey>(() => {
  const q = String(route.query.tab ?? '')
  return (TABS as string[]).includes(q) ? (q as TabKey) : 'overview'
})

function setTab(next: TabKey) {
  router.replace({ query: { ...route.query, tab: next === 'overview' ? undefined : next } })
}

async function loadActivity() {
  if (!userId.value) return
  activityLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/users/{id}/activity', {
      params: {
        path: { id: userId.value },
        query: { year: activityYear.value ?? undefined },
      },
    })
    activity.value = data ?? null
  } finally {
    activityLoading.value = false
  }
}

async function load() {
  if (!Number.isFinite(userId.value) || userId.value <= 0) {
    notFound.value = true
    loading.value = false
    return
  }
  loading.value = true
  notFound.value = false
  activityYear.value = null
  try {
    const [profRes, histRes] = await Promise.all([
      api.GET('/api/v1/users/{id}', { params: { path: { id: userId.value } } }),
      api.GET('/api/v1/users/{id}/rating-history', { params: { path: { id: userId.value } } }),
      loadActivity(),
    ])
    if (!profRes.data) {
      notFound.value = true
      profile.value = null
      return
    }
    profile.value = profRes.data
    ratingHistory.value = histRes.data ?? []
  } finally {
    loading.value = false
  }
}

function onYearChange(y: number | null) {
  activityYear.value = y
  loadActivity()
}

const tabs = computed(() => {
  const p = profile.value
  return [
    { key: 'overview' as const, label: t('profile.home.tabs.overview'), count: null },
    { key: 'rating' as const, label: t('profile.home.tabs.rating'), count: p?.rated_contest_count ?? 0 },
    { key: 'solved' as const, label: t('profile.home.tabs.solved'), count: p?.solved_problem_ids.length ?? 0 },
  ]
})

watch(userId, load, { immediate: true })
</script>

<template>
  <div class="page-container user-home">
    <div v-if="loading && !profile" class="home-grid">
      <div class="surface-card skeleton-pad"><SkeletonBlock preset="card" :rows="3" :loading="true" /></div>
      <div class="surface-card skeleton-pad"><SkeletonBlock preset="article" :rows="8" :loading="true" /></div>
    </div>

    <EmptyState v-else-if="notFound" variant="no-result" :title="t('profile.home.notFound')" description="" />

    <template v-else-if="profile">
      <div v-if="isSelf" class="self-banner">
        <span>{{ t('profile.home.selfBanner') }}</span>
        <router-link to="/profile/overview">
          <el-button size="small">{{ t('profile.home.enterCenter') }}</el-button>
        </router-link>
      </div>

      <div class="home-grid">
        <UserHomeAside :profile="profile" :is-self="isSelf" />

        <section class="home-main">
          <nav class="home-tabs" role="tablist" :aria-label="t('profile.home.tabsLabel')">
            <button
              v-for="tb in tabs"
              :key="tb.key"
              type="button"
              role="tab"
              :aria-selected="tab === tb.key"
              :class="{ on: tab === tb.key }"
              @click="setTab(tb.key)"
            >
              {{ tb.label }}
              <span v-if="tb.count !== null" class="count tabular-nums">{{ tb.count }}</span>
            </button>
          </nav>

          <OverviewTab
            v-if="tab === 'overview'"
            :profile="profile"
            :rating-history="ratingHistory"
            :activity="activity"
            :activity-loading="activityLoading"
            :activity-year="activityYear"
            @update:activity-year="onYearChange"
            @go-tab="setTab"
          />
          <RatingTab v-else-if="tab === 'rating'" :profile="profile" :history="ratingHistory" />
          <SolvedTab v-else :profile="profile" />
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.self-banner {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  margin-bottom: var(--space-5);
  border-radius: var(--radius-md);
  background: var(--accent-blue-bg);
  font-size: var(--fs-sm);
}
.self-banner a {
  margin-left: auto;
  flex: none;
}
.home-grid {
  display: grid;
  grid-template-columns: var(--profile-aside-width) minmax(0, 1fr);
  gap: var(--space-8);
  align-items: start;
}
.skeleton-pad {
  padding: var(--space-5);
}
.home-main {
  min-width: 0;
}
.home-tabs {
  display: flex;
  gap: var(--space-1);
  margin-bottom: var(--space-5);
  border-bottom: 1px solid var(--border-default);
  overflow-x: auto;
  scrollbar-width: none;
}
.home-tabs button {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-bottom: -1px;
  padding: var(--space-3);
  border: 0;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-base);
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-standard);
}
.home-tabs button:hover {
  color: var(--text-primary);
}
.home-tabs button.on {
  color: var(--text-primary);
  font-weight: var(--fw-semibold);
  border-bottom-color: var(--brand-primary);
}
.count {
  padding: 0 7px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-regular);
}
@media (max-width: 1023.98px) {
  .home-grid {
    --profile-aside-width: 240px;
    gap: var(--space-5);
  }
}
@media (max-width: 767.98px) {
  .home-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
  }
  .self-banner {
    flex-direction: column;
    align-items: flex-start;
  }
  .self-banner a {
    margin-left: 0;
  }
}
</style>
