import type { ContestRuleConfig, JudgeResult, ScoringRule } from '@/api/client'

export const DEFAULT_BALLOON_PALETTE: readonly string[] = [
  '#ef4444', // Red
  '#3b82f6', // Blue
  '#22c55e', // Green
  '#f59e0b', // Amber
  '#a855f7', // Purple
  '#06b6d4', // Cyan
  '#ec4899', // Pink
  '#f97316', // Orange
  '#14b8a6', // Teal
  '#6366f1', // Indigo
  '#84cc16', // Lime
  '#eab308', // Yellow
]

export function getBalloonColor(index: number, custom?: string | null): string {
  if (custom && /^#[0-9a-fA-F]{6}$/.test(custom.trim())) {
    return custom.trim()
  }
  return DEFAULT_BALLOON_PALETTE[index % DEFAULT_BALLOON_PALETTE.length]
}

export function defaultRuleConfigFor(rule: ScoringRule): ContestRuleConfig {
  const baseIgnored: JudgeResult[] = ['compile_error', 'internal_error']
  if (rule === 'leetcode') {
    return {
      penalty_per_wrong_sec: 300,
      penalty_mode: 'max_ac_plus_penalty',
      time_precision: 'second',
      ignored_penalty_results: [...baseIgnored],
      tie_breaker: 'standard',
      show_zero_solved: true,
      exclude_managers_from_rank: false,
      starred_can_first_blood: false,
      oi_score_strategy: 'best',
      oi_hide_feedback_during_contest: false,
      freeze_after_end: false,
      show_frozen_pending: true,
      medal_mode: 'none',
      medal_gold: 10,
      medal_silver: 20,
      medal_bronze: 30,
      medal_require_solved: true,
      show_balloon: false,
      show_school: true,
    }
  }
  if (rule === 'oi') {
    return {
      penalty_per_wrong_sec: 0,
      penalty_mode: 'none',
      time_precision: 'second',
      ignored_penalty_results: [...baseIgnored],
      tie_breaker: 'standard',
      show_zero_solved: true,
      exclude_managers_from_rank: false,
      starred_can_first_blood: false,
      oi_score_strategy: 'best',
      oi_hide_feedback_during_contest: false,
      freeze_after_end: false,
      show_frozen_pending: true,
      medal_mode: 'none',
      medal_gold: 10,
      medal_silver: 20,
      medal_bronze: 30,
      medal_require_solved: true,
      show_balloon: false,
      show_school: true,
    }
  }
  return {
    penalty_per_wrong_sec: 1200,
    penalty_mode: 'cumulative',
    time_precision: 'minute',
    ignored_penalty_results: [...baseIgnored],
    tie_breaker: 'standard',
    show_zero_solved: true,
    exclude_managers_from_rank: false,
    starred_can_first_blood: false,
    oi_score_strategy: 'best',
    oi_hide_feedback_during_contest: false,
    freeze_after_end: false,
    show_frozen_pending: true,
    medal_mode: 'none',
    medal_gold: 10,
    medal_silver: 20,
    medal_bronze: 30,
    medal_require_solved: true,
    show_balloon: true,
    show_school: true,
  }
}

export interface ContestPreset {
  id: 'icpc' | 'leetcode' | 'ioi' | 'oi_exam' | 'practice'
  nameKey: string
  descKey: string
  scoring_rule: ScoringRule
  freeze_minutes: number
  hide_other_submissions: boolean
  rule_config: ContestRuleConfig
}

export const CONTEST_PRESETS: ContestPreset[] = [
  {
    id: 'icpc',
    nameKey: 'adminContests.presets.icpc.name',
    descKey: 'adminContests.presets.icpc.desc',
    scoring_rule: 'acm',
    freeze_minutes: 60,
    hide_other_submissions: false,
    rule_config: {
      ...defaultRuleConfigFor('acm'),
      penalty_per_wrong_sec: 1200,
      penalty_mode: 'cumulative',
      time_precision: 'minute',
      medal_mode: 'ratio',
      medal_gold: 10,
      medal_silver: 20,
      medal_bronze: 30,
      show_balloon: true,
    },
  },
  {
    id: 'leetcode',
    nameKey: 'adminContests.presets.leetcode.name',
    descKey: 'adminContests.presets.leetcode.desc',
    scoring_rule: 'leetcode',
    freeze_minutes: 0,
    hide_other_submissions: false,
    rule_config: {
      ...defaultRuleConfigFor('leetcode'),
      penalty_per_wrong_sec: 300,
      penalty_mode: 'max_ac_plus_penalty',
      time_precision: 'second',
    },
  },
  {
    id: 'ioi',
    nameKey: 'adminContests.presets.ioi.name',
    descKey: 'adminContests.presets.ioi.desc',
    scoring_rule: 'oi',
    freeze_minutes: 0,
    hide_other_submissions: false,
    rule_config: {
      ...defaultRuleConfigFor('oi'),
      oi_score_strategy: 'best',
      oi_hide_feedback_during_contest: false,
    },
  },
  {
    id: 'oi_exam',
    nameKey: 'adminContests.presets.oiExam.name',
    descKey: 'adminContests.presets.oiExam.desc',
    scoring_rule: 'oi',
    freeze_minutes: 0,
    hide_other_submissions: true,
    rule_config: {
      ...defaultRuleConfigFor('oi'),
      oi_score_strategy: 'last',
      oi_hide_feedback_during_contest: true,
    },
  },
  {
    id: 'practice',
    nameKey: 'adminContests.presets.practice.name',
    descKey: 'adminContests.presets.practice.desc',
    scoring_rule: 'acm',
    freeze_minutes: 0,
    hide_other_submissions: false,
    rule_config: {
      ...defaultRuleConfigFor('acm'),
      penalty_per_wrong_sec: 0,
      penalty_mode: 'none',
      ignored_penalty_results: ['compile_error', 'presentation_error', 'internal_error'],
      show_balloon: true,
    },
  },
]

export function formatDurationHms(totalSeconds?: number | null): string {
  const s = Math.max(0, Math.floor(totalSeconds ?? 0))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
}

export function formatScore(val?: number | null): string {
  if (val == null) return '-'
  return Number.isInteger(val) ? String(val) : val.toFixed(1)
}

export interface RatingTierMeta {
  key: 'unrated' | 'newbie' | 'pupil' | 'specialist' | 'expert' | 'cm' | 'master' | 'gm'
  labelKey: string
  color: string
}

export function getRatingTier(rating: number, ratedCount: number): RatingTierMeta {
  if (ratedCount <= 0) {
    return { key: 'unrated', labelKey: 'ranklist.tiers.unrated', color: 'var(--text-secondary)' }
  }
  if (rating < 1200) {
    return { key: 'newbie', labelKey: 'ranklist.tiers.newbie', color: 'var(--rating-newbie)' }
  }
  if (rating < 1400) {
    return { key: 'pupil', labelKey: 'ranklist.tiers.pupil', color: 'var(--rating-pupil)' }
  }
  if (rating < 1600) {
    return { key: 'specialist', labelKey: 'ranklist.tiers.specialist', color: 'var(--rating-specialist)' }
  }
  if (rating < 1900) {
    return { key: 'expert', labelKey: 'ranklist.tiers.expert', color: 'var(--rating-expert)' }
  }
  if (rating < 2100) {
    return { key: 'cm', labelKey: 'ranklist.tiers.cm', color: 'var(--rating-cm)' }
  }
  if (rating < 2400) {
    return { key: 'master', labelKey: 'ranklist.tiers.master', color: 'var(--rating-master)' }
  }
  return { key: 'gm', labelKey: 'ranklist.tiers.gm', color: 'var(--rating-gm)' }
}
