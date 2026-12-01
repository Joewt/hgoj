<script setup lang="ts">
withDefaults(
  defineProps<{
    title?: string
    padded?: boolean
  }>(),
  {
    padded: true,
  },
)
</script>

<template>
  <section class="surface-card ui-section-card">
    <header v-if="title || $slots['header-extra']" class="ui-sc-head">
      <h2 v-if="title" class="ui-sc-title">{{ title }}</h2>
      <div v-if="$slots['header-extra']" class="ui-sc-extra">
        <slot name="header-extra" />
      </div>
    </header>
    <div :class="['ui-sc-body', { 'is-padded': padded }]">
      <slot />
    </div>
    <footer v-if="$slots.footer" class="ui-sc-footer">
      <slot name="footer" />
    </footer>
  </section>
</template>

<style scoped>
.ui-section-card {
  overflow: hidden;
}

.ui-sc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
  padding: var(--space-4) var(--space-5);
  border-bottom: 1px solid var(--border-default);
}

.ui-sc-title {
  margin: 0;
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.ui-sc-extra {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.ui-sc-body.is-padded {
  padding: var(--space-5);
}

.ui-sc-footer {
  padding: var(--space-3) var(--space-5);
  border-top: 1px solid var(--border-default);
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-2);
  flex-wrap: wrap;
}
</style>
