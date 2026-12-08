import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { i18n } from '@/i18n'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import DeviceAuthView from '@/views/DeviceAuthView.vue'

const stubs = {
  'el-form': { template: '<form @submit.prevent="$emit(\'submit\', $event)"><slot /></form>' },
  'el-form-item': { props: ['label'], template: '<div><slot /></div>' },
  'el-input': {
    props: ['modelValue', 'placeholder'],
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
  'el-icon': { template: '<i><slot /></i>' },
}

function makeRouter() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/login', component: { template: '<div />' } },
      { path: '/device-auth', component: DeviceAuthView },
    ],
  })
}

describe('DeviceAuthView', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('prompts unauthenticated visitors to sign in first', async () => {
    const auth = useAuthStore()
    auth.initialized = true
    auth.user = null

    const router = makeRouter()
    await router.push('/device-auth?code=ABCD-EFGH')
    await router.isReady()

    const wrapper = mount(DeviceAuthView, {
      global: { plugins: [i18n, router], stubs },
    })
    await flushPromises()

    expect(wrapper.find('.login-prompt').exists()).toBe(true)
    await wrapper.find('.login-prompt button').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/login')
    expect(router.currentRoute.value.query.redirect).toBe('/device-auth?code=ABCD-EFGH')
  })

  it('prefills query code and submits approval for authenticated user', async () => {
    const postSpy = vi.spyOn(api, 'POST').mockResolvedValue({
      data: { status: 'approved', client_name: 'HGOJ Desktop 3.15.0 (macOS)' },
      error: undefined,
      response: new Response(null, { status: 200 }),
    } as never)

    const auth = useAuthStore()
    auth.initialized = true
    auth.csrfToken = 'csrf-tok'
    auth.user = {
      id: 2,
      username: 'bob',
      email: 'bob@hgoj.ac',
      email_verified: true,
      nickname: 'Bob',
      school: null,
      role: 'user',
      must_change_password: false,
      points_balance: 0,
      lifetime_points: 0,
      avatar_url: null,
      bio: null,
    }

    const router = makeRouter()
    await router.push('/device-auth?code=wxyz-2345')
    await router.isReady()

    const wrapper = mount(DeviceAuthView, {
      global: { plugins: [i18n, router], stubs },
    })
    await flushPromises()

    const input = wrapper.find('input')
    expect((input.element as HTMLInputElement).value).toBe('WXYZ-2345')

    await wrapper.find('form').trigger('submit')
    await flushPromises()

    expect(postSpy).toHaveBeenCalledWith('/api/v1/auth/device/approve', {
      body: { user_code: 'WXYZ-2345' },
    })
    expect(wrapper.find('.result-box').exists()).toBe(true)
    expect(wrapper.find('.result-desc').text()).toContain('HGOJ Desktop 3.15.0 (macOS)')
  })
})
