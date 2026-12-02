import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import {
  api,
  extractApiError,
  type CaptchaProvider,
  type Schemas,
  type UserInfo,
} from '@/api/client'
import { runPasskeyAuthentication } from '@/utils/passkey'

export const useAuthStore = defineStore('auth', () => {
  const user = ref<UserInfo | null>(null)
  const csrfToken = ref<string>('')
  const site = ref<Schemas['SiteSettings']>({
    name: 'HGOJ',
    registration_enabled: true,
    captcha_enabled: true,
    captcha_provider: 'image',
    turnstile_configured: false,
    turnstile_site_key: null,
    email_verification_required: false,
    mail_configured: false,
    ranklist_exclude_staff: false,
    avatar_provider: 'cravatar',
    passkey_enabled: true,
    passkey_configured: false,
    passkey_active: false,
  })
  const initialized = ref(false)

  const captchaProvider = computed<CaptchaProvider>(() => {
    if (site.value.captcha_provider) return site.value.captcha_provider
    return site.value.captcha_enabled ? 'image' : 'none'
  })

  const isLoggedIn = computed(() => user.value !== null)
  const isAdmin = computed(() => user.value?.role === 'admin')
  const isTeacherOrAdmin = computed(
    () => user.value?.role === 'admin' || user.value?.role === 'teacher',
  )
  const isEmailRestricted = computed(() =>
    Boolean(
      site.value.email_verification_required &&
        user.value &&
        !user.value.email_verified &&
        user.value.role === 'user',
    ),
  )

  async function fetchMe() {
    const { data, error } = await api.GET('/api/v1/auth/me')
    if (error || !data) {
      initialized.value = true
      return
    }
    user.value = data.user ?? null
    csrfToken.value = data.csrf_token
    site.value = data.site
    initialized.value = true
  }

  async function login(payload: Schemas['LoginRequest']) {
    if (!csrfToken.value) {
      await fetchMe()
    }
    const { data, error } = await api.POST('/api/v1/auth/login', { body: payload })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.login.failed'))
    }
    user.value = data.user ?? null
    csrfToken.value = data.csrf_token
    site.value = data.site
    return data
  }

  async function loginWithPasskey() {
    if (!csrfToken.value) {
      await fetchMe()
    }
    const { data: startData, error: startError } = await api.POST(
      '/api/v1/auth/passkeys/login/start',
    )
    if (startError || !startData) {
      throw new Error(extractApiError(startError, 'auth.login.passkeyFailed'))
    }

    const credential = await runPasskeyAuthentication(startData.options)

    const { data, error } = await api.POST('/api/v1/auth/passkeys/login/finish', {
      body: {
        challenge_id: startData.challenge_id,
        credential,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.login.passkeyFailed'))
    }
    user.value = data.user ?? null
    csrfToken.value = data.csrf_token
    site.value = data.site
    return data
  }

  async function register(payload: Schemas['RegisterRequest']) {
    if (!csrfToken.value) {
      await fetchMe()
    }
    const { data, error } = await api.POST('/api/v1/auth/register', { body: payload })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.register.failed'))
    }
    user.value = data.user ?? null
    csrfToken.value = data.csrf_token
    site.value = data.site
    return data
  }

  async function logout() {
    await api.POST('/api/v1/auth/logout')
    user.value = null
    csrfToken.value = ''
    await fetchMe()
  }

  async function changePassword(payload: Schemas['ChangePasswordRequest']) {
    const { data, error } = await api.PATCH('/api/v1/auth/password', { body: payload })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.changePassword.failed'))
    }
    user.value = data.user ?? null
    csrfToken.value = data.csrf_token
    return data
  }

  function clearUser() {
    user.value = null
  }

  return {
    user,
    csrfToken,
    site,
    captchaProvider,
    initialized,
    isLoggedIn,
    isAdmin,
    isTeacherOrAdmin,
    isEmailRestricted,
    fetchMe,
    login,
    loginWithPasskey,
    register,
    logout,
    changePassword,
    clearUser,
  }
})
