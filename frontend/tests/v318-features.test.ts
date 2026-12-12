import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus, { ElMessageBox } from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { api } from '@/api/client'
import { i18n, setI18nLanguage } from '@/i18n'
import { useAuthStore } from '@/stores/auth'
import { useNotificationsStore } from '@/stores/notifications'
import { reasonTagType } from '@/views/profile/usePointsProgress'
import SolutionTipDialog from '@/components/solutions/SolutionTipDialog.vue'
import SolutionEditorDialog from '@/components/solutions/SolutionEditorDialog.vue'
import ProblemStatementPanel from '@/views/problem-detail/ProblemStatementPanel.vue'
import ActiveSessionsCard from '@/views/profile/sections/ActiveSessionsCard.vue'
import ChangeEmailDialog from '@/views/profile/sections/ChangeEmailDialog.vue'

function makeUser() {
  return {
    id: 1,
    username: 'alice',
    email: 'alice@hgoj.ac',
    email_verified: true,
    nickname: 'Alice',
    school: 'HNIT',
    role: 'user' as const,
    must_change_password: false,
    points_balance: 100,
    lifetime_points: 150,
    growth_level: { level: 1, code: 'apprentice', min_points: 150, next_level_points: 500 },
    avatar_url: null,
    bio: null,
  }
}

describe('v3.18.0 notifications store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setI18nLanguage('zh-CN')
  })

  it('refreshes unread count, marks single and all read, and resets cleanly', async () => {
    const store = useNotificationsStore()

    const getSpy = vi
      .spyOn(api, 'GET')
      .mockResolvedValueOnce({
        data: { unread_count: 5 },
        error: undefined,
        response: new Response(),
      } as never)
      .mockResolvedValueOnce({
        data: { unread_count: 0 },
        error: undefined,
        response: new Response(),
      } as never)

    await store.refreshUnreadCount()
    expect(getSpy).toHaveBeenCalledWith('/api/v1/notifications/unread-count')
    expect(store.unreadCount).toBe(5)

    store.recent = [
      {
        id: 42,
        kind: 'comment_reply',
        i18n_key: 'notifications.templates.comment_reply',
        i18n_params: {},
        link_path: '/problems/1001',
        actor_nickname: 'Bob',
        is_read: false,
        created_at: '2026-12-12T00:00:00Z',
      } as never,
    ]

    vi.spyOn(api, 'POST')
      .mockResolvedValueOnce({
        data: { ok: true },
        error: undefined,
        response: new Response(),
      } as never)
      .mockResolvedValueOnce({
        data: { marked_count: 4 },
        error: undefined,
        response: new Response(),
      } as never)

    await store.markRead(42)
    expect(store.unreadCount).toBe(4)
    expect(store.recent[0].is_read).toBe(true)

    await store.markAllRead()
    expect(store.unreadCount).toBe(0)

    store.unreadCount = 3
    store.reset()
    expect(store.unreadCount).toBe(0)
    expect(store.recent).toEqual([])
  })
})

describe('v3.18.0 SolutionTipDialog & points reasons', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setI18nLanguage('zh-CN')
  })

  it('filters quick tip presets by [tip_min_amount, tip_max_single] and updates balance after tipping', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const auth = useAuthStore()
    auth.user = makeUser()

    const postSpy = vi.spyOn(api, 'POST').mockResolvedValueOnce({
      data: {
        tip_id: 9,
        amount: 20,
        tipper_balance_after: 80,
        author_balance_after: 120,
        tip_count: 1,
        tip_points_total: 20,
        tip_user_count: 1,
        replayed: false,
      },
      error: undefined,
      response: new Response(),
    } as never)

    const wrapper = mount(SolutionTipDialog, {
      props: {
        modelValue: false,
        solutionId: 7,
        solutionTitle: 'DP O(n) 解法',
        config: {
          enabled: true,
          moderation_mode: 'auto',
          require_ac_to_post: true,
          max_solutions_per_user_per_problem: 3,
          min_content_len: 20,
          max_content_len: 30000,
          tip_enabled: true,
          tip_min_amount: 10,
          tip_max_single: 25,
          tip_max_per_solution_per_user: 100,
          tip_daily_cap_per_user: 200,
        },
      },
      global: {
        plugins: [pinia, i18n, ElementPlus],
        stubs: {
          'el-dialog': {
            props: ['modelValue'],
            template: '<div v-if="modelValue"><slot /><slot name="footer" /></div>',
          },
        },
      },
    })

    await wrapper.setProps({ modelValue: true })
    await flushPromises()

    const presetButtons = wrapper.findAll('.preset-row button')
    expect(presetButtons.map((b) => b.text().trim())).toEqual(['10', '20'])

    await presetButtons[1].trigger('click')
    const confirmBtn = wrapper.findAll('button').find((b) => b.text().includes('20'))
    // Click the submit button in footer (contains 确认打赏)
    const submitBtn = wrapper.findAll('button').find((b) => b.text().includes('确认打赏'))
    expect(confirmBtn).toBeDefined()
    expect(submitBtn).toBeDefined()
    await submitBtn!.trigger('click')
    await flushPromises()

    expect(postSpy).toHaveBeenCalledTimes(1)
    expect(auth.user?.points_balance).toBe(80)
    expect(wrapper.emitted('tipped')?.length).toBe(1)
  })

  it('maps solution tip ledger reasons to tag types', () => {
    expect(reasonTagType('solution_tip_sent')).toBe('info')
    expect(reasonTagType('solution_tip_received')).toBe('success')
  })

  it('sends explicit language_id: null when clearing language in SolutionEditorDialog', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)

    const patchSpy = vi.spyOn(api, 'PATCH').mockResolvedValueOnce({
      data: {
        id: 12,
        problem_id: 1001,
        problem_title: 'A+B',
        language_id: null,
        language_code: null,
        language_name: null,
        title: 'Universal DP Solution',
        summary: 'O(n)',
        content_md: 'This is a long enough markdown explanation for the problem.',
        status: 'published',
        is_pinned: false,
        is_featured: false,
        like_count: 0,
        tip_count: 0,
        tip_user_count: 0,
        tip_points_total: 0,
        liked_by_me: false,
        can_edit: true,
        can_delete: true,
        moderation_reason: null,
        author: { id: 1, username: 'alice', nickname: 'Alice', role: 'user', growth_level: 1, avatar_url: null },
        recent_tips: [],
        edited_at: null,
        created_at: '2026-12-12T00:00:00Z',
      },
      error: undefined,
      response: new Response(),
    } as never)

    const wrapper = mount(SolutionEditorDialog, {
      props: {
        modelValue: false,
        problemId: 1001,
        languages: [{ id: 1, code: 'cpp', name: 'C++', enabled: true, sort_order: 1 } as never],
        minContentLen: 20,
        editingSolution: {
          id: 12,
          problem_id: 1001,
          problem_title: 'A+B',
          language_id: 1,
          language_code: 'cpp',
          language_name: 'C++',
          title: 'Universal DP Solution',
          summary: 'O(n)',
          content_md: 'This is a long enough markdown explanation for the problem.',
          status: 'published',
          is_pinned: false,
          is_featured: false,
          like_count: 0,
          tip_count: 0,
          tip_user_count: 0,
          tip_points_total: 0,
          liked_by_me: false,
          can_edit: true,
          can_delete: true,
          moderation_reason: null,
          author: { id: 1, username: 'alice', nickname: 'Alice', role: 'user', growth_level: 1, avatar_url: null },
          recent_tips: [],
          edited_at: null,
          created_at: '2026-12-12T00:00:00Z',
        } as never,
      },
      global: {
        plugins: [pinia, i18n, ElementPlus],
        stubs: {
          'el-dialog': {
            props: ['modelValue'],
            template: '<div v-if="modelValue"><slot /><slot name="footer" /></div>',
          },
          MarkdownView: true,
        },
      },
    })

    await wrapper.setProps({ modelValue: true })
    await flushPromises()

    // Simulate Element Plus clearable select emitting undefined/null on clear
    const select = wrapper.findComponent({ name: 'ElSelect' })
    select.vm.$emit('update:modelValue', undefined)
    await flushPromises()

    const saveBtn = wrapper.findAll('button').find((b) => b.text().includes('保存修改'))
    expect(saveBtn).toBeDefined()
    await saveBtn!.trigger('click')
    await flushPromises()

    expect(patchSpy).toHaveBeenCalledWith('/api/v1/solutions/{id}', {
      params: { path: { id: 12 } },
      body: {
        title: 'Universal DP Solution',
        summary: 'O(n)',
        language_id: null,
        content_md: 'This is a long enough markdown explanation for the problem.',
      },
    })
  })
})

describe('v3.18.0 ProblemStatementPanel multi-sample & solutions tab', () => {
  it('renders first 5 samples with expand toggle, emits fill-sample, and exposes solutions tab', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    setI18nLanguage('zh-CN')
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/problems/:id', component: { template: '<div />' } }],
    })
    await router.push('/problems/1001')
    await router.isReady()

    const samples = Array.from({ length: 7 }, (_, i) => ({
      input: `in-${i + 1}`,
      output: `out-${i + 1}`,
      explanation: i === 0 ? 'First sample note' : '',
    }))

    const wrapper = mount(ProblemStatementPanel, {
      props: {
        problem: {
          id: 1001,
          title: 'A+B',
          statement_md: 'desc',
          input_md: '',
          output_md: '',
          sample_input: 'in-1',
          sample_output: 'out-1',
          samples,
          hint_md: '',
          source: '',
          time_limit_ms: 1000,
          memory_limit_kb: 262144,
          is_special_judge: false,
          spj_type: 'none',
          is_visible: true,
          solutions_locked: false,
          accepted_count: 1,
          submission_count: 2,
          difficulty: 100,
          bank: null,
          tags: [],
          is_favorited: false,
          user_status: null,
        } as never,
        languages: [{ id: 1, code: 'cpp', name: 'C++', enabled: true, sort_order: 1 } as never],
        contestId: null,
        contestLabel: null,
        isSplitLayout: true,
        leftRatio: 50,
        leftTab: 'statement',
        tagsRevealed: true,
      },
      global: {
        plugins: [pinia, i18n, router, ElementPlus],
        stubs: {
          MarkdownView: { props: ['content'], template: '<div class="md-stub">{{ content }}</div>' },
          CommentSection: true,
          ProblemSolutionsPanel: true,
        },
      },
    })

    // Initially renders 5 of 7 samples + expand button
    expect(wrapper.findAll('.sample-group-block').length).toBe(5)
    expect(wrapper.text()).toContain('First sample note')

    const expandBtn = wrapper.find('.sample-expand-row button')
    expect(expandBtn.exists()).toBe(true)
    await expandBtn.trigger('click')
    expect(wrapper.findAll('.sample-group-block').length).toBe(7)

    // Clicking "填入自测" on 2nd sample emits fill-sample with ('in-2', 2)
    const secondFillBtn = wrapper.findAll('.sample-group-header button')[1]
    await secondFillBtn.trigger('click')
    expect(wrapper.emitted('fill-sample')?.[0]).toEqual(['in-2', 2])

    // Clicking middle "题解" tab emits update:leftTab with 'solutions'
    const tabs = wrapper.findAll('.lp-tab')
    expect(tabs.length).toBe(3)
    await tabs[1].trigger('click')
    expect(wrapper.emitted('update:leftTab')?.[0]).toEqual(['solutions'])
  })
})

describe('v3.18.0 ActiveSessionsCard & ChangeEmailDialog', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setI18nLanguage('zh-CN')
  })

  it('lists active sessions and allows revoking non-current sessions by public_id', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)

    vi.spyOn(api, 'GET').mockResolvedValue({
      data: {
        items: [
          {
            public_id: 'pub-cur',
            device_label: 'Chrome · macOS',
            client_type: 'web',
            auth_method: 'password',
            ip: '127.0.0.1',
            created_at: '2026-12-12T00:00:00Z',
            last_seen_at: '2026-12-12T01:00:00Z',
            expires_at: '2026-12-19T00:00:00Z',
            is_current: true,
          },
          {
            public_id: 'pub-other',
            device_label: 'HGOJ Desktop · Windows',
            client_type: 'desktop',
            auth_method: 'device_auth',
            ip: '10.0.0.5',
            created_at: '2026-12-11T00:00:00Z',
            last_seen_at: '2026-12-11T12:00:00Z',
            expires_at: '2026-12-18T00:00:00Z',
            is_current: false,
          },
        ],
      },
      error: undefined,
      response: new Response(),
    } as never)

    vi.spyOn(ElMessageBox, 'confirm').mockResolvedValue('confirm' as never)

    const delSpy = vi.spyOn(api, 'DELETE').mockResolvedValueOnce({
      data: { ok: true },
      error: undefined,
      response: new Response(),
    } as never)

    const wrapper = mount(ActiveSessionsCard, {
      global: { plugins: [pinia, i18n, ElementPlus] },
    })
    await flushPromises()

    expect(wrapper.text()).toContain('Chrome · macOS')
    expect(wrapper.text()).toContain('HGOJ Desktop · Windows')

    const revokeBtn = wrapper.findAll('button').find((b) => b.text().trim() === '下线')
    expect(revokeBtn).toBeDefined()
    await revokeBtn!.trigger('click')
    await flushPromises()

    expect(delSpy).toHaveBeenCalledWith('/api/v1/auth/sessions/{public_id}', {
      params: { path: { public_id: 'pub-other' } },
    })
  })

  it('submits change-email and updates auth user + csrf token', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const auth = useAuthStore()
    auth.user = makeUser()
    auth.csrfToken = 'old-csrf'
    auth.site.captcha_provider = 'none'

    const postSpy = vi.spyOn(api, 'POST').mockResolvedValueOnce({
      data: {
        user: { ...makeUser(), email: 'new@hgoj.ac' },
        csrf_token: 'rotated-csrf',
        points_awarded: 0,
      },
      error: undefined,
      response: new Response(),
    } as never)

    const wrapper = mount(ChangeEmailDialog, {
      props: { modelValue: true },
      global: {
        plugins: [pinia, i18n, ElementPlus],
        stubs: {
          'el-dialog': {
            props: ['modelValue'],
            template: '<div v-if="modelValue"><slot /><slot name="footer" /></div>',
          },
          TurnstileWidget: true,
        },
      },
    })

    const inputs = wrapper.findAll('input')
    await inputs[0].setValue('Secret123!')
    await inputs[1].setValue('new@hgoj.ac')
    await inputs[2].setValue('123456')

    const submitBtn = wrapper.findAll('button').find((b) => b.text().includes('确认更换'))
    expect(submitBtn).toBeDefined()
    await submitBtn!.trigger('click')
    await flushPromises()

    expect(postSpy).toHaveBeenCalledWith('/api/v1/auth/change-email', {
      body: {
        current_password: 'Secret123!',
        new_email: 'new@hgoj.ac',
        code: '123456',
      },
    })
    expect(auth.user?.email).toBe('new@hgoj.ac')
    expect(auth.csrfToken).toBe('rotated-csrf')
    expect(wrapper.emitted('changed')?.length).toBe(1)
  })
})
