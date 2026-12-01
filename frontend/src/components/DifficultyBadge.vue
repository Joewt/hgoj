<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { getDifficultyMeta } from '@/utils/difficulty'

const props = defineProps<{
  difficulty?: number | null
  compact?: boolean
}>()

const { t } = useI18n()
const meta = computed(() => getDifficultyMeta(props.difficulty))
</script>

<template>
  <span
    class="diff-badge"
    :class="{ compact }"
    :style="{ color: meta.colorVar, backgroundColor: meta.bgVar }"
  >
    {{ t(meta.labelKey) }}
  </span>
</template>

<style scoped>
.diff-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 2px 9px;
  border-radius: var(--radius-pill);
  font-size: var(--fs-xs);
  font-weight: 600;
  line-height: 1.5;
  white-space: nowrap;
}

.diff-badge.compact {
  padding: 1px 7px;
  font-size: var(--fs-2xs);
}
</style>