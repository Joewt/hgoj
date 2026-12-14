import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { VueQueryPlugin } from '@tanstack/vue-query'
import { ElLoading } from 'element-plus'
import 'element-plus/theme-chalk/base.css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import 'element-plus/theme-chalk/el-message.css'
import 'element-plus/theme-chalk/el-message-box.css'
import 'element-plus/theme-chalk/el-loading.css'
import '@/styles/theme.css'

import App from './App.vue'
import router from './router'
import { i18n } from '@/i18n'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { useThemeStore } from '@/stores/theme'
import { configureApiClient } from '@/api/client'
import { autoReloadOnce, markFatalError } from '@/utils/appFatal'

// The neutral first-paint canvas in index.html must not outrank theme tokens. Removing it after
// the stylesheet imports above have been evaluated lets `--bg-canvas` drive every theme/mode.
document.getElementById('boot-theme-style')?.remove()

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(router)
app.use(i18n)
app.use(VueQueryPlugin)
app.use(ElLoading)

const authStore = useAuthStore(pinia)
useThemeStore(pinia).initTheme()
useLocaleStore(pinia).initLocale()
configureApiClient({
  getCsrfToken: () => authStore.csrfToken,
  onUnauthorized: () => {
    authStore.clearUser()
  },
  // 会话被删除（重置密码、多端退出）后 CSRF 会失效，静默重建会话避免用户被迫手动刷新
  onSessionStale: () => {
    void authStore.fetchMe()
  },
})

// 兜底日志：组件渲染/生命周期异常不应让页面悄无声息地空白
app.config.errorHandler = (err, _instance, info) => {
  console.error('[hgoj] unhandled vue error', info, err)
}

// Vite 预加载 chunk/CSS 失败（发布后旧缓存、弱网）时自动拉取最新资源，避免白屏
window.addEventListener('vite:preloadError', (event: Event) => {
  event.preventDefault()
  if (autoReloadOnce()) return
  markFatalError()
})

app.mount('#app')
