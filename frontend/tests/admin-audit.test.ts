import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { i18n, setI18nLanguage } from '@/i18n'
import type { AuditLogItem } from '@/api/client'
import {
  ACTION_LABEL_OVERRIDES,
  ACTOR_KIND_LABEL_KEYS,
  CATEGORY_LABEL_KEYS,
  OPERATION_LABEL_KEYS,
  OUTCOME_LABEL_KEYS,
  ROLE_LABEL_KEYS,
  SEVERITY_LABEL_KEYS,
  SOURCE_LABEL_KEYS,
  TARGET_LABEL_KEYS,
  actionLabel,
  buildAuditQuery,
  operationLabel,
  outcomeTagType,
  roleLabel,
  severityTagType,
  targetLabel,
  targetTypeLabel,
} from '@/views/admin/auditLogUtils'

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

import AdminAuditLogsView from '@/views/admin/AdminAuditLogsView.vue'

const t = i18n.global.t

function auditItem(overrides: Partial<AuditLogItem> = {}): AuditLogItem {
  return {
    id: 42,
    event_version: 1,
    source: 'web',
    category: 'admin',
    action: 'problem_update',
    operation: 'update',
    severity: 'info',
    outcome: 'success',
    actor_kind: 'user',
    actor_user_id: 7,
    actor_username: 'alice',
    actor_role: 'teacher',
    target_type: 'problem',
    target_id: '1001',
    target_label: 'A+B',
    method: 'PATCH',
    path: '/api/v1/admin/problems/1001',
    route: '/api/v1/admin/problems/{id}',
    status_code: 200,
    reason: '',
    client_ip: '203.0.113.9',
    user_agent: 'vitest',
    duration_ms: 12,
    request_id: 'req-1',
    details: { path_params: { id: '1001' } },
    created_at: '2026-12-10T12:00:00Z',
    ...overrides,
  }
}

const facetsResponse = {
  facets: {
    sources: [{ value: 'web', count: 2 }],
    categories: [{ value: 'admin', count: 2 }],
    actions: [{ value: 'problem_update', count: 2 }],
    operations: [{ value: 'update', count: 2 }],
    severities: [{ value: 'info', count: 2 }],
    outcomes: [{ value: 'success', count: 2 }],
    actor_kinds: [{ value: 'user', count: 2 }],
    target_types: [{ value: 'problem', count: 2 }],
    total: 2,
  },
  retention: { default_days: 180, overrides: {} },
}

describe('admin audit utilities', () => {
  beforeEach(() => {
    setI18nLanguage('zh-CN')
  })

  it('builds a query without blanks and serializes the local date range', () => {
    const from = new Date('2026-12-01T00:00:00Z')
    const to = new Date('2026-12-02T00:00:00Z')
    const query = buildAuditQuery({
      source: ' web ',
      category: '',
      action: 'problem_update',
      operation: ' ',
      severity: '',
      outcome: 'success',
      actorKind: 'user',
      actor: 'alice',
      targetType: 'problem',
      targetId: '7',
      q: '  id=7  ',
      range: [from, to],
      page: 2,
      pageSize: 50,
    })
    expect(query.source).toBe('web')
    expect(query.category).toBeUndefined()
    expect(query.operation).toBeUndefined()
    expect(query.q).toBe('id=7')
    expect(query.from).toBe(from.toISOString())
    expect(query.to).toBe(to.toISOString())
    expect(query.page).toBe(2)
    expect(query.page_size).toBe(50)
  })

  it('resolves generic labels and compatible tag colors', () => {
    expect(actionLabel(auditItem(), t)).toBe(`${t('adminAudit.targets.problem')} · ${t('adminAudit.operations.update')}`)
    expect(
      actionLabel(auditItem({ action: 'future_event', target_type: 'future', operation: 'rotate' }), t),
    ).toBe('future_event')
    expect(targetLabel(auditItem(), t)).toContain('#1001')
    expect(targetLabel(auditItem(), t)).toContain('A+B')
    expect(severityTagType('critical')).toBe('danger')
    expect(severityTagType('warning')).toBe('warning')
    expect(outcomeTagType('denied')).toBe('warning')
    expect(outcomeTagType('failure')).toBe('danger')
    expect(outcomeTagType('success')).toBe('success')
    expect(roleLabel('teacher', t)).toBe(t('adminAudit.roles.teacher'))
    expect(operationLabel('update', t)).toBe(t('adminAudit.operations.update'))
    expect(operationLabel('custom_op', t)).toBe('custom_op')
    expect(targetTypeLabel('problem', t)).toBe(t('adminAudit.targets.problem'))
    expect(targetTypeLabel('custom_target', t)).toBe('custom_target')
  })

  it('ships every label map key in both locales', () => {
    const maps = [
      ACTION_LABEL_OVERRIDES,
      TARGET_LABEL_KEYS,
      OPERATION_LABEL_KEYS,
      CATEGORY_LABEL_KEYS,
      SOURCE_LABEL_KEYS,
      SEVERITY_LABEL_KEYS,
      OUTCOME_LABEL_KEYS,
      ACTOR_KIND_LABEL_KEYS,
      ROLE_LABEL_KEYS,
    ]
    for (const map of maps) {
      for (const key of Object.values(map)) {
        expect(i18n.global.te(key, 'zh-CN')).toBe(true)
        expect(i18n.global.te(key, 'en-US')).toBe(true)
      }
    }
  })
})

describe('AdminAuditLogsView', () => {
  beforeEach(() => {
    setI18nLanguage('zh-CN')
    apiMocks.get.mockReset()
    apiMocks.post.mockReset()
    apiMocks.get.mockImplementation((path: string) => {
      if (path.endsWith('/facets')) {
        return Promise.resolve({ data: facetsResponse, error: undefined })
      }
      return Promise.resolve({
        data: { items: [auditItem()], total: 1, page: 1, page_size: 20 },
        error: undefined,
      })
    })
  })

  it('renders audit rows with generic action and outcome labels', async () => {
    const wrapper = mount(AdminAuditLogsView, {
      global: { plugins: [i18n, ElementPlus] },
    })
    await flushPromises()

    expect(wrapper.text()).toContain('alice')
    expect(wrapper.text()).toContain(t('adminAudit.targets.problem'))
    expect(wrapper.text()).toContain(t('adminAudit.operations.update'))
    expect(wrapper.text()).toContain(t('adminAudit.outcomes.success'))
    expect(wrapper.text()).toContain('203.0.113.9')
    expect(wrapper.text()).toContain('12 ms')
    expect(wrapper.html()).toContain(t('adminAudit.filters.startTime'))
    expect(wrapper.html()).toContain(t('adminAudit.filters.endTime'))
  })

  it('refetches the list when filters are reset', async () => {
    const wrapper = mount(AdminAuditLogsView, {
      global: { plugins: [i18n, ElementPlus] },
    })
    await flushPromises()
    const callsAfterMount = apiMocks.get.mock.calls.length

    const reset = wrapper
      .findAll('button')
      .find((button) => button.text() === t('adminAudit.filters.reset'))
    expect(reset).toBeTruthy()
    await reset!.trigger('click')
    await flushPromises()

    expect(apiMocks.get.mock.calls.length).toBeGreaterThan(callsAfterMount)
  })
})
