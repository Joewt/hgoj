<script setup lang="ts">
defineProps<{
  title: string
  subtitle?: string
  sticky?: boolean
}>()
</script>

<template>
  <header class="ui-page-header" :class="{ 'is-sticky': sticky }">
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

/* 后台列表页粘性页头：底部留白并入内边距，滚动内容不会从页头与卡片之间露出 */
.ui-page-header.is-sticky {
  position: sticky;
  top: 0;
  z-index: var(--z-sticky);
  background: var(--bg-canvas);
  padding-block: var(--space-2) var(--space-4);
  margin-bottom: 0;
}

@media (max-width: 1023.98px) {
  .ui-page-header.is-sticky {
    top: var(--nav-height);
  }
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
