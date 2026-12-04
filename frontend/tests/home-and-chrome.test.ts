import { beforeEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { i18n, setI18nLanguage } from '@/i18n'
import BrandLogo from '@/components/BrandLogo.vue'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
import ThemeSwitcher from '@/components/ThemeSwitcher.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import HomeHero from '@/components/home/HomeHero.vue'
import ContestSpotlight from '@/components/home/ContestSpotlight.vue'
import FeaturedLists from '@/components/home/FeaturedLists.vue'
import RankPreview from '@/components/home/RankPreview.vue'
import RecentSubmissions from '@/components/home/RecentSubmissions.vue'
import { useLocaleStore } from '@/stores/locale'
import { useThemeStore } from '@/stores/theme'
import type { JudgeResult } from '@/api/client'

const stubs = {
  'router-link': { props: ['to'], template: '<a :href="to"><slot /></a>' },
  'el-icon': { template: '<i><slot /></i>' },
  'el-button': { template: '<button type="button"><slot /></button>' },
  'el-dropdown': {
    emits: ['command'],
    template: '<div><slot /><slot name="dropdown" /></div>',
  },
  'el-dropdown-menu': { template: '<div><slot /></div>' },
  'el-dropdown-item': { props: ['command', 'disabled'], template: '<div class="dd-item"><slot /></div>' },
  'el-skeleton': {
    props: ['loading'],
    template: '<div><slot v-if="loading" name="template" /><slot v-else /></div>',
  },
  'el-skeleton-item': { template: '<span class="sk-item" />' },
}

describe('Chrome, switchers, home widgets & full badge/UI branch coverage', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    localStorage.clear()
    setI18nLanguage('zh-CN')
  })

  it('renders BrandLogo, LocaleSwitcher, and ThemeSwitcher and handles mode changes', () => {
    const logo = mount(BrandLogo, { props: { size: 36 } })
    expect(logo.find('img').attributes('width')).toBe('36')

    const localeStore = useLocaleStore()
    localeStore.initLocale()
    localeStore.setLocale('zh-CN')
    const loc = mount(LocaleSwitcher, { global: { plugins: [i18n], stubs } })
    expect(loc.find('.locale-trigger').text()).toBe('中')

    const themeStore = useThemeStore()
    themeStore.initTheme()
    const theme = mount(ThemeSwitcher, { global: { plugins: [i18n], stubs } })
    expect(theme.findAll('.dd-item')).toHaveLength(3)
    themeStore.setMode('dark')
    expect(themeStore.isDark).toBe(true)
  })

  it('covers every ResultBadge verdict, SkeletonBlock preset, and EmptyState variant', () => {
    const verdicts: JudgeResult[] = [
      'accepted',
      'wrong_answer',
      'time_limit_exceeded',
      'memory_limit_exceeded',
      'runtime_error',
      'compile_error',
      'presentation_error',
      'output_limit_exceeded',
      'internal_error',
    ]
    for (const v of verdicts) {
      const w = mount(ResultBadge, {
        props: { status: 'finished', result: v },
        global: { plugins: [i18n] },
      })
      expect(w.text().length).toBeGreaterThan(0)
    }
    const judging = mount(ResultBadge, { props: { status: 'judging' }, global: { plugins: [i18n] } })
    expect(judging.classes()).toContain('pulse')
    const failed = mount(ResultBadge, { props: { status: 'failed' }, global: { plugins: [i18n] } })
    expect(failed.classes()).not.toContain('pulse')
    const pending = mount(ResultBadge, { props: {}, global: { plugins: [i18n] } })
    expect(pending.classes()).toContain('pulse')

    for (const preset of ['list', 'table', 'card', 'article'] as const) {
      const sk = mount(SkeletonBlock, {
        props: { loading: true, preset, rows: 2 },
        global: { stubs },
      })
      expect(sk.findAll('.sk-item').length).toBeGreaterThan(0)
    }
    const loaded = mount(SkeletonBlock, {
      props: { loading: false },
      slots: { default: '<p class="done">ok</p>' },
      global: { stubs },
    })
    expect(loaded.find('.done').exists()).toBe(true)

    for (const variant of ['empty', 'forbidden'] as const) {
      const es = mount(EmptyState, { props: { variant }, global: { plugins: [i18n], stubs } })
      expect(es.find('.ui-es-title').text().length).toBeGreaterThan(0)
    }
  })

  it('renders HomeHero, ContestSpotlight (upcoming/running/ended), and FeaturedLists', async () => {
    const hero = mount(HomeHero, { global: { plugins: [i18n], stubs } })
    const buttons = hero.findAll('button')
    await buttons[buttons.length - 1]!.trigger('click')
    expect(hero.emitted('random')).toHaveLength(1)

    const baseContest = {
      id: 10,
      title: 'Winter Cup',
      start_at: '2026-12-05T10:00:00Z',
      end_at: '2026-12-05T15:00:00Z',
      scoring_rule: 'leetcode' as const,
      is_rated: true,
      problem_count: 4,
    }
    const upcoming = mount(ContestSpotlight, {
      props: { contest: baseContest, phase: 'upcoming', remainingMs: 2 * 86_400_000 + 3 * 3_600_000 },
      global: { plugins: [i18n], stubs },
    })
    expect(upcoming.text()).toContain('LeetCode')
    expect(upcoming.text()).toContain('Winter Cup')

    const running = mount(ContestSpotlight, {
      props: { contest: { ...baseContest, scoring_rule: 'acm' }, phase: 'running', remainingMs: 90 * 60_000 },
      global: { plugins: [i18n], stubs },
    })
    expect(running.text()).toContain('ACM')

    const ended = mount(ContestSpotlight, {
      props: { contest: baseContest, phase: 'ended', remainingMs: 0 },
      global: { plugins: [i18n], stubs },
    })
    expect(ended.find('.status-ended').exists()).toBe(true)

    const lists = mount(FeaturedLists, {
      props: {
        loading: false,
        isLoggedIn: true,
        items: [
          {
            id: 1,
            slug: 'hot-100',
            title: 'Hot 100',
            description: 'Classic',
            kind: 'official',
            visibility: 'public',
            owner_id: 1,
            owner_username: 'admin',
            owner_nickname: 'Admin',
            is_default_favorite: false,
            is_featured: true,
            cover_theme: 'emerald',
            sort_order: 1,
            problem_count: 10,
            solved_count: 4,
            created_at: '2026-12-01T00:00:00Z',
            updated_at: '2026-12-01T00:00:00Z',
          },
        ],
      },
      global: { plugins: [i18n], stubs },
    })
    expect(lists.text()).toContain('Hot 100')
    expect(lists.find('.list-fill').attributes('style')).toContain('40%')
  })

  it('renders RankPreview (tab switch + retry) and RecentSubmissions (items + error retry)', async () => {
    const rank = mount(RankPreview, {
      props: {
        tab: 'practice',
        practice: [
          {
            rank: 1,
            user_id: 1,
            username: 'alice',
            nickname: 'Alice',
            school: 'HNIT',
            solved_count: 50,
            submission_count: 80,
            accepted_count: 55,
            acceptance_rate: 68.8,
            points_balance: 500,
            lifetime_points: 500,
            growth_level: { level: 1, code: 'apprentice', min_points: 150, next_level_points: 600 },
            rating: 1650,
            rated_contest_count: 2,
            avatar_url: null,
          } as never,
        ],
        practiceMe: null,
        rating: [],
        ratingMe: null,
        loading: false,
        error: false,
        ratingLoading: false,
        ratingError: false,
      },
      global: { plugins: [i18n], stubs },
    })
    expect(rank.text()).toContain('Alice')
    const tabs = rank.findAll('[role="tab"]')
    await tabs[1]!.trigger('click')
    expect(rank.emitted('update:tab')?.[0]).toEqual(['rating'])

    const subs = mount(RecentSubmissions, {
      props: {
        loading: false,
        error: false,
        items: [
          {
            id: 99,
            user_id: 1,
            username: 'alice',
            nickname: 'Alice',
            problem_id: 1001,
            problem_title: 'A+B',
            contest_id: null,
            language_id: 21,
            language_name: 'Rust',
            status: 'finished',
            result: 'accepted',
            time_ms: 4,
            memory_kb: 1024,
            pass_rate: 1.0,
            is_masked: false,
            queued_at: new Date().toISOString(),
          } as never,
        ],
      },
      global: { plugins: [i18n], stubs },
    })
    expect(subs.text()).toContain('#99')
    expect(subs.text()).toContain('Rust')

    const subsErr = mount(RecentSubmissions, {
      props: { loading: false, error: true, items: [] },
      global: { plugins: [i18n], stubs },
    })
    await subsErr.find('button').trigger('click')
    expect(subsErr.emitted('retry')).toHaveLength(1)
  })
})
