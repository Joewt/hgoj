<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { AvatarProvider } from '@/api/client'

const { t } = useI18n()
const avatarProvider = defineModel<AvatarProvider>('avatarProvider', { required: true })
defineProps<{ saving?: boolean }>()
const emit = defineEmits<{ save: [] }>()
</script>

<template>
  <el-form label-position="top" class="tab-form" @submit.prevent="emit('save')">
    <p class="tab-desc">{{ t('adminSettings.sections.avatar') }}</p>
    <el-form-item :label="t('adminSettings.fields.avatarProvider')">
      <el-radio-group v-model="avatarProvider">
        <el-radio-button value="cravatar">{{ t('adminSettings.avatarModes.cravatar') }}</el-radio-button>
        <el-radio-button value="gravatar">{{ t('adminSettings.avatarModes.gravatar') }}</el-radio-button>
        <el-radio-button value="none">{{ t('adminSettings.avatarModes.none') }}</el-radio-button>
      </el-radio-group>
      <div class="field-hint">{{ t('adminSettings.fields.avatarProviderHint') }}</div>
    </el-form-item>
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
</style>
