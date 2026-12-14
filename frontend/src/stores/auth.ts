import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import {
  api,
  createTimeoutSignal,
  extractApiError,
  isCsrfError,
  type CaptchaProvider,
  type Schemas,
  type UserInfo,
} from '@/api/client'
import { runPasskeyAuthentication } from '@/utils/passkey'
import { closeAllWorkbenchesInDesktop } from '@/utils/desktop'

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
    default_theme: 'classic',
  })
  const initialized = ref(false)
  /** 认证引导请求失败（网络异常/超时），用于页面提示「服务暂时不可用」。 */
  const bootstrapFailed = ref(false)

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

  /**
   * 认证引导请求的超时上限。
   *
   * 弱网/后端不可达时不能无限等待：路由守卫会 await 该请求，
   * 一旦挂起整站就停在白屏，且用户没有任何提示。
   */
  const BOOTSTRAP_TIMEOUT_MS = 8000

  let inflightFetchMe: Promise<void> | null = null

  /** 拉取当前登录态与 CSRF 令牌；网络异常不会抛出，避免中断路由导航。 */
  async function fetchMe(): Promise<void> {
    if (inflightFetchMe) return inflightFetchMe
    inflightFetchMe = (async () => {
      try {
        const { data, error } = await api.GET('/api/v1/auth/me', {
          signal: createTimeoutSignal(BOOTSTRAP_TIMEOUT_MS),
        })
        if (error || !data) throw error ?? new Error('empty response')
        user.value = data.user ?? null
        csrfToken.value = data.csrf_token
        site.value = data.site
        bootstrapFailed.value = false
      } catch {
        // 网络异常 / 超时 / 后端不可用：保持未登录态，由页面自行提示，绝不阻塞导航
        bootstrapFailed.value = true
      } finally {
        initialized.value = true
      }
    })()
    try {
      await inflightFetchMe
    } finally {
      inflightFetchMe = null
    }
  }

  async function login(payload: Schemas['LoginRequest']) {
    if (!csrfToken.value) {
      await fetchMe()
    }
    let { data, error } = await api.POST('/api/v1/auth/login', { body: payload })
    if (isCsrfError(error)) {
      // 会话可能已被重置密码/多端退出删除：重建会话后重试一次，避免用户看到「请刷新页面」
      await fetchMe()
      ;({ data, error } = await api.POST('/api/v1/auth/login', { body: payload }))
    }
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
    try {
      await api.POST('/api/v1/auth/logout')
    } catch {
      // 网络异常也要清理本地登录态，否则「退出登录」看起来毫无反应
    }
    user.value = null
    csrfToken.value = ''
    void closeAllWorkbenchesInDesktop()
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

  function applyDeviceLogin(payload: {
    user?: UserInfo | null
    csrf_token?: string | null
    site?: Schemas['SiteSettings'] | null
  }) {
    if (payload.user !== undefined) {
      user.value = payload.user
    }
    if (payload.csrf_token) {
      csrfToken.value = payload.csrf_token
    }
    if (payload.site) {
      site.value = payload.site
    }
    initialized.value = true
    bootstrapFailed.value = false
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
    bootstrapFailed,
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
    applyDeviceLogin,
    clearUser,
  }
})
