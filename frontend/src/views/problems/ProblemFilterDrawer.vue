<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue'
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

/** 打开抽屉前的焦点元素；关闭动画结束后把焦点还回去。 */
let lastFocused: HTMLElement | null = null

function close() {
  emit('update:open', false)
}

function apply() {
  emit('apply')
  close()
}

function onKeydown(e: KeyboardEvent) {
  if (e.key !== 'Escape' || !props.open || e.defaultPrevented) return
  // Element Plus 在抽屉焦点被释放后可能不再处理 Escape，这里兜底关闭。
  e.preventDefault()
  close()
}

function onClosed() {
  lastFocused?.focus()
  lastFocused = null
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      lastFocused =
        document.activeElement instanceof HTMLElement ? document.activeElement : null
      document.addEventListener('keydown', onKeydown)
    } else {
      document.removeEventListener('keydown', onKeydown)
    }
  },
)

onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <el-drawer
    :model-value="props.open"
    direction="btt"
    size="85%"
    append-to-body
    :title="t('problem.filters.drawerTitle')"
    @update:model-value="(v: boolean) => emit('update:open', v)"
    @closed="onClosed"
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
