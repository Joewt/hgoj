<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const auth = useAuthStore()
const loading = ref(false)
const saving = ref(false)
const mailConfigured = ref(false)
const form = reactive({
  name: 'HGOJ',
  registration_enabled: true,
  captcha_enabled: true,
  email_verification_required: false,
})

onMounted(async () => {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/settings')
    if (data) {
      form.name = data.name
      form.registration_enabled = data.registration_enabled
      form.captcha_enabled = data.captcha_enabled
      form.email_verification_required = Boolean(data.email_verification_required)
      mailConfigured.value = Boolean(data.mail_configured)
    }
  } finally {
    loading.value = false
  }
})

async function handleSave() {
  saving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/settings', { body: form })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    form.name = data.name
    form.registration_enabled = data.registration_enabled
    form.captcha_enabled = data.captcha_enabled
    form.email_verification_required = Boolean(data.email_verification_required)
    mailConfigured.value = Boolean(data.mail_configured)
    await auth.fetchMe()
    ElMessage.success(t('adminSettings.saved'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div v-loading="loading">
    <h1 class="title">{{ t('adminSettings.title') }}</h1>
    <p class="sub">{{ t('adminSettings.subtitle') }}</p>

    <div class="surface-card panel">
      <el-form label-position="top" @submit.prevent="handleSave">
        <el-form-item :label="t('adminSettings.fields.siteName')">
          <el-input v-model="form.name" style="max-width: 320px" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.fields.registrationEnabled')">
          <el-switch v-model="form.registration_enabled" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.fields.captchaEnabled')">
          <el-switch v-model="form.captcha_enabled" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.fields.emailVerificationRequired')">
          <el-switch v-model="form.email_verification_required" />
        </el-form-item>
        <el-alert
          v-if="!mailConfigured"
          :title="t('adminSettings.mailNotConfiguredWarning')"
          type="warning"
          :closable="false"
          show-icon
          class="mail-alert"
        />
        <el-button type="primary" native-type="submit" :loading="saving">{{ t('adminSettings.save') }}</el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: 13px; color: var(--text-secondary); }
.panel { padding: 20px; max-width: 560px; }
.mail-alert { margin-bottom: 16px; }
</style>
