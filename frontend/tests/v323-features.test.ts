import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { i18n, setI18nLanguage } from '@/i18n'
import ResultBadge from '@/components/ResultBadge.vue'
import TestcaseGrid from '@/components/TestcaseGrid.vue'

const { getMock } = vi.hoisted(() => ({ getMock: vi.fn() }))

vi.mock('@/api/client', () => ({
  api: { GET: getMock },
}))

import { useContestClarifications } from '@/composables/useContestClarifications'

class FakeEventSource {
  static instances: FakeEventSource[] = []
  listeners = new Map<string, () => void>()
  onopen: (() => void) | null = null
  onerror: (() => void) | null = null
  closed = false
  constructor(public url: string) {
    FakeEventSource.instances.push(this)
  }
  addEventListener(name: string, cb: () => void) {
    this.listeners.set(name, cb)
  }
  emit(name: string) {
    this.listeners.get(name)?.()
  }
  close() {
    this.closed = true
  }
}

describe('useContestClarifications', () => {
  beforeEach(() => {
    getMock.mockReset()
    FakeEventSource.instances = []
    vi.stubGlobal('EventSource', FakeEventSource)
    getMock.mockResolvedValue({
      data: {
        items: [
          {
            id: 1,
            contest_id: 9,
            problem_id: null,
            label: null,
            asker_id: 2,
            asker_username: 'u',
            asker_nickname: 'U',
            question_md: 'q',
            answer_md: null,
            answered_by: null,
            answered_by_username: null,
            answered_at: null,
            is_private: false,
            is_withdrawn: false,
            created_at: '2026-12-14T00:00:00Z',
            updated_at: '2026-12-14T00:00:00Z',
          },
        ],
        pending_count: 1,
      },
    })
  })

  it('loads visible items and refreshes on live events', async () => {
    const feed = useContestClarifications()
    await feed.load(9)
    expect(getMock).toHaveBeenCalledWith('/api/v1/contests/{id}/clarifications', {
      params: { path: { id: 9 } },
    })
    expect(feed.items.value).toHaveLength(1)
    expect(feed.pendingCount.value).toBe(1)

    feed.subscribe(9)
    await Promise.resolve()
    const source = FakeEventSource.instances[0]
    expect(source.url).toContain('/api/v1/contests/9/clarifications/events')
    expect(feed.connected.value).toBe(false)
    source.onopen?.()
    expect(feed.connected.value).toBe(true)
    const calls = getMock.mock.calls.length
    source.emit('clarification_updated')
    await Promise.resolve()
    expect(getMock.mock.calls.length).toBeGreaterThan(calls)
    feed.stop()
    expect(source.closed).toBe(true)
  })
})

describe('v3.23.0 subtask UI regressions', () => {
  beforeEach(() => {
    setI18nLanguage('en-US')
  })

  it('renders partially_accepted in ResultBadge without pending pulse', () => {
    const full = mount(ResultBadge, {
      props: { status: 'finished', result: 'partially_accepted' },
      global: { plugins: [i18n] },
    })
    expect(full.text()).toContain('Partially Accepted')
    expect(full.classes()).not.toContain('pulse')

    const compact = mount(ResultBadge, {
      props: { status: 'finished', result: 'partially_accepted', compact: true },
      global: { plugins: [i18n] },
    })
    expect(compact.text()).toContain('PA')
  })

  it('renders dependency-skipped subtasks in TestcaseGrid even with zero executed cases', () => {
    const wrapper = mount(TestcaseGrid, {
      props: {
        cases: [
          {
            case: '01',
            result: 'wrong_answer',
            time_ms: 10,
            memory_kb: 1024,
            subtask: 'sub1',
            points: 0,
            max_points: 1,
          },
        ],
        subtasks: [
          { key: 'sub1', points: 0, max_points: 30, solved: false, depends_on_met: true },
          { key: 'sub2', points: 0, max_points: 70, solved: false, depends_on_met: false },
        ],
      },
      global: { plugins: [i18n] },
    })
    expect(wrapper.text()).toContain('sub1')
    expect(wrapper.text()).toContain('sub2')
    expect(wrapper.text()).toContain('0 / 70')
  })
})
