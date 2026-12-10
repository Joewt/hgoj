<script setup lang="ts">
import { computed } from 'vue'
import { iconPath } from '../icons'

const props = withDefaults(defineProps<{ name: string; size?: number }>(), { size: 18 })
const path = computed(() => iconPath(props.name))
</script>

<template>
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.75"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    v-html="path"
  />
</template>
