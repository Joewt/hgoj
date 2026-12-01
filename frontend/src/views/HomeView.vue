<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { api, type AnnouncementRow, type DailySubmissionStat, type StatsOverview } from '@/api/client'
import { formatDate, formatDateTime } from '@/i18n/datetime'
import MarkdownView from '@/components/MarkdownView.vue'
import TrendChart from '@/components/TrendChart.vue'
import StatTile from '@/components/ui/StatTile.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

const { t } = useI18n()
const loading = ref(true)
const overview = ref<StatsOverview | null>(null)
const trend = ref<DailySubmissionStat[]>([])
const announcements = ref<AnnouncementRow[]>([])
const activeAnnouncement = ref<AnnouncementRow | null>(null)

onMounted(async () => {
  loading.value = true
  try {
    const [ovRes, trRes, anRes] = await Promise.all([
      api.GET('/api/v1/stats/overview'),
      api.GET('/api/v1/stats/submissions', { params: { query: { days: 7 } } }),
      api.GET('/api/v1/announcements', { params: { query: { page: 1, page_size: 10 } } }),
    ])
    if (ovRes.data) overview.value = ovRes.data
    if (trRes.data) trend.value = trRes.data
    if (anRes.data) announcements.value = anRes.data.items
  } finally {
    loading.value = false
  }
})
</script>

<template>
  <div class="page-container">
    <div class="hero-row">
      <div>
        <h1 class="hero-title">{{ t('home.hero.title') }}</h1>
        <p class="hero-sub">{{ t('home.hero.subtitle') }}</p>
      </div>
      <div class="hero-actions">
        <router-link to="/problems"><el-button type="primary">{{ t('home.hero.startProblems') }}</el-button></router-link>
        <router-link to="/contests"><el-button>{{ t('home.hero.viewContests') }}</el-button></router-link>
      </div>
    </div>

    <SkeletonBlock v-if="loading && !overview" preset="card" :rows="4" :loading="true" class="home-sk" />
    <div v-else-if="overview" class="stats-grid">
      <StatTile :label="t('home.stats.todaySubmissions')" :value="overview.today_submissions" />
      <StatTile :label="t('home.stats.todayAccepted')" :value="overview.today_accepted" tone="success" />
      <StatTile :label="t('home.stats.publicProblems')" :value="overview.total_problems" tone="brand" />
      <StatTile :label="t('home.stats.registeredUsers')" :value="overview.total_users" />
    </div>

    <div class="content-grid">
      <section class="surface-card panel">
        <h2>{{ t('home.announcements.title') }}</h2>
        <SkeletonBlock v-if="loading && announcements.length === 0" preset="list" :rows="3" :loading="true" />
        <EmptyState
          v-else-if="announcements.length === 0"
          compact
          :title="t('home.announcements.empty')"
          description=""
        />
        <div v-else class="ann-list">
          <article
            v-for="ann in announcements"
            :key="ann.id"
            class="ann-item"
            @click="activeAnnouncement = ann"
          >
            <div class="ann-top">
              <el-tag v-if="ann.is_pinned" size="small" type="warning" effect="plain">{{ t('home.announcements.pinned') }}</el-tag>
              <span class="ann-title">{{ ann.title }}</span>
            </div>
            <span class="ann-meta tabular-nums">
              {{ ann.author_nickname ?? t('home.announcements.adminFallback') }} · {{ formatDate(ann.published_at) }}
            </span>
          </article>
        </div>
      </section>

      <section class="surface-card panel">
        <h2>{{ t('home.trend.title') }}</h2>
        <SkeletonBlock v-if="loading && trend.length === 0" preset="list" :rows="3" :loading="true" />
        <TrendChart v-else-if="trend.length" :data="trend" />
      </section>
    </div>

    <el-dialog v-model="activeAnnouncement" :title="activeAnnouncement?.title ?? ''" width="680px">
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
.hero-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-5);
  flex-wrap: wrap;
}
.hero-title { margin: 0; font-size: var(--fs-3xl); font-weight: var(--fw-bold); }
.hero-sub { margin: 5px 0 0; font-size: var(--fs-base); color: var(--text-secondary); }
.hero-actions { display: flex; gap: var(--space-2); }
.hero-actions a { text-decoration: none; }

.home-sk { margin-bottom: var(--space-5); }

.stats-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: var(--space-4);
  margin-bottom: var(--space-5);
}

.content-grid {
  display: grid;
  grid-template-columns: 1.2fr 1fr;
  gap: var(--space-4);
}

@media (max-width: 1023.98px) {
  .content-grid { grid-template-columns: 1fr; }
}

.panel { padding: var(--space-5); }
.panel h2 { margin: 0 0 var(--space-3); font-size: var(--fs-lg); font-weight: var(--fw-bold); }

.ann-list { display: flex; flex-direction: column; }
.ann-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: 11px var(--space-2);
  border-bottom: 1px solid var(--border-default);
  cursor: pointer;
  border-radius: var(--radius-sm);
  transition: background var(--duration-fast) var(--ease-standard);
}
.ann-item:hover { background: var(--bg-hover); }
.ann-top { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
.ann-title { font-size: var(--fs-base); font-weight: var(--fw-medium); }
.ann-meta { font-size: var(--fs-xs); color: var(--text-secondary); white-space: nowrap; }
.dialog-meta { font-size: var(--fs-xs); color: var(--text-secondary); margin-bottom: var(--space-3); }
</style>
