<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { isDesktop, openExternalInDesktop } from '@/utils/desktop'
import TurnstileWidget from '@/components/TurnstileWidget.vue'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const localeStore = useLocaleStore()

const loading = ref(false)
const sendingCode = ref(false)
const cooldown = ref(0)
let cooldownTimer: ReturnType<typeof setInterval> | null = null

const captchaImg = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const form = reactive({
  email: '',
  captcha_id: '',
  captcha_code: '',
  turnstile_token: '',
  code: '',
  new_password: '',
  confirm_password: '',
})

const desktopMode = computed(() => isDesktop())
const isImageCaptcha = computed(() => auth.captchaProvider === 'image')
const isTurnstile = computed(() => auth.captchaProvider === 'turnstile')
const turnstileSiteKey = computed(() => auth.site.turnstile_site_key ?? '')
const sendCodeDisabled = computed(
  () => cooldown.value > 0 || (isTurnstile.value && (desktopMode.value || !form.turnstile_token)),
)

async function openForgotInBrowser() {
  try {
    await openExternalInDesktop('/forgot-password')
  } catch {
    ElMessage.warning(t('auth.desktop.openBrowserFailed'))
  }
}

function startCooldown(seconds: number) {
  cooldown.value = seconds
  if (cooldownTimer) clearInterval(cooldownTimer)
  cooldownTimer = setInterval(() => {
    if (cooldown.value <= 1) {
      cooldown.value = 0
      if (cooldownTimer) {
        clearInterval(cooldownTimer)
        cooldownTimer = null
      }
    } else {
      cooldown.value -= 1
    }
  }, 1000)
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

async function handleSendCode() {
  const email = form.email.trim()
  if (!email || !email.includes('@')) {
    ElMessage.warning(t('auth.forgotPassword.emailRequired'))
    return
  }
  if (isImageCaptcha.value && !form.captcha_code.trim()) {
    ElMessage.warning(t('auth.forgotPassword.captchaRequiredFirst'))
    return
  }
  if (isTurnstile.value && !form.turnstile_token) {
    ElMessage.warning(t('auth.forgotPassword.turnstileRequiredFirst'))
    return
  }

  sendingCode.value = true
  try {
    if (!auth.csrfToken) await auth.fetchMe()
    const { data, error } = await api.POST('/api/v1/auth/email-code', {
      body: {
        email,
        purpose: 'reset_password',
        captcha_id: isImageCaptcha.value ? form.captcha_id : undefined,
        captcha_code: isImageCaptcha.value ? form.captcha_code : undefined,
        turnstile_token: isTurnstile.value ? form.turnstile_token : undefined,
        locale: localeStore.locale,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.forgotPassword.sendFailed'))
    }
    ElMessage.success(t('auth.forgotPassword.codeSent'))
    startCooldown(data.cooldown_seconds || 60)
    await resetHumanVerification()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.forgotPassword.sendFailed'))
    await resetHumanVerification()
  } finally {
    sendingCode.value = false
  }
}

async function handleSubmit() {
  const email = form.email.trim()
  if (!email || !email.includes('@')) {
    ElMessage.warning(t('auth.forgotPassword.emailRequired'))
    return
  }
  if (!form.code.trim()) {
    ElMessage.warning(t('auth.forgotPassword.codeRequired'))
    return
  }
  if (form.new_password.length < 8) {
    ElMessage.warning(t('auth.forgotPassword.passwordTooShort'))
    return
  }
  if (form.new_password !== form.confirm_password) {
    ElMessage.warning(t('auth.changePassword.mismatch'))
    return
  }

  loading.value = true
  let resetOk = false
  try {
    if (!auth.csrfToken) await auth.fetchMe()
    const { data, error } = await api.POST('/api/v1/auth/password-reset', {
      body: {
        email,
        code: form.code.trim(),
        new_password: form.new_password,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.forgotPassword.failed'))
    }
    resetOk = true
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.forgotPassword.failed'))
  } finally {
    loading.value = false
  }

  if (!resetOk) return

  ElMessage.success(t('auth.forgotPassword.success'))
  // 后端已删除该账号的全部会话：先重建匿名会话与 CSRF 令牌，再跳转登录页，
  // 否则登录页首次提交会因旧 CSRF 失效而报「页面已过期，请刷新后重试」。
  await auth.fetchMe()
  // 用 replace 跳转：避免用户点「返回」又回到已失效的找回密码表单
  await router.replace('/login').catch(() => undefined)
}

onMounted(async () => {
  if (!auth.initialized) await auth.fetchMe()
  await refreshCaptcha()
})

onBeforeUnmount(() => {
  if (cooldownTimer) {
    clearInterval(cooldownTimer)
    cooldownTimer = null
  }
})
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>{{ t('auth.forgotPassword.title') }}</h1>
      <p class="sub">{{ t('auth.forgotPassword.subtitle') }}</p>

      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item :label="t('auth.forgotPassword.email')">
          <el-input
            v-model="form.email"
            autocomplete="email"
            :placeholder="t('auth.forgotPassword.emailPlaceholder')"
          />
          <div class="field-hint">{{ t('auth.forgotPassword.verifiedOnlyHint') }}</div>
        </el-form-item>

        <el-form-item v-if="isImageCaptcha" :label="t('auth.login.captcha')">
          <div class="captcha-row">
            <el-input
              v-model="form.captcha_code"
              :placeholder="t('auth.login.captchaPlaceholder')"
            />
            <img
              v-if="captchaImg"
              :src="captchaImg"
              alt="captcha"
              class="captcha-img"
              :title="t('auth.login.captchaRefresh')"
              @click="refreshCaptcha"
            />
          </div>
          <div class="field-hint">{{ t('auth.forgotPassword.captchaBeforeEmailHint') }}</div>
        </el-form-item>

        <el-form-item v-else-if="isTurnstile" :label="t('auth.turnstile.label')">
          <div v-if="desktopMode" class="desktop-browser-guide">
            <el-alert
              :title="t('auth.desktop.turnstileBrowserHint')"
              type="info"
              :closable="false"
              show-icon
            />
            <el-button type="primary" plain class="desktop-guide-btn" @click="openForgotInBrowser">
              {{ t('auth.desktop.openInBrowserButton') }}
            </el-button>
          </div>
          <TurnstileWidget
            v-else-if="turnstileSiteKey"
            ref="turnstileRef"
            v-model="form.turnstile_token"
            :site-key="turnstileSiteKey"
            action="email_code"
          />
          <el-alert
            v-else
            :title="t('auth.turnstile.notConfigured')"
            type="warning"
            :closable="false"
            show-icon
          />
          <div v-if="!desktopMode" class="field-hint">{{ t('auth.forgotPassword.turnstileBeforeEmailHint') }}</div>
        </el-form-item>

        <el-form-item :label="t('auth.forgotPassword.code')">
          <div class="code-row">
            <el-input
              v-model="form.code"
              maxlength="6"
              :placeholder="t('auth.forgotPassword.codePlaceholder')"
            />
            <el-button
              :loading="sendingCode"
              :disabled="sendCodeDisabled"
              @click="handleSendCode"
            >
              {{
                cooldown > 0
                  ? t('auth.forgotPassword.resendCountdown', { seconds: cooldown })
                  : t('auth.forgotPassword.sendCode')
              }}
            </el-button>
          </div>
        </el-form-item>

        <el-form-item :label="t('auth.changePassword.newPassword')">
          <el-input
            v-model="form.new_password"
            type="password"
            show-password
            autocomplete="new-password"
            :placeholder="t('auth.register.passwordPlaceholder')"
          />
        </el-form-item>

        <el-form-item :label="t('auth.changePassword.confirm')">
          <el-input
            v-model="form.confirm_password"
            type="password"
            show-password
            autocomplete="new-password"
            :placeholder="t('auth.forgotPassword.confirmPlaceholder')"
          />
        </el-form-item>

        <el-button type="primary" native-type="submit" :loading="loading" class="submit-btn">
          {{ t('auth.forgotPassword.submit') }}
        </el-button>
      </el-form>

      <div class="auth-footer">
        <router-link to="/login">{{ t('auth.forgotPassword.backToLogin') }}</router-link>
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

.captcha-row,
.code-row {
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

.field-hint {
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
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
  margin-top: var(--space-4);
  text-align: center;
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
