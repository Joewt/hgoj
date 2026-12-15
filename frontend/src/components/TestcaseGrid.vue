<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { JudgeCaseDetail, SubtaskResult } from '@/api/client'
import ResultBadge from './ResultBadge.vue'

const props = defineProps<{
  cases: JudgeCaseDetail[]
  subtasks?: SubtaskResult[]
}>()

const { t } = useI18n()

interface CaseGroup {
  key: string
  cases: JudgeCaseDetail[]
  points?: number
  maxPoints?: number
  solved?: boolean
  dependsOnMet?: boolean
}

const groups = computed<CaseGroup[] | null>(() => {
  const hasCaseSubtasks = props.cases.some((tc) => tc.subtask)
  const hasSubtaskSummaries = (props.subtasks?.length ?? 0) > 0
  if (!hasCaseSubtasks && !hasSubtaskSummaries) return null
  const map = new Map<string, JudgeCaseDetail[]>()
  for (const s of props.subtasks ?? []) {
    if (!map.has(s.key)) map.set(s.key, [])
  }
  for (const tc of props.cases) {
    const key = tc.subtask ?? ''
    if (!map.has(key)) map.set(key, [])
    map.get(key)!.push(tc)
  }
  return Array.from(map.entries()).map(([key, cases]) => {
    const summary = props.subtasks?.find((s) => s.key === key)
    return {
      key,
      cases,
      points: summary?.points,
      maxPoints: summary?.max_points,
      solved: summary?.solved,
      dependsOnMet: summary?.depends_on_met,
    }
  })
})

function formatMem(kb: number): string {
  if (kb >= 1024) return `${(kb / 1024).toFixed(1)} MB`
  return `${kb} KB`
}

function formatPoints(value?: number): string {
  if (value == null) return ''
  return Number.isInteger(value) ? String(value) : value.toFixed(2)
}
</script>

<template>
  <div v-if="groups" class="subtask-list">
    <section v-for="group in groups" :key="group.key" class="subtask-group">
      <header class="subtask-head">
        <span class="subtask-name mono">{{ t('submission.subtasks.group') }} {{ group.key }}</span>
        <span v-if="group.dependsOnMet === false" class="subtask-flag">
          {{ t('submission.subtasks.dependencySkipped') }}
        </span>
        <span v-if="group.maxPoints != null" class="subtask-points tabular-nums">
          {{ formatPoints(group.points) }} / {{ group.maxPoints }}
        </span>
      </header>
      <div class="testcase-grid">
        <div v-for="(tc, idx) in group.cases" :key="tc.case + idx" class="tc-card">
          <div class="tc-head">
            <span class="tc-name mono">#{{ tc.case }}</span>
            <ResultBadge :result="tc.result" compact />
          </div>
          <div class="tc-metrics tabular-nums">
            <span>{{ tc.time_ms }} ms</span>
            <span>{{ formatMem(tc.memory_kb) }}</span>
          </div>
          <div v-if="tc.points != null" class="tc-points tabular-nums">
            {{ Math.round((tc.points ?? 0) * 100) }}%
          </div>
        </div>
      </div>
    </section>
  </div>
  <div v-else class="testcase-grid">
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
.subtask-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.subtask-group {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.subtask-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.subtask-name {
  font-weight: 600;
  color: var(--text-primary);
}

.subtask-flag {
  color: var(--accent-amber);
}

.subtask-points {
  margin-left: auto;
  color: var(--text-primary);
  font-weight: 600;
}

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

.tc-points {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
