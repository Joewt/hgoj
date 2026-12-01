<script setup lang="ts">
withDefaults(
  defineProps<{
    label: string
    value: string | number
    suffix?: string
    tone?: 'default' | 'success' | 'warning' | 'danger' | 'brand'
  }>(),
  {
    tone: 'default',
  },
)
</script>

<template>
  <div class="ui-stat-tile tabular-nums">
    <span class="ui-st-val" :class="`tone-${tone}`">
      {{ value }}<span v-if="suffix" class="ui-st-suf">{{ suffix }}</span>
    </span>
    <span class="ui-st-lbl">{{ label }}</span>
  </div>
</template>

<style scoped>
.ui-stat-tile {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.ui-st-val {
  font-size: var(--fs-3xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
  color: var(--text-primary);
}

.ui-st-val.tone-success { color: var(--verdict-ac); }
.ui-st-val.tone-warning { color: var(--verdict-tle); }
.ui-st-val.tone-danger { color: var(--verdict-wa); }
.ui-st-val.tone-brand { color: var(--brand-primary); }

.ui-st-suf {
  margin-left: var(--space-1);
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  color: var(--text-secondary);
}

.ui-st-lbl {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
