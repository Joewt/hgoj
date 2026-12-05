import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { i18n, setI18nLanguage } from '@/i18n'
import { api, type CommentFeedItem, type DiscussionChannelItem } from '@/api/client'
import DiscussionsView from '@/views/discussions/DiscussionsView.vue'
import DiscussionFeedList from '@/views/discussions/components/DiscussionFeedList.vue'
import RecentDiscussions from '@/components/home/RecentDiscussions.vue'

const routes = [
  { path: '/', component: { template: '<div />' } },
  { path: '/discussions', component: { template: '<div />' } },
  { path: '/profile/comments', component: { template: '<div />' } },
  { path: '/login', component: { template: '<div />' } },
  { path: '/problems/:id', component: { template: '<div />' } },
  { path: '/contests/:id', component: { template: '<div />' } },
]

const elementStubs: Record<string, unknown> = {
  'el-icon': { template: '<i><slot /></i>' },
  'el-button': { template: '<button type="button"><slot /></button>' },
  'el-tag': { template: '<span class="el-tag"><slot /></span>' },
  'el-skeleton': {
    props: ['loading'],
    template: '<div><slot v-if="loading" name="template" /><slot v-else /></div>',
  },
  'el-skeleton-item': { template: '<span class="sk-item" />' },
  'el-alert': { props: ['title'], template: '<div class="el-alert">{{ title }}</div>' },
  'el-input': {
    props: ['modelValue', 'maxlength', 'placeholder', 'size', 'clearable'],
    emits: ['update:modelValue', 'input', 'clear'],
    methods: {
      onInput(event: Event) {
        const value = (event.target as HTMLInputElement).value
        this.$emit('update:modelValue', value)
        this.$emit('input', value)
      },
    },
    template: '<input class="stub-input" :value="modelValue" @input="onInput" />',
  },
  'el-radio-group': {
    props: ['modelValue'],
    emits: ['update:modelValue'],
    methods: {
      pickHot() {
        this.$emit('update:modelValue', 'hot')
      },
    },
    template: '<div class="stub-radio-group"><button class="stub-sort-hot" @click="pickHot">hot</button><slot /></div>',
  },
  'el-radio-button': { props: ['value'], template: '<button class="stub-radio"><slot /></button>' },
  'el-pagination': {
    props: ['currentPage', 'pageSize', 'total'],
    emits: ['update:current-page'],
    methods: {
      pickSecond() {
        this.$emit('update:current-page', 2)
      },
    },
    template: '<div class="stub-pager"><button class="stub-page-2" @click="pickSecond">2</button></div>',
  },
}

function channel(overrides: Partial<DiscussionChannelItem> = {}): DiscussionChannelItem {
  return {
    id: 1,
    slug: 'general',
    name: '综合交流',
    name_en: 'General',
    description: '日常刷题闲聊',
    description_en: 'Daily chat',
    accent: 'blue',
    sort_order: 10,
    is_visible: true,
    comments_locked: false,
    comment_count: 12,
    today_count: 3,
    ...overrides,
  }
}

function feedItem(overrides: Partial<CommentFeedItem> = {}): CommentFeedItem {
  return {
    id: 5,
    target_type: 'problem',
    target_id: 12,
    target_title: 'A + B Problem',
    target_slug: null,
    target_accent: null,
    excerpt: '分享一个 O(n log n) 的做法',
    contains_spoiler: false,
    like_count: 3,
    reply_count: 1,
    created_at: new Date().toISOString(),
    author: {
      id: 2,
      username: 'alice',
      nickname: 'Alice',
      role: 'user',
      lifetime_points: 260,
      solved_problem: true,
      avatar_url: null,
    },
    ...overrides,
  }
}

interface GetInit {
  params?: { query?: Record<string, unknown>; path?: Record<string, unknown> }
}

function ok(data: unknown) {
  return { data, error: undefined, response: new Response() } as never
}

function failed() {
  return {
    data: undefined,
    error: { error: { code: 'internal_error', message: 'boom' } },
    response: new Response(),
  } as never
}

function mockGet(handler: (path: string, init?: GetInit) => unknown) {
  return vi
    .spyOn(api, 'GET')
    .mockImplementation((async (path: string, init?: GetInit) => handler(path, init)) as never)
}

interface MountOptions {
  props?: Record<string, unknown>
  stubs?: Record<string, unknown>
}

async function mountAt(component: unknown, initialPath: string, options: MountOptions = {}) {
  const router = createRouter({ history: createMemoryHistory(), routes })
  await router.push(initialPath)
  await router.isReady()
  const wrapper = mount(component as never, {
    props: options.props,
    global: {
      plugins: [i18n, router, createPinia()],
      stubs: { ...elementStubs, ...(options.stubs ?? {}) },
    },
  })
  await flushPromises()
  return { wrapper, router }
}

const CommentSectionStub = {
  props: { targetType: String, targetId: Number },
  template: '<div class="cs-stub" :data-target-type="targetType" :data-target-id="targetId"></div>',
}

const FeedListStub = {
  props: { channels: Array },
  template: '<div class="feed-list-stub" :data-channels="channels.length"></div>',
}

const viewStubs = {
  CommentSection: CommentSectionStub,
  DiscussionFeedList: FeedListStub,
}

beforeEach(() => {
  setActivePinia(createPinia())
  localStorage.clear()
  setI18nLanguage('zh-CN')
})

describe('DiscussionsView channels and URL state', () => {
  it('loads channels and selects the one requested by ?channel', async () => {
    const channels = [
      channel(),
      channel({ id: 2, slug: 'help', name: '算法求助', name_en: 'Q&A Help', accent: 'emerald', comment_count: 30, today_count: 7 }),
    ]
    const getSpy = mockGet((path) => {
      if (path === '/api/v1/discussion-channels') {
        return ok({ items: channels, enabled: true, moderation_mode: 'post_moderate' })
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionsView, '/discussions?channel=help', { stubs: viewStubs })

    expect(getSpy).toHaveBeenCalledWith('/api/v1/discussion-channels')
    const section = wrapper.find('.cs-stub')
    expect(section.exists()).toBe(true)
    expect(section.attributes('data-target-type')).toBe('global')
    expect(section.attributes('data-target-id')).toBe('2')
    expect(wrapper.find('.channel-btn.active .channel-name').text()).toBe('算法求助')
    expect(wrapper.text()).toContain('综合交流')
    expect(wrapper.text()).toContain('30 主题')
    expect(wrapper.text()).toContain('今日 +7')
  })

  it('falls back to the first visible channel and normalizes the URL', async () => {
    mockGet((path) => {
      if (path === '/api/v1/discussion-channels') {
        return ok({ items: [channel(), channel({ id: 2, slug: 'help', name: '算法求助' })], enabled: true, moderation_mode: 'post_moderate' })
      }
      return ok({})
    })

    const { router, wrapper } = await mountAt(DiscussionsView, '/discussions', { stubs: viewStubs })

    expect(wrapper.find('.cs-stub').attributes('data-target-id')).toBe('1')
    expect(router.currentRoute.value.query.channel).toBe('general')
  })

  it('switches channels with router.replace and syncs the query', async () => {
    mockGet((path) => {
      if (path === '/api/v1/discussion-channels') {
        return ok({ items: [channel(), channel({ id: 2, slug: 'help', name: '算法求助' })], enabled: true, moderation_mode: 'post_moderate' })
      }
      return ok({})
    })

    const { router, wrapper } = await mountAt(DiscussionsView, '/discussions?channel=general', { stubs: viewStubs })
    const buttons = wrapper.findAll('.channel-list .channel-btn')
    await buttons[1]!.trigger('click')
    await flushPromises()

    expect(router.currentRoute.value.query.channel).toBe('help')
    expect(wrapper.find('.cs-stub').attributes('data-target-id')).toBe('2')
  })

  it('renders the feed for ?view=feed and toggles between feed and channels', async () => {
    mockGet((path) => {
      if (path === '/api/v1/discussion-channels') {
        return ok({ items: [channel()], enabled: true, moderation_mode: 'post_moderate' })
      }
      return ok({ items: [], total: 0, page: 1, page_size: 20 })
    })

    const { router, wrapper } = await mountAt(DiscussionsView, '/discussions?view=feed', { stubs: viewStubs })
    expect(wrapper.find('.feed-list-stub').exists()).toBe(true)
    expect(wrapper.find('.cs-stub').exists()).toBe(false)

    const channelButtons = wrapper.findAll('.channel-list .channel-btn')
    await channelButtons[0]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.view).toBeUndefined()
    expect(wrapper.find('.cs-stub').exists()).toBe(true)

    await wrapper.find('.feed-entry').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.view).toBe('feed')
    expect(wrapper.find('.feed-list-stub').exists()).toBe(true)
  })

  it('shows a forbidden empty state when comments are closed', async () => {
    mockGet((path) => {
      if (path === '/api/v1/discussion-channels') {
        return ok({ items: [channel()], enabled: false, moderation_mode: 'disabled' })
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionsView, '/discussions', { stubs: viewStubs })
    expect(wrapper.text()).toContain('全站评论区已关闭')
    expect(wrapper.find('.cs-stub').exists()).toBe(false)
  })

  it('shows a load-error empty state and retries the channel request', async () => {
    let attempt = 0
    const getSpy = mockGet((path) => {
      if (path === '/api/v1/discussion-channels') {
        attempt += 1
        return failed()
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionsView, '/discussions', { stubs: viewStubs })
    expect(wrapper.text()).toContain('讨论频道加载失败')

    await wrapper.find('.ui-es-actions button').trigger('click')
    await flushPromises()
    expect(attempt).toBe(2)
    expect(getSpy).toHaveBeenCalledTimes(2)
  })
})

describe('DiscussionFeedList filters, search and pagination', () => {
  it('requests the documented feed params and reacts to scope/sort changes', async () => {
    const feedCalls: Record<string, unknown>[] = []
    mockGet((path, init) => {
      if (path === '/api/v1/comments/feed') {
        feedCalls.push((init?.params?.query ?? {}) as Record<string, unknown>)
        return ok({ items: [feedItem()], total: 1, page: 1, page_size: 20 })
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionFeedList, '/discussions?view=feed', {
      props: { channels: [channel()] },
    })
    expect(feedCalls[0]).toMatchObject({ scope: 'all', sort: 'newest', page: 1, page_size: 20 })

    await wrapper.findAll('.filter-chip')[1]!.trigger('click')
    await flushPromises()
    expect(feedCalls.at(-1)).toMatchObject({ scope: 'global', page: 1, page_size: 20 })

    await wrapper.find('.stub-sort-hot').trigger('click')
    await flushPromises()
    expect(feedCalls.at(-1)).toMatchObject({ scope: 'global', sort: 'hot', page: 1 })

    expect(wrapper.find('.source-pill').exists()).toBe(true)
    expect(wrapper.text()).toContain('Alice')
  })

  it('does not request on mount when the channels prop is irrelevant, but debounces then clears keywords', async () => {
    const keywords: unknown[] = []
    mockGet((path, init) => {
      if (path === '/api/v1/comments/feed') {
        keywords.push(init?.params?.query?.q)
        return ok({ items: [], total: 0, page: 1, page_size: 20 })
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionFeedList, '/discussions?view=feed', {
      props: { channels: [] },
    })
    expect(keywords).toHaveLength(1)
    expect(keywords[0]).toBeUndefined()

    const input = wrapper.find('.stub-input')
    await input.setValue('dp')
    await input.trigger('input')
    await flushPromises()
    expect(keywords).toHaveLength(1)

    await new Promise((resolve) => setTimeout(resolve, 400))
    await flushPromises()
    expect(keywords.at(-1)).toBe('dp')

    // 清空即时生效：不等待防抖，也不会在 400ms 后再触发一次
    const callCount = keywords.length
    await input.setValue('')
    await input.trigger('input')
    await flushPromises()
    expect(keywords).toHaveLength(callCount + 1)
    expect(keywords.at(-1)).toBeUndefined()

    await new Promise((resolve) => setTimeout(resolve, 400))
    await flushPromises()
    expect(keywords).toHaveLength(callCount + 1)
  })

  it('paginates with page_size 20', async () => {
    const pages: unknown[] = []
    mockGet((path, init) => {
      if (path === '/api/v1/comments/feed') {
        pages.push(init?.params?.query?.page)
        return ok({ items: [feedItem()], total: 45, page: 1, page_size: 20 })
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionFeedList, '/discussions?view=feed', {
      props: { channels: [] },
    })
    expect(wrapper.find('.stub-pager').exists()).toBe(true)

    await wrapper.find('.stub-page-2').trigger('click')
    await flushPromises()
    expect(pages.at(-1)).toBe(2)
  })

  it('navigates to the deep link of the clicked card, with anchor', async () => {
    const channels = [channel(), channel({ id: 2, slug: 'help', name: '算法求助', name_en: 'Q&A Help' })]
    mockGet((path) => {
      if (path === '/api/v1/comments/feed') {
        return ok({
          items: [
            feedItem(),
            feedItem({ id: 9, target_type: 'global', target_id: 2, target_title: '算法求助', target_slug: 'help', target_accent: 'emerald' }),
            feedItem({ id: 11, target_type: 'contest', target_id: 4, target_title: '11 月月赛', target_slug: null }),
          ],
          total: 3,
          page: 1,
          page_size: 20,
        })
      }
      return ok({})
    })

    const { router, wrapper } = await mountAt(DiscussionFeedList, '/discussions?view=feed', {
      props: { channels },
    })
    const labels = wrapper.findAll('.source-pill').map((node) => node.text())
    // commentTargets 统一把题目/比赛渲染为 P{id} · 标题 / C{id} · 标题
    expect(labels[0]).toBe('P12 · A + B Problem')
    expect(labels[1]).toBe('#算法求助')
    expect(labels[2]).toBe('C4 · 11 月月赛')

    const cards = wrapper.findAll('.feed-card')
    await cards[0]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/problems/12?tab=discussion#comment-5')

    await cards[1]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/discussions?channel=help#comment-9')

    await cards[2]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/contests/4?tab=discussion#comment-11')
  })

  it('hides spoiler excerpts behind the unified placeholder', async () => {
    mockGet((path) => {
      if (path === '/api/v1/comments/feed') {
        return ok({
          items: [feedItem({ contains_spoiler: true, excerpt: '' })],
          total: 1,
          page: 1,
          page_size: 20,
        })
      }
      return ok({})
    })

    const { wrapper } = await mountAt(DiscussionFeedList, '/discussions?view=feed', {
      props: { channels: [] },
    })
    expect(wrapper.find('.feed-excerpt.is-spoiler').exists()).toBe(true)
    expect(wrapper.text()).toContain('剧透保护')
  })
})

describe('RecentDiscussions home card', () => {
  it('is hidden when comments are disabled', async () => {
    const { wrapper } = await mountAt(RecentDiscussions, '/', {
      props: { items: [feedItem()], loading: false, enabled: false },
    })
    expect(wrapper.find('.recent-discussions').exists()).toBe(false)
    expect(wrapper.text()).toBe('')
  })

  it('renders a compact empty state when there are no discussions', async () => {
    const { wrapper } = await mountAt(RecentDiscussions, '/', {
      props: { items: [], loading: false },
    })
    expect(wrapper.find('.recent-discussions').exists()).toBe(true)
    expect(wrapper.text()).toContain('暂无公开讨论')
    expect(wrapper.find('.rd-list').exists()).toBe(false)
  })

  it('renders spoiler placeholders and deep-links to the source thread', async () => {
    mockGet(() => ok({}))
    const { router, wrapper } = await mountAt(RecentDiscussions, '/', {
      props: {
        items: [
          feedItem({ id: 77, target_type: 'global', target_id: 2, target_title: '算法求助', target_slug: 'help', contains_spoiler: true, excerpt: '' }),
          feedItem({ id: 5 }),
        ],
        loading: false,
      },
    })

    expect(wrapper.find('.rd-excerpt.is-spoiler').exists()).toBe(true)
    expect(wrapper.text()).toContain('剧透保护')
    expect(wrapper.text()).toContain('#算法求助')

    const rows = wrapper.findAll('.rd-row')
    await rows[0]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/discussions?channel=help#comment-77')

    await rows[1]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/problems/12?tab=discussion#comment-5')
  })
})