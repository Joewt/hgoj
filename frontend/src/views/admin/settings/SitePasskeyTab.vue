<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
const passkeyEnabled = defineModel<boolean>('passkeyEnabled', { required: true })
defineProps<{
  passkeyConfigured: boolean
  passkeyActive: boolean
  passkeyRpId?: string | null
  passkeyRpOrigins: string[]
  saving?: boolean
}>()
const emit = defineEmits<{ save: [] }>()
</script>

<template>
  <el-form label-position="top" class="tab-form" @submit.prevent="emit('save')">
    <p class="tab-desc">{{ t('adminSettings.sections.passkey') }}</p>

    <div class="passkey-header">
      <span class="passkey-title">{{ t('adminSettings.passkeySectionTitle') }}</span>
      <el-tag size="small" effect="plain" :type="passkeyConfigured ? 'success' : 'info'">
        {{
          passkeyConfigured
            ? t('adminSettings.passkeyStatusConfigured')
            : t('adminSettings.passkeyStatusUnconfigured')
        }}
      </el-tag>
      <el-tag size="small" effect="plain" :type="passkeyActive ? 'success' : 'info'">
        {{ passkeyActive ? t('adminSettings.status.active') : t('adminSettings.status.inactive') }}
      </el-tag>
    </div>

    <el-descriptions v-if="passkeyConfigured" :column="1" border size="small" class="passkey-desc">
      <el-descriptions-item :label="t('adminSettings.passkeyRpIdLabel')">
        <span class="mono">{{ passkeyRpId || '—' }}</span>
      </el-descriptions-item>
      <el-descriptions-item :label="t('adminSettings.passkeyOriginsLabel')">
        <div class="origins-list">
          <span v-for="origin in passkeyRpOrigins" :key="origin" class="mono origin-chip">
            {{ origin }}
          </span>
        </div>
      </el-descriptions-item>
    </el-descriptions>

    <el-alert
      v-if="!passkeyConfigured"
      :title="t('adminSettings.passkeyNotConfiguredWarning')"
      type="warning"
      :closable="false"
      show-icon
      class="setting-alert"
    />
    <el-alert
      v-else
      :title="t('adminSettings.passkeyRpIdImmutableTip')"
      type="info"
      :closable="false"
      show-icon
      class="setting-alert"
    />

    <el-form-item :label="t('adminSettings.fields.passkeyEnabled')">
      <div class="passkey-toggle-row">
        <el-switch v-model="passkeyEnabled" :disabled="!passkeyConfigured" />
        <router-link to="/profile/security#passkeys" class="manage-passkeys-link">
          {{ t('adminSettings.manageMyPasskeys') }}
        </router-link>
      </div>
      <div class="field-hint">{{ t('adminSettings.fields.passkeyEnabledHint') }}</div>
    </el-form-item>

    <el-button
      type="primary"
      native-type="submit"
      :loading="saving"
      :disabled="!passkeyConfigured"
    >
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
.passkey-header {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
}
.passkey-title {
  font-size: var(--fs-md);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}
.passkey-desc {
  margin-bottom: var(--space-3);
}
.origins-list {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}
.origin-chip {
  padding: 2px var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  font-size: var(--fs-xs);
}
.passkey-toggle-row {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  width: 100%;
}
.manage-passkeys-link {
  font-size: var(--fs-xs);
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-medium);
}
.manage-passkeys-link:hover {
  text-decoration: underline;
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
</style>
