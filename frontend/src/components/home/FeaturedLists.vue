<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { ProblemListSummary } from '@/api/client'
import SectionCard from '@/components/ui/SectionCard.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

defineProps<{
  items: ProblemListSummary[]
  isLoggedIn: boolean
  loading: boolean
}>()

const { t } = useI18n()

const themeColors: Record<string, string> = {
  blue: 'var(--accent-blue)',
  emerald: 'var(--accent-emerald)',
  purple: 'var(--accent-purple)',
  amber: 'var(--accent-amber)',
  rose: 'var(--accent-rose)',
  cyan: 'var(--accent-cyan)',
}

function themeColor(theme: string | null | undefined): string {
  return themeColors[theme ?? ''] ?? 'var(--accent-blue)'
}

function solvedPercent(list: ProblemListSummary): number {
  if (!list.problem_count) return 0
  return Math.min(100, Math.round((list.solved_count / list.problem_count) * 100))
}
</script>

<template>
  <SectionCard :title="t('home.lists.title')" :padded="false">
    <template #header-extra>
      <router-link class="card-link" to="/lists">{{ t('home.lists.viewAll') }} →</router-link>
    </template>

    <SkeletonBlock
      v-if="loading"
      class="card-pad"
      preset="list"
      :rows="3"
      :loading="true"
    />
    <div v-else-if="items.length === 0" class="card-pad">
      <EmptyState compact :title="t('home.lists.empty')" description="" />
    </div>
    <template v-else>
      <router-link
        v-for="item in items"
        :key="item.id"
        :to="`/lists/${item.id}`"
        class="list-item"
      >
        <div class="list-top">
          <!-- style-allow: 色点颜色由题单 cover_theme 数据驱动 -->
          <span class="list-dot" :style="{ background: themeColor(item.cover_theme) }" />
          <span class="list-title">{{ item.title }}</span>
          <span class="list-count tabular-nums">
            {{ t('home.lists.problemCount', { count: item.problem_count }) }}
          </span>
        </div>
        <!-- style-allow: 进度条宽度由已完成题数计算 -->
        <div class="list-track">
          <div class="list-fill" :style="{ width: `${solvedPercent(item)}%` }" />
        </div>
        <span v-if="isLoggedIn" class="list-meta tabular-nums">
          {{ t('home.lists.solved', { solved: item.solved_count, total: item.problem_count }) }}
        </span>
      </router-link>
    </template>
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

.list-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 11px var(--space-5);
  border-bottom: 1px solid var(--border-default);
  color: inherit;
  text-decoration: none;
  transition: background var(--duration-fast) var(--ease-standard);
}

.list-item:last-child {
  border-bottom: none;
}

.list-item:hover {
  background: var(--bg-hover);
}

.list-item:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}

.list-top {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.list-dot {
  flex-shrink: 0;
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.list-title {
  flex: 1;
  overflow: hidden;
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.list-count {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  white-space: nowrap;
}

.list-track {
  overflow: hidden;
  height: 4px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
}

.list-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--brand-primary);
}

.list-meta {
  color: var(--text-tertiary);
  font-size: var(--fs-2xs);
}
</style>
