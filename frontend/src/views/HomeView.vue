<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { api, type AnnouncementRow, type DailySubmissionStat, type StatsOverview } from '@/api/client'
import { formatDate, formatDateTime } from '@/i18n/datetime'
import MarkdownView from '@/components/MarkdownView.vue'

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
  <div v-loading="loading" class="page-container">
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

    <div v-if="overview" class="stats-grid tabular-nums">
      <div class="surface-card stat-card">
        <span class="stat-label">{{ t('home.stats.todaySubmissions') }}</span>
        <span class="stat-value">{{ overview.today_submissions }}</span>
      </div>
      <div class="surface-card stat-card">
        <span class="stat-label">{{ t('home.stats.todayAccepted') }}</span>
        <span class="stat-value ac">{{ overview.today_accepted }}</span>
      </div>
      <div class="surface-card stat-card">
        <span class="stat-label">{{ t('home.stats.publicProblems') }}</span>
        <span class="stat-value">{{ overview.total_problems }}</span>
      </div>
      <div class="surface-card stat-card">
        <span class="stat-label">{{ t('home.stats.registeredUsers') }}</span>
        <span class="stat-value">{{ overview.total_users }}</span>
      </div>
    </div>

    <div class="content-grid">
      <section class="surface-card panel">
        <h2>{{ t('home.announcements.title') }}</h2>
        <div v-if="announcements.length === 0" class="empty-note">{{ t('home.announcements.empty') }}</div>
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
        <TrendChart v-if="trend.length" :data="trend" />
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

<script lang="ts">
import TrendChart from '@/components/TrendChart.vue'
export default { components: { TrendChart } }
</script>

<style scoped>
.hero-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 22px;
  flex-wrap: wrap;
}
.hero-title { margin: 0; font-size: 24px; font-weight: 700; }
.hero-sub { margin: 5px 0 0; font-size: 14px; color: var(--text-secondary); }
.hero-actions { display: flex; gap: 10px; }
.hero-actions a { text-decoration: none; }

.stats-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: 14px;
  margin-bottom: 20px;
}

.stat-card {
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.stat-label { font-size: 13px; color: var(--text-secondary); }
.stat-value { font-size: 26px; font-weight: 700; color: var(--text-primary); }
.stat-value.ac { color: var(--verdict-ac); }

.content-grid {
  display: grid;
  grid-template-columns: 1.2fr 1fr;
  gap: 18px;
}

@media (max-width: 900px) {
  .content-grid { grid-template-columns: 1fr; }
}

.panel { padding: 20px; }
.panel h2 { margin: 0 0 14px; font-size: 16px; font-weight: 700; }

.ann-list { display: flex; flex-direction: column; }
.ann-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 8px;
  border-bottom: 1px solid var(--border-default);
  cursor: pointer;
  border-radius: 6px;
}
.ann-item:hover { background: var(--bg-subtle); }
.ann-top { display: flex; align-items: center; gap: 8px; min-width: 0; }
.ann-title { font-size: 14px; font-weight: 500; }
.ann-meta { font-size: 12px; color: var(--text-secondary); white-space: nowrap; }
.empty-note { color: var(--text-secondary); font-size: 13.5px; padding: 12px 0; }
.dialog-meta { font-size: 12.5px; color: var(--text-secondary); margin-bottom: 14px; }
</style>
