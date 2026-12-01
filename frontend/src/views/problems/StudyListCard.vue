<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ProblemListSummary } from '@/api/client'

const props = defineProps<{
  list: ProblemListSummary
  showProgress?: boolean
}>()

const emit = defineEmits<{
  (e: 'click'): void
}>()

const { t } = useI18n()

const VALID_ACCENTS = new Set(['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan'])

const accentClass = computed(() => {
  const theme = props.list.cover_theme?.trim()
  return theme && VALID_ACCENTS.has(theme) ? `accent-${theme}` : 'accent-blue'
})

const progressPct = computed(() =>
  props.list.problem_count > 0
    ? Math.round((props.list.solved_count / props.list.problem_count) * 100)
    : 0,
)
</script>

<template>
  <article
    class="study-card hover-lift"
    :class="accentClass"
    role="button"
    tabindex="0"
    @click="emit('click')"
    @keyup.enter="emit('click')"
  >
    <div class="study-card-top">
      <div class="study-title">{{ list.title }}</div>
      <div class="study-desc line-clamp-2">
        {{ list.description || t('problem.featured.defaultDescription') }}
      </div>
    </div>
    <div class="study-footer">
      <div class="study-progress-text tabular-nums">
        <span v-if="showProgress">
          {{ t('problem.featured.solvedProgress', { solved: list.solved_count, total: list.problem_count }) }}
        </span>
        <span v-else>{{ t('problem.featured.problemCount', { count: list.problem_count }) }}</span>
      </div>
      <div class="study-bar">
        <div class="study-bar-fill" :style="{ width: `${progressPct}%` }" />
      </div>
    </div>
  </article>
</template>

<style scoped>
.study-card {
  border-radius: var(--radius-lg);
  padding: var(--space-3) var(--space-4);
  border: 1px solid var(--border-default);
  border-top: 3px solid var(--accent);
  background: var(--bg-surface);
  cursor: pointer;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: var(--space-3);
}

.study-card:hover {
  border-color: var(--brand-primary);
  border-top-color: var(--accent);
}

.study-title {
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
  margin-bottom: var(--space-1);
}

.study-desc {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.study-progress-text {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
  margin-bottom: var(--space-1);
}

.study-bar {
  height: 5px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  overflow: hidden;
}

.study-bar-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--accent);
  transition: width var(--duration-base) var(--ease-standard);
}
</style>
