<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DailySubmissionStat } from '@/api/client'

const props = defineProps<{
  data: DailySubmissionStat[]
}>()

const { t } = useI18n()

const hoveredIdx = ref<number | null>(null)
const maxVal = computed(() => Math.max(5, ...props.data.map((d) => d.total)))

function barHeight(val: number): number {
  return Math.round((val / maxVal.value) * 140)
}
</script>

<template>
  <div class="trend-chart">
    <div class="legend">
      <span class="leg-item"><i class="dot total" /> {{ t('home.trend.legendTotal') }}</span>
      <span class="leg-item"><i class="dot ac" /> {{ t('home.trend.legendAccepted') }}</span>
    </div>
    <div class="bars-wrap">
      <div
        v-for="(item, idx) in data"
        :key="item.date"
        class="bar-col"
        @mouseenter="hoveredIdx = idx"
        @mouseleave="hoveredIdx = null"
        @click="hoveredIdx = hoveredIdx === idx ? null : idx"
      >
        <div v-if="hoveredIdx === idx" class="tooltip tabular-nums">
          {{ item.date }} · {{ item.accepted }}/{{ item.total }}
        </div>
        <div class="bar-track">
          <div class="bar total" :style="{ height: `${barHeight(item.total)}px` }" />
          <div class="bar ac" :style="{ height: `${barHeight(item.accepted)}px` }" />
        </div>
        <span class="x-label tabular-nums">{{ item.date.slice(5) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.trend-chart {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.legend {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.leg-item {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}

.dot {
  width: 9px;
  height: 9px;
  border-radius: var(--radius-xs);
  display: inline-block;
}

.dot.total {
  background: var(--brand-primary);
  opacity: 0.35;
}

.dot.ac {
  background: var(--verdict-ac);
}

.bars-wrap {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: var(--space-3);
  align-items: end;
  padding-top: var(--space-6);
}

.bar-col {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  cursor: pointer;
}

.tooltip {
  position: absolute;
  top: -28px;
  white-space: nowrap;
  padding: 2px var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--text-primary);
  color: var(--bg-surface);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  z-index: var(--z-sticky);
}

.bar-track {
  position: relative;
  width: 100%;
  max-width: 28px;
  height: 144px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  display: flex;
  align-items: flex-end;
  justify-content: center;
  overflow: hidden;
}

.bar {
  position: absolute;
  bottom: 0;
  width: 100%;
  border-radius: var(--radius-xs) var(--radius-xs) 0 0;
  transition: height var(--duration-base) var(--ease-standard);
}

.bar.total {
  background: var(--brand-primary);
  opacity: 0.32;
}

.bar.ac {
  background: var(--verdict-ac);
  width: 60%;
}

.x-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
