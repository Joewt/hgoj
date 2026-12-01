<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { api, type SubmissionSummary } from '@/api/client'
import ResultBadge from '@/components/ResultBadge.vue'
import { formatDateTime } from '@/i18n/datetime'
import { useRemoteSelect } from '@/composables/useRemoteSelect'

export type SubmissionOption = Pick<
  SubmissionSummary,
  | 'id'
  | 'problem_id'
  | 'problem_title'
  | 'username'
  | 'nickname'
  | 'language_name'
  | 'status'
  | 'result'
  | 'queued_at'
>

const props = withDefaults(
  defineProps<{
    modelValue: number | null
    placeholder?: string
    clearable?: boolean
    disabled?: boolean
    size?: 'small' | 'default' | 'large'
  }>(),
  {
    placeholder: undefined,
    clearable: true,
    disabled: false,
    size: 'default',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: number | null]
  select: [value: SubmissionOption | null]
  change: [value: number | null]
}>()

const { t } = useI18n()

const remote = useRemoteSelect<SubmissionOption>({
  pageSize: 20,
  maxLoaded: 100,
  debounceMs: 250,
  async fetchPage(rawQuery, page, pageSize) {
    const q = rawQuery.trim() || undefined
    const { data } = await api.GET('/api/v1/submissions', {
      params: { query: { q, page, page_size: pageSize } },
    })
    return {
      items: (data?.items ?? []).map((s) => ({
        id: s.id,
        problem_id: s.problem_id,
        problem_title: s.problem_title,
        username: s.username,
        nickname: s.nickname,
        language_name: s.language_name,
        status: s.status,
        result: s.result,
        queued_at: s.queued_at,
      })),
      total: data?.total ?? 0,
    }
  },
  async fetchById(id) {
    const { data } = await api.GET('/api/v1/submissions/{id}', {
      params: { path: { id } },
    })
    if (!data) return null
    return {
      id: data.id,
      problem_id: data.problem_id,
      problem_title: data.problem_title,
      username: data.username,
      nickname: data.nickname,
      language_name: data.language_name,
      status: data.status,
      result: data.result,
      queued_at: data.queued_at,
    }
  },
})

const selectedIdList = computed<number[]>(() =>
  typeof props.modelValue === 'number' && props.modelValue > 0 ? [props.modelValue] : [],
)

const options = computed(() => remote.getDisplayOptions(selectedIdList.value))

const internalValue = computed({
  get() {
    return typeof props.modelValue === 'number' ? props.modelValue : undefined
  },
  set(val: number | undefined) {
    const next = typeof val === 'number' ? val : null
    emit('update:modelValue', next)
    emit('select', remote.getCachedById(next))
    emit('change', next)
  },
})

watch(
  selectedIdList,
  (ids) => {
    if (ids.length > 0) {
      void remote.ensureSelectedLoaded(ids)
    }
  },
  { immediate: true },
)
</script>

<template>
  <el-select
    v-model="internalValue"
    filterable
    remote
    reserve-keyword
    :remote-method="remote.handleRemoteSearch"
    :loading="remote.loading.value"
    :loading-text="t('common.selector.loading')"
    :no-match-text="t('common.selector.noMatch')"
    :no-data-text="t('common.selector.noMatch')"
    :clearable="clearable"
    :disabled="disabled"
    :size="size"
    :placeholder="placeholder ?? t('common.selector.submissionPlaceholder')" class="w-full"
    @visible-change="remote.handleVisibleChange"
  >
    <el-option
      v-for="item in options"
      :key="item.id"
      :label="`#${item.id} · P${item.problem_id} ${item.problem_title} (@${item.username})`"
      :value="item.id"
      class="submission-option"
    >
      <div class="sub-option-inner">
        <div class="sub-top">
          <span class="selector-id mono">#{{ item.id }}</span>
          <ResultBadge :status="item.status" :result="item.result" compact />
          <span class="selector-title" :title="`#${item.problem_id} ${item.problem_title}`">
            #{{ item.problem_id }} {{ item.problem_title }}
          </span>
        </div>
        <div class="sub-meta tabular-nums">
          <span>{{ item.nickname }} (@{{ item.username }})</span>
          <span>·</span>
          <span>{{ item.language_name }}</span>
          <span>·</span>
          <span>{{ formatDateTime(item.queued_at) }}</span>
        </div>
      </div>
    </el-option>

    <template v-if="remote.total.value > 0" #footer>
      <div class="selector-footer">
        <span class="selector-count tabular-nums">
          {{
            t('common.selector.showingCount', {
              shown: remote.items.value.length,
              total: remote.total.value,
            })
          }}
        </span>
        <el-button
          v-if="remote.hasMore.value"
          size="small"
          type="primary"
          link
          :loading="remote.loadingMore.value"
          @click.stop="remote.loadMore"
        >
          {{ t('common.selector.loadMore') }}
        </el-button>
        <span v-else-if="remote.reachedCap.value" class="selector-refine">
          {{ t('common.selector.refineHint') }}
        </span>
      </div>
    </template>
  </el-select>
</template>

<style scoped>
:deep(.el-select-dropdown__item.submission-option) {
  height: auto;
  line-height: 1.4;
  padding-top: 6px;
  padding-bottom: 6px;
}

.sub-option-inner {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  min-width: 0;
}

.sub-top {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.selector-id {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  flex-shrink: 0;
}

.selector-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-primary);
  font-weight: 500;
}

.sub-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.selector-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 2px 4px;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.selector-refine {
  color: var(--text-secondary);
  font-size: var(--fs-2xs);
}
</style>
