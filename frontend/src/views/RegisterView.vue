<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const localeStore = useLocaleStore()

const loading = ref(false)
const sendingCode = ref(false)
const cooldown = ref(0)
let cooldownTimer: ReturnType<typeof setInterval> | null = null

const captchaImg = ref('')
const form = reactive({
  username: '',
  email: '',
  nickname: '',
  school: '',
  password: '',
  captcha_id: '',
  captcha_code: '',
  email_code: '',
})

const needEmailVerification = computed(() => Boolean(auth.site.email_verification_required))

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
  if (!auth.site.captcha_enabled) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    form.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    form.captcha_code = ''
  }
}

async function handleSendEmailCode() {
  const email = form.email.trim()
  if (!email || !email.includes('@')) {
    ElMessage.warning(t('auth.register.emailRequiredFirst'))
    return
  }
  if (auth.site.captcha_enabled && !form.captcha_code.trim()) {
    ElMessage.warning(t('auth.register.captchaRequiredFirst'))
    return
  }

  sendingCode.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/email-code', {
      body: {
        email,
        purpose: 'register',
        captcha_id: auth.site.captcha_enabled ? form.captcha_id : undefined,
        captcha_code: auth.site.captcha_enabled ? form.captcha_code : undefined,
        locale: localeStore.locale,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.register.emailCodeSendFailed'))
    }
    ElMessage.success(t('auth.register.emailCodeSent'))
    startCooldown(data.cooldown_seconds || 60)
    await refreshCaptcha()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.register.emailCodeSendFailed'))
    await refreshCaptcha()
  } finally {
    sendingCode.value = false
  }
}

async function handleSubmit() {
  if (needEmailVerification.value && !form.email_code.trim()) {
    ElMessage.warning(t('auth.register.emailCodeRequired'))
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
      captcha_id:
        auth.site.captcha_enabled && !needEmailVerification.value ? form.captcha_id : undefined,
      captcha_code:
        auth.site.captcha_enabled && !needEmailVerification.value ? form.captcha_code : undefined,
      email_code: needEmailVerification.value ? form.email_code.trim() : undefined,
    })
    ElMessage.success(t('auth.register.success'))
    router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.register.failed'))
    if (!needEmailVerification.value) {
      await refreshCaptcha()
    }
  } finally {
    loading.value = false
  }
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
    <div class="auth-locale"><LocaleSwitcher /></div>
    <div class="surface-card auth-card">
      <h1>{{ t('auth.register.title') }}</h1>
      <p class="sub">{{ t('auth.register.subtitle', { site: auth.site.name }) }}</p>

      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item :label="t('auth.register.username')">
          <el-input v-model="form.username" :placeholder="t('auth.register.usernamePlaceholder')" />
        </el-form-item>

        <el-form-item :label="t('auth.register.email')">
          <el-input v-model="form.email" :placeholder="t('auth.register.emailPlaceholder')" />
        </el-form-item>

        <template v-if="needEmailVerification">
          <el-form-item v-if="auth.site.captcha_enabled" :label="t('auth.register.captcha')">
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
            <div class="field-hint">{{ t('auth.register.captchaBeforeEmailHint') }}</div>
          </el-form-item>

          <el-form-item :label="t('auth.register.emailCode')">
            <div class="email-code-row">
              <el-input
                v-model="form.email_code"
                maxlength="6"
                :placeholder="t('auth.register.emailCodePlaceholder')"
              />
              <el-button
                :loading="sendingCode"
                :disabled="cooldown > 0"
                @click="handleSendEmailCode"
              >
                {{
                  cooldown > 0
                    ? t('auth.register.resendCountdown', { seconds: cooldown })
                    : t('auth.register.sendEmailCode')
                }}
              </el-button>
            </div>
          </el-form-item>
        </template>

        <el-form-item :label="t('auth.register.nickname')">
          <el-input v-model="form.nickname" :placeholder="t('auth.register.nicknamePlaceholder')" />
        </el-form-item>

        <el-form-item :label="t('auth.register.school')">
          <el-input v-model="form.school" :placeholder="t('auth.register.schoolPlaceholder')" />
        </el-form-item>

        <el-form-item :label="t('auth.register.password')">
          <el-input v-model="form.password" type="password" show-password :placeholder="t('auth.register.passwordPlaceholder')" />
        </el-form-item>

        <el-form-item
          v-if="auth.site.captcha_enabled && !needEmailVerification"
          :label="t('auth.register.captcha')"
        >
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

        <el-button type="primary" native-type="submit" :loading="loading" style="width: 100%; margin-top: 6px">
          {{ t('auth.register.submit') }}
        </el-button>
      </el-form>

      <div class="auth-footer">
        {{ t('auth.register.haveAccount') }}<router-link to="/login">{{ t('auth.register.loginNow') }}</router-link>
      </div>
    </div>
  </div>
</template>

<style scoped>
.auth-wrap {
  position: relative;
  min-height: calc(100vh - 56px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}

.auth-locale {
  position: absolute;
  top: 18px;
  right: 20px;
}

.auth-card {
  width: 100%;
  max-width: 420px;
  padding: 28px;
}

.auth-card h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
}

.sub {
  margin: 6px 0 18px;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.captcha-row,
.email-code-row {
  display: flex;
  gap: 10px;
  width: 100%;
}

.captcha-img {
  height: 32px;
  border-radius: 6px;
  border: 1px solid var(--border-default);
  cursor: pointer;
}

.field-hint {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-secondary);
  line-height: 1.4;
}

.auth-footer {
  margin-top: 16px;
  text-align: center;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.auth-footer a {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 500;
}
</style>
