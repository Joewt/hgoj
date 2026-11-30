import { i18n } from '@/i18n'

function toDate(value?: string | number | Date | null): Date | null {
  if (value === null || value === undefined || value === '') return null
  const date = value instanceof Date ? value : new Date(value)
  return Number.isNaN(date.getTime()) ? null : date
}

function currentLocale(): string {
  return i18n.global.locale.value
}

/** 按当前语言格式化日期时间，空值返回占位符。 */
export function formatDateTime(value?: string | number | Date | null, withSeconds = true): string {
  const date = toDate(value)
  if (!date) return '—'
  const options: Intl.DateTimeFormatOptions = {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  }
  if (withSeconds) options.second = '2-digit'
  return new Intl.DateTimeFormat(currentLocale(), options).format(date)
}

/** 按当前语言格式化日期（不含时间）。 */
export function formatDate(value?: string | number | Date | null): string {
  const date = toDate(value)
  if (!date) return '—'
  return new Intl.DateTimeFormat(currentLocale(), {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).format(date)
}

/** 按当前语言格式化数字（千分位）。 */
export function formatNumber(value?: number | null): string {
  if (value === null || value === undefined || Number.isNaN(value)) return '—'
  return new Intl.NumberFormat(currentLocale()).format(value)
}

/** 相对时间（分钟 / 小时 / 天），用于公告与提交列表。 */
export function formatRelativeTime(value?: string | number | Date | null): string {
  const date = toDate(value)
  if (!date) return '—'
  const diffMs = Date.now() - date.getTime()
  const minutes = Math.floor(diffMs / 60000)
  if (minutes < 1) return i18n.global.t('common.time.justNow')
  if (minutes < 60) return i18n.global.t('common.time.minutesAgo', { count: minutes })
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return i18n.global.t('common.time.hoursAgo', { count: hours })
  const days = Math.floor(hours / 24)
  if (days < 30) return i18n.global.t('common.time.daysAgo', { count: days })
  return formatDate(date)
}