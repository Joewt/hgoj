<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { Key, Link } from '@element-plus/icons-vue'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { desktopClientName, isDesktop, openExternalInDesktop } from '@/utils/desktop'
import { isPasskeySupported, isUserCancelledPasskeyError } from '@/utils/passkey'
import TurnstileWidget from '@/components/TurnstileWidget.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const passkeyLoading = ref(false)
const desktopMode = computed(() => isDesktop())
const passkeySupported = isPasskeySupported()
const showPasskeyLogin = computed(
  () => !desktopMode.value && Boolean(auth.site.passkey_active) && passkeySupported,
)
const deviceStarting = ref(false)
const deviceSession = ref<{
  deviceCode: string
  userCode: string
  verificationPath: string
  intervalSec: number
  remainingSec: number
} | null>(null)
let devicePollTimer: ReturnType<typeof setInterval> | null = null
let deviceCountdownTimer: ReturnType<typeof setInterval> | null = null

function stopDevicePolling() {
  if (devicePollTimer) {
    clearInterval(devicePollTimer)
    devicePollTimer = null
  }
  if (deviceCountdownTimer) {
    clearInterval(deviceCountdownTimer)
    deviceCountdownTimer = null
  }
}

function cancelDeviceLogin() {
  stopDevicePolling()
  deviceSession.value = null
}

async function reopenDeviceBrowser() {
  if (!deviceSession.value) return
  try {
    const opened = await openExternalInDesktop(deviceSession.value.verificationPath)
    if (!opened) {
      ElMessage.warning(t('auth.desktop.openBrowserFailed'))
    }
  } catch {
    ElMessage.warning(t('auth.desktop.openBrowserFailed'))
  }
}

async function pollDeviceToken() {
  const current = deviceSession.value
  if (!current) return
  try {
    const { data, error, response } = await api.POST('/api/v1/auth/device/token', {
      body: { device_code: current.deviceCode },
    })
    if (response.status === 202 || data?.status === 'authorization_pending') {
      return
    }
    if (response.status === 429) {
      return
    }
    if (response.status === 410 || response.status === 400 || error) {
      cancelDeviceLogin()
      ElMessage.warning(
        response.status === 410
          ? t('auth.desktop.expired')
          : extractApiError(error, 'auth.login.failed'),
      )
      return
    }
    if (data && data.status === 'approved') {
      cancelDeviceLogin()
      auth.applyDeviceLogin(data)
      ElMessage.success(t('auth.login.success'))
      if (data.user?.must_change_password) {
        router.push('/profile/security')
      } else {
        const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/problems'
        router.push(redirect)
      }
    }
  } catch {
    // Transient network blip during polling; keep waiting until expiry.
  }
}

async function startDesktopBrowserLogin() {
  cancelDeviceLogin()
  deviceStarting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/device/start', {
      body: { client_name: desktopClientName() },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.desktop.startFailed'))
    }
    deviceSession.value = {
      deviceCode: data.device_code,
      userCode: data.user_code,
      verificationPath: data.verification_path,
      intervalSec: Math.max(2, data.interval || 3),
      remainingSec: Math.max(60, data.expires_in || 600),
    }

    await reopenDeviceBrowser()

    deviceCountdownTimer = setInterval(() => {
      if (!deviceSession.value) return
      if (deviceSession.value.remainingSec <= 1) {
        cancelDeviceLogin()
        ElMessage.warning(t('auth.desktop.expired'))
      } else {
        deviceSession.value.remainingSec -= 1
      }
    }, 1000)

    devicePollTimer = setInterval(() => {
      void pollDeviceToken()
    }, deviceSession.value.intervalSec * 1000)
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.desktop.startFailed'))
  } finally {
    deviceStarting.value = false
  }
}
const captchaImg = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const form = reactive({
  identifier: '',
  password: '',
  captcha_id: '',
  captcha_code: '',
  turnstile_token: '',
})

const isImageCaptcha = computed(() => auth.captchaProvider === 'image')
const isTurnstile = computed(() => auth.captchaProvider === 'turnstile')
const turnstileSiteKey = computed(() => auth.site.turnstile_site_key ?? '')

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
    const res = await auth.login({
      identifier: form.identifier,
      password: form.password,
      captcha_id: isImageCaptcha.value ? form.captcha_id : undefined,
      captcha_code: isImageCaptcha.value ? form.captcha_code : undefined,
      turnstile_token: isTurnstile.value ? form.turnstile_token : undefined,
    })
    ElMessage.success(t('auth.login.success'))
    if (res.user?.must_change_password) {
      router.push('/profile/security')
    } else {
      const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/problems'
      router.push(redirect)
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.login.failed'))
    await resetHumanVerification()
  } finally {
    loading.value = false
  }
}

async function handlePasskeyLogin() {
  passkeyLoading.value = true
  try {
    const res = await auth.loginWithPasskey()
    ElMessage.success(t('auth.login.success'))
    if (res.user?.must_change_password) {
      router.push('/profile/security')
    } else {
      const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/problems'
      router.push(redirect)
    }
  } catch (e: unknown) {
    if (isUserCancelledPasskeyError(e)) {
      return
    }
    ElMessage.error(e instanceof Error ? e.message : t('auth.login.passkeyFailed'))
  } finally {
    passkeyLoading.value = false
  }
}

onMounted(async () => {
  if (!auth.initialized) await auth.fetchMe()
  await refreshCaptcha()
})

onBeforeUnmount(() => {
  stopDevicePolling()
})
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>{{ t('auth.login.title', { site: auth.site.name }) }}</h1>
      <p class="sub">{{ t('auth.login.subtitle') }}</p>

      <div v-if="desktopMode" class="desktop-auth-section">
        <template v-if="deviceSession">
          <div class="device-waiting-box">
            <p class="device-waiting-text">{{ t('auth.desktop.browserLoginWaiting') }}</p>
            <div class="device-user-code mono">{{ deviceSession.userCode }}</div>
            <p class="device-timer tabular-nums">
              {{ t('auth.desktop.browserLoginExpires', { seconds: deviceSession.remainingSec }) }}
            </p>
            <div class="device-actions">
              <el-button size="small" :icon="Link" @click="reopenDeviceBrowser">
                {{ t('auth.desktop.reopenBrowser') }}
              </el-button>
              <el-button size="small" text @click="cancelDeviceLogin">
                {{ t('auth.desktop.cancelLogin') }}
              </el-button>
            </div>
          </div>
        </template>
        <template v-else>
          <el-button
            type="primary"
            class="submit-btn"
            :icon="Link"
            :loading="deviceStarting"
            @click="startDesktopBrowserLogin"
          >
            {{ t('auth.desktop.browserLoginButton') }}
          </el-button>
          <p class="passkey-hint">{{ t('auth.desktop.browserLoginHint') }}</p>
        </template>

        <el-alert
          v-if="isTurnstile"
          :title="t('auth.desktop.turnstileBrowserHint')"
          type="info"
          :closable="false"
          show-icon
          class="desktop-turnstile-alert"
        />

        <div v-else class="passkey-divider desktop-divider">
          <span>{{ t('auth.desktop.passwordDivider') }}</span>
        </div>
      </div>

      <el-form v-if="!desktopMode || !isTurnstile" label-position="top" @submit.prevent="handleSubmit">
        <el-form-item :label="t('auth.login.identifier')">
          <el-input v-model="form.identifier" autocomplete="username" :placeholder="t('auth.login.identifierPlaceholder')" />
        </el-form-item>

        <el-form-item class="pwd-form-item" :label="t('auth.login.password')">
          <template #label>
            <div class="pwd-label-row">
              <span>{{ t('auth.login.password') }}</span>
              <router-link to="/forgot-password" class="forgot-link">
                {{ t('auth.login.forgotPassword') }}
              </router-link>
            </div>
          </template>
          <el-input
            v-model="form.password"
            type="password"
            show-password
            autocomplete="current-password"
            :placeholder="t('auth.login.passwordPlaceholder')"
          />
        </el-form-item>

        <el-form-item v-if="isImageCaptcha" :label="t('auth.login.captcha')">
          <div class="captcha-row">
            <el-input v-model="form.captcha_code" :placeholder="t('auth.login.captchaPlaceholder')" />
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
          <TurnstileWidget
            v-if="turnstileSiteKey"
            ref="turnstileRef"
            v-model="form.turnstile_token"
            :site-key="turnstileSiteKey"
            action="login"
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
          :type="desktopMode ? 'default' : 'primary'"
          native-type="submit"
          :loading="loading"
          :disabled="passkeyLoading || Boolean(deviceSession)"
          class="submit-btn"
        >
          {{ t('auth.login.submit') }}
        </el-button>
      </el-form>

      <p v-if="desktopMode && auth.site.passkey_active && !isTurnstile" class="passkey-hint">
        {{ t('auth.desktop.passkeyUnavailableHint') }}
      </p>

      <div v-if="showPasskeyLogin" class="passkey-section">
        <div class="passkey-divider">
          <span>{{ t('auth.login.orDivider') }}</span>
        </div>
        <el-button
          class="passkey-btn"
          :icon="Key"
          :loading="passkeyLoading"
          :disabled="loading"
          @click="handlePasskeyLogin"
        >
          {{ t('auth.login.passkeyButton') }}
        </el-button>
        <p class="passkey-hint">{{ t('auth.login.passkeyHint') }}</p>
      </div>

      <div v-if="auth.site.registration_enabled" class="auth-footer">
        <span>{{ t('auth.login.noAccount') }}</span>
        <router-link to="/register">{{ t('auth.login.registerNow') }}</router-link>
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

.passkey-section {
  margin-top: var(--space-4);
}

.passkey-divider {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}

.passkey-divider::before,
.passkey-divider::after {
  content: '';
  flex: 1;
  height: 1px;
  background: var(--border-default);
}

.passkey-btn {
  width: 100%;
}

.passkey-hint {
  margin: var(--space-2) 0 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  text-align: center;
  line-height: var(--lh-normal);
}

.desktop-auth-section {
  margin-bottom: var(--space-4);
}

.desktop-divider {
  margin-top: var(--space-4);
  margin-bottom: var(--space-2);
}

.desktop-turnstile-alert {
  margin-top: var(--space-4);
}

.device-waiting-box {
  padding: var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  text-align: center;
}

.device-waiting-text {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.device-user-code {
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  letter-spacing: 0.16em;
  color: var(--brand-primary);
  margin: var(--space-2) 0;
}

.device-timer {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}

.device-actions {
  display: flex;
  justify-content: center;
  gap: var(--space-2);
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

.pwd-form-item :deep(.el-form-item__label) {
  width: 100%;
}

.pwd-label-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
}

.forgot-link {
  font-size: var(--fs-xs);
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-medium);
}

.forgot-link:hover {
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
