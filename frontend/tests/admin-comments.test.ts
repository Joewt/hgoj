import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { i18n, setI18nLanguage } from '@/i18n'
import type { AdminCommentDetail, AdminCommentItem } from '@/api/client'

const apiMocks = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  patch: vi.fn(),
  del: vi.fn(),
}))

vi.mock('@/api/client', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/api/client')>()
  return {
    ...actual,
    api: {
      GET: apiMocks.get,
      POST: apiMocks.post,
      PATCH: apiMocks.patch,
      DELETE: apiMocks.del,
      PUT: vi.fn(),
    },
  }
})

import AdminCommentsView from '@/views/admin/AdminCommentsView.vue'
import AdminDiscussionChannelsTab from '@/views/admin/components/AdminDiscussionChannelsTab.vue'
import AdminCommentDetailDrawer from '@/views/admin/components/AdminCommentDetailDrawer.vue'

const t = i18n.global.t

const routerLinkStub = {
  props: ['to'],
  template: '<a :href="String(to)"><slot /></a>',
}

const mountOptions = {
  global: {
    plugins: [i18n, ElementPlus],
    stubs: { 'router-link': routerLinkStub },
  },
}

function commentItem(overrides: Partial<AdminCommentItem> = {}): AdminCommentItem {
  return {
    id: 11,
    target_type: 'global',
    target_id: 2,
    target_title: '算法求助',
    target_slug: 'help',
    root_id: null,
    author_id: 7,
    author_username: 'alice',
    author_nickname: 'Alice',
    author_role: 'user',
    content_excerpt: 'EXCERPT_TEXT',
    contains_spoiler: false,
    is_pinned: false,
    status: 'pending_review',
    like_count: 1,
    reply_count: 2,
    report_count: 3,
    open_report_count: 1,
    reply_to_nickname: null,
    parent_excerpt: null,
    client_ip: '203.0.113.9',
    matched_rules: ['spam_word'],
    moderation_reason: '',
    moderated_at: null,
    edited_at: null,
    created_at: '2026-12-05T10:00:00Z',
    open_reports: [
      {
        id: 91,
        comment_id: 11,
        reporter_id: 8,
        reporter_username: 'bob',
        reporter_nickname: 'Bob',
        reason: 'spam',
        detail: '',
        status: 'open',
        handled_note: '',
        handled_by: null,
        handled_at: null,
        created_at: '2026-12-05T11:00:00Z',
      },
    ],
    ...overrides,
  }
}

function detailFixture(overrides: Partial<AdminCommentDetail> = {}): AdminCommentDetail {
  return {
    id: 11,
    target_type: 'global',
    target_id: 2,
    target_title: '算法求助',
    target_slug: 'help',
    root_id: null,
    parent_id: 3,
    parent_excerpt: 'PARENT_EXCERPT',
    author_id: 7,
    author_username: 'alice',
    author_nickname: 'Alice',
    author_role: 'user',
    content_md: '# FULL_MARKDOWN_BODY',
    contains_spoiler: false,
    is_pinned: false,
    status: 'hidden_by_reports',
    like_count: 4,
    reply_count: 1,
    report_count: 2,
    client_ip: '203.0.113.9',
    matched_rules: ['spam_word'],
    moderation_reason: '',
    moderated_at: null,
    moderated_by: null,
    moderated_by_nickname: null,
    edited_at: null,
    created_at: '2026-12-05T10:00:00Z',
    reports: [
      {
        id: 91,
        comment_id: 11,
        reporter_id: 8,
        reporter_username: 'bob',
        reporter_nickname: 'Bob',
        reason: 'spam',
        detail: 'REPORT_DETAIL_OPEN',
        status: 'open',
        handled_note: '',
        handled_by: null,
        handled_at: null,
        created_at: '2026-12-05T11:00:00Z',
      },
      {
        id: 92,
        comment_id: 11,
        reporter_id: 9,
        reporter_username: 'carol',
        reporter_nickname: 'Carol',
        reason: 'abuse',
        detail: 'REPORT_DETAIL_HANDLED',
        status: 'resolved',
        handled_note: 'HANDLED_NOTE_TEXT',
        handled_by: 1,
        handled_at: '2026-12-05T12:00:00Z',
        created_at: '2026-12-05T11:30:00Z',
      },
    ],
    ...overrides,
  }
}

function summaryFixture() {
  return {
    pending_review_count: 5,
    open_reports_count: 4,
    hidden_by_reports_count: 3,
    actionable_count: 9,
    today_count: 12,
    muted_users_count: 2,
    total_channels: 4,
    enabled: true,
    moderation_mode: 'auto',
  }
}

function defaultGetImpl(path: string) {
  if (path === '/api/v1/admin/comments/summary') return Promise.resolve({ data: summaryFixture() })
  if (path === '/api/v1/admin/comments') {
    return Promise.resolve({
      data: { items: [commentItem()], total: 1, page: 1, page_size: 20 },
    })
  }
  if (path === '/api/v1/admin/comments/{id}') return Promise.resolve({ data: detailFixture() })
  if (path === '/api/v1/admin/discussion-channels') {
    return Promise.resolve({
      data: {
        items: [
          {
            id: 2,
            slug: 'help',
            name: '算法求助',
            name_en: 'Q&A Help',
            description: '',
            description_en: '',
            accent: 'emerald',
            sort_order: 20,
            is_visible: true,
            comments_locked: false,
            comment_count: 6,
            today_count: 1,
          },
        ],
        enabled: true,
        moderation_mode: 'auto',
      },
    })
  }
  if (path === '/api/v1/admin/comments/config') {
    return Promise.resolve({
      data: {
        enabled: true,
        moderation_mode: 'auto',
        min_length: 2,
        max_length: 2000,
        max_lines: 40,
        max_links: 2,
        cooldown_seconds: 15,
        rate_limit_10m_user: 5,
        rate_limit_daily_user: 30,
        rate_limit_10m_ip: 15,
        daily_report_limit: 10,
        edit_window_minutes: 15,
        review_external_links: true,
        auto_hide_report_threshold: 3,
        lock_during_active_contest: true,
      },
    })
  }
  if (path === '/api/v1/admin/comments/mutes') return Promise.resolve({ data: [] })
  if (path === '/api/v1/admin/comments/sensitive-words') return Promise.resolve({ data: [] })
  if (path === '/api/v1/admin/users') return Promise.resolve({ data: { items: [], total: 0 } })
  return Promise.resolve({ data: undefined })
}

beforeEach(() => {
  setI18nLanguage('zh-CN')
  document.body.innerHTML = ''
  apiMocks.get.mockReset()
  apiMocks.post.mockReset()
  apiMocks.patch.mockReset()
  apiMocks.del.mockReset()
  apiMocks.get.mockImplementation(defaultGetImpl)
  apiMocks.post.mockResolvedValue({ data: { approved_count: 0, deleted_count: 0 } })
  apiMocks.patch.mockResolvedValue({ data: {} })
  apiMocks.del.mockResolvedValue({ data: {} })
})

describe('admin comments governance workbench', () => {
  it('renders the 5 tabs in the required order with deduplicated queue badge', async () => {
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()
    const labels = wrapper.findAll('.el-tabs__item').map((node) => node.text().replace(/\s+/g, ' ').trim())
    expect(labels).toHaveLength(5)
    expect(labels[0]).toContain(t('adminComments.tabs.queue'))
    expect(labels[1]).toContain(t('adminComments.tabs.all'))
    expect(labels[2]).toContain(t('adminComments.tabs.channels'))
    expect(labels[3]).toContain(t('adminComments.tabs.wordsAndMutes'))
    expect(labels[4]).toContain(t('adminComments.tabs.config'))

    // actionable_count (9) is deduplicated and drives the queue badge only once
    expect(labels[0]).toContain('9')
    expect(labels[3]).toContain('2')

    // table renders the excerpt instead of the removed content_md field
    expect(wrapper.text()).toContain('EXCERPT_TEXT')
  })

  it('requests the actionable queue by default and sends comment_ids to batch-moderate', async () => {
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()

    const listCall = apiMocks.get.mock.calls.find((call) => call[0] === '/api/v1/admin/comments')
    expect(listCall).toBeTruthy()
    expect(listCall?.[1]).toMatchObject({
      params: { query: { page: 1, page_size: 20, only_actionable: true } },
    })

    const vm = wrapper.vm as unknown as {
      onQueueSelection: (rows: AdminCommentItem[]) => void
      openBatchModerate: (action: 'approve' | 'delete', context: 'queue' | 'all') => void
      submitBatchModerate: () => Promise<void>
      batchDialog: { reason: string; action: string }
    }
    vm.onQueueSelection([{ id: 11 }, { id: 12 }, { id: 11 }])
    vm.openBatchModerate('approve', 'queue')
    vm.batchDialog.reason = ''
    apiMocks.post.mockResolvedValueOnce({ data: { approved_count: 2, deleted_count: 0 } })
    await vm.submitBatchModerate()

    expect(apiMocks.post).toHaveBeenCalledWith('/api/v1/admin/comments/batch-moderate', {
      body: { comment_ids: [11, 12], action: 'approve', reason: '' },
    })

    // deletion requires a reason: no request is sent without one
    apiMocks.post.mockClear()
    vm.onQueueSelection([{ id: 21 }])
    vm.openBatchModerate('delete', 'queue')
    await vm.submitBatchModerate()
    expect(apiMocks.post).not.toHaveBeenCalled()

    vm.batchDialog.reason = '广告引流'
    await vm.submitBatchModerate()
    expect(apiMocks.post).toHaveBeenCalledWith('/api/v1/admin/comments/batch-moderate', {
      body: { comment_ids: [21], action: 'delete', reason: '广告引流' },
    })
  })

  it('caps a batch at 100 unique comment ids', async () => {
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      onQueueSelection: (rows: { id: number }[]) => void
      openBatchModerate: (action: 'approve' | 'delete', context: 'queue' | 'all') => void
      batchDialog: { reason: string }
      submitBatchModerate: () => Promise<void>
    }
    const rows = Array.from({ length: 100 }, (_, i) => ({ id: i + 1 }))
    vm.onQueueSelection(rows)
    vm.openBatchModerate('approve', 'queue')
    apiMocks.post.mockResolvedValueOnce({ data: { approved_count: 100, deleted_count: 0 } })
    await vm.submitBatchModerate()
    const body = apiMocks.post.mock.calls[0]?.[1]?.body as { comment_ids: number[] }
    expect(body.comment_ids).toHaveLength(100)
  })
})

describe('discussion channels tab', () => {
  it('validates slug rules and rejects reserved words before calling the API', async () => {
    const wrapper = mount(AdminDiscussionChannelsTab, mountOptions)
    await flushPromises()

    const vm = wrapper.vm as unknown as {
      validateSlug: (slug: string) => string
      validateForm: () => string
      openCreate: () => void
      submit: () => Promise<void>
      form: { slug: string; name: string; name_en: string }
      editingId: number | null
    }

    expect(vm.validateSlug('ab')).toBe('')
    expect(vm.validateSlug('a')).toBe('adminComments.channels.validation.slugLength')
    expect(vm.validateSlug('a'.repeat(33))).toBe('adminComments.channels.validation.slugLength')
    expect(vm.validateSlug('feed')).toBe('adminComments.channels.validation.slugReserved')
    expect(vm.validateSlug('all')).toBe('adminComments.channels.validation.slugReserved')
    expect(vm.validateSlug('Bad_Slug')).toBe('adminComments.channels.validation.slugFormat')
    expect(vm.validateSlug('-abc')).toBe('adminComments.channels.validation.slugFormat')
    expect(vm.validateSlug('abc-')).toBe('adminComments.channels.validation.slugFormat')
    expect(vm.validateSlug('')).toBe('adminComments.channels.validation.slugRequired')

    vm.openCreate()
    vm.form.slug = 'ok-slug'
    vm.form.name = '中文名'
    vm.form.name_en = ''
    expect(vm.validateForm()).toBe('adminComments.channels.validation.nameEnRequired')
    vm.form.name_en = 'English'
    expect(vm.validateForm()).toBe('')

    apiMocks.post.mockResolvedValueOnce({ data: { id: 99 } })
    await vm.submit()
    expect(apiMocks.post).toHaveBeenCalledWith('/api/v1/admin/discussion-channels', {
      body: expect.objectContaining({ slug: 'ok-slug', name: '中文名', name_en: 'English' }),
    })
  })

  it('flags a 409 slug conflict', async () => {
    const wrapper = mount(AdminDiscussionChannelsTab, mountOptions)
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      openCreate: () => void
      submit: () => Promise<void>
      form: { slug: string; name: string; name_en: string }
    }
    vm.openCreate()
    vm.form.slug = 'taken'
    vm.form.name = '中文名'
    vm.form.name_en = 'English'
    apiMocks.post.mockResolvedValueOnce({ error: { error: { code: 'conflict', message: 'slug exists' } } })
    await vm.submit()
    expect(apiMocks.post).toHaveBeenCalledTimes(1)
  })
})

describe('admin comment detail drawer', () => {
  it('loads full markdown and renders every report including handled ones', async () => {
    const wrapper = mount(AdminCommentDetailDrawer, {
      ...mountOptions,
      props: { modelValue: true, commentId: 11, commentConfigEnabled: true },
    })
    await flushPromises()
    await wrapper.vm.$nextTick()

    const text = wrapper.text()
    expect(text).toContain('FULL_MARKDOWN_BODY')
    expect(text).toContain('PARENT_EXCERPT')
    expect(text).toContain('REPORT_DETAIL_OPEN')
    expect(text).toContain('REPORT_DETAIL_HANDLED')
    expect(text).toContain('HANDLED_NOTE_TEXT')
    expect(text).toContain(t('adminComments.reportStatuses.resolved'))
    expect(text).toContain(t('comments.report.reasons.abuse'))
    expect(text).toContain('spam_word')
  })

  it('shows a not-found state and emits updates after moderation succeeds', async () => {
    apiMocks.get.mockImplementationOnce(() =>
      Promise.resolve({ error: { error: { code: 'not_found', message: '评论不存在' } } }),
    )
    const wrapper = mount(AdminCommentDetailDrawer, {
      ...mountOptions,
      props: { modelValue: true, commentId: 404, commentConfigEnabled: true },
    })
    await flushPromises()
    expect(wrapper.text()).toContain(t('adminComments.drawer.notFoundTitle'))
    expect(apiMocks.get).toHaveBeenCalledWith('/api/v1/admin/comments/{id}', {
      params: { path: { id: 404 } },
    })
  })
})
describe('KPI cards, global targets and the all-comments tab', () => {
  it('switches the queue filter when a KPI card is clicked and links global targets to the channel', async () => {
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()

    // global target column uses commentTargets (/discussions?channel=slug)
    expect(wrapper.find('a[href="/discussions?channel=help"]').exists()).toBe(true)

    const cards = wrapper.findAll('.kpi-card')
    expect(cards).toHaveLength(6)
    await cards[0]!.trigger('click')
    await flushPromises()

    const calls = apiMocks.get.mock.calls.filter((call) => call[0] === '/api/v1/admin/comments')
    const lastQuery = calls[calls.length - 1]?.[1]?.params?.query
    expect(lastQuery).toMatchObject({ status: 'pending_review', page: 1, page_size: 20 })
  })

  it('sends the batch restore payload from the all-comments tab', async () => {
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      activeTab: string
      onAllSelection: (rows: { id: number }[]) => void
      openBatchModerate: (action: 'approve' | 'delete', context: 'queue' | 'all') => void
      batchDialog: { reason: string }
      submitBatchModerate: () => Promise<void>
    }
    vm.activeTab = 'all'
    await flushPromises()
    expect(wrapper.text()).toContain('EXCERPT_TEXT')

    vm.onAllSelection([{ id: 31 }, { id: 32 }])
    vm.openBatchModerate('approve', 'all')
    vm.batchDialog.reason = '误判恢复'
    apiMocks.post.mockResolvedValueOnce({ data: { approved_count: 2, deleted_count: 0 } })
    await vm.submitBatchModerate()

    expect(apiMocks.post).toHaveBeenCalledWith('/api/v1/admin/comments/batch-moderate', {
      body: { comment_ids: [31, 32], action: 'approve', reason: '误判恢复' },
    })
  })

  it('disables editing when the site-wide comment switch is off', async () => {
    apiMocks.get.mockImplementation((path: string) => {
      if (path === '/api/v1/admin/comments/summary') {
        return Promise.resolve({ data: { ...summaryFixture(), enabled: false } })
      }
      return defaultGetImpl(path)
    })
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      openEdit: (row: AdminCommentItem) => Promise<void>
    }
    await vm.openEdit(commentItem({ id: 55 }))
    const detailCalls = apiMocks.get.mock.calls.filter((call) => call[0] === '/api/v1/admin/comments/{id}')
    expect(detailCalls).toHaveLength(0)
  })
})

describe('user 360 comments tab', () => {
  it('queries comments by author and posts author-scoped cleanup', async () => {
    const AdminUserCommentsTab = (await import('@/views/admin/components/AdminUserCommentsTab.vue')).default
    const wrapper = mount(AdminUserCommentsTab, {
      ...mountOptions,
      props: {
        userId: 7,
        userName: 'Alice',
        isMuted: true,
        mutedUntil: '2026-12-31T00:00:00Z',
        muteReason: '刷屏',
      },
    })
    await flushPromises()

    const listCall = apiMocks.get.mock.calls.find((call) => call[0] === '/api/v1/admin/comments')
    expect(listCall?.[1]).toMatchObject({
      params: { query: { author_id: 7, page: 1, page_size: 20 } },
    })
    expect(wrapper.text()).toContain(t('adminUsers.detail.comments.muted'))
    expect(wrapper.text()).toContain(t('adminUsers.detail.comments.unmute'))

    apiMocks.post.mockResolvedValueOnce({ data: { deleted_count: 3 } })
    const vm = wrapper.vm as unknown as {
      cleanupForm: { hours: number; reason: string }
      submitCleanup: () => Promise<void>
    }
    vm.cleanupForm.hours = 48
    vm.cleanupForm.reason = '集中清理刷屏'
    await vm.submitCleanup()
    expect(apiMocks.post).toHaveBeenCalledWith('/api/v1/admin/comments/batch-delete', {
      body: { author_id: 7, hours: 48, reason: '集中清理刷屏' },
    })
  })
})
describe('lazy tab panes', () => {
  it('mounts the channels, words/mutes and config panes on demand', async () => {
    const wrapper = mount(AdminCommentsView, mountOptions)
    await flushPromises()
    const vm = wrapper.vm as unknown as { activeTab: string }

    vm.activeTab = 'channels'
    await flushPromises()
    expect(wrapper.text()).toContain(t('adminComments.channels.desc'))
    expect(apiMocks.get.mock.calls.some((call) => call[0] === '/api/v1/admin/discussion-channels')).toBe(true)

    vm.activeTab = 'wordsAndMutes'
    await flushPromises()
    expect(wrapper.text()).toContain(t('adminComments.words.title'))
    expect(apiMocks.get.mock.calls.some((call) => call[0] === '/api/v1/admin/comments/mutes')).toBe(true)

    vm.activeTab = 'config'
    await flushPromises()
    expect(wrapper.text()).toContain(t('adminComments.config.enabled'))
    expect(apiMocks.get.mock.calls.some((call) => call[0] === '/api/v1/admin/comments/config')).toBe(true)
  })
})
describe('drawer edit gating', () => {
  it('refuses to edit when the site-wide comment switch is off', async () => {
    const wrapper = mount(AdminCommentDetailDrawer, {
      ...mountOptions,
      props: { modelValue: true, commentId: 11, commentConfigEnabled: false },
    })
    await flushPromises()
    const vm = wrapper.vm as unknown as { openEditDialog: () => void; editVisible: boolean }
    vm.openEditDialog()
    expect(vm.editVisible).toBe(false)
    expect(apiMocks.patch).not.toHaveBeenCalled()
  })
})
