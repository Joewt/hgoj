<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowDown,
  ArrowUp,
  Expand,
  Fold,
  Hide,
  Refresh,
  Search,
  SortDown,
  SortUp,
  Star,
  StarFilled,
  View,
} from '@element-plus/icons-vue'
import type { TagRow } from '@/api/client'
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import { DIFFICULTY_OPTIONS } from '@/utils/difficulty'

const props = defineProps<{
  tags: TagRow[]
  selectedDifficulties: string[]
  selectedTags: string[]
  tagMode: 'and' | 'or'
  selectedStatus: string
  favoriteOnly: boolean
  sortBy: string
  sortOrder: 'asc' | 'desc'
  queryText: string
  hideTags: boolean
  isLoggedIn: boolean
  pickingRandom: boolean
  hasActiveFilters: boolean
  sidebarCollapsed?: boolean
  showSidebarToggle?: boolean
  variant?: 'default' | 'drawer'
}>()

const emit = defineEmits<{
  (e: 'update:selectedDifficulties', v: string[]): void
  (e: 'update:tagMode', v: 'and' | 'or'): void
  (e: 'update:selectedStatus', v: string): void
  (e: 'update:favoriteOnly', v: boolean): void
  (e: 'update:sortBy', v: string): void
  (e: 'update:queryText', v: string): void
  (e: 'toggle-tag', slug: string): void
  (e: 'toggle-sort-order'): void
  (e: 'toggle-hide-tags'): void
  (e: 'toggle-sidebar'): void
  (e: 'apply', resetPage?: boolean): void
  (e: 'clear-all'): void
  (e: 'pick-random'): void
}>()

const { t } = useI18n()
const { tagName: tagLabel, tagGroupName } = useCatalogLabels()

const tagsExpanded = ref(false)

const STATUS_OPTIONS = ['todo', 'attempted', 'solved'] as const
const SORT_OPTIONS = [
  { value: 'id', labelKey: 'problem.filters.sortDefault' },
  { value: 'difficulty', labelKey: 'problem.filters.sortDifficulty' },
  { value: 'ac_rate', labelKey: 'problem.filters.sortAcRate' },
  { value: 'submissions', labelKey: 'problem.filters.sortSubmissions' },
  { value: 'accepted', labelKey: 'problem.filters.sortAccepted' },
] as const

const tagGroups = computed(() => {
  const map = new Map<string, TagRow[]>()
  for (const tag of props.tags) {
    const arr = map.get(tag.group_name) ?? []
    arr.push(tag)
    map.set(tag.group_name, arr)
  }
  return Array.from(map.entries()).map(([group, list]) => ({ group, list }))
})

const hotTags = computed(() => {
  const sorted = [...props.tags].sort(
    (a, b) => b.problem_count - a.problem_count || a.sort_order - b.sort_order,
  )
  return sorted.slice(0, 12)
})

function tagNameBySlug(slug: string): string {
  const found = props.tags.find((tag) => tag.slug === slug)
  return found ? tagLabel(found) : tagLabel({ slug })
}

function diffLabelByCode(code: string): string {
  const meta = DIFFICULTY_OPTIONS.find((d) => d.code === code || String(d.value) === code)
  return meta ? t(meta.labelKey) : code
}

function statusLabelOf(code: string): string {
  if (code === 'solved') return t('problem.filters.statusSolved')
  if (code === 'attempted') return t('problem.filters.statusAttempted')
  return t('problem.filters.statusTodo')
}
</script>

<template>
  <div class="stack-3 filter-bar" :class="{ 'is-drawer': variant === 'drawer' }">
    <!-- Collapsible Algorithm Tag Cloud -->
    <section v-if="tags.length > 0" class="surface-card tag-cloud-card">
      <div v-if="!tagsExpanded" class="tag-cloud-compact">
        <div class="tag-pills-row">
          <button
            v-for="tag in hotTags"
            :key="tag.id"
            type="button"
            class="tag-pill"
            :class="{ active: selectedTags.includes(tag.slug) }"
            @click="emit('toggle-tag', tag.slug)"
          >
            <!-- style-allow: backend data-driven tag color -->
            <span class="tag-dot" :style="{ backgroundColor: tag.color }" />
            <span>{{ tagLabel(tag) }}</span>
            <span class="tag-count tabular-nums">{{ tag.problem_count }}</span>
          </button>
        </div>
        <button type="button" class="expand-btn" @click="tagsExpanded = true">
          <span>{{ t('problem.tags.expandAll', { count: tags.length }) }}</span>
          <el-icon><ArrowDown /></el-icon>
        </button>
      </div>

      <div v-else class="tag-cloud-expanded">
        <div class="tag-expanded-head">
          <span class="tag-expanded-title">{{ t('problem.tags.filterTitle') }}</span>
          <div class="tag-expanded-actions">
            <el-radio-group
              v-if="selectedTags.length >= 2"
              :model-value="tagMode"
              size="small"
              @update:model-value="(v: string | number | boolean | undefined) => { emit('update:tagMode', v === 'or' ? 'or' : 'and'); emit('apply', true) }"
            >
              <el-radio-button value="and">{{ t('problem.tags.and') }}</el-radio-button>
              <el-radio-button value="or">{{ t('problem.tags.or') }}</el-radio-button>
            </el-radio-group>
            <button type="button" class="expand-btn" @click="tagsExpanded = false">
              <span>{{ t('problem.tags.collapse') }}</span>
              <el-icon><ArrowUp /></el-icon>
            </button>
          </div>
        </div>
        <div class="tag-groups-list">
          <div v-for="grp in tagGroups" :key="grp.group" class="tag-group-row">
            <span class="tag-group-name">{{ tagGroupName(grp.group) }}</span>
            <div class="tag-pills-row">
              <button
                v-for="tag in grp.list"
                :key="tag.id"
                type="button"
                class="tag-pill"
                :class="{ active: selectedTags.includes(tag.slug) }"
                @click="emit('toggle-tag', tag.slug)"
              >
                <!-- style-allow: backend data-driven tag color -->
                <span class="tag-dot" :style="{ backgroundColor: tag.color }" />
                <span>{{ tagLabel(tag) }}</span>
                <span class="tag-count tabular-nums">{{ tag.problem_count }}</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- Filter & Sort Toolbar -->
    <section class="surface-card toolbar-card">
      <div class="toolbar-row">
        <el-select
          :model-value="selectedDifficulties"
          multiple
          collapse-tags
          clearable
          class="ctrl-diff"
          :placeholder="t('problem.filters.difficultyPlaceholder')"
          @update:model-value="(v: string[]) => { emit('update:selectedDifficulties', v); emit('apply', true) }"
        >
          <el-option
            v-for="d in DIFFICULTY_OPTIONS"
            :key="d.code"
            :label="t(d.labelKey)"
            :value="d.code"
          />
        </el-select>

        <el-select
          v-if="isLoggedIn"
          :model-value="selectedStatus"
          clearable
          class="ctrl-status"
          :placeholder="t('problem.filters.statusPlaceholder')"
          @update:model-value="(v: string) => { emit('update:selectedStatus', v || ''); emit('apply', true) }"
        >
          <el-option
            v-for="s in STATUS_OPTIONS"
            :key="s"
            :label="statusLabelOf(s)"
            :value="s"
          />
        </el-select>

        <div class="sort-group">
          <el-select
            :model-value="sortBy"
            class="ctrl-sort"
            @update:model-value="(v: string) => { emit('update:sortBy', v); emit('apply', false) }"
          >
            <el-option
              v-for="o in SORT_OPTIONS"
              :key="o.value"
              :label="t(o.labelKey)"
              :value="o.value"
            />
          </el-select>
          <el-button
            :title="sortOrder === 'asc' ? t('problem.filters.sortAscTitle') : t('problem.filters.sortDescTitle')"
            :aria-label="sortOrder === 'asc' ? t('problem.filters.sortAscTitle') : t('problem.filters.sortDescTitle')"
            @click="emit('toggle-sort-order')"
          >
            <el-icon><SortUp v-if="sortOrder === 'asc'" /><SortDown v-else /></el-icon>
          </el-button>
        </div>

        <el-input
          :model-value="queryText"
          :placeholder="t('problem.filters.searchPlaceholder')"
          clearable
          class="search-input"
          @update:model-value="(v: string) => emit('update:queryText', v)"
          @keyup.enter="emit('apply', true)"
          @clear="emit('apply', true)"
        >
          <template #prefix>
            <el-icon><Search /></el-icon>
          </template>
        </el-input>

        <el-button
          v-if="isLoggedIn"
          :type="favoriteOnly ? 'warning' : undefined"
          :plain="!favoriteOnly"
          @click="emit('update:favoriteOnly', !favoriteOnly); emit('apply', true)"
        >
          <el-icon class="btn-icon"><StarFilled v-if="favoriteOnly" /><Star v-else /></el-icon>
          {{ t('problem.filters.favorite') }}
        </el-button>

        <el-button class="random-btn" type="primary" plain :loading="pickingRandom" @click="emit('pick-random')">
          <el-icon class="btn-icon"><Refresh /></el-icon>
          {{ t('problem.filters.random') }}
        </el-button>

        <el-button
          v-if="showSidebarToggle"
          class="stats-toggle"
          :aria-expanded="!sidebarCollapsed"
          aria-controls="problem-sidebar"
          :title="sidebarCollapsed ? t('problem.sidebar.showStats') : t('problem.sidebar.hideStats')"
          @click="emit('toggle-sidebar')"
        >
          <el-icon class="btn-icon"><Expand v-if="sidebarCollapsed" /><Fold v-else /></el-icon>
          {{ sidebarCollapsed ? t('problem.sidebar.showStats') : t('problem.sidebar.hideStats') }}
        </el-button>

        <el-tooltip :content="hideTags ? t('problem.tags.hideTooltipHidden') : t('problem.tags.hideTooltipVisible')">
          <el-button text @click="emit('toggle-hide-tags')">
            <el-icon class="btn-icon"><Hide v-if="hideTags" /><View v-else /></el-icon>
            {{ hideTags ? t('problem.tags.hidden') : t('problem.tags.show') }}
          </el-button>
        </el-tooltip>
      </div>

      <!-- Active Filter Chips -->
      <div v-if="hasActiveFilters" class="active-chips-row">
        <span class="chips-label">{{ t('problem.filters.activeLabel') }}</span>
        <el-tag
          v-for="d in selectedDifficulties"
          :key="`d-${d}`"
          closable
          size="small"
          @close="emit('update:selectedDifficulties', selectedDifficulties.filter((x) => x !== d)); emit('apply', true)"
        >
          {{ t('problem.filters.difficultyChip', { name: diffLabelByCode(d) }) }}
        </el-tag>
        <el-tag
          v-for="slug in selectedTags"
          :key="`t-${slug}`"
          closable
          size="small"
          type="primary"
          @close="emit('toggle-tag', slug)"
        >
          {{ tagNameBySlug(slug) }}
        </el-tag>
        <el-tag
          v-if="selectedTags.length >= 2"
          size="small"
          effect="plain"
          class="mode-chip"
          @click="emit('update:tagMode', tagMode === 'and' ? 'or' : 'and'); emit('apply', true)"
        >
          {{ t('problem.filters.modeChip', { mode: tagMode.toUpperCase() }) }}
        </el-tag>
        <el-tag
          v-if="selectedStatus"
          closable
          size="small"
          type="success"
          @close="emit('update:selectedStatus', ''); emit('apply', true)"
        >
          {{ t('problem.filters.statusChip', { status: statusLabelOf(selectedStatus) }) }}
        </el-tag>
        <el-tag
          v-if="favoriteOnly"
          closable
          size="small"
          type="warning"
          @close="emit('update:favoriteOnly', false); emit('apply', true)"
        >
          {{ t('problem.filters.favoriteOnly') }}
        </el-tag>
        <el-button link type="primary" size="small" @click="emit('clear-all')">
          {{ t('problem.filters.clearAll') }}
        </el-button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.tag-cloud-card {
  padding: var(--space-3) var(--space-4);
}

.tag-cloud-compact {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-3);
}

.tag-pills-row {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  flex: 1;
}

.tag-pill {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-pill);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: var(--fs-xs);
  cursor: pointer;
  transition: all var(--duration-fast) var(--ease-standard);
}

.tag-pill:hover {
  border-color: var(--brand-primary);
}

.tag-pill.active {
  background: var(--brand-primary);
  border-color: var(--brand-primary);
  color: var(--text-on-brand);
}

.tag-pill.active .tag-dot {
  background-color: var(--text-on-brand) !important;
}

.tag-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.tag-count {
  font-size: var(--fs-2xs);
  opacity: 0.72;
}

.expand-btn {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  border: none;
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  cursor: pointer;
  white-space: nowrap;
  padding: var(--space-1) var(--space-2);
}

.expand-btn:hover {
  color: var(--brand-primary);
}

.tag-expanded-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-3);
  flex-wrap: wrap;
  gap: var(--space-2);
}

.tag-expanded-title {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.tag-expanded-actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.tag-groups-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.tag-group-row {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
}

.tag-group-name {
  width: 82px;
  flex-shrink: 0;
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--text-secondary);
  padding-top: var(--space-1);
}

.toolbar-card {
  padding: var(--space-3) var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.toolbar-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.ctrl-diff { width: 150px; }
.ctrl-status { width: 118px; }
.ctrl-sort { width: 150px; }

.sort-group {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.search-input {
  flex: 1;
  min-width: 180px;
}

.btn-icon {
  margin-right: var(--space-1);
}

.active-chips-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
  padding-top: var(--space-2);
  border-top: 1px solid var(--border-default);
}

.chips-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.mode-chip {
  cursor: pointer;
}

@media (max-width: 767.98px) {
  .tag-group-row {
    flex-direction: column;
    gap: var(--space-1);
  }
  .ctrl-diff,
  .ctrl-status,
  .ctrl-sort {
    width: 100%;
  }
  .sort-group {
    width: 100%;
  }
}

/* 统计栏切换只在桌面显示（<1024px 统计栏固定显示在表格下方） */
.stats-toggle {
  display: none;
}

@media (min-width: 1024px) {
  .stats-toggle {
    display: inline-flex;
  }
}

/* 移动端筛选抽屉：控件占满宽度，隐藏「随机一题」这类导航型操作 */
.filter-bar.is-drawer .toolbar-row {
  flex-direction: column;
  align-items: stretch;
}

.filter-bar.is-drawer .ctrl-diff,
.filter-bar.is-drawer .ctrl-status,
.filter-bar.is-drawer .ctrl-sort,
.filter-bar.is-drawer .sort-group {
  width: 100%;
}

.filter-bar.is-drawer .search-input {
  min-width: 0;
}

.filter-bar.is-drawer .random-btn {
  display: none;
}

.filter-bar.is-drawer .tag-cloud-compact {
  flex-direction: column;
}
</style>
