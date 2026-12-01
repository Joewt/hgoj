<script setup lang="ts">
import type { JudgeCaseDetail } from '@/api/client'
import ResultBadge from './ResultBadge.vue'

defineProps<{
  cases: JudgeCaseDetail[]
}>()

function formatMem(kb: number): string {
  if (kb >= 1024) return `${(kb / 1024).toFixed(1)} MB`
  return `${kb} KB`
}
</script>

<template>
  <div class="testcase-grid">
    <div v-for="(tc, idx) in cases" :key="tc.case + idx" class="tc-card">
      <div class="tc-head">
        <span class="tc-name mono">#{{ tc.case }}</span>
        <ResultBadge :result="tc.result" compact />
      </div>
      <div class="tc-metrics tabular-nums">
        <span>{{ tc.time_ms }} ms</span>
        <span>{{ formatMem(tc.memory_kb) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.testcase-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 10px;
}

.tc-card {
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.tc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.tc-name {
  font-size: var(--fs-xs);
  font-weight: 600;
  color: var(--text-primary);
}

.tc-metrics {
  display: flex;
  justify-content: space-between;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
