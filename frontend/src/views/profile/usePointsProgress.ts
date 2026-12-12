import { computed, type Ref } from 'vue'
import type { MyPointsSummaryResponse, PointReason } from '@/api/client'

/** Derived progress values shared by the personal center overview and points sections. */
export function usePointsProgress(summary: Ref<MyPointsSummaryResponse | null>) {
  const levelProgressPct = computed(() => {
    const s = summary.value
    if (!s) return 0
    const next = s.growth_level.next_level_points
    if (next == null) return 100
    const span = Math.max(1, next - s.growth_level.min_points)
    const done = Math.max(0, s.lifetime_points - s.growth_level.min_points)
    return Math.min(100, Math.round((done / span) * 100))
  })

  const levelDiffToNext = computed(() => {
    const s = summary.value
    if (!s || s.growth_level.next_level_points == null) return 0
    return Math.max(0, s.growth_level.next_level_points - s.lifetime_points)
  })

  const practiceCapPct = computed(() => {
    const s = summary.value
    if (!s || s.daily_practice_cap <= 0) return 0
    return Math.min(100, Math.round((s.today_practice_earned / s.daily_practice_cap) * 100))
  })

  return { levelProgressPct, levelDiffToNext, practiceCapPct }
}

export function reasonTagType(reason: PointReason): 'success' | 'warning' | 'danger' | 'info' | 'primary' {
  switch (reason) {
    case 'problem_first_ac':
    case 'daily_first_ac':
    case 'email_verified':
    case 'historical_backfill':
    case 'solution_tip_received':
      return 'success'
    case 'contest_participation':
    case 'contest_medal':
      return 'warning'
    case 'admin_grant':
      return 'primary'
    case 'admin_spend':
    case 'solution_tip_sent':
      return 'info'
    case 'admin_penalty':
    case 'plagiarism_clawback':
    case 'contest_dq_clawback':
      return 'danger'
  }
}

export function formatDelta(val: number): string {
  return val > 0 ? `+${val}` : String(val)
}
