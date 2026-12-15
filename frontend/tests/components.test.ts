import { beforeEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { i18n, setI18nLanguage } from '@/i18n'
import ResultBadge from '@/components/ResultBadge.vue'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import DifficultyRing from '@/components/DifficultyRing.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import RatingBadge from '@/components/RatingBadge.vue'
import Identicon from '@/components/Identicon.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import MarkdownView from '@/components/MarkdownView.vue'
import TestcaseGrid from '@/components/TestcaseGrid.vue'
import ActivityHeatmap from '@/components/ActivityHeatmap.vue'
import RatingChart from '@/components/RatingChart.vue'
import TrendChart from '@/components/TrendChart.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import StatTile from '@/components/ui/StatTile.vue'
import PageHeader from '@/components/ui/PageHeader.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import ContestRuleSummaryBar from '@/components/contest/ContestRuleSummaryBar.vue'
import { defaultRuleConfigFor } from '@/constants/contestPresets'
import { failedAvatarUrls } from '@/utils/avatar'

const elStubs = {
  'el-icon': { template: '<i class="el-icon-stub"><slot /></i>' },
  'el-button': { template: '<button type="button"><slot /></button>' },
  'el-skeleton': {
    props: ['loading'],
    template: '<div><slot v-if="loading" name="template" /><slot v-else /></div>',
  },
  'el-skeleton-item': { template: '<span class="sk-item" />' },
  'el-select': { template: '<select><slot /></select>' },
  'el-option': { template: '<option />' },
  'el-dialog': { props: ['modelValue'], template: '<div v-if="modelValue"><slot /></div>' },
  'el-descriptions': { template: '<div><slot /></div>' },
  'el-descriptions-item': { template: '<div><slot /></div>' },
}

const elDirectives = {
  loading: () => {},
}

describe('Core UI & visualization components', () => {
  beforeEach(() => {
    setI18nLanguage('zh-CN')
    failedAvatarUrls.clear()
  })

  it('renders ResultBadge for all verdicts, queued/judging pulse, masked, and compact', () => {
    const ac = mount(ResultBadge, {
      props: { status: 'finished', result: 'accepted' },
      global: { plugins: [i18n] },
    })
    expect(ac.classes()).not.toContain('pulse')
    expect(ac.text()).toBeTruthy()

    const queued = mount(ResultBadge, {
      props: { status: 'queued' },
      global: { plugins: [i18n] },
    })
    expect(queued.classes()).toContain('pulse')

    const masked = mount(ResultBadge, {
      props: { masked: true, compact: true },
      global: { plugins: [i18n] },
    })
    expect(masked.classes()).toContain('compact')
  })

  it('renders DifficultyBadge, GrowthLevelBadge, and RatingBadge accurately', () => {
    const diff = mount(DifficultyBadge, {
      props: { difficulty: 300, compact: true },
      global: { plugins: [i18n] },
    })
    expect(diff.classes()).toContain('compact')
    expect(diff.text()).toBeTruthy()

    const lvl = mount(GrowthLevelBadge, {
      props: { lifetimePoints: 600, showTitle: true },
      global: { plugins: [i18n] },
    })
    expect(lvl.text()).toContain('Lv.2')

    const unrated = mount(RatingBadge, {
      props: { rating: 1500, ratedCount: 0, showTitle: true },
      global: { plugins: [i18n] },
    })
    expect(unrated.find('.tier-name').exists()).toBe(false)

    const rated = mount(RatingBadge, {
      props: { rating: 1950, ratedCount: 3, showTitle: true },
      global: { plugins: [i18n] },
    })
    expect(rated.text()).toContain('1950')
    expect(rated.find('.tier-name').exists()).toBe(true)
  })

  it('renders DifficultyRing SVG segments and totals', () => {
    const w = mount(DifficultyRing, {
      props: {
        stats: {
          total_problems: 10,
          solved_total: 4,
          attempted_total: 1,
          by_difficulty: [
            { difficulty: 100, total: 5, solved: 3, attempted: 0 },
            { difficulty: 300, total: 5, solved: 1, attempted: 1 },
          ],
        },
      },
      global: { plugins: [i18n] },
    })
    expect(w.findAll('circle.seg')).toHaveLength(2)
    expect(w.find('.center b').text()).toBe('4')
    expect(w.findAll('.diff-row')).toHaveLength(2)
  })

  it('renders Identicon deterministically and handles UserAvatar image load/error fallback', async () => {
    const id1 = mount(Identicon, { props: { seed: 'alice' } })
    const id2 = mount(Identicon, { props: { seed: 'alice' } })
    expect(id1.html()).toBe(id2.html())
    expect(id1.findAll('rect.identicon-cell').length).toBeGreaterThan(0)

    const avatar = mount(UserAvatar, {
      props: { username: 'alice', url: 'https://cravatar.cn/avatar/abc?d=404', size: 'lg' },
      global: { plugins: [i18n] },
    })
    const img = avatar.find('img')
    expect(img.exists()).toBe(true)
    await img.trigger('load')
    expect(img.classes()).toContain('visible')

    await img.trigger('error')
    expect(failedAvatarUrls.has('https://cravatar.cn/avatar/abc?d=404')).toBe(true)
    expect(avatar.find('img').exists()).toBe(false)
  })

  it('renders MarkdownView with KaTeX math, sanitizes XSS, and enforces commentMode rules', () => {
    const w = mount(MarkdownView, {
      props: {
        content: '# Hello\n\nInline $a+b$ and block:\n\n$$x^2$$\n\n<script>alert(1)</script>',
      },
    })
    expect(w.html()).toContain('<h1>Hello</h1>')
    expect(w.html()).toContain('katex')
    expect(w.html()).not.toContain('<script>')

    const comment = mount(MarkdownView, {
      props: {
        content: '![pic](https://example.com/a.png) [link](https://example.com)',
        commentMode: true,
      },
    })
    expect(comment.find('img').exists()).toBe(false)
    expect(comment.html()).toContain('rel="noopener noreferrer nofollow"')
  })

  it('renders TestcaseGrid with KB/MB memory formatting', () => {
    const w = mount(TestcaseGrid, {
      props: {
        cases: [
          { case: '01', result: 'accepted', time_ms: 12, memory_kb: 512 },
          { case: '02', result: 'wrong_answer', time_ms: 35, memory_kb: 2048 },
        ],
      },
      global: { plugins: [i18n] },
    })
    expect(w.findAll('.tc-card')).toHaveLength(2)
    expect(w.text()).toContain('512 KB')
    expect(w.text()).toContain('2.0 MB')
  })

  it('groups TestcaseGrid by subtask and shows earned points', () => {
    const w = mount(TestcaseGrid, {
      props: {
        cases: [
          { case: 'sub1.01', result: 'accepted', time_ms: 1, memory_kb: 100, subtask: 'sub1', points: 1, max_points: 1 },
          { case: 'sub1.02', result: 'wrong_answer', time_ms: 2, memory_kb: 100, subtask: 'sub1', points: 0, max_points: 1 },
          { case: 'sub2.01', result: 'accepted', time_ms: 3, memory_kb: 100, subtask: 'sub2', points: 1, max_points: 1 },
        ],
        subtasks: [
          { key: 'sub1', points: 30, max_points: 30, solved: false, depends_on_met: true },
          { key: 'sub2', points: 70, max_points: 70, solved: true, depends_on_met: false },
        ],
      },
      global: { plugins: [i18n] },
    })
    expect(w.findAll('.subtask-group')).toHaveLength(2)
    expect(w.text()).toContain('30 / 30')
    expect(w.text()).toContain('70 / 70')
    expect(w.text()).toContain('依赖未满足')
  })

  it('renders ActivityHeatmap, RatingChart, and TrendChart with interactive tooltips', async () => {
    const heatmap = mount(ActivityHeatmap, {
      props: {
        year: null,
        data: {
          range_start: '2026-11-20',
          range_end: '2026-12-04',
          available_years: [2026],
          active_days: 2,
          total_submissions: 7,
          current_streak: 2,
          max_streak: 2,
          days: [
            { date: '2026-12-03', submissions: 2, accepted: 1 },
            { date: '2026-12-04', submissions: 5, accepted: 3 },
          ],
        },
      },
      global: { plugins: [i18n], stubs: elStubs, directives: elDirectives },
    })
    expect(heatmap.findAll('.heatmap-grid i.cell').length).toBeGreaterThanOrEqual(15)
    const yearBtn = heatmap.findAll('.year-pills button').find((b) => b.text() === '2026')
    await yearBtn?.trigger('click')
    expect(heatmap.emitted('update:year')?.[0]).toEqual([2026])

    const rchart = mount(RatingChart, {
      props: {
        history: [
          {
            contest_id: 1,
            contest_title: 'Round 1',
            rank: 2,
            old_rating: 1500,
            new_rating: 1620,
            delta: 120,
            calculated_at: '2026-12-01T12:00:00Z',
          },
          {
            contest_id: 2,
            contest_title: 'Round 2',
            rank: 1,
            old_rating: 1620,
            new_rating: 1750,
            delta: 130,
            calculated_at: '2026-12-04T12:00:00Z',
          },
        ],
      },
      global: { plugins: [i18n] },
    })
    expect(rchart.find('polyline').exists()).toBe(true)

    const tchart = mount(TrendChart, {
      props: {
        data: [
          { date: '2026-12-03', total: 10, accepted: 6 },
          { date: '2026-12-04', total: 20, accepted: 15 },
        ],
      },
      global: { plugins: [i18n] },
    })
    const cols = tchart.findAll('.bar-col')
    expect(cols).toHaveLength(2)
    await cols[1]!.trigger('mouseenter')
    expect(tchart.find('.tooltip').text()).toContain('15/20')
  })

  it('renders UI primitives (EmptyState, StatTile, PageHeader, SectionCard, SkeletonBlock) and ContestRuleSummaryBar', async () => {
    const noRes = mount(EmptyState, {
      props: { variant: 'no-result' },
      global: { plugins: [i18n], stubs: elStubs },
    })
    await noRes.find('button').trigger('click')
    expect(noRes.emitted('reset')).toHaveLength(1)

    const errState = mount(EmptyState, {
      props: { variant: 'error' },
      global: { plugins: [i18n], stubs: elStubs },
    })
    await errState.find('button').trigger('click')
    expect(errState.emitted('retry')).toHaveLength(1)

    const stat = mount(StatTile, { props: { label: 'AC Rate', value: 88.5, suffix: '%', tone: 'success' } })
    expect(stat.text()).toContain('88.5%')

    const header = mount(PageHeader, {
      props: { title: 'Problems', subtitle: 'Practice' },
      slots: { actions: '<button>New</button>' },
    })
    expect(header.text()).toContain('Problems')
    expect(header.text()).toContain('New')

    const card = mount(SectionCard, {
      props: { title: 'Overview' },
      slots: { default: '<p>Body</p>', footer: '<span>Foot</span>' },
    })
    expect(card.text()).toContain('Overview')
    expect(card.text()).toContain('Foot')

    const sk = mount(SkeletonBlock, {
      props: { loading: true, preset: 'table', rows: 3 },
      slots: { default: '<div class="real">Loaded</div>' },
      global: { stubs: elStubs },
    })
    expect(sk.find('.sk-table').exists()).toBe(true)
    expect(sk.find('.real').exists()).toBe(false)

    const bar = mount(ContestRuleSummaryBar, {
      props: {
        contest: {
          id: 1,
          title: 'ICPC Mock',
          description_md: '',
          start_at: '2026-12-04T00:00:00Z',
          end_at: '2026-12-04T05:00:00Z',
          scoring_rule: 'acm',
          rule_config: defaultRuleConfigFor('acm'),
          is_public: true,
          freeze_minutes: 60,
          unfrozen_at: null,
          is_rated: true,
          rating_calculated_at: null,
          points_granted_at: null,
          hide_other_submissions: false,
          allowed_language_ids: null,
          is_visible: true,
          created_by: 1,
          created_at: '2026-12-01T00:00:00Z',
          problem_count: 5,
        } as never,
        medalCutoffs: { gold: 3, silver: 6, bronze: 9 },
        isFrozen: false,
      },
      global: { plugins: [i18n], stubs: elStubs },
    })
    expect(bar.text()).toContain('ACM / ICPC')
    expect(bar.text()).toContain('Rated')
    expect(bar.find('.medal-legend').exists()).toBe(true)
  })
})
