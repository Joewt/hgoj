<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { getGrowthLevel } from '@/constants/pointsLevels'

const props = defineProps<{
  lifetimePoints: number
  showTitle?: boolean
  compact?: boolean
}>()

const { t } = useI18n()
const meta = computed(() => getGrowthLevel(props.lifetimePoints))
</script>

<template>
  <span
    class="level-badge mono tabular-nums"
    :class="{ compact }"
    :style="{ color: meta.color, borderColor: meta.color }"
    :title="`${t(meta.labelKey)} (${lifetimePoints} EXP)`"
  >
    Lv.{{ meta.level }}<span v-if="showTitle" class="lvl-title"> {{ t(meta.labelKey) }}</span>
  </span>
</template>

<style scoped>
.level-badge {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  border: 1px solid currentColor;
  font-size: var(--fs-2xs);
  font-weight: 700;
  line-height: 1.4;
  white-space: nowrap;
}
.level-badge.compact {
  padding: 0 5px;
  font-size: var(--fs-2xs);
}
.lvl-title {
  font-family: var(--font-sans);
  font-weight: 600;
}
</style>
