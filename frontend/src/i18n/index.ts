import { createI18n } from 'vue-i18n'
import { detectInitialLocale, FALLBACK_LOCALE } from './registry'
import zhCN from './locales/zh-CN'
import enUS from './locales/en-US'

/** 语言包集合，索引签名保证新增语言无需改动 i18n 实例类型。 */
const messages: Record<string, typeof zhCN> = {
  'zh-CN': zhCN,
  'en-US': enUS,
}

export const i18n = createI18n({
  legacy: false,
  globalInjection: true,
  locale: detectInitialLocale(),
  fallbackLocale: FALLBACK_LOCALE,
  messages,
  missingWarn: import.meta.env.DEV,
  fallbackWarn: import.meta.env.DEV,
})

/** 切换 vue-i18n 当前语言（不负责持久化与 Element Plus，见 stores/locale.ts）。 */
export function setI18nLanguage(code: string) {
  i18n.global.locale.value = code
}

export type { LocaleMeta } from './registry'
export {
  DEFAULT_LOCALE,
  FALLBACK_LOCALE,
  LOCALE_STORAGE_KEY,
  SUPPORTED_LOCALES,
  detectInitialLocale,
  findLocale,
  getStoredLocale,
  isSupportedLocale,
  matchLocale,
} from './registry'