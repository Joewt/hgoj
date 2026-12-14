<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api, type AnnouncementRow } from '@/api/client'
import { formatDate, formatDateTime } from '@/i18n/datetime'
import { useHomeDashboard } from '@/composables/useHomeDashboard'
import { useAuthStore } from '@/stores/auth'
import MarkdownView from '@/components/MarkdownView.vue'
import TrendChart from '@/components/TrendChart.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import StatTile from '@/components/ui/StatTile.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import HomeHero from '@/components/home/HomeHero.vue'
import ContestSpotlight from '@/components/home/ContestSpotlight.vue'
import RecentSubmissions from '@/components/home/RecentSubmissions.vue'
import RankPreview from '@/components/home/RankPreview.vue'
import RecentDiscussions from '@/components/home/RecentDiscussions.vue'
import FeaturedLists from '@/components/home/FeaturedLists.vue'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()

const {
  homeLoading,
  homeError,
  overview,
  trend,
  announcements,
  spotlight,
  recentSubmissions,
  featuredLists,
  commentsEnabled,
  recentDiscussions,
  rankTab,
  rankLoading,
  rankError,
  practiceItems,
  practiceMe,
  ratingItems,
  ratingMe,
  ratingLoading,
  ratingError,
  phase,
  remainingMs,
  passRate,
  loadHome,
  reloadRank,
  setRankTab,
} = useHomeDashboard()

const activeAnnouncement = ref<AnnouncementRow | null>(null)
const randomLoading = ref(false)

async function openRandomProblem() {
  if (randomLoading.value) return
  randomLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/problems/random')
    if (error || !data) {
      ElMessage.error(t('home.hero.randomFailed'))
      return
    }
    router.push(`/problems/${data.problem_id}`)
  } catch {
    ElMessage.error(t('home.hero.randomFailed'))
  } finally {
    randomLoading.value = false
  }
}
</script>

<template>
  <div class="page-container">
    <section class="hero-band">
      <HomeHero @random="openRandomProblem" />
      <ContestSpotlight
        v-if="spotlight && phase"
        :contest="spotlight"
        :phase="phase"
        :remaining-ms="remainingMs"
      />
      <aside v-else class="contest-spotlight-empty" aria-live="off">
        <span class="empty-eyebrow">{{ t('home.spotlight.title') }}</span>
        <h2 class="empty-title">{{ t('home.spotlight.emptyTitle') }}</h2>
        <p class="empty-hint">{{ t('home.spotlight.emptyHint') }}</p>
        <router-link to="/contests" class="empty-link">
          {{ t('home.spotlight.allContests') }} →
        </router-link>
      </aside>
    </section>

    <div v-if="homeError" class="surface-card home-error">
      <EmptyState
        variant="error"
        :title="t('home.error.title')"
        :description="t('home.error.description')"
        @retry="loadHome"
      />
    </div>

    <template v-else>
      <section class="stats-band surface-card" :aria-label="t('home.stats.title')">
        <div class="stat-cell">
          <StatTile
            :label="t('home.stats.todaySubmissions')"
            :value="overview?.today_submissions ?? '—'"
          />
          <span v-if="overview" class="stat-extra tabular-nums">
            {{ t('home.stats.totalSubmissions', { count: overview.total_submissions }) }}
          </span>
        </div>
        <div class="stat-cell">
          <StatTile
            :label="t('home.stats.todayAccepted')"
            :value="overview?.today_accepted ?? '—'"
            tone="success"
          />
        </div>
        <div class="stat-cell">
          <StatTile
            :label="t('home.stats.publicProblems')"
            :value="overview?.total_problems ?? '—'"
            tone="brand"
          />
        </div>
        <div class="stat-cell">
          <StatTile
            :label="t('home.stats.registeredUsers')"
            :value="overview?.total_users ?? '—'"
          />
        </div>
        <div class="rate-cell">
          <div class="rate-top">
            <span class="rate-label">{{ t('home.stats.passRate') }}</span>
            <span class="rate-value tabular-nums" :class="{ 'tone-ac': passRate !== null }">
              {{ passRate === null ? '—' : `${passRate}%` }}
            </span>
          </div>
          <!-- style-allow: 进度条宽度由今日通过率计算 -->
          <div class="rate-track">
            <div class="rate-fill" :style="{ width: `${passRate ?? 0}%` }" />
          </div>
          <span class="rate-hint">{{ t('home.stats.passRateHint') }}</span>
        </div>
      </section>

      <div class="content-grid">
        <div class="col-main">
          <RecentSubmissions
            :items="recentSubmissions"
            :loading="homeLoading"
            :error="false"
            @retry="loadHome"
          />

          <SectionCard :title="t('home.trend.title')">
            <template #header-extra>
              <router-link class="card-link" to="/status">
                {{ t('home.trend.viewAll') }} →
              </router-link>
            </template>
            <SkeletonBlock
              v-if="homeLoading && trend.length === 0"
              preset="list"
              :rows="3"
              :loading="true"
            />
            <EmptyState
              v-else-if="trend.length === 0"
              compact
              :title="t('home.trend.empty')"
              description=""
            />
            <TrendChart v-else :data="trend" />
          </SectionCard>

          <RecentDiscussions
            v-if="commentsEnabled"
            :items="recentDiscussions"
            :loading="homeLoading"
          />
        </div>

        <aside class="col-side">
          <RankPreview
            :tab="rankTab"
            :practice="practiceItems"
            :practice-me="practiceMe"
            :rating="ratingItems"
            :rating-me="ratingMe"
            :loading="rankLoading"
            :error="rankError"
            :rating-loading="ratingLoading"
            :rating-error="ratingError"
            @update:tab="setRankTab"
            @retry="reloadRank"
          />

          <SectionCard :title="t('home.announcements.title')" :padded="false">
            <SkeletonBlock
              v-if="homeLoading && announcements.length === 0"
              class="card-pad"
              preset="list"
              :rows="3"
              :loading="true"
            />
            <div v-else-if="announcements.length === 0" class="card-pad">
              <EmptyState compact :title="t('home.announcements.empty')" description="" />
            </div>
            <div v-else class="ann-list">
              <button
                v-for="ann in announcements"
                :key="ann.id"
                type="button"
                class="ann-item"
                @click="activeAnnouncement = ann"
              >
                <span class="ann-main">
                  <span v-if="ann.is_pinned" class="ann-pin">{{ t('home.announcements.pinned') }}</span>
                  <span class="ann-title">{{ ann.title }}</span>
                </span>
                <span class="ann-meta tabular-nums">{{ formatDate(ann.published_at) }}</span>
              </button>
            </div>
          </SectionCard>

          <FeaturedLists
            v-if="homeLoading || featuredLists.length > 0"
            :items="featuredLists"
            :is-logged-in="auth.isLoggedIn"
            :loading="homeLoading"
          />
        </aside>
      </div>
    </template>

    <el-dialog
      :model-value="activeAnnouncement !== null"
      :title="activeAnnouncement?.title ?? ''"
      width="680px"
      @close="activeAnnouncement = null"
    >
      <template v-if="activeAnnouncement">
        <div class="dialog-meta">
          {{ t('home.announcements.publishedAt', { time: formatDateTime(activeAnnouncement.published_at) }) }} ·
          {{ activeAnnouncement.author_nickname ?? t('home.announcements.adminFallback') }}
        </div>
        <MarkdownView :content="activeAnnouncement.content_md" />
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.hero-band {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 340px;
  gap: var(--space-6);
  align-items: center;
  padding: var(--space-5) var(--space-6);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-xl);
  background:
    linear-gradient(
      135deg,
      var(--accent-blue-bg),
      var(--accent-purple-bg) 55%,
      var(--accent-emerald-bg)
    ),
    var(--bg-surface);
}

.contest-spotlight-empty {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-width: 0;
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-lg);
  background: var(--bg-surface);
  box-shadow: var(--shadow-sm);
}

.empty-eyebrow {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  letter-spacing: 0.4px;
}

.empty-title {
  margin: 0;
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.empty-hint {
  margin: 0;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  line-height: var(--lh-normal);
}

.empty-link {
  margin-top: var(--space-1);
  color: var(--brand-primary);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}

.empty-link:hover {
  text-decoration: underline;
}

.empty-link:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: 2px;
  border-radius: var(--radius-xs);
}

.stats-band {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr)) 220px;
  margin-top: var(--space-4);
}

.stat-cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: var(--space-3) var(--space-4);
  border-left: 1px solid var(--border-default);
}

.stat-cell:first-child {
  border-left: none;
}

.stat-extra {
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}

.rate-cell {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 6px;
  padding: var(--space-3) var(--space-4);
  border-left: 1px solid var(--border-default);
}

.rate-top {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--space-2);
}

.rate-label,
.rate-hint {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}

.rate-hint {
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}

.rate-value {
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}

.tone-ac {
  color: var(--verdict-ac);
}

.rate-track {
  overflow: hidden;
  height: 6px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
}

.rate-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--verdict-ac);
}

.content-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.9fr) minmax(0, 1fr);
  gap: var(--space-4);
  align-items: start;
  margin-top: var(--space-4);
}

.col-main,
.col-side {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  min-width: 0;
}

.home-error {
  margin-top: var(--space-4);
}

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

.ann-list {
  display: flex;
  flex-direction: column;
}

.ann-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  height: 42px;
  padding: 0 var(--space-5);
  border: none;
  border-bottom: 1px solid var(--border-default);
  background: transparent;
  color: inherit;
  font-family: inherit;
  text-align: left;
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-standard);
}

.ann-item:last-child {
  border-bottom: none;
}

.ann-item:hover {
  background: var(--bg-hover);
}

.ann-item:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}

.ann-main {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.ann-pin {
  flex-shrink: 0;
  padding: 1px 5px;
  border-radius: var(--radius-xs);
  background: var(--accent-amber-bg);
  color: var(--accent-amber);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-bold);
}

.ann-title {
  overflow: hidden;
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ann-meta {
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
  white-space: nowrap;
}

.dialog-meta {
  margin-bottom: var(--space-3);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}

@media (max-width: 1279.98px) {
  .hero-band {
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: var(--space-5);
    padding: var(--space-4) var(--space-5);
  }

  .stats-band {
    grid-template-columns: repeat(4, minmax(0, 1fr)) 200px;
  }

  .content-grid {
    grid-template-columns: minmax(0, 1.7fr) minmax(0, 1fr);
  }
}

@media (max-width: 1023.98px) {
  .hero-band {
    grid-template-columns: 1fr;
  }

  .stats-band {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .stat-cell:nth-child(3) {
    border-left: none;
  }

  .stat-cell:nth-child(n + 3) {
    border-top: 1px solid var(--border-default);
  }

  .rate-cell {
    grid-column: 1 / -1;
    border-left: none;
    border-top: 1px solid var(--border-default);
  }

  .content-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 767.98px) {
  .hero-band {
    padding: var(--space-4);
  }

  .content-grid {
    grid-template-columns: 1fr;
  }

  .stat-extra {
    display: none;
  }

  .ann-meta {
    display: none;
  }
}
</style>
