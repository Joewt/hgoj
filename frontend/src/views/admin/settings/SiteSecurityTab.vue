<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { CaptchaProvider } from '@/api/client'

const { t } = useI18n()
const registrationEnabled = defineModel<boolean>('registrationEnabled', { required: true })
const captchaProvider = defineModel<CaptchaProvider>('captchaProvider', { required: true })
const emailVerificationRequired = defineModel<boolean>('emailVerificationRequired', { required: true })
defineProps<{
  turnstileConfigured: boolean
  turnstileSiteKey?: string | null
  mailConfigured: boolean
  saving?: boolean
}>()
const emit = defineEmits<{ save: [] }>()
</script>

<template>
  <el-form label-position="top" class="tab-form" @submit.prevent="emit('save')">
    <p class="tab-desc">{{ t('adminSettings.sections.security') }}</p>

    <el-form-item :label="t('adminSettings.fields.registrationEnabled')">
      <el-switch v-model="registrationEnabled" />
    </el-form-item>

    <el-form-item :label="t('adminSettings.fields.captchaProvider')">
      <el-radio-group v-model="captchaProvider">
        <el-radio-button value="none">{{ t('adminSettings.captchaModes.none') }}</el-radio-button>
        <el-radio-button value="image">{{ t('adminSettings.captchaModes.image') }}</el-radio-button>
        <el-radio-button
          value="turnstile"
          :disabled="!turnstileConfigured && captchaProvider !== 'turnstile'"
        >
          {{ t('adminSettings.captchaModes.turnstile') }}
        </el-radio-button>
      </el-radio-group>
      <div class="field-hint">{{ t('adminSettings.fields.captchaProviderHint') }}</div>
    </el-form-item>

    <el-alert
      v-if="!turnstileConfigured"
      :title="t('adminSettings.turnstileNotConfiguredWarning')"
      :type="captchaProvider === 'turnstile' ? 'warning' : 'info'"
      :closable="false"
      show-icon
      class="setting-alert"
    />
    <div v-else class="status-row">
      <el-tag type="success" effect="plain" size="small">
        {{ t('adminSettings.status.turnstileConfigured') }}
      </el-tag>
      <span class="status-label">{{ t('adminSettings.status.turnstileSiteKey') }}</span>
      <span class="mono status-value">{{ turnstileSiteKey || '—' }}</span>
    </div>

    <el-form-item :label="t('adminSettings.fields.emailVerificationRequired')">
      <el-switch v-model="emailVerificationRequired" />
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
    <div v-else class="status-row">
      <el-tag type="success" effect="plain" size="small">
        {{ t('adminSettings.status.mailConfigured') }}
      </el-tag>
    </div>

    <el-button type="primary" native-type="submit" :loading="saving">
      {{ t('adminSettings.save') }}
    </el-button>
  </el-form>
</template>

<style scoped>
.tab-form {
  max-width: 620px;
  padding-top: var(--space-2);
}
.tab-desc {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: 1.6;
}
.field-hint {
  width: 100%;
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: 1.5;
}
.setting-alert {
  margin-bottom: var(--space-4);
}
.status-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-4);
}
.status-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.status-value {
  font-size: var(--fs-xs);
  color: var(--text-primary);
  padding: 2px var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  word-break: break-all;
}
</style>
