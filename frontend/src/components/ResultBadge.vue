<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { JudgeResult, SubmissionStatus } from '@/api/client'

const props = defineProps<{
  status?: SubmissionStatus
  result?: JudgeResult | null
  masked?: boolean
  compact?: boolean
}>()

const { t } = useI18n()

type VerdictKey =
  | 'accepted'
  | 'partiallyAccepted'
  | 'wrongAnswer'
  | 'timeLimitExceeded'
  | 'memoryLimitExceeded'
  | 'runtimeError'
  | 'compileError'
  | 'presentationError'
  | 'outputLimitExceeded'
  | 'internalError'
  | 'queued'
  | 'judging'
  | 'pending'
  | 'masked'

const meta = computed<{ key: VerdictKey; color: string; bg: string; pulse: boolean }>(() => {
  if (props.masked) {
    return { key: 'masked', color: 'var(--cell-frozen)', bg: 'var(--cell-frozen-bg)', pulse: false }
  }
  if (props.status === 'queued') {
    return { key: 'queued', color: 'var(--verdict-pending)', bg: 'var(--verdict-pending-bg)', pulse: true }
  }
  if (props.status === 'judging') {
    return { key: 'judging', color: 'var(--brand-primary)', bg: 'var(--verdict-pe-bg)', pulse: true }
  }
  if (props.status === 'failed' || props.result === 'internal_error') {
    return { key: 'internalError', color: 'var(--verdict-pending)', bg: 'var(--verdict-pending-bg)', pulse: false }
  }
  switch (props.result) {
    case 'accepted':
      return { key: 'accepted', color: 'var(--verdict-ac)', bg: 'var(--verdict-ac-bg)', pulse: false }
    case 'partially_accepted':
      return { key: 'partiallyAccepted', color: 'var(--accent-amber)', bg: 'var(--verdict-tle-bg)', pulse: false }
    case 'wrong_answer':
      return { key: 'wrongAnswer', color: 'var(--verdict-wa)', bg: 'var(--verdict-wa-bg)', pulse: false }
    case 'time_limit_exceeded':
      return { key: 'timeLimitExceeded', color: 'var(--verdict-tle)', bg: 'var(--verdict-tle-bg)', pulse: false }
    case 'memory_limit_exceeded':
      return { key: 'memoryLimitExceeded', color: 'var(--verdict-mle)', bg: 'var(--verdict-mle-bg)', pulse: false }
    case 'runtime_error':
      return { key: 'runtimeError', color: 'var(--verdict-re)', bg: 'var(--verdict-re-bg)', pulse: false }
    case 'compile_error':
      return { key: 'compileError', color: 'var(--verdict-ce)', bg: 'var(--verdict-ce-bg)', pulse: false }
    case 'presentation_error':
      return { key: 'presentationError', color: 'var(--verdict-pe)', bg: 'var(--verdict-pe-bg)', pulse: false }
    case 'output_limit_exceeded':
      return { key: 'outputLimitExceeded', color: 'var(--verdict-ole)', bg: 'var(--verdict-ole-bg)', pulse: false }
    default:
      return { key: 'pending', color: 'var(--verdict-pending)', bg: 'var(--verdict-pending-bg)', pulse: true }
  }
})

const label = computed(() =>
  props.compact
    ? t(`common.verdictShort.${meta.value.key}`)
    : t(`common.verdict.${meta.value.key}`),
)
</script>

<template>
  <span
    class="result-badge"
    :class="{ pulse: meta.pulse, compact }"
    :style="{ color: meta.color, backgroundColor: meta.bg }"
  >
    <span class="dot" :style="{ backgroundColor: meta.color }" />
    <span>{{ label }}</span>
  </span>
</template>

<style scoped>
.result-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 10px;
  border-radius: var(--radius-pill);
  font-size: var(--fs-xs);
  font-weight: 600;
  line-height: 1.4;
  white-space: nowrap;
}

.result-badge.compact {
  padding: 2px 7px;
  font-size: var(--fs-xs);
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.pulse {
  animation: verdict-pulse calc(var(--duration-slow) * 4) var(--ease-standard) infinite;
}

@keyframes verdict-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.55; }
}
</style>