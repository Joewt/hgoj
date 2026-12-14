import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { flushPromises, mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus, { ElMessage, ElMessageBox } from 'element-plus'
import { i18n, setI18nLanguage } from '@/i18n'
import type { AdminSiteSettings, Schemas } from '@/api/client'

const apiMocks = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  patch: vi.fn(),
  put: vi.fn(),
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
      PUT: apiMocks.put,
      DELETE: apiMocks.del,
    },
  }
})

import AdminSettingsView from '@/views/admin/AdminSettingsView.vue'
import AdminStoragePanel from '@/views/admin/AdminStoragePanel.vue'

const t = i18n.global.t

function settingsFixture(overrides: Partial<AdminSiteSettings> = {}): AdminSiteSettings {
  return {
    name: 'HGOJ',
    default_theme: 'classic',
    registration_enabled: true,
    captcha_enabled: true,
    captcha_provider: 'image',
    turnstile_configured: false,
    turnstile_site_key: null,
    email_verification_required: false,
    mail_configured: false,
    ranklist_exclude_staff: false,
    avatar_provider: 'cravatar',
    passkey_enabled: false,
    passkey_configured: false,
    passkey_active: false,
    passkey_rp_id: null,
    passkey_rp_origins: [],
    ...overrides,
  }
}

function storageFixture(): Schemas['StorageSettingsView'] {
  return {
    access_key_configured: false,
    avatar: {
      pending_ttl_days: 7,
      review_required: true,
      upload_enabled: true,
      upload_rate_per_day: 5,
    },
    backend: 'local',
    default_backend: 'local',
    key_writable: true,
    local_dir: '/data/assets',
    max_total_bytes: 0,
    min_free_bytes: 0,
    package_max_bytes: 268435456,
    s3_addressing_style: 'path',
    s3_bucket: '',
    s3_configured: false,
    s3_disable_bulk_delete: true,
    s3_endpoint: '',
    s3_prefix: 'assets',
    s3_provider: 'generic',
    s3_region: '',
    secret_key_configured: false,
    trash_retention_days: 30,
    unbound_ttl_hours: 24,
    upload_rate_per_min: 30,
    usage: {
      active_count: 0,
      assets_bytes: 0,
      attachment_bytes: 0,
      avatar_bytes: 0,
      image_bytes: 0,
      local_bytes: 0,
      max_total_bytes: 0,
      pending_avatar_count: 0,
      s3_bytes: 0,
      total_bytes: 0,
      trash_bytes: 0,
      trashed_count: 0,
      variants_bytes: 0,
    },
    warn_percent: 80,
  }
}

let currentSettings: AdminSiteSettings

function defaultGetImpl(path: string) {
  if (path === '/api/v1/admin/settings') return Promise.resolve({ data: currentSettings })
  if (path === '/api/v1/auth/me') {
    return Promise.resolve({ data: { csrf_token: 'csrf', user: null, site: null } })
  }
  if (path === '/api/v1/admin/storage') return Promise.resolve({ data: storageFixture() })
  if (path === '/api/v1/admin/storage/migrations') return Promise.resolve({ data: [] })
  return Promise.resolve({ data: undefined })
}

type SettingsVm = {
  activeTab: string
  form: {
    name: string
    default_theme: string
    registration_enabled: boolean
    captcha_provider: string
    email_verification_required: boolean
    ranklist_exclude_staff: boolean
    avatar_provider: string
    passkey_enabled: boolean
  }
  saveGroup: (group: string) => Promise<void>
  isDirty: (group: string) => boolean
}

async function mountView(path = '/admin/settings') {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div>home</div>' } },
      { path: '/admin/settings', component: AdminSettingsView },
    ],
  })
  await router.push(path)
  await router.isReady()

  const pinia = createPinia()
  setActivePinia(pinia)
  const wrapper = mount(
    { template: '<router-view />' },
    { global: { plugins: [pinia, i18n, ElementPlus, router] } },
  )
  await flushPromises()
  return { wrapper, router, view: wrapper.findComponent(AdminSettingsView) }
}

beforeEach(() => {
  setI18nLanguage('zh-CN')
  currentSettings = settingsFixture()
  apiMocks.get.mockReset()
  apiMocks.post.mockReset()
  apiMocks.patch.mockReset()
  apiMocks.put.mockReset()
  apiMocks.del.mockReset()
  apiMocks.get.mockImplementation(defaultGetImpl)
  apiMocks.patch.mockImplementation(() => Promise.resolve({ data: currentSettings }))
})

describe('v3.19.1 admin settings grouped tabs', () => {
  it('renders the seven tabs in the required order', async () => {
    const { view } = await mountView()
    const labels = view.findAll('.el-tabs__item').map((node) => node.text().replace(/\s+/g, ' ').trim())
    expect(labels).toHaveLength(7)
    expect(labels[0]).toContain(t('adminSettings.tabs.basic'))
    expect(labels[1]).toContain(t('adminSettings.tabs.appearance'))
    expect(labels[2]).toContain(t('adminSettings.tabs.security'))
    expect(labels[3]).toContain(t('adminSettings.tabs.ranklist'))
    expect(labels[4]).toContain(t('adminSettings.tabs.avatar'))
    expect(labels[5]).toContain(t('adminSettings.tabs.passkey'))
    expect(labels[6]).toContain(t('adminSettings.tabs.storage'))
  })

  it('saves only the site name for the basic tab', async () => {
    const { view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    vm.form.name = '  HGOJ Next  '
    apiMocks.patch.mockResolvedValueOnce({ data: settingsFixture({ name: 'HGOJ Next' }) })
    await vm.saveGroup('basic')

    expect(apiMocks.patch).toHaveBeenCalledWith('/api/v1/admin/settings', {
      body: { name: 'HGOJ Next' },
    })
  })

  it('saves only the site default theme from the appearance tab', async () => {
    const { view } = await mountView('/admin/settings?tab=appearance')
    const vm = view.vm as unknown as SettingsVm

    vm.form.default_theme = 'nord'
    apiMocks.patch.mockResolvedValueOnce({ data: settingsFixture({ default_theme: 'nord' }) })
    await vm.saveGroup('appearance')

    expect(apiMocks.patch).toHaveBeenLastCalledWith('/api/v1/admin/settings', {
      body: { default_theme: 'nord' },
    })
  })

  it('blocks an empty site name before sending the request', async () => {
    const warning = vi.spyOn(ElMessage, 'warning')
    const { view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    vm.form.name = '   '
    await vm.saveGroup('basic')

    expect(apiMocks.patch).not.toHaveBeenCalled()
    expect(warning).toHaveBeenCalled()
  })

  it('sends exactly the three security fields and never captcha_enabled', async () => {
    const { view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    vm.form.registration_enabled = false
    vm.form.captcha_provider = 'none'
    vm.form.email_verification_required = true
    apiMocks.patch.mockResolvedValueOnce({
      data: settingsFixture({
        registration_enabled: false,
        captcha_provider: 'none',
        captcha_enabled: false,
        email_verification_required: true,
      }),
    })
    await vm.saveGroup('security')

    expect(apiMocks.patch).toHaveBeenCalledWith('/api/v1/admin/settings', {
      body: {
        registration_enabled: false,
        captcha_provider: 'none',
        email_verification_required: true,
      },
    })
    const body = apiMocks.patch.mock.calls[0]?.[1]?.body as Record<string, unknown>
    expect(body).not.toHaveProperty('captcha_enabled')
  })

  it('sends the ranklist, avatar and passkey payloads independently', async () => {
    currentSettings = settingsFixture({
      passkey_configured: true,
      passkey_active: true,
      passkey_rp_id: 'hgoj.ac',
      passkey_rp_origins: ['https://hgoj.ac'],
    })
    const { view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    vm.form.ranklist_exclude_staff = true
    await vm.saveGroup('ranklist')
    expect(apiMocks.patch).toHaveBeenLastCalledWith('/api/v1/admin/settings', {
      body: { ranklist_exclude_staff: true },
    })

    vm.form.avatar_provider = 'gravatar'
    await vm.saveGroup('avatar')
    expect(apiMocks.patch).toHaveBeenLastCalledWith('/api/v1/admin/settings', {
      body: { avatar_provider: 'gravatar' },
    })

    vm.form.passkey_enabled = true
    await vm.saveGroup('passkey')
    expect(apiMocks.patch).toHaveBeenLastCalledWith('/api/v1/admin/settings', {
      body: { passkey_enabled: true },
    })
  })

  it('omits passkey_enabled when the environment is not configured', async () => {
    const { view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    expect(vm.form.passkey_enabled).toBe(false)
    await vm.saveGroup('passkey')

    expect(apiMocks.patch).not.toHaveBeenCalled()
  })

  it('shows a dot on the modified tab and clears it after a successful save', async () => {
    const { view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    expect(view.findAll('.dirty-dot')).toHaveLength(0)

    vm.form.name = 'Changed'
    await nextTick()
    expect(view.findAll('.dirty-dot')).toHaveLength(1)
    expect(view.find('.dirty-dot').attributes('aria-label')).toBe(t('adminSettings.unsavedDot'))

    apiMocks.patch.mockResolvedValueOnce({ data: settingsFixture({ name: 'Changed' }) })
    await vm.saveGroup('basic')
    await nextTick()
    expect(view.findAll('.dirty-dot')).toHaveLength(0)
  })

  it('reads ?tab=, writes it back on switch and drops it on basic', async () => {
    const { router, view } = await mountView('/admin/settings?tab=storage')
    const vm = view.vm as unknown as SettingsVm

    expect(vm.activeTab).toBe('storage')
    expect(apiMocks.get.mock.calls.some((call) => call[0] === '/api/v1/admin/storage')).toBe(true)

    vm.activeTab = 'security'
    await flushPromises()
    expect(router.currentRoute.value.query.tab).toBe('security')

    vm.activeTab = 'basic'
    await flushPromises()
    expect(router.currentRoute.value.query.tab).toBeUndefined()
  })

  it('follows query changes from history navigation', async () => {
    const { router, view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    await router.push('/admin/settings?tab=avatar')
    await flushPromises()
    expect(vm.activeTab).toBe('avatar')
  })

  it('treats unsaved storage edits as dirty for the dot and the leave guard', async () => {
    const confirm = vi.spyOn(ElMessageBox, 'confirm')
    const { router, wrapper } = await mountView('/admin/settings?tab=storage')

    expect(wrapper.findAll('.dirty-dot')).toHaveLength(0)
    const panel = wrapper.findComponent(AdminStoragePanel)
    const panelVm = panel.vm as unknown as { cfg: { s3_bucket: string } }
    panelVm.cfg.s3_bucket = 'hgoj-test'
    await nextTick()
    expect(wrapper.findAll('.dirty-dot')).toHaveLength(1)

    confirm.mockRejectedValueOnce('cancel')
    await router.push('/')
    await flushPromises()
    expect(confirm).toHaveBeenCalled()
    expect(router.currentRoute.value.path).toBe('/admin/settings')
  })

  it('confirms before leaving with unsaved changes', async () => {
    const confirm = vi.spyOn(ElMessageBox, 'confirm')
    const { router, view } = await mountView()
    const vm = view.vm as unknown as SettingsVm

    vm.form.name = 'Unsaved'
    await nextTick()

    confirm.mockRejectedValueOnce('cancel')
    await router.push('/')
    await flushPromises()
    expect(confirm).toHaveBeenCalled()
    expect(router.currentRoute.value.path).toBe('/admin/settings')

    confirm.mockResolvedValueOnce('confirm' as never)
    await router.push('/')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/')
  })

  it('does not confirm when nothing is dirty', async () => {
    const confirm = vi.spyOn(ElMessageBox, 'confirm')
    const { router } = await mountView()

    await router.push('/')
    await flushPromises()
    expect(confirm).not.toHaveBeenCalled()
    expect(router.currentRoute.value.path).toBe('/')
  })
})

describe('AdminStoragePanel embedded mode', () => {
  it('hides the title/subtitle header when embedded', async () => {
    const wrapper = mount(AdminStoragePanel, {
      props: { embedded: true },
      global: { plugins: [i18n, ElementPlus] },
    })
    await flushPromises()

    expect(wrapper.find('.panel-head').exists()).toBe(false)
    expect(wrapper.find('.embedded-status').exists()).toBe(true)
    expect(wrapper.text()).not.toContain(t('adminSettings.storage.subtitle'))
  })

  it('keeps the header when rendered standalone', async () => {
    const wrapper = mount(AdminStoragePanel, {
      global: { plugins: [i18n, ElementPlus] },
    })
    await flushPromises()

    expect(wrapper.find('.panel-head').exists()).toBe(true)
    expect(wrapper.text()).toContain(t('adminSettings.storage.title'))
  })

  it('reports unsaved edits through dirty-change', async () => {
    const wrapper = mount(AdminStoragePanel, {
      props: { embedded: true },
      global: { plugins: [i18n, ElementPlus] },
    })
    await flushPromises()

    const events = () => wrapper.emitted('dirty-change') ?? []
    const lastEvent = () => events()[events().length - 1]

    const panelVm = wrapper.vm as unknown as { cfg: { s3_bucket: string; s3_access_key: string } }
    panelVm.cfg.s3_bucket = 'hgoj-test'
    await nextTick()
    expect(lastEvent()).toEqual([true])

    panelVm.cfg.s3_bucket = ''
    await nextTick()
    expect(lastEvent()).toEqual([false])

    panelVm.cfg.s3_access_key = 'new-key'
    await nextTick()
    expect(lastEvent()).toEqual([true])
  })
})
