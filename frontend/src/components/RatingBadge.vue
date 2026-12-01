<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { getRatingTier } from '@/constants/contestPresets'

const props = defineProps<{
  rating: number
  ratedCount: number
  showTitle?: boolean
}>()

const { t } = useI18n()
const tier = computed(() => getRatingTier(props.rating, props.ratedCount))
</script>

<template>
  <span class="rating-badge tabular-nums" :style="{ color: tier.color }">
    <span class="dot" :style="{ backgroundColor: tier.color }" />
    <span class="val">{{ ratedCount > 0 ? rating : t('ranklist.tiers.unrated') }}</span>
    <span v-if="showTitle && ratedCount > 0" class="tier-name">({{ t(tier.labelKey) }})</span>
  </span>
</template>

<style scoped>
.rating-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-weight: 700;
  font-size: var(--fs-sm);
}
.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}
.tier-name {
  font-weight: 500;
  font-size: var(--fs-xs);
  opacity: 0.9;
}
</style>
