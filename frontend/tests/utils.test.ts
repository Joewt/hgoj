import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { failedAvatarUrls, maskEmail } from '@/utils/avatar'
import {
  DIFFICULTY_OPTIONS,
  RATED_DIFFICULTIES,
  getDifficultyMeta,
  loadHideTagsPref,
  saveHideTagsPref,
} from '@/utils/difficulty'
import {
  autoReloadOnce,
  clearFatalError,
  fatalError,
  isChunkLoadError,
  markFatalError,
} from '@/utils/appFatal'
import {
  finishNavigation,
  navigationPending,
  startNavigation,
} from '@/utils/navigationProgress'
import {
  formatPasskeyEnvironment,
  isPasskeySupported,
  isUserCancelledPasskeyError,
  runPasskeyAuthentication,
  runPasskeyRegistration,
} from '@/utils/passkey'

vi.mock('@simplewebauthn/browser', () => ({
  browserSupportsWebAuthn: vi.fn(() => true),
  startRegistration: vi.fn(async ({ optionsJSON }) => ({ id: 'reg-1', echoed: optionsJSON })),
  startAuthentication: vi.fn(async ({ optionsJSON, useBrowserAutofill }) => ({
    id: 'auth-1',
    echoed: optionsJSON,
    useBrowserAutofill,
  })),
}))

describe('utils/avatar', () => {
  it('masks email addresses safely for short and long local parts', () => {
    expect(maskEmail('zhangsan@hnit.edu.cn')).toBe('zhan***@hnit.edu.cn')
    expect(maskEmail('ab@hgoj.ac')).toBe('a***@hgoj.ac')
    expect(maskEmail('abc@hgoj.ac')).toBe('ab***@hgoj.ac')
    expect(maskEmail('not-an-email')).toBe('not-an-email')
    expect(maskEmail('@broken.com')).toBe('@broken.com')
    failedAvatarUrls.add('https://example.com/a.png')
    expect(failedAvatarUrls.has('https://example.com/a.png')).toBe(true)
    failedAvatarUrls.clear()
  })
})

describe('utils/difficulty', () => {
  beforeEach(() => {
    localStorage.clear()
  })

  it('maps sparse difficulty integers to the 5 semantic tiers', () => {
    expect(DIFFICULTY_OPTIONS).toHaveLength(5)
    expect(RATED_DIFFICULTIES).toHaveLength(4)
    expect(getDifficultyMeta(null).code).toBe('unrated')
    expect(getDifficultyMeta(0).code).toBe('unrated')
    expect(getDifficultyMeta(1).code).toBe('intro')
    expect(getDifficultyMeta(149).code).toBe('intro')
    expect(getDifficultyMeta(150).code).toBe('easy')
    expect(getDifficultyMeta(249).code).toBe('easy')
    expect(getDifficultyMeta(250).code).toBe('medium')
    expect(getDifficultyMeta(349).code).toBe('medium')
    expect(getDifficultyMeta(350).code).toBe('hard')
    expect(getDifficultyMeta(800).code).toBe('hard')
  })

  it('persists hide-tags preference in localStorage', () => {
    expect(loadHideTagsPref()).toBe(false)
    saveHideTagsPref(true)
    expect(loadHideTagsPref()).toBe(true)
    saveHideTagsPref(false)
    expect(loadHideTagsPref()).toBe(false)
  })
})

describe('utils/appFatal', () => {
  beforeEach(() => {
    clearFatalError()
    sessionStorage.clear()
  })

  it('tracks fatalError state and identifies chunk load errors', () => {
    expect(fatalError.value).toBe(false)
    markFatalError()
    expect(fatalError.value).toBe(true)
    clearFatalError()
    expect(fatalError.value).toBe(false)

    expect(isChunkLoadError(new Error('Failed to fetch dynamically imported module'))).toBe(true)
    expect(isChunkLoadError('Unable to preload CSS for chunk')).toBe(true)
    expect(isChunkLoadError(new Error('Validation failed'))).toBe(false)
    expect(isChunkLoadError(null)).toBe(false)
  })

  it('autoReloadOnce triggers at most once per 60s window', () => {
    const reloadSpy = vi.fn()
    Object.defineProperty(window, 'location', {
      configurable: true,
      value: { ...window.location, reload: reloadSpy },
    })

    expect(autoReloadOnce()).toBe(true)
    expect(reloadSpy).toHaveBeenCalledTimes(1)
    expect(autoReloadOnce()).toBe(false)
    expect(reloadSpy).toHaveBeenCalledTimes(1)
  })
})

describe('utils/navigationProgress', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('keeps progress active for at least MIN_VISIBLE_MS then clears', () => {
    startNavigation()
    expect(navigationPending.value).toBe(true)

    finishNavigation()
    expect(navigationPending.value).toBe(true)

    vi.advanceTimersByTime(170)
    expect(navigationPending.value).toBe(false)

    // Calling finish when inactive is a no-op
    finishNavigation()
    expect(navigationPending.value).toBe(false)
  })
})

describe('utils/passkey', () => {
  it('checks secure context support and user cancellation errors', () => {
    Object.defineProperty(window, 'isSecureContext', { configurable: true, value: false })
    expect(isPasskeySupported()).toBe(false)
    Object.defineProperty(window, 'isSecureContext', { configurable: true, value: true })
    expect(isPasskeySupported()).toBe(true)

    expect(isUserCancelledPasskeyError({ name: 'NotAllowedError' })).toBe(true)
    expect(isUserCancelledPasskeyError({ name: 'AbortError' })).toBe(true)
    expect(isUserCancelledPasskeyError({ cause: { name: 'NotAllowedError' } })).toBe(true)
    expect(isUserCancelledPasskeyError({ code: 'ERROR_CEREMONY_ABORTED' })).toBe(true)
    expect(isUserCancelledPasskeyError({ name: 'InvalidStateError' })).toBe(false)
    expect(isUserCancelledPasskeyError(null)).toBe(false)
  })

  it('unwraps publicKey envelopes and formats device environment', async () => {
    const reg = await runPasskeyRegistration({ publicKey: { challenge: 'abc' } })
    expect((reg as unknown as { echoed: { challenge: string } }).echoed).toEqual({ challenge: 'abc' })

    const auth = await runPasskeyAuthentication({ challenge: 'xyz' })
    expect((auth as unknown as { echoed: { challenge: string }; useBrowserAutofill: boolean })).toMatchObject({
      echoed: { challenge: 'xyz' },
      useBrowserAutofill: false,
    })

    expect(formatPasskeyEnvironment('macOS', 'Safari')).toBe('macOS · Safari')
    expect(formatPasskeyEnvironment('  Linux ', '')).toBe('Linux')
    expect(formatPasskeyEnvironment('', '')).toBe('')
  })
})
