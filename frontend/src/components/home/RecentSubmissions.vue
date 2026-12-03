<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { SubmissionSummary } from '@/api/client'
import { formatRelativeTime } from '@/i18n/datetime'
import ResultBadge from '@/components/ResultBadge.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

defineProps<{
  items: SubmissionSummary[]
  loading: boolean
  error: boolean
}>()

const emit = defineEmits<{
  (e: 'retry'): void
}>()

const { t } = useI18n()
</script>

<template>
  <SectionCard :title="t('home.recent.title')" :padded="false">
    <template #header-extra>
      <router-link class="card-link" to="/status">{{ t('home.recent.viewAll') }} →</router-link>
    </template>

    <SkeletonBlock v-if="loading" class="card-pad" preset="list" :rows="6" :loading="true" />
    <div v-else-if="error" class="card-pad">
      <EmptyState variant="error" compact @retry="emit('retry')" />
    </div>
    <div v-else-if="items.length === 0" class="card-pad">
      <EmptyState compact :title="t('home.recent.empty')" description="" />
    </div>
    <div v-else class="sub-list">
      <router-link
        v-for="item in items"
        :key="item.id"
        :to="`/submissions/${item.id}`"
        class="sub-row"
      >
        <span class="sub-id">#{{ item.id }}</span>
        <span class="sub-problem">{{ item.problem_title }}</span>
        <span class="sub-user">{{ item.nickname }}</span>
        <ResultBadge compact :status="item.status" :result="item.result" :masked="item.is_masked" />
        <span class="sub-lang">{{ item.language_name }}</span>
        <span class="sub-time tabular-nums">{{ formatRelativeTime(item.queued_at) }}</span>
      </router-link>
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

.sub-row {
  display: grid;
  grid-template-columns: 64px minmax(0, 1fr) 92px 132px 74px 76px;
  align-items: center;
  gap: var(--space-2);
  height: 44px;
  padding: 0 var(--space-5);
  border-bottom: 1px solid var(--border-default);
  color: inherit;
  font-size: var(--fs-sm);
  text-decoration: none;
  transition: background var(--duration-fast) var(--ease-standard);
}

.sub-row:last-child {
  border-bottom: none;
}

.sub-row:hover {
  background: var(--bg-hover);
}

.sub-row:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
}

.sub-id {
  overflow: hidden;
  color: var(--text-tertiary);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sub-problem {
  overflow: hidden;
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sub-user {
  overflow: hidden;
  color: var(--text-secondary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sub-lang {
  overflow: hidden;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sub-time {
  color: var(--text-tertiary);
  font-size: var(--fs-xs);
  text-align: right;
  white-space: nowrap;
}

@media (max-width: 1279.98px) {
  .sub-row {
    grid-template-columns: 58px minmax(0, 1fr) 82px 118px 64px 68px;
    padding: 0 var(--space-4);
  }
}

@media (max-width: 767.98px) {
  .sub-row {
    grid-template-columns: 52px minmax(0, 1fr) 104px 56px;
    padding: 0 var(--space-3);
  }

  .sub-user,
  .sub-lang {
    display: none;
  }
}
</style>
