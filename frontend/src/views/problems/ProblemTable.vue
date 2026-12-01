<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { CircleCheckFilled, Star, StarFilled, WarningFilled } from '@element-plus/icons-vue'
import type { ProblemSummary } from '@/api/client'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import { useResponsiveColumns } from '@/composables/useResponsiveColumns'

defineProps<{
  items: ProblemSummary[]
  loading: boolean
  loadError: string | null
  hasActiveFilters: boolean
  hideTags: boolean
  page: number
  pageSize: number
  total: number
}>()

const emit = defineEmits<{
  (e: 'update:page', v: number): void
  (e: 'open-problem', id: number): void
  (e: 'toggle-tag', slug: string): void
  (e: 'toggle-favorite', row: ProblemSummary, ev: Event): void
  (e: 'reset-filters'): void
  (e: 'retry'): void
}>()

const { t } = useI18n()

const { isColumnVisible } = useResponsiveColumns(
  [
    { key: 'status', priority: 'primary' },
    { key: 'id', priority: 'primary' },
    { key: 'title', priority: 'primary' },
    { key: 'difficulty', priority: 'primary' },
    { key: 'acRate', priority: 'secondary' },
    { key: 'favorite', priority: 'secondary' },
  ] as const,
  { hideBelow: 'md' },
)

function acRate(row: ProblemSummary): string {
  if (!row.submission_count) return '0.0%'
  return `${((row.accepted_count / row.submission_count) * 100).toFixed(1)}%`
}
</script>

<template>
  <section class="surface-card table-wrap">
    <SkeletonBlock preset="table" :rows="8" :loading="loading && items.length === 0">
      <EmptyState
        v-if="loadError"
        variant="error"
        :description="loadError"
        @retry="emit('retry')"
      />
      <EmptyState
        v-else-if="!loading && items.length === 0"
        :variant="hasActiveFilters ? 'no-result' : 'empty'"
        @reset="emit('reset-filters')"
      />
      <div v-else class="scroll-x">
        <el-table
          v-loading="loading"
          :data="items"
          class="w-full"
          row-class-name="clickable-row"
          @row-click="(row: ProblemSummary) => emit('open-problem', row.id)"
        >
          <el-table-column :label="t('common.fields.status')" width="68" align="center">
            <template #default="{ row }">
              <el-icon v-if="row.user_status === 'solved'" color="var(--verdict-ac)" :size="18">
                <CircleCheckFilled />
              </el-icon>
              <el-icon v-else-if="row.user_status === 'attempted'" color="var(--verdict-tle)" :size="18">
                <WarningFilled />
              </el-icon>
              <span v-else class="status-empty">-</span>
            </template>
          </el-table-column>

          <el-table-column prop="id" label="#" width="68">
            <template #default="{ row }">
              <span class="mono tabular-nums id-text">{{ row.id }}</span>
            </template>
          </el-table-column>

          <el-table-column prop="title" :label="t('common.fields.problem')" min-width="220">
            <template #default="{ row }">
              <div class="title-cell">
                <div class="title-line">
                  <span class="problem-title">{{ row.title }}</span>
                  <el-tag v-if="row.is_special_judge" size="small" type="warning" effect="plain">
                    SPJ
                  </el-tag>
                </div>
                <div v-if="!hideTags && row.tags && row.tags.length > 0" class="row-tags">
                  <span
                    v-for="tag in row.tags.slice(0, 3)"
                    :key="tag.id"
                    class="mini-tag"
                    @click.stop="emit('toggle-tag', tag.slug)"
                  >
                    {{ tag.name }}
                  </span>
                  <span v-if="row.tags.length > 3" class="mini-tag muted">
                    +{{ row.tags.length - 3 }}
                  </span>
                </div>
              </div>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.difficulty')" width="112" align="center">
            <template #default="{ row }">
              <DifficultyBadge :difficulty="row.difficulty" />
            </template>
          </el-table-column>

          <el-table-column
            v-if="isColumnVisible('acRate')"
            :label="t('problem.table.acceptRate')"
            width="132"
            align="right"
          >
            <template #default="{ row }">
              <div class="rate-cell tabular-nums">
                <span class="rate-main">{{ acRate(row) }}</span>
                <span class="rate-sub">{{ row.accepted_count }}/{{ row.submission_count }}</span>
              </div>
            </template>
          </el-table-column>

          <el-table-column v-if="isColumnVisible('favorite')" label="" width="48" align="center">
            <template #default="{ row }">
              <button
                type="button"
                class="fav-btn"
                :class="{ active: row.is_favorited }"
                :title="row.is_favorited ? t('problem.table.favoriteRemove') : t('problem.table.favoriteAdd')"
                :aria-label="row.is_favorited ? t('problem.table.favoriteRemove') : t('problem.table.favoriteAdd')"
                @click="emit('toggle-favorite', row, $event)"
              >
                <el-icon :size="16">
                  <StarFilled v-if="row.is_favorited" />
                  <Star v-else />
                </el-icon>
              </button>
            </template>
          </el-table-column>
        </el-table>
      </div>

      <div v-if="!loadError && total > 0" class="pagination-row">
        <el-pagination
          :current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          background
          @update:current-page="(v: number) => emit('update:page', v)"
        />
      </div>
    </SkeletonBlock>
  </section>
</template>

<style scoped>
.table-wrap {
  overflow: hidden;
}

.id-text {
  font-weight: var(--fw-semibold);
  color: var(--text-secondary);
}

.title-cell {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.title-line {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.problem-title {
  font-weight: var(--fw-medium);
  color: var(--text-primary);
}

.row-tags {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}

.mini-tag {
  font-size: var(--fs-2xs);
  padding: 1px var(--space-2);
  border-radius: var(--radius-xs);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  border: 1px solid var(--border-default);
}

.mini-tag:hover {
  color: var(--brand-primary);
  border-color: var(--brand-primary);
}

.mini-tag.muted {
  opacity: 0.7;
}

.rate-cell {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  line-height: var(--lh-tight);
}

.rate-main {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.rate-sub {
  font-size: var(--fs-2xs);
  color: var(--text-secondary);
}

.fav-btn {
  border: none;
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  padding: var(--space-1);
  border-radius: var(--radius-sm);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.fav-btn:hover {
  background: var(--bg-subtle);
  color: var(--favorite);
}

.fav-btn.active {
  color: var(--favorite);
}

.status-empty {
  color: var(--text-secondary);
  opacity: 0.4;
}

.pagination-row {
  padding: var(--space-3) var(--space-4);
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}

:deep(.clickable-row) {
  cursor: pointer;
}
</style>
