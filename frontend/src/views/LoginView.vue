<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { Key } from '@element-plus/icons-vue'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { isPasskeySupported, isUserCancelledPasskeyError } from '@/utils/passkey'
import TurnstileWidget from '@/components/TurnstileWidget.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const passkeyLoading = ref(false)
const passkeySupported = isPasskeySupported()
const showPasskeyLogin = computed(() => Boolean(auth.site.passkey_active) && passkeySupported)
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
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>{{ t('auth.login.title', { site: auth.site.name }) }}</h1>
      <p class="sub">{{ t('auth.login.subtitle') }}</p>

      <el-form label-position="top" @submit.prevent="handleSubmit">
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

        <el-button type="primary" native-type="submit" :loading="loading" :disabled="passkeyLoading" class="submit-btn">
          {{ t('auth.login.submit') }}
        </el-button>
      </el-form>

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
