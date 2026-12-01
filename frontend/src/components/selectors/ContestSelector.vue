<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { api, type ContestRow } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import { useRemoteSelect } from '@/composables/useRemoteSelect'

export type ContestOption = Pick<
  ContestRow,
  'id' | 'title' | 'scoring_rule' | 'start_at' | 'end_at' | 'problem_count' | 'is_visible'
>

const props = withDefaults(
  defineProps<{
    modelValue: number | null
    initialOptions?: ContestOption[]
    placeholder?: string
    clearable?: boolean
    disabled?: boolean
    size?: 'small' | 'default' | 'large'
  }>(),
  {
    initialOptions: () => [],
    placeholder: undefined,
    clearable: true,
    disabled: false,
    size: 'default',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: number | null]
  select: [value: ContestOption | null]
  change: [value: number | null]
  loaded: [items: ContestOption[], total: number]
}>()

const { t } = useI18n()

const remote = useRemoteSelect<ContestOption>({
  pageSize: 20,
  maxLoaded: 100,
  debounceMs: 250,
  async fetchPage(rawQuery, page, pageSize) {
    const q = rawQuery.trim() || undefined
    const { data } = await api.GET('/api/v1/admin/contests', {
      params: { query: { q, page, page_size: pageSize } },
    })
    return {
      items: (data?.items ?? []).map((c) => ({
        id: c.id,
        title: c.title,
        scoring_rule: c.scoring_rule,
        start_at: c.start_at,
        end_at: c.end_at,
        problem_count: c.problem_count,
        is_visible: c.is_visible,
      })),
      total: data?.total ?? 0,
    }
  },
  async fetchById(id) {
    const { data } = await api.GET('/api/v1/contests/{id}', {
      params: { path: { id } },
    })
    if (!data?.contest) return null
    const c = data.contest
    return {
      id: c.id,
      title: c.title,
      scoring_rule: c.scoring_rule,
      start_at: c.start_at,
      end_at: c.end_at,
      problem_count: c.problem_count,
      is_visible: c.is_visible,
    }
  },
  onFirstPageLoaded(items, total, q) {
    if (!q) {
      emit('loaded', items, total)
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

function contestPhase(c: ContestOption): 'upcoming' | 'running' | 'ended' {
  const now = Date.now()
  const start = new Date(c.start_at).getTime()
  const end = new Date(c.end_at).getTime()
  if (now < start) return 'upcoming'
  if (now > end) return 'ended'
  return 'running'
}

function phaseTagType(phase: 'upcoming' | 'running' | 'ended') {
  if (phase === 'running') return 'success'
  if (phase === 'upcoming') return 'warning'
  return 'info'
}

function phaseLabel(phase: 'upcoming' | 'running' | 'ended') {
  if (phase === 'running') return t('common.selector.contestStatus.running')
  if (phase === 'upcoming') return t('common.selector.contestStatus.upcoming')
  return t('common.selector.contestStatus.ended')
}

watch(
  () => props.initialOptions,
  (list) => {
    if (list && list.length > 0) {
      remote.seedOptions(list)
    }
  },
  { immediate: true, deep: true },
)

watch(
  selectedIdList,
  (ids) => {
    if (ids.length > 0) {
      void remote.ensureSelectedLoaded(ids)
    }
  },
  { immediate: true },
)

defineExpose({
  preload: () => remote.searchImmediate(''),
})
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
    :placeholder="placeholder ?? t('common.selector.contestPlaceholder')" class="w-full"
    @visible-change="remote.handleVisibleChange"
  >
    <el-option
      v-for="item in options"
      :key="item.id"
      :label="`#${item.id} ${item.title}`"
      :value="item.id"
      class="contest-option"
    >
      <div class="contest-option-inner">
        <div class="contest-top">
          <span class="selector-id mono">#{{ item.id }}</span>
          <span class="selector-title" :title="item.title">{{ item.title }}</span>
          <span class="selector-badges">
            <el-tag size="small" effect="plain">{{ item.scoring_rule.toUpperCase() }}</el-tag>
            <el-tag size="small" :type="phaseTagType(contestPhase(item))" effect="plain">
              {{ phaseLabel(contestPhase(item)) }}
            </el-tag>
          </span>
        </div>
        <div class="contest-sub tabular-nums">
          {{ formatDateTime(item.start_at) }} ~ {{ formatDateTime(item.end_at) }}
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
:deep(.el-select-dropdown__item.contest-option) {
  height: auto;
  line-height: 1.4;
  padding-top: 6px;
  padding-bottom: 6px;
}

.contest-option-inner {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  min-width: 0;
}

.contest-top {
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

.selector-badges {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.contest-sub {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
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
