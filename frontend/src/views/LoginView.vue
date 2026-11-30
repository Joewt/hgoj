<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const captchaImg = ref('')
const form = reactive({
  identifier: '',
  password: '',
  captcha_id: '',
  captcha_code: '',
})

async function refreshCaptcha() {
  if (!auth.site.captcha_enabled) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    form.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    form.captcha_code = ''
  }
}

async function handleSubmit() {
  loading.value = true
  try {
    const res = await auth.login({
      identifier: form.identifier,
      password: form.password,
      captcha_id: auth.site.captcha_enabled ? form.captcha_id : undefined,
      captcha_code: auth.site.captcha_enabled ? form.captcha_code : undefined,
    })
    ElMessage.success(t('auth.login.success'))
    if (res.user?.must_change_password) {
      router.push('/change-password')
    } else {
      const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/problems'
      router.push(redirect)
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.login.failed'))
    await refreshCaptcha()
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
    <div class="auth-locale"><LocaleSwitcher /></div>
    <div class="surface-card auth-card">
      <h1>{{ t('auth.login.title', { site: auth.site.name }) }}</h1>
      <p class="sub">{{ t('auth.login.subtitle') }}</p>

      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item :label="t('auth.login.identifier')">
          <el-input v-model="form.identifier" autocomplete="username" :placeholder="t('auth.login.identifierPlaceholder')" />
        </el-form-item>

        <el-form-item :label="t('auth.login.password')">
          <el-input
            v-model="form.password"
            type="password"
            show-password
            autocomplete="current-password"
            :placeholder="t('auth.login.passwordPlaceholder')"
          />
        </el-form-item>

        <el-form-item v-if="auth.site.captcha_enabled" :label="t('auth.login.captcha')">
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

        <el-button type="primary" native-type="submit" :loading="loading" style="width: 100%; margin-top: 6px">
          {{ t('auth.login.submit') }}
        </el-button>
      </el-form>

      <div v-if="auth.site.registration_enabled" class="auth-footer">
        {{ t('auth.login.noAccount') }}<router-link to="/register">{{ t('auth.login.registerNow') }}</router-link>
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
  max-width: 400px;
  padding: 28px;
}

.auth-card h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
}

.sub {
  margin: 6px 0 20px;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.captcha-row {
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