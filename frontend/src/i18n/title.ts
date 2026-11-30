import { i18n } from '@/i18n'
import { useAuthStore } from '@/stores/auth'

let currentTitleKey: string | undefined

/** 路由切换时记录页面标题键，语言切换后可据此刷新 document.title。 */
export function setTitleKey(key?: string) {
  currentTitleKey = key
}

export function refreshDocumentTitle() {
  const auth = useAuthStore()
  const siteName = auth.site?.name || i18n.global.t('common.appName')
  const pageTitle =
    currentTitleKey && i18n.global.te(currentTitleKey) ? i18n.global.t(currentTitleKey) : ''
  document.title = pageTitle
    ? i18n.global.t('common.meta.titleTemplate', { page: pageTitle, site: siteName })
    : siteName
}