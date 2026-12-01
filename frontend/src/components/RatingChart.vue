<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UserRatingHistoryItem } from '@/api/client'
import { getRatingTier } from '@/constants/contestPresets'

const props = defineProps<{
  history: UserRatingHistoryItem[]
}>()

const { t } = useI18n()
const hoveredIdx = ref<number | null>(null)

const width = 680
const height = 220
const padL = 48
const padR = 20
const padT = 18
const padB = 28

const bounds = computed(() => {
  const vals = props.history.map((h) => h.new_rating)
  const minRaw = vals.length ? Math.min(...vals, 1300) : 1200
  const maxRaw = vals.length ? Math.max(...vals, 1700) : 1800
  const minY = Math.max(0, Math.floor((minRaw - 100) / 100) * 100)
  const maxY = Math.ceil((maxRaw + 100) / 100) * 100
  return { minY, maxY: Math.max(maxY, minY + 400) }
})

const points = computed(() => {
  const list = props.history
  const { minY, maxY } = bounds.value
  const plotW = width - padL - padR
  const plotH = height - padT - padB
  return list.map((item, idx) => {
    const x = list.length === 1 ? padL + plotW / 2 : padL + (idx / (list.length - 1)) * plotW
    const ratio = (item.new_rating - minY) / (maxY - minY)
    const y = padT + (1 - ratio) * plotH
    const tier = getRatingTier(item.new_rating, 1)
    return { x, y, item, color: tier.color }
  })
})

const polylinePoints = computed(() => points.value.map((p) => `${p.x},${p.y}`).join(' '))

const yTicks = computed(() => {
  const { minY, maxY } = bounds.value
  const step = maxY - minY <= 600 ? 100 : 200
  const ticks: { val: number; y: number }[] = []
  const plotH = height - padT - padB
  for (let v = minY; v <= maxY; v += step) {
    const y = padT + (1 - (v - minY) / (maxY - minY)) * plotH
    ticks.push({ val: v, y })
  }
  return ticks
})

const activePoint = computed(() =>
  hoveredIdx.value !== null ? points.value[hoveredIdx.value] ?? null : null,
)
</script>

<template>
  <div class="rating-chart-wrap">
    <svg :viewBox="`0 0 ${width} ${height}`" class="rating-svg" preserveAspectRatio="xMidYMid meet">
      <g v-for="tk in yTicks" :key="tk.val">
        <line :x1="padL" :x2="width - padR" :y1="tk.y" :y2="tk.y" class="grid-line" />
        <text :x="padL - 8" :y="tk.y + 4" text-anchor="end" class="axis-label">{{ tk.val }}</text>
      </g>
      <polyline v-if="points.length > 1" :points="polylinePoints" fill="none" class="trend-line" />
      <g v-for="(pt, idx) in points" :key="pt.item.contest_id">
        <circle
          :cx="pt.x"
          :cy="pt.y"
          :r="hoveredIdx === idx ? 6 : 4.5"
          :fill="pt.color"
          stroke="var(--bg-surface)"
          stroke-width="2"
          class="pt-dot"
          @mouseenter="hoveredIdx = idx"
          @mouseleave="hoveredIdx = null"
          @click="hoveredIdx = hoveredIdx === idx ? null : idx"
        />
      </g>
    </svg>
    <div v-if="activePoint" class="hover-tip tabular-nums">
      <strong>{{ activePoint.item.contest_title }}</strong>
      <span> · #{{ activePoint.item.rank }}</span>
      <span> · {{ activePoint.item.new_rating }}</span>
      <span :class="activePoint.item.delta >= 0 ? 'pos' : 'neg'">
        ({{ activePoint.item.delta >= 0 ? `+${activePoint.item.delta}` : activePoint.item.delta }})
      </span>
    </div>
    <div v-else class="hover-tip muted">
      {{ t('profile.rating.chartHint') }}
    </div>
  </div>
</template>

<style scoped>
.rating-chart-wrap {
  width: 100%;
}
.rating-svg {
  width: 100%;
  max-height: 220px;
  display: block;
}
.grid-line {
  stroke: var(--border-default);
  stroke-dasharray: 3 3;
  stroke-width: 1;
}
.axis-label {
  fill: var(--text-secondary);
  font-size: var(--fs-2xs);
  font-family: var(--font-mono);
}
.trend-line {
  stroke: var(--brand-primary);
  stroke-width: 2.2;
  stroke-linejoin: round;
  stroke-linecap: round;
}
.pt-dot {
  cursor: pointer;
  transition: r var(--duration-fast) var(--ease-standard);
}
.hover-tip {
  margin-top: var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-primary);
  min-height: 20px;
}
.hover-tip.muted {
  color: var(--text-secondary);
}
.pos {
  color: var(--verdict-ac);
  font-weight: var(--fw-bold);
  margin-left: var(--space-1);
}
.neg {
  color: var(--verdict-wa);
  font-weight: var(--fw-bold);
  margin-left: var(--space-1);
}
</style>
