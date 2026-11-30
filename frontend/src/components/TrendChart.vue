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
  gap: 16px;
  font-size: 12.5px;
  color: var(--text-secondary);
}

.leg-item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.dot {
  width: 9px;
  height: 9px;
  border-radius: 3px;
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
  grid-template-columns: repeat(auto-fit, minmax(44px, 1fr));
  gap: 12px;
  align-items: end;
  padding-top: 26px;
}

.bar-col {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}

.tooltip {
  position: absolute;
  top: -28px;
  white-space: nowrap;
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--text-primary);
  color: var(--bg-surface);
  font-size: 11.5px;
  font-weight: 600;
  z-index: 5;
}

.bar-track {
  position: relative;
  width: 28px;
  height: 144px;
  border-radius: 6px;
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
  border-radius: 5px 5px 0 0;
  transition: height 0.25s ease;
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
  font-size: 12px;
  color: var(--text-secondary);
}
</style>
