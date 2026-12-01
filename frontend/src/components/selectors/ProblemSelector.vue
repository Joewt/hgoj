<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { api } from '@/api/client'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import { useRemoteSelect } from '@/composables/useRemoteSelect'

export interface ProblemOption {
  id: number
  title: string
  difficulty?: number
  is_visible?: boolean
  accepted_count?: number
  submission_count?: number
}

const props = withDefaults(
  defineProps<{
    modelValue: number | number[] | null
    multiple?: boolean
    scope?: 'admin' | 'public'
    disabledIds?: number[]
    initialOptions?: ProblemOption[]
    placeholder?: string
    clearable?: boolean
    disabled?: boolean
    size?: 'small' | 'default' | 'large'
  }>(),
  {
    multiple: false,
    scope: 'public',
    disabledIds: () => [],
    initialOptions: () => [],
    placeholder: undefined,
    clearable: true,
    disabled: false,
    size: 'default',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: number | number[] | null]
  select: [value: ProblemOption | ProblemOption[] | null]
  change: [value: number | number[] | null]
}>()

const { t } = useI18n()

function normalizeProblemQuery(raw: string): string {
  const trimmed = raw.trim()
  if (!trimmed) return ''
  const match = trimmed.match(/^[#pP](\d+)$/)
  return match ? match[1] : trimmed
}

const remote = useRemoteSelect<ProblemOption>({
  pageSize: 20,
  maxLoaded: 100,
  debounceMs: 250,
  async fetchPage(rawQuery, page, pageSize) {
    const q = normalizeProblemQuery(rawQuery) || undefined
    if (props.scope === 'admin') {
      const { data } = await api.GET('/api/v1/admin/problems', {
        params: { query: { q, page, page_size: pageSize } },
      })
      return {
        items: (data?.items ?? []).map((p) => ({
          id: p.id,
          title: p.title,
          difficulty: p.difficulty,
          is_visible: p.is_visible,
          accepted_count: p.accepted_count,
          submission_count: p.submission_count,
        })),
        total: data?.total ?? 0,
      }
    }
    const { data } = await api.GET('/api/v1/problems', {
      params: { query: { q, page, page_size: pageSize } },
    })
    return {
      items: (data?.items ?? []).map((p) => ({
        id: p.id,
        title: p.title,
        difficulty: p.difficulty,
        is_visible: p.is_visible,
        accepted_count: p.accepted_count,
        submission_count: p.submission_count,
      })),
      total: data?.total ?? 0,
    }
  },
  async fetchById(id) {
    const { data } = await api.GET('/api/v1/problems/{id}', {
      params: { path: { id } },
    })
    if (!data) return null
    return {
      id: data.id,
      title: data.title,
      difficulty: data.difficulty,
      is_visible: data.is_visible,
      accepted_count: data.accepted_count,
      submission_count: data.submission_count,
    }
  },
})

const selectedIdList = computed<number[]>(() => {
  if (props.multiple) {
    return Array.isArray(props.modelValue) ? props.modelValue : []
  }
  return typeof props.modelValue === 'number' && props.modelValue > 0 ? [props.modelValue] : []
})

const disabledSet = computed(() => new Set(props.disabledIds))

const options = computed(() => remote.getDisplayOptions(selectedIdList.value))

const internalValue = computed({
  get() {
    if (props.multiple) {
      return Array.isArray(props.modelValue) ? props.modelValue : []
    }
    return typeof props.modelValue === 'number' ? props.modelValue : undefined
  },
  set(val: number | number[] | undefined) {
    if (props.multiple) {
      const arr = Array.isArray(val) ? val : []
      emit('update:modelValue', arr)
      emit(
        'select',
        arr
          .map((id) => remote.getCachedById(id))
          .filter((item): item is ProblemOption => item !== null),
      )
      emit('change', arr)
    } else {
      const next = typeof val === 'number' ? val : null
      emit('update:modelValue', next)
      emit('select', remote.getCachedById(next))
      emit('change', next)
    }
  },
})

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

watch(
  () => props.scope,
  () => {
    remote.reset(false)
  },
)
</script>

<template>
  <el-select
    v-model="internalValue"
    :multiple="multiple"
    :collapse-tags="multiple"
    :collapse-tags-tooltip="multiple"
    :max-collapse-tags="multiple ? 3 : 1"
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
    :placeholder="placeholder ?? t('common.selector.problemPlaceholder')" class="w-full"
    @visible-change="remote.handleVisibleChange"
  >
    <el-option
      v-for="item in options"
      :key="item.id"
      :label="`#${item.id} ${item.title}`"
      :value="item.id"
      :disabled="disabledSet.has(item.id) && !selectedIdList.includes(item.id)"
    >
      <div class="selector-option-row">
        <span class="selector-id mono">#{{ item.id }}</span>
        <span class="selector-title" :title="item.title">{{ item.title }}</span>
        <span class="selector-badges">
          <DifficultyBadge v-if="item.difficulty !== undefined" :difficulty="item.difficulty" compact />
          <el-tag
            v-if="scope === 'admin' && item.is_visible === false"
            size="small"
            type="info"
            effect="plain"
          >
            {{ t('common.selector.hiddenBadge') }}
          </el-tag>
        </span>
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
.selector-option-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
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
}

.selector-badges {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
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
