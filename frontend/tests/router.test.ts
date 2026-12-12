import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import router from '@/router'
import { useAuthStore } from '@/stores/auth'
import { FORCE_PASSWORD_PATH } from '@/views/profile/menu'
import { setI18nLanguage } from '@/i18n'

function makeUser(role: 'user' | 'teacher' | 'admin', mustChangePassword = false) {
  return {
    id: 1,
    username: role,
    email: `${role}@hgoj.ac`,
    email_verified: true,
    nickname: role,
    school: null,
    role,
    must_change_password: mustChangePassword,
    points_balance: 0,
    lifetime_points: 0,
    growth_level: { level: 0, code: 'novice', min_points: 0, next_level_points: 150 },
    avatar_url: null,
    bio: null,
  }
}

describe('router navigation guards', () => {
  beforeEach(async () => {
    setActivePinia(createPinia())
    setI18nLanguage('zh-CN')
    const auth = useAuthStore()
    auth.initialized = true
    auth.user = null
    await router.push('/')
    await router.isReady()
  })

  it('redirects unauthenticated visitors from protected routes to /login with redirect query', async () => {
    await router.push('/profile/overview')
    expect(router.currentRoute.value.path).toBe('/login')
    expect(router.currentRoute.value.query.redirect).toBe('/profile/overview')

    await router.push('/admin/users')
    expect(router.currentRoute.value.path).toBe('/login')
    expect(router.currentRoute.value.query.redirect).toBe('/admin/users')
  })

  it('enforces must_change_password redirect to /profile/security', async () => {
    const auth = useAuthStore()
    auth.user = makeUser('user', true)

    await router.push('/problems')
    expect(router.currentRoute.value.path).toBe(FORCE_PASSWORD_PATH)
  })

  it('enforces RBAC on /admin routes for user, teacher, and admin', async () => {
    const auth = useAuthStore()

    // Regular user cannot enter any /admin route
    auth.user = makeUser('user')
    await router.push('/admin/contests')
    expect(router.currentRoute.value.path).toBe('/')

    // Teacher can enter /admin/contests, but admin-only /admin/users redirects to /admin/contests
    auth.user = makeUser('teacher')
    await router.push('/admin/contests')
    expect(router.currentRoute.value.path).toBe('/admin/contests')

    await router.push('/admin/users')
    expect(router.currentRoute.value.path).toBe('/admin/contests')

    await router.push('/admin/audit-logs')
    expect(router.currentRoute.value.path).toBe('/admin/contests')

    await router.push('/admin/solutions')
    expect(router.currentRoute.value.path).toBe('/admin/contests')

    // Admin can enter /admin, /admin/users, /admin/audit-logs, and /admin/solutions
    auth.user = makeUser('admin')
    await router.push('/admin/users')
    expect(router.currentRoute.value.path).toBe('/admin/users')

    await router.push('/admin/audit-logs')
    expect(router.currentRoute.value.path).toBe('/admin/audit-logs')

    await router.push('/admin/solutions')
    expect(router.currentRoute.value.path).toBe('/admin/solutions')
    expect(document.title).toContain('HGOJ')
  })

  it('allows authenticated users to access /profile/notifications and /profile/solutions', async () => {
    const auth = useAuthStore()
    auth.user = makeUser('user')

    await router.push('/profile/notifications')
    expect(router.currentRoute.value.path).toBe('/profile/notifications')

    await router.push('/profile/solutions')
    expect(router.currentRoute.value.path).toBe('/profile/solutions')
  })

  it('redirects /change-password to /profile/security and updates nested route titles', async () => {
    const auth = useAuthStore()
    auth.user = makeUser('user')

    await router.push('/change-password')
    expect(router.currentRoute.value.path).toBe('/profile/security')

    await router.push('/profile/points')
    expect(router.currentRoute.value.path).toBe('/profile/points')
    expect(document.title).toContain(' - ')
  })

  it('calls fetchMe when auth is not yet initialized', async () => {
    const auth = useAuthStore()
    auth.initialized = false
    const spy = vi.spyOn(auth, 'fetchMe').mockImplementation(async () => {
      auth.initialized = true
    })

    await router.push('/problems')
    expect(spy).toHaveBeenCalledTimes(1)
    expect(router.currentRoute.value.path).toBe('/problems')
  })
})
