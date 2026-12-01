<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useLocaleStore } from '@/stores/locale'
import { useThemeStore } from '@/stores/theme'

interface TurnstileRenderOptions {
  sitekey: string
  action?: string
  theme?: 'light' | 'dark' | 'auto'
  language?: string
  size?: 'normal' | 'flexible' | 'compact'
  callback?: (token: string) => void
  'expired-callback'?: () => void
  'timeout-callback'?: () => void
  'error-callback'?: (errorCode?: string) => void
}

interface TurnstileApi {
  render: (container: HTMLElement, options: TurnstileRenderOptions) => string
  reset: (widgetId?: string) => void
  remove: (widgetId?: string) => void
}

declare global {
  interface Window {
    turnstile?: TurnstileApi
  }
}

const TURNSTILE_SCRIPT_ID = 'cf-turnstile-api-script'
const TURNSTILE_SCRIPT_SRC = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit'

let scriptPromise: Promise<TurnstileApi> | null = null

function loadTurnstileScript(): Promise<TurnstileApi> {
  if (typeof window === 'undefined') {
    return Promise.reject(new Error('Turnstile requires browser environment'))
  }
  if (window.turnstile) {
    return Promise.resolve(window.turnstile)
  }
  if (scriptPromise) {
    return scriptPromise
  }

  scriptPromise = new Promise<TurnstileApi>((resolve, reject) => {
    const finish = () => {
      if (window.turnstile) {
        resolve(window.turnstile)
      } else {
        scriptPromise = null
        reject(new Error('Turnstile API unavailable after script load'))
      }
    }
    const fail = () => {
      scriptPromise = null
      reject(new Error('Failed to load Turnstile script'))
    }

    const existing = document.getElementById(TURNSTILE_SCRIPT_ID) as HTMLScriptElement | null
    if (existing) {
      if (window.turnstile) {
        resolve(window.turnstile)
        return
      }
      existing.addEventListener('load', finish, { once: true })
      existing.addEventListener('error', fail, { once: true })
      return
    }

    const script = document.createElement('script')
    script.id = TURNSTILE_SCRIPT_ID
    script.src = TURNSTILE_SCRIPT_SRC
    script.async = true
    script.defer = true
    script.addEventListener('load', finish, { once: true })
    script.addEventListener('error', fail, { once: true })
    document.head.appendChild(script)
  })

  return scriptPromise
}

const props = defineProps<{
  siteKey: string
  action: 'login' | 'register' | 'email_code'
  modelValue?: string
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', token: string): void
  (e: 'verified', token: string): void
  (e: 'expired'): void
  (e: 'error', code?: string): void
}>()

const { t } = useI18n()
const themeStore = useThemeStore()
const localeStore = useLocaleStore()

const containerRef = ref<HTMLElement | null>(null)
const widgetId = ref<string | null>(null)
const loading = ref(false)
const loadError = ref(false)
let unmounted = false
let renderSeq = 0

const turnstileTheme = computed<'light' | 'dark'>(() => (themeStore.isDark ? 'dark' : 'light'))
const turnstileLanguage = computed(() => {
  const loc = localeStore.locale.toLowerCase()
  if (loc.startsWith('zh')) return 'zh-cn'
  if (loc.startsWith('en')) return 'en'
  return 'auto'
})

function cleanupWidget() {
  if (widgetId.value && window.turnstile) {
    try {
      window.turnstile.remove(widgetId.value)
    } catch {
      // Ignore cleanup errors if DOM already detached
    }
  }
  widgetId.value = null
  if (containerRef.value) {
    containerRef.value.innerHTML = ''
  }
}

async function mountWidget() {
  const seq = ++renderSeq
  emit('update:modelValue', '')
  cleanupWidget()

  if (!props.siteKey || !containerRef.value) {
    return
  }

  loading.value = true
  loadError.value = false
  try {
    const api = await loadTurnstileScript()
    if (unmounted || seq !== renderSeq || !containerRef.value) return

    widgetId.value = api.render(containerRef.value, {
      sitekey: props.siteKey,
      action: props.action,
      theme: turnstileTheme.value,
      language: turnstileLanguage.value,
      size: 'flexible',
      callback: (token: string) => {
        if (unmounted || seq !== renderSeq) return
        emit('update:modelValue', token)
        emit('verified', token)
      },
      'expired-callback': () => {
        if (unmounted || seq !== renderSeq) return
        emit('update:modelValue', '')
        emit('expired')
      },
      'timeout-callback': () => {
        if (unmounted || seq !== renderSeq) return
        emit('update:modelValue', '')
        emit('expired')
      },
      'error-callback': (code?: string) => {
        if (unmounted || seq !== renderSeq) return
        emit('update:modelValue', '')
        emit('error', code)
      },
    })
  } catch {
    if (!unmounted && seq === renderSeq) {
      loadError.value = true
      emit('update:modelValue', '')
      emit('error')
    }
  } finally {
    if (!unmounted && seq === renderSeq) {
      loading.value = false
    }
  }
}

function reset() {
  emit('update:modelValue', '')
  if (loadError.value || !widgetId.value || !window.turnstile) {
    void mountWidget()
    return
  }
  try {
    window.turnstile.reset(widgetId.value)
  } catch {
    void mountWidget()
  }
}

defineExpose({ reset })

watch(
  [() => props.siteKey, () => props.action, turnstileTheme, turnstileLanguage],
  () => {
    void mountWidget()
  },
)

onMounted(() => {
  void mountWidget()
})

onBeforeUnmount(() => {
  unmounted = true
  cleanupWidget()
})
</script>

<template>
  <div class="turnstile-wrap">
    <div v-if="loadError" class="turnstile-error">
      <span>{{ t('auth.turnstile.loadFailed') }}</span>
      <el-button link type="primary" size="small" @click="mountWidget">
        {{ t('auth.turnstile.retry') }}
      </el-button>
    </div>
    <div v-else ref="containerRef" class="turnstile-slot" />
    <div v-if="loading && !loadError" class="turnstile-loading">
      {{ t('auth.turnstile.loading') }}
    </div>
  </div>
</template>

<style scoped>
.turnstile-wrap {
  width: 100%;
}

.turnstile-slot {
  width: 100%;
  min-height: 65px;
}

.turnstile-loading {
  margin-top: 4px;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.turnstile-error {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
