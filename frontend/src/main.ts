import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { VueQueryPlugin } from '@tanstack/vue-query'
import ElementPlus from 'element-plus'
import 'element-plus/dist/index.css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import 'katex/dist/katex.min.css'
import '@/styles/theme.css'

import App from './App.vue'
import router from './router'
import { i18n } from '@/i18n'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { useThemeStore } from '@/stores/theme'
import { configureApiClient } from '@/api/client'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(router)
app.use(i18n)
app.use(VueQueryPlugin)
app.use(ElementPlus)

const authStore = useAuthStore(pinia)
useThemeStore(pinia).initTheme()
useLocaleStore(pinia).initLocale()
configureApiClient({
  getCsrfToken: () => authStore.csrfToken,
  onUnauthorized: () => {
    authStore.clearUser()
  },
})

app.mount('#app')