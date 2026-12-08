<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { isDesktop, openExternalInDesktop } from '@/utils/desktop'
import TurnstileWidget from '@/components/TurnstileWidget.vue'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const captchaImg = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const form = reactive({
  username: '',
  email: '',
  nickname: '',
  school: '',
  password: '',
  captcha_id: '',
  captcha_code: '',
  turnstile_token: '',
})

const desktopMode = computed(() => isDesktop())
const isImageCaptcha = computed(() => auth.captchaProvider === 'image')
const isTurnstile = computed(() => auth.captchaProvider === 'turnstile')
const turnstileSiteKey = computed(() => auth.site.turnstile_site_key ?? '')

async function openRegisterInBrowser() {
  try {
    await openExternalInDesktop('/register')
  } catch {
    ElMessage.warning(t('auth.desktop.openBrowserFailed'))
  }
}

async function refreshCaptcha() {
  if (!isImageCaptcha.value) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    form.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    form.captcha_code = ''
  }
}

async function resetHumanVerification() {
  if (isImageCaptcha.value) {
    await refreshCaptcha()
  } else if (isTurnstile.value) {
    form.turnstile_token = ''
    turnstileRef.value?.reset()
  }
}

async function handleSubmit() {
  if (isTurnstile.value && !form.turnstile_token) {
    ElMessage.warning(t('auth.turnstile.required'))
    return
  }
  loading.value = true
  try {
    await auth.register({
      username: form.username,
      email: form.email,
      nickname: form.nickname || form.username,
      school: form.school || undefined,
      password: form.password,
      captcha_id: isImageCaptcha.value ? form.captcha_id : undefined,
      captcha_code: isImageCaptcha.value ? form.captcha_code : undefined,
      turnstile_token: isTurnstile.value ? form.turnstile_token : undefined,
    })
    ElMessage.success(t('auth.register.success'))
    router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.register.failed'))
    await resetHumanVerification()
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  if (!auth.initialized) await auth.fetchMe()
  await refreshCaptcha()
})
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>{{ t('auth.register.title') }}</h1>
      <p class="sub">{{ t('auth.register.subtitle', { site: auth.site.name }) }}</p>

      <el-alert
        v-if="auth.initialized && !auth.site.registration_enabled"
        :title="t('auth.register.closed')"
        type="warning"
        :closable="false"
        show-icon
      />

      <el-form v-else label-position="top" @submit.prevent="handleSubmit">
        <el-form-item :label="t('auth.register.username')">
          <el-input
            v-model="form.username"
            autocomplete="username"
            :placeholder="t('auth.register.usernamePlaceholder')"
          />
        </el-form-item>

        <el-form-item :label="t('auth.register.email')">
          <el-input
            v-model="form.email"
            autocomplete="email"
            :placeholder="t('auth.register.emailPlaceholder')"
          />
        </el-form-item>

        <el-form-item :label="t('auth.register.nickname')">
          <el-input v-model="form.nickname" :placeholder="t('auth.register.nicknamePlaceholder')" />
        </el-form-item>

        <el-form-item :label="t('auth.register.school')">
          <el-input v-model="form.school" :placeholder="t('auth.register.schoolPlaceholder')" />
        </el-form-item>

        <el-form-item :label="t('auth.register.password')">
          <el-input
            v-model="form.password"
            type="password"
            show-password
            autocomplete="new-password"
            :placeholder="t('auth.register.passwordPlaceholder')"
          />
        </el-form-item>

        <el-form-item v-if="isImageCaptcha" :label="t('auth.register.captcha')">
          <div class="captcha-row">
            <el-input v-model="form.captcha_code" :placeholder="t('auth.register.captchaPlaceholder')" />
            <img
              v-if="captchaImg"
              :src="captchaImg"
              alt="captcha"
              class="captcha-img"
              :title="t('auth.login.captchaRefresh')"
              @click="refreshCaptcha"
            />
          </div>
        </el-form-item>

        <el-form-item v-else-if="isTurnstile" :label="t('auth.turnstile.label')">
          <div v-if="desktopMode" class="desktop-browser-guide">
            <el-alert
              :title="t('auth.desktop.turnstileBrowserHint')"
              type="info"
              :closable="false"
              show-icon
            />
            <el-button type="primary" plain class="desktop-guide-btn" @click="openRegisterInBrowser">
              {{ t('auth.desktop.openInBrowserButton') }}
            </el-button>
          </div>
          <TurnstileWidget
            v-else-if="turnstileSiteKey"
            ref="turnstileRef"
            v-model="form.turnstile_token"
            :site-key="turnstileSiteKey"
            action="register"
          />
          <el-alert
            v-else
            :title="t('auth.turnstile.notConfigured')"
            type="warning"
            :closable="false"
            show-icon
          />
        </el-form-item>

        <el-button
          type="primary"
          native-type="submit"
          :loading="loading"
          :disabled="desktopMode && isTurnstile"
          class="submit-btn"
        >
          {{ t('auth.register.submit') }}
        </el-button>
      </el-form>

      <div class="auth-footer">
        <span>{{ t('auth.register.haveAccount') }}</span>
        <router-link to="/login">{{ t('auth.register.loginNow') }}</router-link>
      </div>
    </div>
  </div>
</template>

<style scoped>
.auth-wrap {
  position: relative;
  min-height: calc(100vh - var(--nav-height));
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-6);
}

.auth-card {
  width: 100%;
  max-width: 420px;
  padding: var(--space-8);
}

.auth-card h1 {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}

.sub {
  margin: var(--space-1) 0 var(--space-5);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.captcha-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
}

.captcha-img {
  display: block;
  height: 32px;
  flex-shrink: 0;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  cursor: pointer;
}

.submit-btn {
  width: 100%;
  margin-top: var(--space-2);
}

.desktop-browser-guide {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 100%;
}

.desktop-guide-btn {
  align-self: flex-start;
}

.auth-footer {
  display: flex;
  justify-content: center;
  align-items: center;
  gap: var(--space-1);
  margin-top: var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.auth-footer a {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-medium);
}

.auth-footer a:hover {
  text-decoration: underline;
}

@media (max-width: 639.98px) {
  .auth-wrap {
    padding: var(--space-4);
  }
  .auth-card {
    padding: var(--space-5);
  }
}
</style>
