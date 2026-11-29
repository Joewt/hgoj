<script setup lang="ts">
import { computed } from 'vue'
import { getDifficultyMeta } from '@/utils/difficulty'

const props = defineProps<{
  difficulty?: number | null
  compact?: boolean
}>()

const meta = computed(() => getDifficultyMeta(props.difficulty))
</script>

<template>
  <span
    class="diff-badge"
    :class="{ compact }"
    :style="{ color: meta.colorVar, backgroundColor: meta.bgVar }"
  >
    {{ meta.label }}
  </span>
</template>

<style scoped>
.diff-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 2px 9px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.5;
  white-space: nowrap;
}

.diff-badge.compact {
  padding: 1px 7px;
  font-size: 11.5px;
}
</style>
