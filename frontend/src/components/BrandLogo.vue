<script setup lang="ts">
withDefaults(
  defineProps<{
    size?: number
  }>(),
  {
    size: 28,
  },
)
</script>

<template>
  <img
    src="/favicon.svg"
    alt=""
    aria-hidden="true"
    class="brand-logo"
    :width="size"
    :height="size"
    :style="{ width: `${size}px`, height: `${size}px` }"
  />
</template>

<style scoped>
.brand-logo {
  display: inline-block;
  flex-shrink: 0;
  user-select: none;
}
</style>
