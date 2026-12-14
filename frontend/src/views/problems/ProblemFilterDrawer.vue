<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const props = defineProps<{
  open: boolean
}>()

const emit = defineEmits<{
  (e: 'update:open', v: boolean): void
  (e: 'apply'): void
  (e: 'clear-all'): void
}>()

const { t } = useI18n()

function close() {
  emit('update:open', false)
}

function apply() {
  emit('apply')
  close()
}
</script>

<template>
  <el-drawer
    :model-value="props.open"
    direction="btt"
    size="85%"
    append-to-body
    :title="t('problem.filters.drawerTitle')"
    @update:model-value="(v: boolean) => emit('update:open', v)"
  >
    <div id="problem-filter-drawer" class="drawer-body">
      <slot />
    </div>
    <template #footer>
      <div class="drawer-footer">
        <el-button @click="emit('clear-all')">{{ t('problem.filters.clearAll') }}</el-button>
        <el-button type="primary" @click="apply">{{ t('problem.filters.applyFilters') }}</el-button>
      </div>
    </template>
  </el-drawer>
</template>

<style scoped>
.drawer-body {
  display: flex;
  flex-direction: column;
}

.drawer-footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}
</style>
