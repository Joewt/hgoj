<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
const ranklistExcludeStaff = defineModel<boolean>('ranklistExcludeStaff', { required: true })
defineProps<{ saving?: boolean }>()
const emit = defineEmits<{ save: [] }>()
</script>

<template>
  <el-form label-position="top" class="tab-form" @submit.prevent="emit('save')">
    <p class="tab-desc">{{ t('adminSettings.sections.ranklist') }}</p>
    <el-form-item :label="t('adminSettings.fields.ranklistExcludeStaff')">
      <el-switch v-model="ranklistExcludeStaff" />
      <div class="field-hint">{{ t('adminSettings.fields.ranklistExcludeStaffHint') }}</div>
    </el-form-item>
    <el-button type="primary" native-type="submit" :loading="saving">
      {{ t('adminSettings.save') }}
    </el-button>
  </el-form>
</template>

<style scoped>
.tab-form {
  max-width: 520px;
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
