<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, type FormInstance, type FormRules } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { maskEmail } from '@/utils/avatar'
import { isDesktop, openExternalInDesktop } from '@/utils/desktop'
import TurnstileWidget from '@/components/TurnstileWidget.vue'
import SectionHeader from '../SectionHeader.vue'
import PasskeyManager from './PasskeyManager.vue'
import ActiveSessionsCard from './ActiveSessionsCard.vue'
import ChangeEmailDialog from './ChangeEmailDialog.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const localeStore = useLocaleStore()

const formRef = ref<FormInstance>()
const loading = ref(false)
const form = reactive({ old_password: '', new_password: '', confirm_password: '' })

const rules = computed<FormRules>(() => ({
  old_password: [{ required: true, message: t('auth.changePassword.current'), trigger: 'blur' }],
  new_password: [{ required: true, min: 8, message: t('auth.changePassword.newPassword'), trigger: 'blur' }],
  confirm_password: [
    {
      validator: (_rule, value: string, cb: (err?: Error) => void) =>
        value === form.new_password ? cb() : cb(new Error(t('auth.changePassword.mismatch'))),
      trigger: 'blur',
    },
  ],
}))

const maskedEmail = computed(() => maskEmail(auth.user?.email ?? ''))
const changeEmailVisible = ref(false)
const sessionsCardRef = ref<InstanceType<typeof ActiveSessionsCard> | null>(null)

function handleEmailChanged() {
  void sessionsCardRef.value?.fetchSessions()
}

// Email verification state
const desktopMode = computed(() => isDesktop())
const isImageCaptcha = computed(() => auth.captchaProvider === 'image')
const isTurnstile = computed(() => auth.captchaProvider === 'turnstile')
const turnstileSiteKey = computed(() => auth.site.turnstile_site_key ?? '')

async function openSecurityInBrowser() {
  try {
    await openExternalInDesktop('/profile/security')
  } catch {
    ElMessage.warning(t('auth.desktop.openBrowserFailed'))
  }
}
const captchaImg = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const sendingCode = ref(false)
const verifyingEmail = ref(false)
const cooldown = ref(0)
let cooldownTimer: ReturnType<typeof setInterval> | null = null

const verifyForm = reactive({
  code: '',
  captcha_id: '',
  captcha_code: '',
  turnstile_token: '',
})

const sendCodeDisabled = computed(
  () => cooldown.value > 0 || (isTurnstile.value && (desktopMode.value || !verifyForm.turnstile_token)),
)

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
  if (!isImageCaptcha.value || auth.user?.email_verified) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    verifyForm.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    verifyForm.captcha_code = ''
  }
}

async function resetHumanVerification() {
  if (isImageCaptcha.value) {
    await refreshCaptcha()
  } else if (isTurnstile.value) {
    verifyForm.turnstile_token = ''
    turnstileRef.value?.reset()
  }
}

async function handleSendEmailCode() {
  if (isImageCaptcha.value && !verifyForm.captcha_code.trim()) {
    ElMessage.warning(t('profile.security.captchaRequiredFirst'))
    return
  }
  if (isTurnstile.value && !verifyForm.turnstile_token) {
    ElMessage.warning(t('profile.security.turnstileRequiredFirst'))
    return
  }
  sendingCode.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/email-code', {
      body: {
        purpose: 'verify_email',
        captcha_id: isImageCaptcha.value ? verifyForm.captcha_id : undefined,
        captcha_code: isImageCaptcha.value ? verifyForm.captcha_code : undefined,
        turnstile_token: isTurnstile.value ? verifyForm.turnstile_token : undefined,
        locale: localeStore.locale,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.sendCodeFailed'))
    }
    ElMessage.success(t('profile.security.codeSent'))
    startCooldown(data.cooldown_seconds || 60)
    await resetHumanVerification()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.sendCodeFailed'))
    await resetHumanVerification()
  } finally {
    sendingCode.value = false
  }
}

async function handleVerifyEmail() {
  if (!verifyForm.code.trim()) {
    ElMessage.warning(t('profile.security.codeRequired'))
    return
  }
  verifyingEmail.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/verify-email', {
      body: { code: verifyForm.code.trim() },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.verifyFailed'))
    }
    auth.user = data.user
    verifyForm.code = ''
    if (data.points_awarded > 0) {
      ElMessage.success(
        t('profile.security.verifySuccessWithPoints', { points: data.points_awarded }),
      )
    } else {
      ElMessage.success(t('profile.security.verifySuccess'))
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.verifyFailed'))
  } finally {
    verifyingEmail.value = false
  }
}

async function submit() {
  if (!formRef.value) return
  const ok = await formRef.value.validate().catch(() => false)
  if (!ok) return
  const wasForced = !!auth.user?.must_change_password
  loading.value = true
  try {
    await auth.changePassword({ old_password: form.old_password, new_password: form.new_password })
    ElMessage.success(t('auth.changePassword.success'))
    formRef.value.resetFields()
    if (wasForced) router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.changePassword.failed'))
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  if (auth.user && !auth.user.email_verified) {
    refreshCaptcha()
  }
  if (route.hash === '#passkeys') {
    void nextTick(() => {
      document.getElementById('passkeys')?.scrollIntoView({ behavior: 'smooth', block: 'start' })
    })
  }
})

onBeforeUnmount(() => {
  if (cooldownTimer) {
    clearInterval(cooldownTimer)
    cooldownTimer = null
  }
})
</script>

<template>
  <section>
    <SectionHeader :title="t('profile.menu.security')" />

    <el-alert
      v-if="auth.user?.must_change_password"
      type="warning"
      :closable="false"
      show-icon
      :title="t('auth.changePassword.mustChange')"
      class="force-alert"
    />

    <div v-if="auth.user" class="block">
      <h3 class="block-title">{{ t('profile.security.emailTitle') }}</h3>
      <el-descriptions :column="1" border>
        <el-descriptions-item :label="t('profile.settings.email')">
          <div class="email-row">
            <div>
              <span class="email">{{ maskedEmail }}</span>
              <el-tag size="small" effect="plain" :type="auth.user.email_verified ? 'success' : 'warning'">
                {{ auth.user.email_verified ? t('profile.settings.verified') : t('profile.settings.unverified') }}
              </el-tag>
            </div>
            <el-button size="small" plain @click="changeEmailVisible = true">
              {{ t('profile.security.changeEmail.button') }}
            </el-button>
          </div>
        </el-descriptions-item>
      </el-descriptions>

      <div v-if="!auth.user.email_verified" class="surface-card verify-card">
        <p class="verify-hint">{{ t('profile.security.verifyHint') }}</p>
        <el-form label-position="top" class="verify-form" @submit.prevent="handleVerifyEmail">
          <el-form-item v-if="isImageCaptcha" :label="t('auth.login.captcha')">
            <div class="captcha-row">
              <el-input
                v-model="verifyForm.captcha_code"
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
          </el-form-item>

          <el-form-item v-else-if="isTurnstile" :label="t('auth.turnstile.label')">
            <div v-if="desktopMode" class="desktop-browser-guide">
              <el-alert
                :title="t('auth.desktop.turnstileBrowserHint')"
                type="info"
                :closable="false"
                show-icon
              />
              <el-button type="primary" plain class="desktop-guide-btn" @click="openSecurityInBrowser">
                {{ t('auth.desktop.openInBrowserButton') }}
              </el-button>
            </div>
            <TurnstileWidget
              v-else-if="turnstileSiteKey"
              ref="turnstileRef"
              v-model="verifyForm.turnstile_token"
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
          </el-form-item>

          <el-form-item :label="t('profile.security.codeLabel')">
            <div class="code-row">
              <el-input
                v-model="verifyForm.code"
                maxlength="6"
                :placeholder="t('profile.security.codePlaceholder')"
              />
              <el-button
                :loading="sendingCode"
                :disabled="sendCodeDisabled"
                @click="handleSendEmailCode"
              >
                {{
                  cooldown > 0
                    ? t('profile.security.resendCountdown', { seconds: cooldown })
                    : t('profile.security.sendCode')
                }}
              </el-button>
            </div>
          </el-form-item>

          <el-button type="primary" native-type="submit" :loading="verifyingEmail">
            {{ t('profile.security.verifyButton') }}
          </el-button>
        </el-form>
      </div>
    </div>

    <PasskeyManager v-if="auth.user" />

    <ActiveSessionsCard v-if="auth.user" ref="sessionsCardRef" />

    <ChangeEmailDialog v-model="changeEmailVisible" @changed="handleEmailChanged" />

    <div class="block">
      <h3 class="block-title">{{ t('profile.security.passwordTitle') }}</h3>
      <p class="hint">{{ t('profile.security.passwordHint') }}</p>
      <el-form ref="formRef" :model="form" :rules="rules" label-position="top" class="pwd-form" @submit.prevent="submit">
        <el-form-item :label="t('auth.changePassword.current')" prop="old_password">
          <el-input v-model="form.old_password" type="password" show-password autocomplete="current-password" />
        </el-form-item>
        <el-form-item :label="t('auth.changePassword.newPassword')" prop="new_password">
          <el-input v-model="form.new_password" type="password" show-password autocomplete="new-password" />
        </el-form-item>
        <el-form-item :label="t('auth.changePassword.confirm')" prop="confirm_password">
          <el-input v-model="form.confirm_password" type="password" show-password autocomplete="new-password" />
        </el-form-item>
        <el-button type="primary" native-type="submit" :loading="loading">
          {{ t('auth.changePassword.submit') }}
        </el-button>
      </el-form>
    </div>
  </section>
</template>

<style scoped>
.force-alert {
  margin-bottom: var(--space-5);
}
.block {
  margin-bottom: var(--space-8);
}
.block-title {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
}
.hint {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.pwd-form,
.verify-form {
  max-width: 420px;
}
.email {
  margin-right: var(--space-2);
}
.email-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}
.verify-card {
  margin-top: var(--space-4);
  padding: var(--space-4) var(--space-5);
}
.verify-hint {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}
.captcha-row,
.code-row {
  display: flex;
  gap: var(--space-2);
  width: 100%;
}
.captcha-img {
  height: 32px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  cursor: pointer;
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
</style>
