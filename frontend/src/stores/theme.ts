import { defineStore } from 'pinia'
import { ref } from 'vue'

const STORAGE_KEY = 'hgoj_theme'

export const useThemeStore = defineStore('theme', () => {
  const isDark = ref(false)

  function applyTheme(dark: boolean) {
    isDark.value = dark
    document.documentElement.classList.toggle('dark', dark)
    localStorage.setItem(STORAGE_KEY, dark ? 'dark' : 'light')
  }

  function initTheme() {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved === 'dark' || saved === 'light') {
      applyTheme(saved === 'dark')
    } else {
      const prefersDark = window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? false
      applyTheme(prefersDark)
    }
  }

  function toggleTheme() {
    applyTheme(!isDark.value)
  }

  return { isDark, initTheme, toggleTheme }
})
