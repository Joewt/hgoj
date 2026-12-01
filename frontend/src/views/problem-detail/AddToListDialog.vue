<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { ProblemListSummary } from '@/api/client'

defineProps<{
  modelValue: boolean
  loading: boolean
  lists: ProblemListSummary[]
  memberListIds: number[]
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
  (e: 'toggle', list: ProblemListSummary): void
}>()

const { t } = useI18n()
const router = useRouter()
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="t('problemDetail.listDialog.title')"
    width="420px"
    @update:model-value="(v: boolean) => emit('update:modelValue', v)"
  >
    <div v-loading="loading" class="list-picker-body">
      <div v-if="lists.length === 0 && !loading" class="empty-picker">
        {{ t('problemDetail.listDialog.empty') }}
      </div>
      <div
        v-for="lst in lists"
        :key="lst.id"
        class="picker-row"
        @click="emit('toggle', lst)"
      >
        <el-checkbox
          :model-value="memberListIds.includes(lst.id)"
          @click.stop
          @change="emit('toggle', lst)"
        >
          {{ lst.title }}
        </el-checkbox>
        <span class="picker-count tabular-nums">
          {{ t('problemDetail.listDialog.problemCount', { count: lst.problem_count }) }}
        </span>
      </div>
    </div>
    <template #footer>
      <el-button @click="router.push('/lists')">
        {{ t('problemDetail.listDialog.manageAll') }}
      </el-button>
      <el-button type="primary" @click="emit('update:modelValue', false)">
        {{ t('problemDetail.listDialog.done') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.list-picker-body {
  min-height: 80px;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.empty-picker {
  text-align: center;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  padding: var(--space-5) 0;
}

.picker-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  cursor: pointer;
}

.picker-row:hover {
  background: var(--bg-active);
}

.picker-count {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
