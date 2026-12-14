<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { THEME_IDS, type ThemeId } from '@/constants/themes'
import ThemePreviewCard from '@/components/ThemePreviewCard.vue'

withDefaults(
  defineProps<{
    modelValue: ThemeId
    currentDefault: ThemeId
    saving?: boolean
  }>(),
  { saving: false },
)

const emit = defineEmits<{
  'update:modelValue': [value: ThemeId]
  save: []
}>()

const { t } = useI18n()

function select(id: ThemeId) {
  emit('update:modelValue', id)
}
</script>

<template>
  <section class="appearance-tab">
    <p class="section-desc">{{ t('adminSettings.sections.appearance') }}</p>

    <div class="theme-grid">
      <ThemePreviewCard
        v-for="id in THEME_IDS"
        :key="id"
        :theme-id="id"
        :selected="modelValue === id"
        :current="currentDefault === id"
        @select="select"
      />
    </div>

    <p class="hint">{{ t('adminSettings.fields.defaultThemeHint') }}</p>

    <el-button type="primary" :loading="saving" @click="emit('save')">
      {{ t('adminSettings.save') }}
    </el-button>
  </section>
</template>

<style scoped>
.appearance-tab {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.section-desc {
  margin: 0;
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  color: var(--text-secondary);
}

.theme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: var(--space-3);
}

.hint {
  margin: 0;
  font-size: var(--fs-xs);
  line-height: var(--lh-normal);
  color: var(--text-secondary);
}

@media (max-width: 639.98px) {
  .theme-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
