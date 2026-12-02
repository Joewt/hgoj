<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UserActivityResponse } from '@/api/client'

/** GitHub-style 53×7 submission heatmap with month/weekday labels, legend and streak summary. */
const props = defineProps<{
  data: UserActivityResponse | null
  loading?: boolean
  /** Selected calendar year; `null` = trailing 365 days. */
  year: number | null
}>()

const emit = defineEmits<{
  (e: 'update:year', value: number | null): void
}>()

const { t, locale } = useI18n()
const scroller = ref<HTMLElement | null>(null)

function parseDate(s: string): Date {
  const [y, m, d] = s.split('-').map(Number)
  return new Date(y, m - 1, d)
}
function fmt(d: Date): string {
  const m = String(d.getMonth() + 1).padStart(2, '0')
  const day = String(d.getDate()).padStart(2, '0')
  return `${d.getFullYear()}-${m}-${day}`
}
function level(n: number): number {
  if (n <= 0) return 0
  if (n <= 2) return 1
  if (n <= 5) return 2
  if (n <= 9) return 3
  return 4
}

interface Cell {
  key: string
  col: number
  row: number
  count: number
  level: number
  label: string
}

const grid = computed(() => {
  const d = props.data
  if (!d) return { cells: [] as Cell[], months: [] as { col: number; label: string }[], cols: 53 }
  const counts = new Map(d.days.map((x) => [x.date, x.submissions]))
  const start = parseDate(d.range_start)
  const end = parseDate(d.range_end)
  const cursor = new Date(start)
  cursor.setDate(cursor.getDate() - cursor.getDay()) // back to Sunday
  const monthFmt = new Intl.DateTimeFormat(locale.value, { month: 'short' })
  const cells: Cell[] = []
  const months: { col: number; label: string }[] = []
  let col = 0
  let lastMonth = -1
  while (cursor <= end) {
    const row = cursor.getDay()
    if (row === 0) {
      col += 1
      // Label a column when the month changes within its first week
      const probe = new Date(cursor)
      if (probe < start) probe.setTime(start.getTime())
      if (probe.getMonth() !== lastMonth && probe <= end) {
        lastMonth = probe.getMonth()
        months.push({ col, label: monthFmt.format(probe) })
      }
    }
    if (cursor >= start) {
      const key = fmt(cursor)
      const count = counts.get(key) ?? 0
      cells.push({
        key,
        col,
        row: row + 1,
        count,
        level: level(count),
        label: t('profile.activity.cell', { date: key, count }),
      })
    }
    cursor.setDate(cursor.getDate() + 1)
  }
  // Drop a month label that would collide with the next one or overflow past the last column
  const filtered = months.filter(
    (m, i) => (i === months.length - 1 ? col - m.col >= 2 : months[i + 1].col - m.col >= 3),
  )
  return { cells, months: filtered, cols: col }
})

const weekdayLabels = computed(() => {
  const f = new Intl.DateTimeFormat(locale.value, { weekday: 'short' })
  // 2026-11-29 is a Sunday; show Mon / Wed / Fri like GitHub
  return [1, 3, 5].map((offset) => ({ row: offset + 1, label: f.format(new Date(2026, 10, 29 + offset)) }))
})

const title = computed(() => {
  const total = props.data?.total_submissions ?? 0
  return props.year == null
    ? t('profile.activity.titlePastYear', { count: total })
    : t('profile.activity.titleYear', { year: props.year, count: total })
})

function scrollToEnd() {
  nextTick(() => {
    const el = scroller.value
    if (el) el.scrollLeft = el.scrollWidth
  })
}
watch(() => props.data, scrollToEnd)
onMounted(scrollToEnd)
</script>

<template>
  <div class="heatmap">
    <div class="heatmap-head">
      <h3 class="heatmap-title tabular-nums">{{ title }}</h3>
      <div v-if="data && data.available_years.length" class="year-pills" role="group" :aria-label="t('profile.activity.yearLabel')">
        <button type="button" :class="{ on: year == null }" @click="emit('update:year', null)">
          {{ t('profile.activity.pastYear') }}
        </button>
        <button
          v-for="y in data.available_years"
          :key="y"
          type="button"
          :class="{ on: year === y }"
          @click="emit('update:year', y)"
        >
          {{ y }}
        </button>
      </div>
    </div>

    <div ref="scroller" v-loading="loading" class="heatmap-scroll scroll-x">
      <div class="heatmap-grid" role="img" :aria-label="title">
        <span
          v-for="m in grid.months"
          :key="`m-${m.col}`"
          class="mlabel"
          :style="{ gridColumn: m.col + 1 }"
        >{{ m.label }}</span>
        <span
          v-for="w in weekdayLabels"
          :key="`w-${w.row}`"
          class="wlabel"
          :style="{ gridRow: w.row + 1 }"
        >{{ w.label }}</span>
        <i
          v-for="c in grid.cells"
          :key="c.key"
          class="cell"
          :data-level="c.level"
          :title="c.label"
          :aria-label="c.label"
          :style="{ gridColumn: c.col + 1, gridRow: c.row + 1 }"
        />
      </div>
    </div>

    <div class="heatmap-foot">
      <span class="streaks tabular-nums">
        <span>{{ t('profile.activity.activeDays') }} <b>{{ data?.active_days ?? 0 }}</b></span>
        <span>{{ t('profile.activity.maxStreak') }} <b>{{ data?.max_streak ?? 0 }}</b></span>
        <span>{{ t('profile.activity.currentStreak') }} <b>{{ data?.current_streak ?? 0 }}</b></span>
      </span>
      <span class="legend" aria-hidden="true">
        {{ t('profile.activity.less') }}
        <i v-for="l in [0, 1, 2, 3, 4]" :key="l" class="cell" :data-level="l" />
        {{ t('profile.activity.more') }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.heatmap-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
  margin-bottom: var(--space-3);
}
.heatmap-title {
  margin: 0;
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
}
.year-pills {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
}
.year-pills button {
  border: 0;
  padding: 2px var(--space-3);
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-standard);
}
.year-pills button:hover {
  background: var(--bg-hover);
}
.year-pills button.on {
  background: var(--brand-primary);
  color: var(--text-on-brand);
}
.heatmap-scroll {
  padding-bottom: var(--space-1);
}
.heatmap-grid {
  --cell: var(--heat-cell-size);
  display: grid;
  grid-template-columns: 26px;
  grid-auto-columns: var(--cell);
  grid-template-rows: var(--space-4) repeat(7, var(--cell));
  gap: var(--heat-cell-gap);
  width: max-content;
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}
.mlabel {
  grid-row: 1;
  width: 0;
  overflow: visible;
  white-space: nowrap;
  line-height: var(--space-4);
}
.wlabel {
  grid-column: 1;
  line-height: var(--cell);
  font-size: var(--fs-2xs);
}
.cell {
  display: inline-block;
  width: var(--heat-cell-size);
  height: var(--heat-cell-size);
  border-radius: var(--radius-xs);
  background: var(--heat-0);
  outline: 1px solid var(--heat-outline);
  outline-offset: -1px;
}
.cell[data-level='1'] { background: var(--heat-1); }
.cell[data-level='2'] { background: var(--heat-2); }
.cell[data-level='3'] { background: var(--heat-3); }
.cell[data-level='4'] { background: var(--heat-4); }
.heatmap-grid .cell:hover {
  outline-color: var(--text-primary);
}
.heatmap-foot {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  margin-top: var(--space-3);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.streaks {
  display: flex;
  gap: var(--space-4);
  flex-wrap: wrap;
}
.streaks b {
  color: var(--text-primary);
  font-size: var(--fs-sm);
}
.legend {
  display: inline-flex;
  align-items: center;
  gap: 3px;
}
</style>
