import type { Language } from 'element-plus/es/locale'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import en from 'element-plus/es/locale/lang/en'

export interface LocaleMeta {
  /** BCP 47 语言标签，如 zh-CN / en-US */
  code: string
  /** 语言自称，用于切换菜单展示（不随当前语言变化） */
  label: string
  /** 导航栏窄标签（中 / EN） */
  short: string
  /** Element Plus 内置组件文案语言包 */
  elementLocale: Language
}

/** 语言注册表：新增语言在此追加一项，并在 locales/<code>/ 下提供同构语言包即可。 */
export const SUPPORTED_LOCALES: LocaleMeta[] = [
  { code: 'zh-CN', label: '简体中文', short: '中', elementLocale: zhCn },
  { code: 'en-US', label: 'English', short: 'EN', elementLocale: en },
]

export const DEFAULT_LOCALE = 'zh-CN'
export const FALLBACK_LOCALE = 'zh-CN'
export const LOCALE_STORAGE_KEY = 'hgoj_locale'

export function isSupportedLocale(code?: string | null): boolean {
  if (!code) return false
  return SUPPORTED_LOCALES.some((locale) => locale.code.toLowerCase() === code.toLowerCase())
}

export function findLocale(code?: string | null): LocaleMeta | undefined {
  if (!code) return undefined
  return SUPPORTED_LOCALES.find((locale) => locale.code.toLowerCase() === code.toLowerCase())
}

/** 将浏览器语言标签（如 en-GB、zh-TW、ja-JP）匹配到受支持的语言，未匹配返回 null。 */
export function matchLocale(input?: string | null): string | null {
  if (!input) return null
  const exact = findLocale(input)
  if (exact) return exact.code
  const primary = input.toLowerCase().split(/[-_]/)[0]
  if (!primary) return null
  const byPrimary = SUPPORTED_LOCALES.find(
    (locale) => locale.code.toLowerCase().split('-')[0] === primary,
  )
  return byPrimary?.code ?? null
}

export function getStoredLocale(): string | null {
  try {
    const saved = localStorage.getItem(LOCALE_STORAGE_KEY)
    return saved && isSupportedLocale(saved) ? saved : null
  } catch {
    return null
  }
}

export function getBrowserLocales(): string[] {
  if (typeof navigator === 'undefined') return []
  const languages = Array.isArray(navigator.languages) && navigator.languages.length > 0
    ? [...navigator.languages]
    : []
  if (navigator.language) languages.push(navigator.language)
  return languages
}

/** 首次进入时的语言：显式选择 > 浏览器语言 > 默认语言。 */
export function detectInitialLocale(): string {
  const stored = getStoredLocale()
  if (stored) return stored
  for (const candidate of getBrowserLocales()) {
    const matched = matchLocale(candidate)
    if (matched) return matched
  }
  return DEFAULT_LOCALE
}