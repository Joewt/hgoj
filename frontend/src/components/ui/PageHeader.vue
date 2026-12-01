<script setup lang="ts">
defineProps<{
  title: string
  subtitle?: string
}>()
</script>

<template>
  <header class="ui-page-header">
    <div v-if="$slots.breadcrumb" class="ui-ph-breadcrumb">
      <slot name="breadcrumb" />
    </div>
    <div class="ui-ph-row">
      <div class="ui-ph-main">
        <div class="ui-ph-title-line">
          <h1 class="ui-ph-title">{{ title }}</h1>
          <slot name="meta" />
        </div>
        <p v-if="subtitle" class="ui-ph-sub">{{ subtitle }}</p>
      </div>
      <div v-if="$slots.actions" class="ui-ph-actions">
        <slot name="actions" />
      </div>
    </div>
  </header>
</template>

<style scoped>
.ui-page-header {
  margin-bottom: var(--space-5);
}

.ui-ph-breadcrumb {
  margin-bottom: var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.ui-ph-row {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.ui-ph-main {
  min-width: 0;
  flex: 1 1 240px;
}

.ui-ph-title-line {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.ui-ph-title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
  color: var(--text-primary);
}

.ui-ph-sub {
  margin: var(--space-1) 0 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.ui-ph-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
</style>
