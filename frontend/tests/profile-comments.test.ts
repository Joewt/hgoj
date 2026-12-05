import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { i18n, setI18nLanguage } from '@/i18n'
import { ElMessageBox } from 'element-plus'
import type { CommentEligibility, MyCommentsResponse } from '@/api/client'
import CommentsSection from '@/views/profile/sections/CommentsSection.vue'

const { get, patch, del } = vi.hoisted(() => ({
  get: vi.fn(),
  patch: vi.fn(),
  del: vi.fn(),
}))

vi.mock('@/api/client', () => ({
  api: { GET: get, PATCH: patch, DELETE: del },
  extractApiError: (_err: unknown, fallbackKey: string) => fallbackKey,
}))

vi.mock('element-plus', () => ({
  ElMessage: { success: vi.fn(), error: vi.fn(), warning: vi.fn(), info: vi.fn() },
  ElMessageBox: { confirm: vi.fn(() => Promise.resolve('confirm')) },
}))

type MyItem = MyCommentsResponse['items'][number]

interface ReplyItem {
  id: number
  author: {
    id: number
    username: string
    nickname: string
    role: 'user' | 'teacher' | 'admin'
    lifetime_points: number
    solved_problem: boolean
    avatar_url?: string | null
  }
  excerpt: string
  contains_spoiler: boolean
  quoted_excerpt: string
  target_type: 'global' | 'problem' | 'contest'
  target_id: number
  target_title: string
  target_accessible: boolean
  target_slug?: string | null
  target_accent?: string | null
  created_at: string
}

const summaryFixture = {
  total_comments: 24,
  published_count: 22,
  pending_count: 1,
  total_likes: 142,
  received_replies_count: 19,
}

const eligibilityOk: CommentEligibility = {
  can_comment: true,
  reason: 'ok',
  min_points_required: 10,
  my_lifetime_points: 2450,
  mute_until: null,
  mute_reason: null,
  email_verified: true,
}

function myItem(overrides: Partial<MyItem> = {}): MyItem {
  return {
    id: 101,
    target_type: 'global',
    target_id: 1,
    target_title: '综合交流',
    target_slug: 'general',
    target_accent: 'blue',
    target_accessible: true,
    root_id: null,
    reply_to_nickname: null,
    content_md: '这是我在讨论广场发布的一条评论内容。',
    contains_spoiler: false,
    is_pinned: false,
    status: 'published',
    moderation_reason: null,
    like_count: 15,
    reply_count: 4,
    can_edit: true,
    can_delete: true,
    edited_at: null,
    created_at: '2026-12-05T09:00:00Z',
    ...overrides,
  }
}

function replyItem(overrides: Partial<ReplyItem> = {}): ReplyItem {
  return {
    id: 201,
    author: {
      id: 7,
      username: 'chenhao',
      nickname: '陈浩',
      role: 'user',
      lifetime_points: 860,
      solved_problem: true,
      avatar_url: null,
    },
    excerpt: '我记得 pushdown 的时候要先乘后加。',
    contains_spoiler: false,
    quoted_excerpt: '区间加、区间乘的懒标记该怎么下传？',
    target_type: 'global',
    target_id: 1,
    target_title: '综合交流',
    target_accessible: true,
    target_slug: 'general',
    target_accent: 'blue',
    created_at: '2026-12-05T10:30:00Z',
    ...overrides,
  }
}

const stubs = {
  'router-link': { props: ['to'], template: '<a :href="to"><slot /></a>' },
  'el-icon': { template: '<i class="el-icon-stub"><slot /></i>' },
  'el-button': { template: '<button type="button"><slot /></button>' },
  'el-tag': { props: ['type'], template: '<span class="el-tag-stub"><slot /></span>' },
  'el-select': {
    props: ['modelValue', 'size'],
    emits: ['update:modelValue', 'change'],
    template: '<select class="el-select-stub" :value="modelValue" @change="onChange"><slot /></select>',
    methods: {
      onChange(event: Event) {
        const value = (event.target as HTMLSelectElement).value
        this.$emit('update:modelValue', value)
        this.$emit('change', value)
      },
    },
  },
  'el-option': { props: ['value', 'label'], template: '<option :value="value">{{ label }}</option>' },
  'el-input': {
    props: ['modelValue', 'placeholder', 'size'],
    emits: ['update:modelValue'],
    template:
      '<input :value="modelValue" :placeholder="placeholder" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
  'el-switch': {
    props: ['modelValue'],
    emits: ['update:modelValue'],
    template: '<button type="button" class="el-switch-stub" @click="$emit(\'update:modelValue\', !modelValue)"></button>',
  },
  'el-pagination': {
    props: ['currentPage', 'pageSize', 'total'],
    emits: ['current-change'],
    template: '<div class="el-pagination-stub" />',
  },
  'el-dialog': {
    props: ['modelValue'],
    template: '<div v-if="modelValue" class="dialog"><slot /><slot name="footer" /></div>',
  },
  'el-skeleton': {
    props: ['loading'],
    template: '<div><slot v-if="loading" name="template" /><slot v-else /></div>',
  },
  'el-skeleton-item': { template: '<span class="sk-item" />' },
}

let minePayload: MyCommentsResponse
let repliesPayload: { items: ReplyItem[]; total: number; page: number; page_size: number }

function mountSection() {
  return mount(CommentsSection, { global: { plugins: [i18n], stubs } })
}

function buttonByText(wrapper: ReturnType<typeof mount>, text: string) {
  return wrapper.findAll('button').find((btn) => btn.text() === text)
}

beforeEach(() => {
  setI18nLanguage('zh-CN')
  get.mockReset()
  patch.mockReset()
  del.mockReset()
  minePayload = {
    items: [myItem()],
    total: 1,
    page: 1,
    page_size: 20,
    summary: summaryFixture,
    eligibility: eligibilityOk,
  }
  repliesPayload = { items: [replyItem()], total: 1, page: 1, page_size: 20 }
  get.mockImplementation(async (path: string) => {
    if (path === '/api/v1/comments/me') return { data: minePayload, error: undefined }
    if (path === '/api/v1/comments/me/replies') return { data: repliesPayload, error: undefined }
    return { data: undefined, error: { error: { code: 'not_found' } } }
  })
  patch.mockImplementation(async () => ({ data: { status: 'published' }, error: undefined }))
  del.mockImplementation(async () => ({ data: undefined, error: undefined }))
  vi.mocked(ElMessageBox.confirm).mockClear()
})

describe('Profile CommentsSection', () => {
  it('renders KPI cards, tab counts, and the eligibility banner from /comments/me', async () => {
    const wrapper = mountSection()
    await flushPromises()

    expect(get).toHaveBeenCalledWith(
      '/api/v1/comments/me',
      expect.objectContaining({
        params: expect.objectContaining({ query: expect.objectContaining({ page: 1, page_size: 20 }) }),
      }),
    )

    expect(wrapper.findAll('.kpi-value').map((node) => node.text())).toEqual(['24', '142', '19', '1'])
    expect(wrapper.findAll('.kpi-label').map((node) => node.text())).toEqual([
      '我发布的评论',
      '累计获赞',
      '收到的回复',
      '审核中',
    ])

    const tabs = wrapper.findAll('.tab-btn')
    expect(tabs).toHaveLength(2)
    expect(tabs[0]!.text()).toContain('我发布的评论')
    expect(tabs[0]!.text()).toContain('24')
    expect(tabs[1]!.text()).toContain('收到的回复')
    expect(tabs[1]!.text()).toContain('19')

    const banner = wrapper.find('.elig-bar')
    expect(banner.exists()).toBe(true)
    expect(banner.text()).toContain('当前账号发言权限正常')
    expect(banner.text()).toContain('2,450')
  })

  it('re-queries with target_type, status, and q filters and resets the page', async () => {
    const wrapper = mountSection()
    await flushPromises()

    get.mockClear()
    await wrapper.findAll('.filter-pill').find((pill) => pill.text() === '公开题目')!.trigger('click')
    await flushPromises()
    expect(get).toHaveBeenLastCalledWith(
      '/api/v1/comments/me',
      expect.objectContaining({
        params: expect.objectContaining({
          query: expect.objectContaining({ target_type: 'problem', page: 1 }),
        }),
      }),
    )

    get.mockClear()
    await wrapper.find('select.el-select-stub').setValue('pending')
    await flushPromises()
    expect(get).toHaveBeenLastCalledWith(
      '/api/v1/comments/me',
      expect.objectContaining({
        params: expect.objectContaining({
          query: expect.objectContaining({ target_type: 'problem', status: 'pending', page: 1 }),
        }),
      }),
    )

    get.mockClear()
    const search = wrapper.find('input')
    await search.setValue('懒标记')
    await search.trigger('keyup.enter')
    await flushPromises()
    expect(get).toHaveBeenLastCalledWith(
      '/api/v1/comments/me',
      expect.objectContaining({
        params: expect.objectContaining({
          query: expect.objectContaining({ status: 'pending', q: '懒标记', page: 1 }),
        }),
      }),
    )
  })

  it('only shows edit/delete actions the API marks as available and hides inaccessible targets', async () => {
    minePayload.items = [
      myItem({ id: 1, can_edit: true, can_delete: true }),
      myItem({
        id: 2,
        status: 'deleted_by_admin',
        moderation_reason: '包含站外群引流信息',
        content_md: '（该评论已被管理员删除）',
        can_edit: false,
        can_delete: false,
      }),
      myItem({
        id: 3,
        target_type: 'problem',
        target_id: 1042,
        target_title: null,
        target_slug: null,
        target_accent: null,
        target_accessible: false,
        can_edit: false,
        can_delete: true,
      }),
    ]
    minePayload.total = 3

    const wrapper = mountSection()
    await flushPromises()

    const cards = wrapper.findAll('.comment-card')
    expect(cards).toHaveLength(3)

    const firstButtons = cards[0]!.findAll('button').map((btn) => btn.text())
    expect(firstButtons).toContain('编辑')
    expect(firstButtons).toContain('删除')
    expect(cards[0]!.find('a.act-link').attributes('href')).toBe('/discussions?channel=general#comment-1')

    const adminDeleted = cards[1]!
    expect(adminDeleted.text()).toContain('管理员已删除')
    expect(adminDeleted.text()).toContain('包含站外群引流信息')
    expect(adminDeleted.text()).toContain('该评论因违反社区规范已被管理员移除')
    expect(adminDeleted.findAll('button').map((btn) => btn.text())).not.toContain('编辑')
    expect(adminDeleted.findAll('button').map((btn) => btn.text())).not.toContain('删除')

    const hiddenTarget = cards[2]!
    expect(hiddenTarget.text()).toContain('目标已隐藏')
    expect(hiddenTarget.find('a.act-link').exists()).toBe(false)
    expect(hiddenTarget.findAll('button').map((btn) => btn.text())).toContain('删除')
  })

  it('edits a comment through the dialog and refreshes the list', async () => {
    const wrapper = mountSection()
    await flushPromises()

    await buttonByText(wrapper, '编辑')!.trigger('click')
    expect(wrapper.find('.dialog').exists()).toBe(true)

    get.mockClear()
    await buttonByText(wrapper, '保存修改')!.trigger('click')
    await flushPromises()

    expect(patch).toHaveBeenCalledWith(
      '/api/v1/comments/{id}',
      expect.objectContaining({
        params: { path: { id: 101 } },
        body: { content_md: '这是我在讨论广场发布的一条评论内容。', contains_spoiler: false },
      }),
    )
    expect(get).toHaveBeenCalledWith('/api/v1/comments/me', expect.anything())
    expect(wrapper.find('.dialog').exists()).toBe(false)
  })

  it('confirms and deletes a comment, then refreshes the list', async () => {
    const wrapper = mountSection()
    await flushPromises()

    get.mockClear()
    await buttonByText(wrapper, '删除')!.trigger('click')
    await flushPromises()

    expect(ElMessageBox.confirm).toHaveBeenCalled()
    expect(del).toHaveBeenCalledWith('/api/v1/comments/{id}', { params: { path: { id: 101 } } })
    expect(get).toHaveBeenCalledWith('/api/v1/comments/me', expect.anything())
  })

  it('renders the received replies tab with spoiler placeholders and deep links', async () => {
    repliesPayload.items = [
      replyItem({ id: 201, contains_spoiler: true, excerpt: '', quoted_excerpt: '' }),
      replyItem({ id: 202, excerpt: '第二条回复内容', quoted_excerpt: '被引用的原评论摘要' }),
    ]
    repliesPayload.total = 2

    const wrapper = mountSection()
    await flushPromises()
    await wrapper.findAll('.tab-btn')[1]!.trigger('click')
    await flushPromises()

    expect(get).toHaveBeenCalledWith(
      '/api/v1/comments/me/replies',
      expect.objectContaining({ params: { query: { page: 1, page_size: 20 } } }),
    )

    const cards = wrapper.findAll('.reply-card')
    expect(cards).toHaveLength(2)
    expect(cards[0]!.text()).toContain('该回复含剧透内容，前往原讨论查看')
    expect(cards[1]!.text()).toContain('第二条回复内容')
    expect(cards[1]!.text()).toContain('你的原评论')
    expect(cards[1]!.text()).toContain('被引用的原评论摘要')
    expect(cards[1]!.text()).toContain('陈浩')
    expect(cards[1]!.text()).toContain('Lv.')
    expect(cards[1]!.find('.user-avatar').exists()).toBe(true)
    expect(cards[1]!.find('a.act-link').text()).toBe('前往原讨论回复 →')
    expect(cards[1]!.find('a.act-link').attributes('href')).toBe('/discussions?channel=general#comment-202')
  })

  it('renders every eligibility reason with the matching guidance link', async () => {
    const cases: { eligibility: CommentEligibility; text: string; href?: string }[] = [
      {
        eligibility: { ...eligibilityOk, reason: 'points', can_comment: false, my_lifetime_points: 3 },
        text: '成长值不足，暂不能发表评论',
        href: '/profile/points',
      },
      {
        eligibility: { ...eligibilityOk, reason: 'email_unverified', can_comment: false, email_verified: false },
        text: '邮箱尚未验证',
        href: '/profile/settings',
      },
      {
        eligibility: {
          ...eligibilityOk,
          reason: 'muted',
          can_comment: false,
          mute_reason: '多次发布广告',
          mute_until: '9999-12-31T00:00:00Z',
        },
        text: '永久禁言',
      },
      { eligibility: { ...eligibilityOk, reason: 'readonly', can_comment: false }, text: '全站评论区处于只读模式' },
      { eligibility: { ...eligibilityOk, reason: 'disabled', can_comment: false }, text: '全站评论区已关闭' },
    ]

    for (const testCase of cases) {
      minePayload.eligibility = testCase.eligibility
      const wrapper = mountSection()
      await flushPromises()
      const banner = wrapper.find('.elig-bar')
      expect(banner.text()).toContain(testCase.text)
      expect(banner.classes().join(' ')).toContain(`tone-`)
      if (testCase.href) {
        expect(wrapper.find('.elig-link').attributes('href')).toBe(testCase.href)
      } else {
        expect(wrapper.find('.elig-link').exists()).toBe(false)
      }
      wrapper.unmount()
    }
  })
})
