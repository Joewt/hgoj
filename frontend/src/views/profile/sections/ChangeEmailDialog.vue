<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { isDesktop, openExternalInDesktop } from '@/utils/desktop'
import TurnstileWidget from '@/components/TurnstileWidget.vue'

const props = defineProps<{
  modelValue: boolean
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'changed'): void
}>()

const { t } = useI18n()
const auth = useAuthStore()
const localeStore = useLocaleStore()

const visible = computed({
  get: () => props.modelValue,
  set: (val: boolean) => emit('update:modelValue', val),
})

const desktopMode = computed(() => isDesktop())
const isImageCaptcha = computed(() => auth.captchaProvider === 'image')
const isTurnstile = computed(() => auth.captchaProvider === 'turnstile')
const turnstileSiteKey = computed(() => auth.site.turnstile_site_key ?? '')

const captchaImg = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)
const sendingCode = ref(false)
const submitting = ref(false)
const cooldown = ref(0)
let cooldownTimer: ReturnType<typeof setInterval> | null = null

const form = reactive({
  current_password: '',
  new_email: '',
  code: '',
  captcha_id: '',
  captcha_code: '',
  turnstile_token: '',
})

const sendCodeDisabled = computed(
  () => cooldown.value > 0 || (isTurnstile.value && (desktopMode.value || !form.turnstile_token)),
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

async function openSecurityInBrowser() {
  try {
    await openExternalInDesktop('/profile/security')
  } catch {
    ElMessage.warning(t('auth.desktop.openBrowserFailed'))
  }
}

async function handleSendCode() {
  const email = form.new_email.trim()
  if (!email || !email.includes('@')) {
    ElMessage.warning(t('profile.security.changeEmail.emailRequired'))
    return
  }
  if (isImageCaptcha.value && !form.captcha_code.trim()) {
    ElMessage.warning(t('profile.security.captchaRequiredFirst'))
    return
  }
  if (isTurnstile.value && !form.turnstile_token) {
    ElMessage.warning(t('profile.security.turnstileRequiredFirst'))
    return
  }
  sendingCode.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/email-code', {
      body: {
        email,
        purpose: 'change_email',
        captcha_id: isImageCaptcha.value ? form.captcha_id : undefined,
        captcha_code: isImageCaptcha.value ? form.captcha_code : undefined,
        turnstile_token: isTurnstile.value ? form.turnstile_token : undefined,
        locale: localeStore.locale,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.sendCodeFailed'))
    }
    ElMessage.success(t('profile.security.changeEmail.codeSent'))
    startCooldown(data.cooldown_seconds || 60)
    await resetHumanVerification()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.sendCodeFailed'))
    await resetHumanVerification()
  } finally {
    sendingCode.value = false
  }
}

async function handleSubmit() {
  if (!form.current_password) {
    ElMessage.warning(t('profile.security.changeEmail.passwordRequired'))
    return
  }
  const email = form.new_email.trim()
  if (!email || !email.includes('@')) {
    ElMessage.warning(t('profile.security.changeEmail.emailRequired'))
    return
  }
  if (!form.code.trim()) {
    ElMessage.warning(t('profile.security.codeRequired'))
    return
  }
  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/change-email', {
      body: {
        current_password: form.current_password,
        new_email: email,
        code: form.code.trim(),
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.changeEmail.failed'))
    }
    auth.user = data.user
    auth.csrfToken = data.csrf_token
    if (data.points_awarded > 0) {
      ElMessage.success(
        t('profile.security.changeEmail.successWithPoints', { points: data.points_awarded }),
      )
    } else {
      ElMessage.success(t('profile.security.changeEmail.success'))
    }
    visible.value = false
    emit('changed')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.changeEmail.failed'))
  } finally {
    submitting.value = false
  }
}

watch(visible, (open) => {
  if (open) {
    form.current_password = ''
    form.new_email = ''
    form.code = ''
    form.captcha_code = ''
    form.turnstile_token = ''
    void refreshCaptcha()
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
  <el-dialog
    v-model="visible"
    :title="t('profile.security.changeEmail.title')"
    width="460px"
    destroy-on-close
  >
    <p class="dialog-hint">{{ t('profile.security.changeEmail.hint') }}</p>

    <el-form label-position="top" @submit.prevent="handleSubmit">
      <el-form-item :label="t('profile.security.changeEmail.currentPassword')">
        <el-input
          v-model="form.current_password"
          type="password"
          show-password
          autocomplete="current-password"
          :placeholder="t('profile.security.changeEmail.currentPasswordPlaceholder')"
        />
      </el-form-item>

      <el-form-item :label="t('profile.security.changeEmail.newEmail')">
        <el-input
          v-model="form.new_email"
          type="email"
          autocomplete="email"
          :placeholder="t('profile.security.changeEmail.newEmailPlaceholder')"
        />
      </el-form-item>

      <el-form-item v-if="isImageCaptcha" :label="t('auth.login.captcha')">
        <div class="inline-row">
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
      </el-form-item>

      <el-form-item v-else-if="isTurnstile" :label="t('auth.turnstile.label')">
        <div v-if="desktopMode" class="desktop-guide">
          <el-alert
            :title="t('auth.desktop.turnstileBrowserHint')"
            type="info"
            :closable="false"
            show-icon
          />
          <el-button type="primary" plain @click="openSecurityInBrowser">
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
      </el-form-item>

      <el-form-item :label="t('profile.security.codeLabel')">
        <div class="inline-row">
          <el-input
            v-model="form.code"
            maxlength="6"
            :placeholder="t('profile.security.codePlaceholder')"
          />
          <el-button
            :loading="sendingCode"
            :disabled="sendCodeDisabled"
            @click="handleSendCode"
          >
            {{
              cooldown > 0
                ? t('profile.security.resendCountdown', { seconds: cooldown })
                : t('profile.security.sendCode')
            }}
          </el-button>
        </div>
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="visible = false">{{ t('common.actions.cancel') }}</el-button>
      <el-button type="primary" :loading="submitting" @click="handleSubmit">
        {{ t('profile.security.changeEmail.submit') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.dialog-hint {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.inline-row {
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

.desktop-guide {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 100%;
}
</style>
