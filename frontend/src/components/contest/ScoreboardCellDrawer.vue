<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { api, type SubmissionSummary } from '@/api/client'
import ResultBadge from '@/components/ResultBadge.vue'
import { formatDateTime } from '@/i18n/datetime'

const props = defineProps<{
  modelValue: boolean
  contestId: number
  userId: number | null
  userDisplay: string
  problemId: number | null
  problemLabel: string
  virtualRoundId?: number | null
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
}>()

const { t } = useI18n()
const router = useRouter()
const loading = ref(false)
const items = ref<SubmissionSummary[]>([])

async function loadCellSubs() {
  if (!props.userId || !props.problemId) return
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/contests/{id}/submissions', {
      params: {
        path: { id: props.contestId },
        query: {
          user_id: props.userId,
          problem_id: props.problemId,
          virtual_round_id: props.virtualRoundId ?? undefined,
          page: 1,
          page_size: 50,
        },
      },
    })
    items.value = data?.items ?? []
  } finally {
    loading.value = false
  }
}

watch(
  () => [props.modelValue, props.userId, props.problemId],
  ([open]) => {
    if (open) loadCellSubs()
  },
)
</script>

<template>
  <el-drawer
    :model-value="modelValue"
    :title="t('contestDetail.scoreboard.cellDrawerTitle', { user: userDisplay, label: problemLabel })"
    size="520px"
    @update:model-value="(v: boolean) => emit('update:modelValue', v)"
  >
    <el-table
      v-loading="loading"
      :data="items" class="w-full"
      size="small"
      row-class-name="clickable-row"
      @row-click="(row: SubmissionSummary) => router.push(`/submissions/${row.id}`)"
    >
      <el-table-column prop="id" label="ID" width="76">
        <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
      </el-table-column>
      <el-table-column :label="t('common.fields.result')" min-width="150">
        <template #default="{ row }">
          <ResultBadge :status="row.status" :result="row.result" :masked="row.is_masked" compact />
        </template>
      </el-table-column>
      <el-table-column prop="language_name" :label="t('common.fields.language')" width="84" />
      <el-table-column
        v-if="items.some((row) => row.score != null)"
        :label="t('submission.subtasks.score')"
        width="92"
        align="right"
      >
        <template #default="{ row }">
          <span class="tabular-nums">{{ row.score }} / {{ row.score_max ?? '-' }}</span>
        </template>
      </el-table-column>
      <el-table-column :label="t('common.fields.time')" width="78" align="right">
        <template #default="{ row }">
          <span class="tabular-nums">{{ row.time_ms != null ? `${row.time_ms}ms` : '-' }}</span>
        </template>
      </el-table-column>
      <el-table-column :label="t('common.fields.submittedAt')" width="140">
        <template #default="{ row }">
          <span class="tabular-nums text-xs">{{ formatDateTime(row.queued_at) }}</span>
        </template>
      </el-table-column>
    </el-table>
  </el-drawer>
</template>
