<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { useAuthStore } from '@/stores/auth'
import { useThemeStore } from '@/stores/theme'
import { useLocaleStore } from '@/stores/locale'
import { fatalError } from '@/utils/appFatal'
import { navigationPending } from '@/utils/navigationProgress'

const { t } = useI18n()
const localeStore = useLocaleStore()
const authStore = useAuthStore()
const themeStore = useThemeStore()
const router = useRouter()

// Apply the site default theme when auth bootstrap / admin saves update it. Wait for the site
// response so the cached theme used by the first paint is not briefly replaced by the store
// default; explicit user choices are protected inside the store.
watch(
  [() => authStore.initialized, () => authStore.bootstrapFailed, () => authStore.site.default_theme],
  ([ready, failed, id]) => {
    if (ready && !failed && id) themeStore.applySiteDefault(id)
  },
  { immediate: true },
)

/**
 * 首次导航完成前展示占位界面。
 *
 * 初始导航需要等待 /auth/me（弱网下可能数秒），期间 router-view 没有任何内容，
 * 浏览器会呈现纯白页面；占位界面让「加载中」对用户可见。
 */
const booted = ref(false)
router
  .isReady()
  .then(() => {
    booted.value = true
  })
  .catch(() => {
    // 首次导航失败时由 router.onError 统一兜底展示错误页
    booted.value = true
  })

function reloadPage() {
  window.location.reload()
}
</script>

<template>
  <el-config-provider :locale="localeStore.elementLocale">
    <div v-if="navigationPending" class="nav-progress" aria-hidden="true">
      <div class="nav-progress__bar" />
    </div>

    <div v-if="fatalError" class="fatal-screen">
      <div class="surface-card fatal-card">
        <h1>{{ t('ui.crash.title') }}</h1>
        <p>{{ t('ui.crash.desc') }}</p>
        <el-button type="primary" @click="reloadPage">{{ t('ui.crash.reload') }}</el-button>
      </div>
    </div>

    <div v-else-if="!booted" class="boot-screen">
      <div class="boot-spinner" aria-hidden="true" />
      <p>{{ t('ui.boot.loading') }}</p>
    </div>

    <router-view v-else />
  </el-config-provider>
</template>

<style scoped>
/* 顶部导航进度条：弱网下点击导航即刻给出反馈，避免「点了没反应」 */
.nav-progress {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  z-index: var(--z-toast);
  overflow: hidden;
  pointer-events: none;
}

.nav-progress__bar {
  width: 40%;
  height: 100%;
  background: var(--brand-primary);
  border-radius: var(--radius-pill);
  animation: nav-progress-slide 1s var(--ease-standard) infinite;
}

@keyframes nav-progress-slide {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(250%);
  }
}

.boot-screen {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  background: var(--bg-canvas);
  color: var(--text-secondary);
  font-size: var(--fs-sm);
}

.boot-spinner {
  width: 28px;
  height: 28px;
  border: 2px solid var(--border-default);
  border-top-color: var(--brand-primary);
  border-radius: 50%;
  animation: boot-spin 0.8s linear infinite;
}

@keyframes boot-spin {
  to {
    transform: rotate(360deg);
  }
}

.fatal-screen {
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-6);
  background: var(--bg-canvas);
}

.fatal-card {
  width: 100%;
  max-width: 420px;
  padding: var(--space-8);
  text-align: center;
}

.fatal-card h1 {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.fatal-card p {
  margin: 0 0 var(--space-5);
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  color: var(--text-secondary);
}
</style>
