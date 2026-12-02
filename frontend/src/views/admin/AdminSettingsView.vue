<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type AvatarProvider, type CaptchaProvider } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const auth = useAuthStore()
const loading = ref(false)
const saving = ref(false)
const mailConfigured = ref(false)
const turnstileConfigured = ref(false)

const form = reactive<{
  name: string
  registration_enabled: boolean
  captcha_provider: CaptchaProvider
  email_verification_required: boolean
  ranklist_exclude_staff: boolean
  avatar_provider: AvatarProvider
}>({
  name: 'HGOJ',
  registration_enabled: true,
  captcha_provider: 'image',
  email_verification_required: false,
  ranklist_exclude_staff: false,
  avatar_provider: 'cravatar',
})

function applySettings(data: {
  name: string
  registration_enabled: boolean
  captcha_enabled: boolean
  captcha_provider?: CaptchaProvider
  turnstile_configured?: boolean
  email_verification_required: boolean
  mail_configured?: boolean
  ranklist_exclude_staff?: boolean
  avatar_provider?: AvatarProvider
}) {
  form.name = data.name
  form.registration_enabled = data.registration_enabled
  form.captcha_provider = data.captcha_provider ?? (data.captcha_enabled ? 'image' : 'none')
  form.email_verification_required = Boolean(data.email_verification_required)
  form.ranklist_exclude_staff = Boolean(data.ranklist_exclude_staff)
  form.avatar_provider = data.avatar_provider ?? 'cravatar'
  mailConfigured.value = Boolean(data.mail_configured)
  turnstileConfigured.value = Boolean(data.turnstile_configured)
}

onMounted(async () => {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/settings')
    if (data) {
      applySettings(data)
    }
  } finally {
    loading.value = false
  }
})

async function handleSave() {
  saving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/settings', {
      body: {
        name: form.name,
        registration_enabled: form.registration_enabled,
        captcha_provider: form.captcha_provider,
        email_verification_required: form.email_verification_required,
        ranklist_exclude_staff: form.ranklist_exclude_staff,
        avatar_provider: form.avatar_provider,
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    applySettings(data)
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
        <el-form-item :label="t('adminSettings.fields.captchaProvider')">
          <el-radio-group v-model="form.captcha_provider">
            <el-radio-button value="none">
              {{ t('adminSettings.captchaModes.none') }}
            </el-radio-button>
            <el-radio-button value="image">
              {{ t('adminSettings.captchaModes.image') }}
            </el-radio-button>
            <el-radio-button
              value="turnstile"
              :disabled="!turnstileConfigured && form.captcha_provider !== 'turnstile'"
            >
              {{ t('adminSettings.captchaModes.turnstile') }}
            </el-radio-button>
          </el-radio-group>
          <div class="field-hint">{{ t('adminSettings.fields.captchaProviderHint') }}</div>
        </el-form-item>
        <el-alert
          v-if="!turnstileConfigured"
          :title="t('adminSettings.turnstileNotConfiguredWarning')"
          :type="form.captcha_provider === 'turnstile' ? 'warning' : 'info'"
          :closable="false"
          show-icon
          class="setting-alert"
        />
        <el-alert
          v-else-if="form.captcha_provider === 'turnstile'"
          :title="t('adminSettings.turnstileConfiguredHint')"
          type="success"
          :closable="false"
          show-icon
          class="setting-alert"
        />
        <el-form-item :label="t('adminSettings.fields.emailVerificationRequired')">
          <el-switch v-model="form.email_verification_required" />
          <div class="field-hint">{{ t('adminSettings.fields.emailVerificationRequiredHint') }}</div>
        </el-form-item>
        <el-alert
          v-if="!mailConfigured"
          :title="t('adminSettings.mailNotConfiguredWarning')"
          type="warning"
          :closable="false"
          show-icon
          class="setting-alert"
        />
        <el-form-item :label="t('adminSettings.fields.ranklistExcludeStaff')">
          <el-switch v-model="form.ranklist_exclude_staff" />
          <div class="field-hint">{{ t('adminSettings.fields.ranklistExcludeStaffHint') }}</div>
        </el-form-item>
        <el-form-item :label="t('adminSettings.fields.avatarProvider')">
          <el-radio-group v-model="form.avatar_provider">
            <el-radio-button value="cravatar">{{ t('adminSettings.avatarModes.cravatar') }}</el-radio-button>
            <el-radio-button value="gravatar">{{ t('adminSettings.avatarModes.gravatar') }}</el-radio-button>
            <el-radio-button value="none">{{ t('adminSettings.avatarModes.none') }}</el-radio-button>
          </el-radio-group>
          <div class="field-hint">{{ t('adminSettings.fields.avatarProviderHint') }}</div>
        </el-form-item>
        <el-button type="primary" native-type="submit" :loading="saving">{{ t('adminSettings.save') }}</el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: var(--fs-sm); color: var(--text-secondary); }
.panel { padding: 20px; max-width: 600px; }
.field-hint { width: 100%; margin-top: 6px; font-size: var(--fs-xs); color: var(--text-secondary); line-height: 1.5; }
.setting-alert { margin-bottom: 16px; }
</style>
