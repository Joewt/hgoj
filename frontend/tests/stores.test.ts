import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { useThemeStore } from '@/stores/theme'
import { LOCALE_STORAGE_KEY } from '@/i18n/registry'
import * as passkeyUtils from '@/utils/passkey'

const baseSite = {
  name: 'HGOJ',
  registration_enabled: true,
  captcha_enabled: false,
  captcha_provider: 'none' as const,
  turnstile_configured: false,
  turnstile_site_key: null,
  email_verification_required: true,
  mail_configured: true,
  ranklist_exclude_staff: false,
  avatar_provider: 'cravatar' as const,
  passkey_enabled: true,
  passkey_configured: true,
  passkey_active: true,
}

const sampleUser = {
  id: 1,
  username: 'alice',
  email: 'alice@hgoj.ac',
  email_verified: false,
  nickname: 'Alice',
  school: 'HNIT',
  role: 'user' as const,
  must_change_password: false,
  points_balance: 100,
  lifetime_points: 100,
  growth_level: { level: 0, code: 'novice', min_points: 0, next_level_points: 150 },
  avatar_url: null,
  bio: null,
}

describe('useAuthStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('fetches current session, deduplicates concurrent calls, and computes role/email guards', async () => {
    const getSpy = vi.spyOn(api, 'GET').mockResolvedValue({
      data: { user: sampleUser, csrf_token: 'csrf-1', site: baseSite },
      error: undefined,
      response: new Response(),
    } as never)

    const auth = useAuthStore()
    await Promise.all([auth.fetchMe(), auth.fetchMe()])

    expect(getSpy).toHaveBeenCalledTimes(1)
    expect(auth.initialized).toBe(true)
    expect(auth.bootstrapFailed).toBe(false)
    expect(auth.isLoggedIn).toBe(true)
    expect(auth.isAdmin).toBe(false)
    expect(auth.isTeacherOrAdmin).toBe(false)
    expect(auth.isEmailRestricted).toBe(true)
    expect(auth.captchaProvider).toBe('none')

    // Admin is exempt from email verification restriction
    auth.user = { ...sampleUser, role: 'admin' }
    expect(auth.isAdmin).toBe(true)
    expect(auth.isTeacherOrAdmin).toBe(true)
    expect(auth.isEmailRestricted).toBe(false)
  })

  it('sets bootstrapFailed without throwing when fetchMe fails', async () => {
    vi.spyOn(api, 'GET').mockRejectedValue(new Error('network down'))
    const auth = useAuthStore()
    await auth.fetchMe()

    expect(auth.initialized).toBe(true)
    expect(auth.bootstrapFailed).toBe(true)
    expect(auth.isLoggedIn).toBe(false)
  })

  it('retries login once on csrf_invalid and updates store on success', async () => {
    const getSpy = vi.spyOn(api, 'GET').mockResolvedValue({
      data: { user: null, csrf_token: 'fresh-csrf', site: baseSite },
      error: undefined,
      response: new Response(),
    } as never)

    const postSpy = vi
      .spyOn(api, 'POST')
      .mockResolvedValueOnce({
        data: undefined,
        error: { error: { code: 'csrf_invalid', message: 'stale' } },
        response: new Response(null, { status: 403 }),
      } as never)
      .mockResolvedValueOnce({
        data: { user: sampleUser, csrf_token: 'authed-csrf', site: baseSite },
        error: undefined,
        response: new Response(null, { status: 200 }),
      } as never)

    const auth = useAuthStore()
    auth.csrfToken = 'stale-csrf'
    await auth.login({ identifier: 'alice', password: 'Password123!' })

    expect(getSpy).toHaveBeenCalledTimes(1)
    expect(postSpy).toHaveBeenCalledTimes(2)
    expect(auth.user?.username).toBe('alice')
    expect(auth.csrfToken).toBe('authed-csrf')
  })

  it('supports passkey login, register, changePassword, logout, and clearUser', async () => {
    vi.spyOn(api, 'GET').mockResolvedValue({
      data: { user: null, csrf_token: 'anon-csrf', site: baseSite },
      error: undefined,
      response: new Response(),
    } as never)

    vi.spyOn(passkeyUtils, 'runPasskeyAuthentication').mockResolvedValue({ id: 'cred-1' } as never)

    const postSpy = vi.spyOn(api, 'POST')
    // loginWithPasskey: start + finish
    postSpy
      .mockResolvedValueOnce({
        data: { challenge_id: 'ch-1', options: { publicKey: {} } },
        error: undefined,
        response: new Response(),
      } as never)
      .mockResolvedValueOnce({
        data: { user: sampleUser, csrf_token: 'pk-csrf', site: baseSite },
        error: undefined,
        response: new Response(),
      } as never)

    const auth = useAuthStore()
    await auth.loginWithPasskey()
    expect(auth.csrfToken).toBe('pk-csrf')
    expect(auth.user?.id).toBe(1)

    // register
    postSpy.mockResolvedValueOnce({
      data: { user: { ...sampleUser, username: 'bob' }, csrf_token: 'reg-csrf', site: baseSite },
      error: undefined,
      response: new Response(),
    } as never)
    await auth.register({
      username: 'bob',
      email: 'bob@hgoj.ac',
      nickname: 'Bob',
      password: 'Password123!',
    })
    expect(auth.user?.username).toBe('bob')

    // changePassword
    vi.spyOn(api, 'PATCH').mockResolvedValueOnce({
      data: { user: { ...sampleUser, username: 'bob' }, csrf_token: 'chg-csrf', site: baseSite },
      error: undefined,
      response: new Response(),
    } as never)
    await auth.changePassword({ old_password: 'Password123!', new_password: 'NewPassword456!' })
    expect(auth.csrfToken).toBe('chg-csrf')

    // logout clears user even if POST rejects
    postSpy.mockRejectedValueOnce(new Error('offline'))
    await auth.logout()
    expect(auth.user).toBeNull()
    expect(auth.csrfToken).toBe('anon-csrf')

    auth.user = sampleUser
    auth.clearUser()
    expect(auth.user).toBeNull()
  })
})

describe('useLocaleStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    localStorage.clear()
  })

  it('initializes, switches, persists locale, and ignores unsupported locales', () => {
    const store = useLocaleStore()
    store.initLocale()
    store.setLocale('en-US')

    expect(store.locale).toBe('en-US')
    expect(store.current.short).toBe('EN')
    expect(localStorage.getItem(LOCALE_STORAGE_KEY)).toBe('en-US')
    expect(document.documentElement.lang).toBe('en-US')

    store.setLocale('xx-XX')
    expect(store.locale).toBe('en-US')
  })
})

describe('useThemeStore', () => {
  let changeHandler: ((e: MediaQueryListEvent) => void) | null = null

  beforeEach(() => {
    setActivePinia(createPinia())
    localStorage.clear()
    document.documentElement.classList.remove('dark')
    document.head.innerHTML = '<meta name="theme-color" content="#ffffff">'
    changeHandler = null

    Object.defineProperty(window, 'matchMedia', {
      configurable: true,
      writable: true,
      value: vi.fn((query: string) => ({
        matches: false,
        media: query,
        addEventListener: (_: string, cb: (e: MediaQueryListEvent) => void) => {
          changeHandler = cb
        },
        removeEventListener: vi.fn(),
      })),
    })
  })

  it('initializes from storage, toggles light/dark, and reacts to system changes', () => {
    const store = useThemeStore()
    store.initTheme()
    expect(store.mode).toBe('system')
    expect(store.isDark).toBe(false)

    // OS switches to dark while in system mode
    changeHandler?.({ matches: true } as MediaQueryListEvent)
    expect(store.isDark).toBe(true)
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    expect(document.querySelector('meta[name="theme-color"]')?.getAttribute('content')).toBe('#111827')

    store.toggleTheme()
    expect(store.mode).toBe('light')
    expect(store.isDark).toBe(false)
    expect(localStorage.getItem('hgoj_theme')).toBe('light')

    store.setMode('dark')
    expect(store.isDark).toBe(true)
    expect(document.documentElement.style.colorScheme).toBe('dark')
  })
})
