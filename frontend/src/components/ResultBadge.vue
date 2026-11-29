<script setup lang="ts">
import { computed } from 'vue'
import type { JudgeResult, SubmissionStatus } from '@/api/client'

const props = defineProps<{
  status?: SubmissionStatus
  result?: JudgeResult | null
  compact?: boolean
}>()

const meta = computed(() => {
  if (props.status === 'queued') {
    return { label: 'Queued', short: 'PD', color: 'var(--verdict-pending)', bg: 'var(--verdict-pending-bg)', pulse: true }
  }
  if (props.status === 'judging') {
    return { label: 'Judging', short: 'RJ', color: 'var(--brand-primary)', bg: 'var(--verdict-pe-bg)', pulse: true }
  }
  if (props.status === 'failed' || props.result === 'internal_error') {
    return { label: 'Internal Error', short: 'IE', color: 'var(--verdict-pending)', bg: 'var(--verdict-pending-bg)', pulse: false }
  }
  switch (props.result) {
    case 'accepted':
      return { label: 'Accepted', short: 'AC', color: 'var(--verdict-ac)', bg: 'var(--verdict-ac-bg)', pulse: false }
    case 'wrong_answer':
      return { label: 'Wrong Answer', short: 'WA', color: 'var(--verdict-wa)', bg: 'var(--verdict-wa-bg)', pulse: false }
    case 'time_limit_exceeded':
      return { label: 'Time Limit Exceeded', short: 'TLE', color: 'var(--verdict-tle)', bg: 'var(--verdict-tle-bg)', pulse: false }
    case 'memory_limit_exceeded':
      return { label: 'Memory Limit Exceeded', short: 'MLE', color: 'var(--verdict-mle)', bg: 'var(--verdict-mle-bg)', pulse: false }
    case 'runtime_error':
      return { label: 'Runtime Error', short: 'RE', color: 'var(--verdict-re)', bg: 'var(--verdict-re-bg)', pulse: false }
    case 'compile_error':
      return { label: 'Compile Error', short: 'CE', color: 'var(--verdict-ce)', bg: 'var(--verdict-ce-bg)', pulse: false }
    case 'presentation_error':
      return { label: 'Presentation Error', short: 'PE', color: 'var(--verdict-pe)', bg: 'var(--verdict-pe-bg)', pulse: false }
    case 'output_limit_exceeded':
      return { label: 'Output Limit Exceeded', short: 'OLE', color: 'var(--verdict-ole)', bg: 'var(--verdict-ole-bg)', pulse: false }
    default:
      return { label: 'Pending', short: 'PD', color: 'var(--verdict-pending)', bg: 'var(--verdict-pending-bg)', pulse: true }
  }
})
</script>

<template>
  <span
    class="result-badge"
    :class="{ pulse: meta.pulse, compact }"
    :style="{ color: meta.color, backgroundColor: meta.bg }"
  >
    <span class="dot" :style="{ backgroundColor: meta.color }" />
    <span>{{ compact ? meta.short : meta.label }}</span>
  </span>
</template>

<style scoped>
.result-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 600;
  line-height: 1.4;
  white-space: nowrap;
}

.result-badge.compact {
  padding: 2px 7px;
  font-size: 12px;
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.pulse {
  animation: verdict-pulse 1.4s ease-in-out infinite;
}

@keyframes verdict-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.55; }
}
</style>
