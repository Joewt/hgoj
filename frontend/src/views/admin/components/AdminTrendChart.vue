<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AdminTrendPoint } from '@/api/client'

const props = defineProps<{ data: AdminTrendPoint[] }>()
const { t } = useI18n()
const hovered = ref<number | null>(null)

const maxValue = computed(() => {
  const values = props.data.flatMap((d) => [d.submissions, d.accepted, d.registrations])
  return Math.max(4, ...values)
})

function height(value: number): string {
  if (value <= 0) return '0%'
  return `${Math.max(3, Math.round((value / maxValue.value) * 100))}%`
}

function tooltipAlignClass(idx: number): string {
  if (idx <= 1) return 'align-left'
  if (idx >= props.data.length - 2) return 'align-right'
  return ''
}
</script>

<template>
  <div class="admin-trend">
    <div class="legend">
      <span class="leg"><i class="dot submissions" />{{ t('adminDashboard.trend.submissions') }}</span>
      <span class="leg"><i class="dot accepted" />{{ t('adminDashboard.trend.accepted') }}</span>
      <span class="leg"><i class="dot registrations" />{{ t('adminDashboard.trend.registrations') }}</span>
    </div>
    <div v-if="!data.length" class="trend-empty">{{ t('adminDashboard.trend.empty') }}</div>
    <div v-else class="chart-scroll">
      <div class="chart" :class="`cols-${data.length}`">
        <div
          v-for="(item, idx) in data"
          :key="item.date"
          class="col"
          @mouseenter="hovered = idx"
          @mouseleave="hovered = null"
        >
          <div v-if="hovered === idx" class="tooltip tabular-nums" :class="tooltipAlignClass(idx)">
            <span>{{ item.date }}</span>
            <span>{{ t('adminDashboard.trend.submissions') }}: {{ item.submissions }}</span>
            <span>{{ t('adminDashboard.trend.accepted') }}: {{ item.accepted }}</span>
            <span>{{ t('adminDashboard.trend.registrations') }}: {{ item.registrations }}</span>
          </div>
          <div class="track">
            <i class="bar submissions" :style="{ height: height(item.submissions) }" />
            <i class="bar accepted" :style="{ height: height(item.accepted) }" />
            <i class="bar registrations" :style="{ height: height(item.registrations) }" />
          </div>
          <span class="x-label tabular-nums">{{ item.date.slice(5) }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.admin-trend {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.legend {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-4);
  flex-wrap: wrap;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.leg {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}
.dot {
  display: inline-block;
  width: 9px;
  height: 9px;
  border-radius: var(--radius-xs);
}
.dot.submissions,
.bar.submissions {
  background: var(--brand-primary);
  opacity: 0.35;
}
.dot.accepted,
.bar.accepted {
  background: var(--verdict-ac);
}
.dot.registrations,
.bar.registrations {
  background: var(--verdict-tle);
}
.trend-empty {
  padding: var(--space-8) var(--space-4);
  text-align: center;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.chart-scroll {
  overflow-x: auto;
  padding-bottom: var(--space-1);
}
.chart {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(36px, 1fr);
  gap: var(--space-2);
  align-items: end;
  padding-top: var(--space-2);
  min-width: 720px;
}
.chart.cols-14 {
  grid-template-columns: repeat(14, minmax(36px, 1fr));
}
.col {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
}
.tooltip {
  position: absolute;
  top: var(--space-1);
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  flex-direction: column;
  gap: 1px;
  white-space: nowrap;
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--text-primary);
  color: var(--bg-surface);
  font-size: var(--fs-2xs);
  z-index: var(--z-sticky);
  pointer-events: none;
}
.tooltip.align-left {
  left: 0;
  transform: none;
}
.tooltip.align-right {
  left: auto;
  right: 0;
  transform: none;
}
.track {
  display: flex;
  align-items: flex-end;
  justify-content: center;
  gap: 2px;
  width: 100%;
  height: 240px;
  padding: 0 var(--space-1);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
}
.bar {
  display: block;
  width: 30%;
  border-radius: var(--radius-xs) var(--radius-xs) 0 0;
  transition: height var(--duration-base) var(--ease-standard);
}
.x-label {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}
</style>