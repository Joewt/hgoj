import { i18n } from '@/i18n'
import { useAuthStore } from '@/stores/auth'

let currentTitleKey: string | undefined
let currentParentTitleKey: string | undefined

/** 路由切换时记录页面标题键（以及嵌套路由的父级标题键），语言切换后可据此刷新 document.title。 */
export function setTitleKey(key?: string, parentKey?: string) {
  currentTitleKey = key
  currentParentTitleKey = parentKey
}

export function refreshDocumentTitle() {
  const auth = useAuthStore()
  const siteName = auth.site?.name || i18n.global.t('common.appName')
  const own = currentTitleKey && i18n.global.te(currentTitleKey) ? i18n.global.t(currentTitleKey) : ''
  const parent =
    currentParentTitleKey && i18n.global.te(currentParentTitleKey) ? i18n.global.t(currentParentTitleKey) : ''
  const pageTitle = own && parent ? `${own} - ${parent}` : own || parent
  document.title = pageTitle
    ? i18n.global.t('common.meta.titleTemplate', { page: pageTitle, site: siteName })
    : siteName
}