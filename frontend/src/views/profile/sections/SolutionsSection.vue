<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Coin, Star } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CommentStatus,
  type MySolutionItem,
} from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import EmptyState from '@/components/ui/EmptyState.vue'
import SectionHeader from '../SectionHeader.vue'

const { t } = useI18n()

const loading = ref(false)
const items = ref<MySolutionItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = 15
const statusFilter = ref<CommentStatus | ''>('')

const statusOptions: CommentStatus[] = [
  'published',
  'pending_review',
  'hidden_by_reports',
  'deleted_by_admin',
  'deleted_by_author',
]

function statusTagType(status: CommentStatus): 'success' | 'warning' | 'danger' | 'info' {
  switch (status) {
    case 'published':
      return 'success'
    case 'pending_review':
      return 'warning'
    case 'hidden_by_reports':
    case 'deleted_by_admin':
      return 'danger'
    default:
      return 'info'
  }
}

async function fetchMySolutions() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/solutions/me', {
      params: {
        query: {
          status: statusFilter.value || undefined,
          page: page.value,
          page_size: pageSize,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
  } finally {
    loading.value = false
  }
}

watch(statusFilter, () => {
  page.value = 1
  void fetchMySolutions()
})

onMounted(() => {
  void fetchMySolutions()
})
</script>

<template>
  <section>
    <SectionHeader :title="t('solutions.my.title')" :subtitle="t('solutions.my.subtitle')">
      <el-select
        v-model="statusFilter"
        size="small"
        clearable
        :placeholder="t('solutions.my.statusAll')"
        class="status-select"
      >
        <el-option
          v-for="s in statusOptions"
          :key="s"
          :label="t(`adminComments.statuses.${s}`)"
          :value="s"
        />
      </el-select>
    </SectionHeader>

    <div v-loading="loading" class="surface-card solutions-card">
      <EmptyState
        v-if="!loading && items.length === 0"
        compact
        :title="t('solutions.my.empty')"
        :description="t('solutions.my.emptyHint')"
      />

      <div v-else class="solution-list">
        <article v-for="item in items" :key="item.id" class="solution-row">
          <div class="row-top">
            <div class="row-badges">
              <el-tag size="small" :type="statusTagType(item.status)" effect="plain">
                {{ t(`adminComments.statuses.${item.status}`) }}
              </el-tag>
              <el-tag v-if="item.is_pinned" size="small" type="warning" effect="plain">
                {{ t('solutions.pinnedBadge') }}
              </el-tag>
              <el-tag v-if="item.is_featured" size="small" type="success" effect="plain">
                {{ t('solutions.featuredBadge') }}
              </el-tag>
              <el-tag size="small" effect="plain">
                {{ item.language_name ?? t('solutions.genericLanguage') }}
              </el-tag>
            </div>
            <span class="row-time tabular-nums">{{ formatDateTime(item.created_at) }}</span>
          </div>

          <div class="row-main">
            <router-link
              :to="`/problems/${item.problem_id}?tab=solutions#solution-${item.id}`"
              class="solution-title"
            >
              {{ item.title }}
            </router-link>
            <router-link :to="`/problems/${item.problem_id}`" class="problem-link">
              #{{ item.problem_id }} {{ item.problem_title }}
            </router-link>
            <p v-if="item.summary" class="solution-summary">{{ item.summary }}</p>
            <p v-if="item.moderation_reason" class="moderation-note">
              {{ t('solutions.detail.moderationReason', { reason: item.moderation_reason }) }}
            </p>
          </div>

          <div class="row-footer">
            <div class="row-metrics tabular-nums">
              <span class="metric">
                <el-icon><Star /></el-icon>
                {{ t('solutions.stats.likes', { count: item.like_count }) }}
              </span>
              <span class="metric tip-metric">
                <el-icon><Coin /></el-icon>
                {{ t('solutions.stats.tipsCount', { count: item.tip_count }) }}
                ({{ item.tip_points_total }})
              </span>
            </div>
            <router-link
              :to="`/problems/${item.problem_id}?tab=solutions#solution-${item.id}`"
              class="view-link"
            >
              {{ t('solutions.my.viewProblem') }} →
            </router-link>
          </div>
        </article>
      </div>

      <div v-if="total > pageSize" class="pager">
        <el-pagination
          v-model:current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          background
          size="small"
          @current-change="fetchMySolutions"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.status-select {
  width: 150px;
}

.solutions-card {
  padding: var(--space-4) var(--space-5);
}

.solution-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.solution-row {
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.row-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.row-badges {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

.row-time {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}

.row-main {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.solution-title {
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
  text-decoration: none;
}

.solution-title:hover {
  color: var(--brand-primary);
}

.problem-link {
  font-size: var(--fs-xs);
  color: var(--brand-primary);
  text-decoration: none;
}

.problem-link:hover {
  text-decoration: underline;
}

.solution-summary {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.moderation-note {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--verdict-wa);
}

.row-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding-top: var(--space-1);
  border-top: 1px dashed var(--border-default);
}

.row-metrics {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.metric {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.tip-metric {
  color: var(--points-coin);
  font-weight: var(--fw-medium);
}

.view-link {
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--brand-primary);
  text-decoration: none;
}

.view-link:hover {
  text-decoration: underline;
}

.pager {
  display: flex;
  justify-content: flex-end;
  padding-top: var(--space-4);
}
</style>
