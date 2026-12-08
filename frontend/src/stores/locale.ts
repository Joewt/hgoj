import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { i18n, setI18nLanguage } from '@/i18n'
import { refreshDocumentTitle } from '@/i18n/title'
import { broadcastDesktopMessage } from '@/utils/desktop'
import {
  DEFAULT_LOCALE,
  LOCALE_STORAGE_KEY,
  SUPPORTED_LOCALES,
  detectInitialLocale,
  findLocale,
} from '@/i18n/registry'

export const useLocaleStore = defineStore('locale', () => {
  const locale = ref<string>(i18n.global.locale.value)
  const supportedLocales = SUPPORTED_LOCALES
  const current = computed(() => findLocale(locale.value) ?? SUPPORTED_LOCALES[0])
  const elementLocale = computed(() => current.value.elementLocale)

  function apply(code: string) {
    const meta = findLocale(code) ?? findLocale(DEFAULT_LOCALE)
    if (!meta) return
    locale.value = meta.code
    setI18nLanguage(meta.code)
    document.documentElement.lang = meta.code
  }

  /** 用户显式切换语言：更新 i18n、Element Plus、html lang，并持久化。 */
  function setLocale(code: string, broadcast = true) {
    if (!findLocale(code)) return
    apply(code)
    try {
      localStorage.setItem(LOCALE_STORAGE_KEY, code)
    } catch {
      /* localStorage 不可用时忽略，仅本次会话生效 */
    }
    refreshDocumentTitle()
    if (broadcast) {
      broadcastDesktopMessage({ type: 'locale_changed', locale: code })
    }
  }

  /** 应用启动时初始化：显式选择 > 浏览器语言 > 默认语言。 */
  function initLocale() {
    apply(detectInitialLocale())
  }

  return { locale, current, supportedLocales, elementLocale, setLocale, initLocale }
})