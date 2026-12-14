import { defineStore } from 'pinia'
import { ref } from 'vue'
import {
  DEFAULT_THEME_ID,
  THEME_META,
  THEME_STORAGE_KEYS,
  isThemeId,
  normalizeThemeId,
  type ThemeId,
} from '@/constants/themes'
import { broadcastDesktopMessage } from '@/utils/desktop'

export type ThemeMode = 'light' | 'dark' | 'system'

const STORAGE_KEY = THEME_STORAGE_KEYS.mode
const EXPLICIT_KEY = THEME_STORAGE_KEYS.explicit
const SITE_KEY = THEME_STORAGE_KEYS.site

function readStorage(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

function writeStorage(key: string, value: string): void {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Ignore storage failures in restricted contexts
  }
}

function removeStorage(key: string): void {
  try {
    localStorage.removeItem(key)
  } catch {
    // Ignore storage failures in restricted contexts
  }
}

export const useThemeStore = defineStore('theme', () => {
  const mode = ref<ThemeMode>('system')
  const themeId = ref<ThemeId>(DEFAULT_THEME_ID)
  /** True when the user explicitly picked a theme (stored in `hgoj_theme_id`). */
  const explicitTheme = ref(false)
  /** Last site default received from `/api/v1/site` (also cached for first paint). */
  const siteTheme = ref<ThemeId>(DEFAULT_THEME_ID)
  const isDark = ref(false)
  let mql: MediaQueryList | null = null
  let listenerBound = false

  function resolveDark(targetMode: ThemeMode): boolean {
    if (targetMode === 'dark') return true
    if (targetMode === 'light') return false
    return typeof window !== 'undefined'
      ? (window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false)
      : false
  }

  function metaColor(dark: boolean): string {
    if (typeof document !== 'undefined') {
      const value = getComputedStyle(document.documentElement)
        .getPropertyValue('--meta-theme-color')
        .trim()
      if (value) return value
    }
    const meta = THEME_META[themeId.value]
    return dark ? meta.metaColorDark : meta.metaColorLight
  }

  function applyResolved(dark = resolveDark(mode.value)) {
    isDark.value = dark
    if (typeof document === 'undefined') return
    const root = document.documentElement
    root.setAttribute('data-theme', themeId.value)
    root.classList.toggle('dark', dark)
    root.style.colorScheme = dark ? 'dark' : 'light'
    const meta = document.querySelector('meta[name="theme-color"]')
    if (meta) {
      meta.setAttribute('content', metaColor(dark))
    }
  }

  function handleSystemChange(e: MediaQueryListEvent) {
    if (mode.value === 'system') {
      applyResolved(e.matches)
    }
  }

  function ensureSystemListener() {
    if (listenerBound || typeof window === 'undefined' || !window.matchMedia) return
    mql = window.matchMedia('(prefers-color-scheme: dark)')
    mql.addEventListener('change', handleSystemChange)
    listenerBound = true
  }

  function broadcast() {
    broadcastDesktopMessage({ type: 'theme_changed', mode: mode.value, theme: themeId.value })
  }

  function setMode(next: ThemeMode, notify = true) {
    mode.value = next
    writeStorage(STORAGE_KEY, next)
    ensureSystemListener()
    applyResolved()
    if (notify) broadcast()
  }

  /** Explicitly pick a theme (stops following the site default). */
  function setTheme(next: ThemeId, notify = true) {
    themeId.value = normalizeThemeId(next)
    explicitTheme.value = true
    writeStorage(EXPLICIT_KEY, themeId.value)
    applyResolved()
    if (notify) broadcast()
  }

  /** Drop the explicit marker and follow the current site default again. */
  function followSiteDefault(notify = true) {
    explicitTheme.value = false
    removeStorage(EXPLICIT_KEY)
    themeId.value = siteTheme.value
    applyResolved()
    if (notify) broadcast()
  }

  /**
   * Apply the site default fetched from `/api/v1/site`. Explicit user choices always win; the
   * cache is refreshed either way so the first paint of the next visit is closer to truth.
   */
  function applySiteDefault(next: ThemeId, notify = false) {
    siteTheme.value = normalizeThemeId(next)
    writeStorage(SITE_KEY, siteTheme.value)
    if (!explicitTheme.value) {
      themeId.value = siteTheme.value
      applyResolved()
      if (notify) broadcast()
    }
  }

  /** Cross-window sync (desktop workbench): apply without touching storage or explicit state. */
  function syncRemote(nextMode: ThemeMode, nextTheme: ThemeId) {
    mode.value = nextMode
    themeId.value = normalizeThemeId(nextTheme)
    applyResolved()
  }

  function initTheme() {
    const savedMode = readStorage(STORAGE_KEY)
    if (savedMode === 'light' || savedMode === 'dark' || savedMode === 'system') {
      mode.value = savedMode
    } else {
      // Keep default 'system' without locking localStorage to a resolved light/dark value
      mode.value = 'system'
    }

    const savedExplicit = readStorage(EXPLICIT_KEY)
    const savedSite = readStorage(SITE_KEY)
    siteTheme.value = normalizeThemeId(savedSite)
    if (savedExplicit && isThemeId(savedExplicit)) {
      themeId.value = savedExplicit
      explicitTheme.value = true
    } else {
      themeId.value = siteTheme.value
      explicitTheme.value = false
    }

    ensureSystemListener()
    applyResolved()
  }

  function toggleTheme() {
    setMode(isDark.value ? 'light' : 'dark')
  }

  return {
    mode,
    themeId,
    explicitTheme,
    siteTheme,
    isDark,
    setMode,
    setTheme,
    followSiteDefault,
    applySiteDefault,
    syncRemote,
    initTheme,
    toggleTheme,
  }
})
