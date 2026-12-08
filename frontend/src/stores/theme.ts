import { defineStore } from 'pinia'
import { ref } from 'vue'
import { broadcastDesktopMessage } from '@/utils/desktop'

export type ThemeMode = 'light' | 'dark' | 'system'

const STORAGE_KEY = 'hgoj_theme'
const NAV_BG_LIGHT = '#ffffff'
const NAV_BG_DARK = '#111827'

export const useThemeStore = defineStore('theme', () => {
  const mode = ref<ThemeMode>('system')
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

  function applyResolved(dark: boolean) {
    isDark.value = dark
    if (typeof document === 'undefined') return
    document.documentElement.classList.toggle('dark', dark)
    document.documentElement.style.colorScheme = dark ? 'dark' : 'light'
    const meta = document.querySelector('meta[name="theme-color"]')
    if (meta) {
      meta.setAttribute('content', dark ? NAV_BG_DARK : NAV_BG_LIGHT)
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

  function setMode(next: ThemeMode, broadcast = true) {
    mode.value = next
    try {
      localStorage.setItem(STORAGE_KEY, next)
    } catch {
      // Ignore storage failures in restricted contexts
    }
    ensureSystemListener()
    applyResolved(resolveDark(next))
    if (broadcast) {
      broadcastDesktopMessage({ type: 'theme_changed', mode: next })
    }
  }

  function initTheme() {
    let saved: string | null = null
    try {
      saved = localStorage.getItem(STORAGE_KEY)
    } catch {
      saved = null
    }
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      mode.value = saved
    } else {
      // Keep default 'system' without locking localStorage to a resolved light/dark value
      mode.value = 'system'
    }
    ensureSystemListener()
    applyResolved(resolveDark(mode.value))
  }

  function toggleTheme() {
    setMode(isDark.value ? 'light' : 'dark')
  }

  return { mode, isDark, setMode, initTheme, toggleTheme }
})
