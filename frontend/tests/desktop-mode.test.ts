import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { i18n } from '@/i18n'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { desktopClientName, desktopVersion, isDesktop, openExternalInDesktop } from '@/utils/desktop'
import * as passkeyUtils from '@/utils/passkey'
import LoginView from '@/views/LoginView.vue'
import PasskeyManager from '@/views/profile/sections/PasskeyManager.vue'

const stubs = {
  'el-form': { template: '<form @submit.prevent="$emit(\'submit\', $event)"><slot /></form>' },
  'el-form-item': { props: ['label'], template: '<div><slot name="label" /><slot /></div>' },
  'el-input': {
    props: ['modelValue', 'placeholder', 'type'],
    emits: ['update:modelValue'],
    template: '<input :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
  'el-button': {
    props: ['disabled', 'loading', 'type'],
    template: '<button :disabled="disabled"><slot /></button>',
  },
  'el-alert': {
    props: ['title', 'description'],
    template: '<div class="stub-alert">{{ title }} {{ description }}</div>',
  },
  'el-tag': { template: '<span><slot /></span>' },
  'el-icon': { template: '<i><slot /></i>' },
  'el-dialog': { props: ['modelValue'], template: '<div v-if="modelValue"><slot /><slot name="footer" /></div>' },
  'el-steps': { template: '<div><slot /></div>' },
  'el-step': { template: '<div />' },
  TurnstileWidget: { template: '<div class="stub-turnstile" />' },
}

function makeRouter() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/login', component: LoginView },
      { path: '/register', component: { template: '<div />' } },
      { path: '/forgot-password', component: { template: '<div />' } },
      { path: '/problems', component: { template: '<div />' } },
      { path: '/profile/security', component: { template: '<div />' } },
    ],
  })
}

describe('desktop mode utilities and UI behavior', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    delete window.__HGOJ_DESKTOP__
    delete window.__TAURI_INTERNALS__
  })

  afterEach(() => {
    delete window.__HGOJ_DESKTOP__
    delete window.__TAURI_INTERNALS__
  })

  it('detects desktop runtime and invokes open_external_url safely', async () => {
    expect(isDesktop()).toBe(false)
    expect(desktopVersion()).toBeNull()
    expect(await openExternalInDesktop('/device-auth')).toBe(false)

    window.__HGOJ_DESKTOP__ = { version: '3.15.0' }
    const invoke = vi.fn().mockResolvedValue(undefined)
    window.__TAURI_INTERNALS__ = { invoke }

    expect(isDesktop()).toBe(true)
    expect(desktopVersion()).toBe('3.15.0')
    expect(desktopClientName()).toContain('HGOJ Desktop 3.15.0')
    expect(await openExternalInDesktop('/device-auth?code=ABCD-EFGH')).toBe(true)
    expect(invoke).toHaveBeenCalledWith('open_external_url', {
      pathOrUrl: '/device-auth?code=ABCD-EFGH',
    })
  })

  it('keeps Web login view unchanged when __HGOJ_DESKTOP__ is absent', async () => {
    vi.spyOn(passkeyUtils, 'isPasskeySupported').mockReturnValue(true)
    const auth = useAuthStore()
    auth.initialized = true
    auth.site.passkey_active = true
    auth.site.captcha_provider = 'none'

    const router = makeRouter()
    await router.push('/login')
    await router.isReady()

    const wrapper = mount(LoginView, {
      global: { plugins: [i18n, router], stubs },
    })
    await flushPromises()

    expect(wrapper.find('.desktop-auth-section').exists()).toBe(false)
    expect(wrapper.find('.passkey-section').exists()).toBe(true)
  })

  it('hides Passkey and Turnstile in desktop login and starts browser device auth', async () => {
    window.__HGOJ_DESKTOP__ = { version: '3.15.0' }
    const invoke = vi.fn().mockResolvedValue(undefined)
    window.__TAURI_INTERNALS__ = { invoke }
    vi.spyOn(passkeyUtils, 'isPasskeySupported').mockReturnValue(true)

    const postSpy = vi.spyOn(api, 'POST').mockResolvedValue({
      data: {
        device_code: 'opaque-device-code-1234567890',
        user_code: 'ABCD-EFGH',
        verification_path: '/device-auth?code=ABCD-EFGH',
        expires_in: 600,
        interval: 3,
      },
      error: undefined,
      response: new Response(null, { status: 200 }),
    } as never)

    const auth = useAuthStore()
    auth.initialized = true
    auth.site.passkey_active = true
    auth.site.captcha_provider = 'turnstile'
    auth.site.turnstile_site_key = 'site-key-test'

    const router = makeRouter()
    await router.push('/login')
    await router.isReady()

    const wrapper = mount(LoginView, {
      global: { plugins: [i18n, router], stubs },
    })
    await flushPromises()

    expect(wrapper.find('.desktop-auth-section').exists()).toBe(true)
    expect(wrapper.find('.passkey-section').exists()).toBe(false)
    expect(wrapper.find('.stub-turnstile').exists()).toBe(false)

    await wrapper.find('.desktop-auth-section button').trigger('click')
    await flushPromises()

    expect(postSpy).toHaveBeenCalledWith(
      '/api/v1/auth/device/start',
      expect.objectContaining({ body: expect.any(Object) }),
    )
    expect(invoke).toHaveBeenCalledWith('open_external_url', {
      pathOrUrl: '/device-auth?code=ABCD-EFGH',
    })
    expect(wrapper.find('.device-user-code').text()).toBe('ABCD-EFGH')
    wrapper.unmount()
  })

  it('disables Passkey binding in PasskeyManager on desktop while preserving browser binding button', async () => {
    window.__HGOJ_DESKTOP__ = { version: '3.15.0' }
    vi.spyOn(passkeyUtils, 'isPasskeySupported').mockReturnValue(true)
    vi.spyOn(api, 'GET').mockResolvedValue({
      data: { items: [], max_count: 10 },
      error: undefined,
      response: new Response(null, { status: 200 }),
    } as never)

    const auth = useAuthStore()
    auth.site.passkey_active = true
    auth.user = {
      id: 1,
      username: 'alice',
      email: 'alice@hgoj.ac',
      email_verified: true,
      nickname: 'Alice',
      school: null,
      role: 'user',
      must_change_password: false,
      points_balance: 0,
      lifetime_points: 0,
      avatar_url: null,
      bio: null,
    }

    const wrapper = mount(PasskeyManager, {
      global: { plugins: [i18n], stubs, directives: { loading: {} } },
    })
    await flushPromises()

    const buttons = wrapper.findAll('.pk-header-actions button')
    expect(buttons.length).toBe(2)
    expect(buttons[1].attributes('disabled')).toBeDefined()
    expect(wrapper.find('.stub-alert').exists()).toBe(true)
  })
})
