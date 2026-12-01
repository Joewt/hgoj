<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { CircleCheckFilled, Lock } from '@element-plus/icons-vue'
import type { PointsCapabilities } from '@/api/client'

defineProps<{
  capabilities: PointsCapabilities
}>()

const { t } = useI18n()
</script>

<template>
  <ul class="cap-list">
    <li :class="{ unlocked: capabilities.can_comment }">
      <el-icon><CircleCheckFilled v-if="capabilities.can_comment" /><Lock v-else /></el-icon>
      <span>{{ t('points.capabilities.comment') }}</span>
      <el-tag size="small" :type="capabilities.can_comment ? 'success' : 'info'" effect="plain">
        {{ capabilities.can_comment ? t('points.capabilities.unlocked') : t('points.capabilities.locked', { points: capabilities.comment_min_points }) }}
      </el-tag>
    </li>
    <li :class="{ unlocked: capabilities.can_post_solution }">
      <el-icon><CircleCheckFilled v-if="capabilities.can_post_solution" /><Lock v-else /></el-icon>
      <span>{{ t('points.capabilities.solution') }}</span>
      <el-tag size="small" :type="capabilities.can_post_solution ? 'success' : 'info'" effect="plain">
        {{ capabilities.can_post_solution ? t('points.capabilities.unlocked') : t('points.capabilities.locked', { points: capabilities.solution_min_points }) }}
      </el-tag>
    </li>
    <li :class="{ unlocked: capabilities.can_create_bounty }">
      <el-icon><CircleCheckFilled v-if="capabilities.can_create_bounty" /><Lock v-else /></el-icon>
      <span>{{ t('points.capabilities.bounty') }}</span>
      <el-tag size="small" :type="capabilities.can_create_bounty ? 'success' : 'info'" effect="plain">
        {{ capabilities.can_create_bounty ? t('points.capabilities.unlocked') : t('points.capabilities.locked', { points: capabilities.bounty_min_points }) }}
      </el-tag>
    </li>
  </ul>
</template>

<style scoped>
.cap-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.cap-list li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  border-bottom: 1px dashed var(--border-default);
}
.cap-list li:last-child {
  border-bottom: 0;
}
.cap-list li .el-tag {
  margin-left: auto;
}
.cap-list li.unlocked {
  color: var(--text-primary);
}
.cap-list li.unlocked .el-icon {
  color: var(--verdict-ac);
}
</style>
