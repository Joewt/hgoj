import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { mount } from '@vue/test-utils'
import { i18n, setI18nLanguage } from '@/i18n'
import { api } from '@/api/client'
import { useBreakpoint } from '@/composables/useBreakpoint'
import { useResponsiveColumns } from '@/composables/useResponsiveColumns'
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import { useRemoteSelect } from '@/composables/useRemoteSelect'
import { useSubmissionEvents } from '@/composables/useSubmissionEvents'
import {
  contestPhase,
  contestRemainingMs,
  todayPassRate,
  useHomeDashboard,
} from '@/composables/useHomeDashboard'

function withSetup<T>(composable: () => T) {
  let result!: T
  const Comp = defineComponent({
    setup() {
      result = composable()
      return () => h('div')
    },
  })
  const wrapper = mount(Comp, { global: { plugins: [i18n] } })
  return { result, wrapper }
}

describe('useBreakpoint & useResponsiveColumns', () => {
  it('detects mobile, tablet, and desktop widths and updates on resize', () => {
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 500 })
    const { result, wrapper } = withSetup(() => useBreakpoint())
    expect(result.isMobile.value).toBe(true)
    expect(result.isTablet.value).toBe(false)
    expect(result.isDesktop.value).toBe(false)

    window.innerWidth = 900
    window.dispatchEvent(new Event('resize'))
    expect(result.isTablet.value).toBe(true)

    window.innerWidth = 1280
    window.dispatchEvent(new Event('resize'))
    expect(result.isDesktop.value).toBe(true)
    wrapper.unmount()
  })

  it('hides secondary columns below configured breakpoint', () => {
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 600 })
    const { result, wrapper } = withSetup(() =>
      useResponsiveColumns(
        [
          { key: 'id', priority: 'primary' },
          { key: 'source', priority: 'secondary' },
        ] as const,
        { hideBelow: 'md' },
      ),
    )
    expect(result.isColumnVisible('id')).toBe(true)
    expect(result.isColumnVisible('source')).toBe(false)

    window.innerWidth = 1024
    window.dispatchEvent(new Event('resize'))
    expect(result.isColumnVisible('source')).toBe(true)
    wrapper.unmount()
  })
})

describe('useCatalogLabels', () => {
  it('localizes built-in banks/tags and falls back when admin renames them', () => {
    setI18nLanguage('en-US')
    const { result, wrapper } = withSetup(() => useCatalogLabels())

    expect(result.bankName({ slug: 'main', name: '主题库' })).not.toBe('主题库')
    expect(result.bankName({ slug: 'main', name: 'Custom Bank' })).toBe('Custom Bank')
    expect(result.tagName({ slug: 'dp', name: '动态规划' })).not.toBe('动态规划')
    expect(result.tagName({ slug: 'custom', name: 'MyTag' })).toBe('MyTag')
    expect(result.tagGroupName('基础算法')).not.toBe('基础算法')
    expect(result.tagGroupName('Custom Group')).toBe('Custom Group')

    wrapper.unmount()
    setI18nLanguage('zh-CN')
  })
})

describe('useRemoteSelect', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('supports debounced search, pagination, dedup, seedOptions, and ensureSelectedLoaded', async () => {
    const fetchPage = vi.fn(async (q: string, page: number) => {
      if (page === 1) {
        return {
          items: [
            { id: 1, title: `${q}-1` },
            { id: 2, title: `${q}-2` },
          ],
          total: 3,
        }
      }
      return {
        items: [
          { id: 2, title: `${q}-2` },
          { id: 3, title: `${q}-3` },
        ],
        total: 3,
      }
    })
    const fetchById = vi.fn(async (id: number) => ({ id, title: `Fetched-${id}` }))

    const { result, wrapper } = withSetup(() =>
      useRemoteSelect({ pageSize: 2, maxLoaded: 10, debounceMs: 100, fetchPage, fetchById }),
    )

    result.handleVisibleChange(true)
    await vi.runAllTimersAsync()
    expect(result.items.value).toHaveLength(2)
    expect(result.hasMore.value).toBe(true)

    await result.loadMore()
    expect(result.items.value.map((i) => i.id)).toEqual([1, 2, 3])
    expect(result.hasMore.value).toBe(false)

    // Ensure selected missing ID gets fetched and prepended in getDisplayOptions
    await result.ensureSelectedLoaded([99])
    expect(result.getCachedById(99)?.title).toBe('Fetched-99')
    expect(result.getDisplayOptions([99]).map((i) => i.id)[0]).toBe(99)

    // Debounced remote search
    result.handleRemoteSearch('abc')
    expect(fetchPage).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(110)
    expect(fetchPage).toHaveBeenCalledTimes(3)
    expect(fetchPage).toHaveBeenLastCalledWith('abc', 1, 2)

    result.seedOptions([{ id: 50, title: 'Seeded' }])
    expect(result.getCachedById(50)?.title).toBe('Seeded')

    result.reset(true)
    expect(result.items.value).toHaveLength(0)
    expect(result.getCachedById(50)).toBeNull()
    wrapper.unmount()
  })
})

describe('useSubmissionEvents', () => {
  class MockEventSource {
    static instances: MockEventSource[] = []
    listeners = new Map<string, (e: MessageEvent) => void>()
    onerror: (() => void) | null = null
    closed = false
    constructor(public url: string) {
      MockEventSource.instances.push(this)
    }
    addEventListener(type: string, cb: (e: MessageEvent) => void) {
      this.listeners.set(type, cb)
    }
    emit(type: string, payload: unknown) {
      this.listeners.get(type)?.({ data: JSON.stringify(payload) } as MessageEvent)
    }
    close() {
      this.closed = true
    }
  }

  beforeEach(() => {
    MockEventSource.instances = []
    vi.stubGlobal('EventSource', MockEventSource)
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.useRealTimers()
  })

  it('streams SSE status, merges progress cases, and fires onFinished', () => {
    const onFinished = vi.fn()
    const { result, wrapper } = withSetup(() => useSubmissionEvents())

    result.subscribe(42, onFinished)
    expect(result.streaming.value).toBe(true)
    const es = MockEventSource.instances[0]!
    expect(es.url).toBe('/api/v1/submissions/42/events')

    es.emit('progress', {
      id: 42,
      status: 'judging',
      result: null,
      time_ms: null,
      memory_kb: null,
      pass_rate: null,
      judge_detail: [{ case: '01', result: 'accepted', time_ms: 5, memory_kb: 512 }],
      compile_output: null,
      runtime_output: null,
      error_message: null,
    })
    es.emit('progress', {
      id: 42,
      status: 'judging',
      result: null,
      time_ms: null,
      memory_kb: null,
      pass_rate: null,
      judge_detail: [{ case: '02', result: 'accepted', time_ms: 8, memory_kb: 512 }],
      compile_output: null,
      runtime_output: null,
      error_message: null,
    })
    expect(result.event.value?.judge_detail).toHaveLength(2)

    es.emit('finished', {
      id: 42,
      status: 'finished',
      result: 'accepted',
      time_ms: 8,
      memory_kb: 512,
      pass_rate: 1.0,
      judge_detail: [],
      compile_output: null,
      runtime_output: null,
      error_message: null,
    })
    expect(result.streaming.value).toBe(false)
    expect(es.closed).toBe(true)
    expect(onFinished).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })

  it('falls back to polling when SSE errors out', async () => {
    vi.useFakeTimers()
    vi.spyOn(api, 'GET').mockResolvedValue({
      data: {
        id: 77,
        status: 'finished',
        result: 'wrong_answer',
        time_ms: 10,
        memory_kb: 1024,
        pass_rate: 0.5,
        judge_detail: [],
        compile_output: null,
        runtime_output: null,
        error_message: null,
      },
      error: undefined,
      response: new Response(),
    } as never)

    const onFinished = vi.fn()
    const { result, wrapper } = withSetup(() => useSubmissionEvents())
    result.subscribe(77, onFinished)

    const es = MockEventSource.instances[0]!
    es.onerror?.()
    await vi.advanceTimersByTimeAsync(1100)

    expect(result.event.value?.result).toBe('wrong_answer')
    expect(onFinished).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})

describe('useHomeDashboard helpers & composable', () => {
  it('computes todayPassRate, contestPhase, and contestRemainingMs accurately', () => {
    expect(todayPassRate(null)).toBeNull()
    expect(todayPassRate({ today_submissions: 0, today_accepted: 0 } as never)).toBeNull()
    expect(todayPassRate({ today_submissions: 3, today_accepted: 2 } as never)).toBe(66.7)

    const spotlight = {
      id: 1,
      title: 'Round 1',
      start_at: '2026-12-05T10:00:00Z',
      end_at: '2026-12-05T12:00:00Z',
      scoring_rule: 'acm' as const,
      is_rated: true,
      problem_count: 5,
    }
    const startMs = new Date(spotlight.start_at).getTime()
    const endMs = new Date(spotlight.end_at).getTime()

    expect(contestPhase(null, startMs)).toBeNull()
    expect(contestPhase(spotlight, startMs - 60_000)).toBe('upcoming')
    expect(contestRemainingMs(spotlight, startMs - 60_000)).toBe(60_000)
    expect(contestPhase(spotlight, startMs + 30_000)).toBe('running')
    expect(contestRemainingMs(spotlight, startMs + 30_000)).toBe(endMs - (startMs + 30_000))
    expect(contestPhase(spotlight, endMs + 1000)).toBe('ended')
    expect(contestRemainingMs(spotlight, endMs + 1000)).toBe(0)
  })

  it('loads home stats, practice ranklist, and lazily loads rating tab', async () => {
    const getSpy = vi.spyOn(api, 'GET').mockImplementation(async (path: string) => {
      if (path === '/api/v1/stats/home') {
        return {
          data: {
            overview: { today_submissions: 10, today_accepted: 5 },
            trend: [],
            announcements: [],
            spotlight: null,
            recent_submissions: [],
            featured_lists: [],
          },
          error: undefined,
          response: new Response(),
        } as never
      }
      return {
        data: { items: [], my_row: null },
        error: undefined,
        response: new Response(),
      } as never
    })

    const { result, wrapper } = withSetup(() => useHomeDashboard())
    await vi.waitFor(() => expect(result.homeLoading.value).toBe(false))
    expect(result.passRate.value).toBe(50)

    result.setRankTab('rating')
    await vi.waitFor(() => expect(result.ratingLoading.value).toBe(false))
    expect(getSpy).toHaveBeenCalledWith('/api/v1/ranklist/rating', expect.anything())

    wrapper.unmount()
  })
})
