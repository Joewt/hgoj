<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Box, CircleCloseFilled, Lock, Search } from '@element-plus/icons-vue'

const props = withDefaults(
  defineProps<{
    variant?: 'empty' | 'no-result' | 'forbidden' | 'error'
    title?: string
    description?: string
    compact?: boolean
  }>(),
  {
    variant: 'empty',
    compact: false,
  },
)

const emit = defineEmits<{
  (e: 'reset'): void
  (e: 'retry'): void
}>()

const { t } = useI18n()

const resolvedTitle = computed(() => {
  if (props.title) return props.title
  if (props.variant === 'no-result') return t('ui.empty.noResultTitle')
  if (props.variant === 'forbidden') return t('ui.empty.forbiddenTitle')
  if (props.variant === 'error') return t('ui.empty.errorTitle')
  return t('ui.empty.defaultTitle')
})

const resolvedDesc = computed(() => {
  if (props.description !== undefined) return props.description
  if (props.variant === 'no-result') return t('ui.empty.noResultDesc')
  if (props.variant === 'forbidden') return t('ui.empty.forbiddenDesc')
  if (props.variant === 'error') return t('ui.empty.errorDesc')
  return t('ui.empty.defaultDesc')
})
</script>

<template>
  <div class="ui-empty-state" :class="{ compact }">
    <div class="ui-es-icon" :class="`tone-${variant}`">
      <slot name="icon">
        <el-icon :size="compact ? 26 : 34">
          <Search v-if="variant === 'no-result'" />
          <Lock v-else-if="variant === 'forbidden'" />
          <CircleCloseFilled v-else-if="variant === 'error'" />
          <Box v-else />
        </el-icon>
      </slot>
    </div>
    <p class="ui-es-title">{{ resolvedTitle }}</p>
    <p v-if="resolvedDesc" class="ui-es-desc">{{ resolvedDesc }}</p>
    <div v-if="$slots.actions || variant === 'no-result' || variant === 'error'" class="ui-es-actions">
      <slot name="actions">
        <el-button v-if="variant === 'no-result'" size="small" plain @click="emit('reset')">
          {{ t('ui.actions.resetFilters') }}
        </el-button>
        <el-button v-else-if="variant === 'error'" size="small" type="primary" plain @click="emit('retry')">
          {{ t('ui.actions.retry') }}
        </el-button>
      </slot>
    </div>
  </div>
</template>

<style scoped>
.ui-empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: var(--space-10) var(--space-4);
  gap: var(--space-2);
}

.ui-empty-state.compact {
  padding: var(--space-6) var(--space-3);
}

.ui-es-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  color: var(--text-tertiary);
  margin-bottom: var(--space-1);
}

.ui-empty-state.compact .ui-es-icon {
  width: 44px;
  height: 44px;
}

.ui-es-icon.tone-error {
  background: var(--verdict-wa-bg);
  color: var(--verdict-wa);
}

.ui-es-icon.tone-forbidden {
  background: var(--verdict-tle-bg);
  color: var(--verdict-tle);
}

.ui-es-title {
  margin: 0;
  font-size: var(--fs-md);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.ui-es-desc {
  margin: 0;
  max-width: 420px;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.ui-es-actions {
  margin-top: var(--space-2);
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
</style>
