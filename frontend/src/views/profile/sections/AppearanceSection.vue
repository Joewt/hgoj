<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import SectionHeader from '../SectionHeader.vue'
import ThemePanel from '@/components/ThemePanel.vue'

const { t } = useI18n()
</script>

<template>
  <section>
    <SectionHeader :title="t('appearance.title')" />
    <p class="intro">{{ t('appearance.subtitle') }}</p>
    <div class="surface-card appearance-card">
      <ThemePanel hide-heading />
    </div>
  </section>
</template>

<style scoped>
.intro {
  margin: 0 0 var(--space-4);
  max-width: 720px;
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  color: var(--text-secondary);
}

.appearance-card {
  max-width: 880px;
  padding: var(--space-4) var(--space-5);
}
</style>
