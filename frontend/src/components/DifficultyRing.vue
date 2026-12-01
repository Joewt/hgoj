<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ProblemStatsResponse } from '@/api/client'
import { getDifficultyMeta, type DifficultyMeta } from '@/utils/difficulty'

/** LeetCode-style solved ring split by difficulty + per-difficulty rows. */
const props = defineProps<{
  stats: ProblemStatsResponse
}>()

const { t } = useI18n()
const R = 54
const C = 2 * Math.PI * R

// Aggregate sparse difficulty values into the 5 display buckets (unrated/intro/easy/medium/hard)
const rows = computed(() => {
  const buckets = new Map<string, { difficulty: number; solved: number; total: number; meta: DifficultyMeta }>()
  for (const d of props.stats.by_difficulty) {
    if (d.total <= 0) continue
    const meta = getDifficultyMeta(d.difficulty)
    const b = buckets.get(meta.code) ?? { difficulty: meta.value, solved: 0, total: 0, meta }
    b.solved += d.solved
    b.total += d.total
    buckets.set(meta.code, b)
  }
  return [...buckets.values()].sort((a, b) => a.difficulty - b.difficulty)
})

const solved = computed(() => rows.value.reduce((a, r) => a + r.solved, 0))
const total = computed(() => rows.value.reduce((a, r) => a + r.total, 0))

const segments = computed(() => {
  let offset = 0
  const denom = Math.max(1, total.value)
  return rows.value
    .filter((r) => r.solved > 0)
    .map((r) => {
      const len = (r.solved / denom) * C
      const seg = { key: r.difficulty, color: r.meta.colorVar, dash: `${Math.max(len - 2, 0.5)} ${C}`, offset: -offset }
      offset += len
      return seg
    })
})
</script>

<template>
  <div class="solve-card">
    <div class="ring" role="img" :aria-label="t('profile.home.solvedOf', { solved, total })">
      <svg viewBox="0 0 128 128" aria-hidden="true">
        <circle class="track" cx="64" cy="64" :r="R" />
        <circle
          v-for="s in segments"
          :key="s.key"
          class="seg"
          cx="64"
          cy="64"
          :r="R"
          :style="{ stroke: s.color }"
          :stroke-dasharray="s.dash"
          :stroke-dashoffset="s.offset"
          transform="rotate(-90 64 64)"
        />
      </svg>
      <div class="center">
        <b class="tabular-nums">{{ solved }}</b>
        <span>{{ t('profile.home.solvedOfTotal', { total }) }}</span>
      </div>
    </div>
    <div class="diff-rows">
      <div v-for="r in rows" :key="r.difficulty" class="diff-row">
        <span class="diff-name" :class="`accent-text-${r.meta.code}`">{{ t(r.meta.labelKey) }}</span>
        <span class="tabular-nums">
          <b>{{ r.solved }}</b><span class="muted"> / {{ r.total }}</span>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.solve-card {
  display: flex;
  gap: var(--space-5);
  align-items: center;
}
.ring {
  position: relative;
  width: 128px;
  height: 128px;
  flex: none;
}
.ring svg {
  display: block;
  width: 100%;
  height: 100%;
}
.track {
  fill: none;
  stroke: var(--bg-subtle);
  stroke-width: 10;
}
.seg {
  fill: none;
  stroke-width: 10;
  stroke-linecap: round;
}
.center {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
}
.center b {
  font-size: var(--fs-4xl);
  line-height: var(--lh-tight);
}
.center span {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.diff-rows {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.diff-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  font-size: var(--fs-sm);
}
.diff-name {
  font-weight: var(--fw-semibold);
}
.accent-text-unrated { color: var(--diff-unrated); }
.accent-text-intro { color: var(--diff-intro); }
.accent-text-easy { color: var(--diff-easy); }
.accent-text-medium { color: var(--diff-medium); }
.accent-text-hard { color: var(--diff-hard); }
.muted {
  color: var(--text-secondary);
}
@media (max-width: 639.98px) {
  .solve-card {
    flex-direction: column;
    align-items: stretch;
  }
  .ring {
    align-self: center;
  }
}
</style>
