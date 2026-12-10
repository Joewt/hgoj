<script setup lang="ts">
import Icon from './Icon.vue'
import { dismissToast, state } from '../store'

function iconFor(kind: 'ok' | 'err' | 'info'): string {
  if (kind === 'ok') return 'check'
  if (kind === 'err') return 'alert'
  return 'clock'
}
</script>

<template>
  <div class="toast-host" aria-live="polite">
    <button
      v-for="toast in state.toasts"
      :key="toast.id"
      class="toast"
      :class="toast.kind"
      type="button"
      :title="toast.message"
      @click="dismissToast(toast.id)"
    >
      <Icon :name="iconFor(toast.kind)" :size="14" />
      <span>{{ toast.message }}</span>
    </button>
  </div>
</template>
