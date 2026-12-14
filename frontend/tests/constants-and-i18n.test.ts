import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import { BREAKPOINTS } from '@/constants/breakpoints'
import { CODE_TEMPLATES } from '@/constants/codeTemplates'
import { DEFAULT_THEME_ID, THEME_IDS, THEME_META } from '@/constants/themes'
import { GROWTH_LEVEL_TIERS, getGrowthLevel } from '@/constants/pointsLevels'
import {
  CONTEST_PRESETS,
  DEFAULT_BALLOON_PALETTE,
  defaultRuleConfigFor,
  formatDurationHms,
  formatScore,
  getBalloonColor,
  getRatingTier,
} from '@/constants/contestPresets'
import {
  DEFAULT_LOCALE,
  LOCALE_STORAGE_KEY,
  SUPPORTED_LOCALES,
  detectInitialLocale,
  findLocale,
  getStoredLocale,
  isSupportedLocale,
  matchLocale,
} from '@/i18n/registry'
import { setI18nLanguage } from '@/i18n'
import { formatDate, formatDateTime, formatNumber, formatRelativeTime } from '@/i18n/datetime'
import { refreshDocumentTitle, setTitleKey } from '@/i18n/title'
import { FORCE_PASSWORD_PATH, PROFILE_MENU } from '@/views/profile/menu'
import { formatDelta, reasonTagType, usePointsProgress } from '@/views/profile/usePointsProgress'
import type { MyPointsSummaryResponse, PointReason } from '@/api/client'

describe('constants', () => {
  it('defines ordered breakpoints and code templates for all 6 judge languages', () => {
    expect(BREAKPOINTS.sm).toBeLessThan(BREAKPOINTS.md)
    expect(BREAKPOINTS.md).toBeLessThan(BREAKPOINTS.lg)
    expect(BREAKPOINTS.lg).toBeLessThan(BREAKPOINTS.xl)

    for (const lang of ['c', 'cpp', 'java', 'python', 'go', 'rust']) {
      expect(CODE_TEMPLATES[lang]).toBeTruthy()
    }
    expect(CODE_TEMPLATES.rust).toContain('fn main()')
  })

  it('defines the five built-in themes with complete metadata', () => {
    expect(THEME_IDS).toEqual(['classic', 'geek', 'paper', 'solarized', 'nord'])
    expect(DEFAULT_THEME_ID).toBe('classic')
    for (const id of THEME_IDS) {
      expect(THEME_META[id].id).toBe(id)
      expect(THEME_META[id].nameKey).toBe(`appearance.themes.${id}.name`)
      expect(THEME_META[id].descriptionKey).toBe(`appearance.themes.${id}.description`)
    }
  })

  it('maps 7-tier growth levels matching backend domain thresholds', () => {
    expect(GROWTH_LEVEL_TIERS).toHaveLength(7)
    expect(getGrowthLevel(-10).level).toBe(0)
    expect(getGrowthLevel(0).code).toBe('novice')
    expect(getGrowthLevel(149).level).toBe(0)
    expect(getGrowthLevel(150).level).toBe(1)
    expect(getGrowthLevel(600).level).toBe(2)
    expect(getGrowthLevel(2000).level).toBe(3)
    expect(getGrowthLevel(5500).level).toBe(4)
    expect(getGrowthLevel(14000).level).toBe(5)
    expect(getGrowthLevel(36000).code).toBe('legend')
    expect(getGrowthLevel(999999).nextLevelPoints).toBeNull()
  })

  it('handles contest presets, balloon colors, formatting, and rating tiers', () => {
    expect(getBalloonColor(0, '#123abc')).toBe('#123abc')
    expect(getBalloonColor(0, 'not-hex')).toBe(DEFAULT_BALLOON_PALETTE[0])
    expect(getBalloonColor(DEFAULT_BALLOON_PALETTE.length + 1)).toBe(DEFAULT_BALLOON_PALETTE[1])

    expect(defaultRuleConfigFor('acm').penalty_per_wrong_sec).toBe(1200)
    expect(defaultRuleConfigFor('leetcode').penalty_mode).toBe('max_ac_plus_penalty')
    expect(defaultRuleConfigFor('oi').penalty_mode).toBe('none')
    expect(CONTEST_PRESETS.map((p) => p.id)).toEqual(['icpc', 'leetcode', 'ioi', 'oi_exam', 'practice'])

    expect(formatDurationHms(null)).toBe('00:00:00')
    expect(formatDurationHms(-5)).toBe('00:00:00')
    expect(formatDurationHms(3661)).toBe('01:01:01')

    expect(formatScore(null)).toBe('-')
    expect(formatScore(100)).toBe('100')
    expect(formatScore(66.66)).toBe('66.7')

    expect(getRatingTier(1500, 0).key).toBe('unrated')
    expect(getRatingTier(1199, 1).key).toBe('newbie')
    expect(getRatingTier(1200, 1).key).toBe('pupil')
    expect(getRatingTier(1400, 1).key).toBe('specialist')
    expect(getRatingTier(1600, 1).key).toBe('expert')
    expect(getRatingTier(1900, 1).key).toBe('cm')
    expect(getRatingTier(2100, 1).key).toBe('master')
    expect(getRatingTier(2400, 1).key).toBe('gm')
  })
})

describe('i18n registry, datetime, and document title', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    localStorage.clear()
    setI18nLanguage('zh-CN')
  })

  it('matches and detects locales cleanly', () => {
    expect(SUPPORTED_LOCALES.length).toBeGreaterThanOrEqual(2)
    expect(isSupportedLocale('zh-CN')).toBe(true)
    expect(isSupportedLocale('EN-us')).toBe(true)
    expect(isSupportedLocale('fr-FR')).toBe(false)
    expect(isSupportedLocale(null)).toBe(false)

    expect(findLocale('en-US')?.short).toBe('EN')
    expect(matchLocale('en-GB')).toBe('en-US')
    expect(matchLocale('zh_TW')).toBe('zh-CN')
    expect(matchLocale('ja-JP')).toBeNull()
    expect(matchLocale('')).toBeNull()

    expect(getStoredLocale()).toBeNull()
    localStorage.setItem(LOCALE_STORAGE_KEY, 'en-US')
    expect(getStoredLocale()).toBe('en-US')
    expect(detectInitialLocale()).toBe('en-US')

    localStorage.setItem(LOCALE_STORAGE_KEY, 'unsupported')
    expect(getStoredLocale()).toBeNull()
    Object.defineProperty(navigator, 'languages', { configurable: true, value: ['ja-JP'] })
    Object.defineProperty(navigator, 'language', { configurable: true, value: 'ja-JP' })
    expect(detectInitialLocale()).toBe(DEFAULT_LOCALE)
  })

  it('formats dates, numbers, and relative times across ranges', () => {
    expect(formatDateTime(null)).toBe('—')
    expect(formatDateTime('invalid-date')).toBe('—')
    expect(formatDateTime('2026-12-04T08:30:45Z')).toMatch(/2026/)
    expect(formatDate('2026-12-04T08:30:45Z')).toMatch(/2026/)
    expect(formatDate(undefined)).toBe('—')

    expect(formatNumber(null)).toBe('—')
    expect(formatNumber(Number.NaN)).toBe('—')
    expect(formatNumber(12345)).toMatch(/12,345/)

    const now = Date.now()
    vi.spyOn(Date, 'now').mockReturnValue(now)
    expect(formatRelativeTime(null)).toBe('—')
    expect(formatRelativeTime(now - 10_000)).toBeTruthy()
    expect(formatRelativeTime(now - 15 * 60_000)).toMatch(/15/)
    expect(formatRelativeTime(now - 3 * 3600_000)).toMatch(/3/)
    expect(formatRelativeTime(now - 5 * 86400_000)).toMatch(/5/)
    expect(formatRelativeTime(now - 60 * 86400_000)).toMatch(/\d{4}/)
  })

  it('updates document.title for standalone and nested routes', () => {
    setTitleKey(undefined, undefined)
    refreshDocumentTitle()
    expect(document.title).toContain('HGOJ')

    setTitleKey('nav.problems')
    refreshDocumentTitle()
    expect(document.title).toContain('题库')

    setTitleKey('profile.menu.points', 'nav.profile')
    refreshDocumentTitle()
    expect(document.title).toContain(' - ')
  })
})

describe('views/profile menu & usePointsProgress', () => {
  it('defines profile menu groups and forced password path', () => {
    expect(PROFILE_MENU).toHaveLength(2)
    expect(PROFILE_MENU[1].items.map((item) => item.name)).toEqual([
      'profile-settings',
      'profile-appearance',
      'profile-security',
    ])
    expect(FORCE_PASSWORD_PATH).toBe('/profile/security')
  })

  it('computes growth progress, remaining points, practice cap, tag types, and deltas', () => {
    const summary = ref<MyPointsSummaryResponse | null>(null)
    const { levelProgressPct, levelDiffToNext, practiceCapPct } = usePointsProgress(summary)

    expect(levelProgressPct.value).toBe(0)
    expect(levelDiffToNext.value).toBe(0)
    expect(practiceCapPct.value).toBe(0)

    summary.value = {
      points_balance: 300,
      lifetime_points: 375,
      growth_level: {
        level: 1,
        code: 'apprentice',
        min_points: 150,
        next_level_points: 600,
      },
      today_practice_earned: 60,
      daily_practice_cap: 100,
      daily_checkin_claimed: true,
      capabilities: {
        can_comment: true,
        can_create_personal_list: true,
        can_publish_public_list: true,
        max_personal_lists: 20,
      },
    } as MyPointsSummaryResponse

    expect(levelProgressPct.value).toBe(50)
    expect(levelDiffToNext.value).toBe(225)
    expect(practiceCapPct.value).toBe(60)

    // Max level (next_level_points == null)
    summary.value = {
      ...summary.value,
      lifetime_points: 40000,
      growth_level: { level: 6, code: 'legend', min_points: 36000, next_level_points: null },
    }
    expect(levelProgressPct.value).toBe(100)
    expect(levelDiffToNext.value).toBe(0)

    const allReasons: PointReason[] = [
      'problem_first_ac',
      'daily_first_ac',
      'email_verified',
      'historical_backfill',
      'contest_participation',
      'contest_medal',
      'admin_grant',
      'admin_spend',
      'admin_penalty',
      'plagiarism_clawback',
      'contest_dq_clawback',
    ]
    for (const r of allReasons) {
      expect(['success', 'warning', 'danger', 'info', 'primary']).toContain(reasonTagType(r))
    }

    expect(formatDelta(25)).toBe('+25')
    expect(formatDelta(0)).toBe('0')
    expect(formatDelta(-10)).toBe('-10')
  })
})
