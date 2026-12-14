<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { api, type ContestRow } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import PageHeader from '@/components/ui/PageHeader.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { useResponsiveColumns } from '@/composables/useResponsiveColumns'

const { t } = useI18n()
const router = useRouter()
const loading = ref(false)
const loadedOnce = ref(false)
const loadError = ref(false)
const items = ref<ContestRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)

const { isColumnVisible } = useResponsiveColumns([
  { key: 'id', priority: 'primary' },
  { key: 'title', priority: 'primary' },
  { key: 'status', priority: 'primary' },
  { key: 'startAt', priority: 'secondary' },
  { key: 'duration', priority: 'secondary' },
  { key: 'problemCount', priority: 'secondary' },
])

async function fetchContests() {
  loading.value = true
  loadError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/contests', {
      params: { query: { page: page.value, page_size: pageSize.value } },
    })
    if (error || !data) {
      loadError.value = true
      return
    }
    items.value = data.items
    total.value = data.total
    loadedOnce.value = true
  } catch {
    loadError.value = true
  } finally {
    loading.value = false
  }
}

function contestStatus(c: ContestRow): { labelKey: string; type: 'info' | 'success' | 'warning' } {
  const now = Date.now()
  const s = new Date(c.start_at).getTime()
  const e = new Date(c.end_at).getTime()
  if (now < s) return { labelKey: 'contests.status.notStarted', type: 'warning' }
  if (now <= e) return { labelKey: 'contests.status.running', type: 'success' }
  return { labelKey: 'contests.status.ended', type: 'info' }
}

function durationText(c: ContestRow): string {
  const mins = Math.max(0, Math.round((new Date(c.end_at).getTime() - new Date(c.start_at).getTime()) / 60000))
  const h = Math.floor(mins / 60)
  const m = mins % 60
  return h > 0 ? `${h}h ${m}m` : `${m}m`
}

watch(page, fetchContests)
onMounted(fetchContests)
</script>

<template>
  <div class="page-container">
    <PageHeader :title="t('contests.title')" :subtitle="t('contests.subtitle')" />

    <div class="surface-card table-wrap">
      <SkeletonBlock v-if="loading && !loadedOnce" preset="table" :rows="6" :loading="true" />
      <EmptyState v-else-if="loadError && !loadedOnce" variant="error" @retry="fetchContests" />
      <div v-else class="scroll-x">
        <el-table
          v-loading="loading"
          :data="items"
          class="w-full"
          row-class-name="clickable-row"
          @row-click="(row: ContestRow) => router.push(`/contests/${row.id}`)"
        >
          <el-table-column prop="id" label="#" width="74">
            <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
          </el-table-column>
          <el-table-column prop="title" :label="t('contests.table.name')" min-width="260">
            <template #default="{ row }">
              <div class="cluster">
                <span class="contest-title">{{ row.title }}</span>
                <el-tag size="small" effect="plain">
                  {{ row.scoring_rule === 'leetcode' ? 'LeetCode' : row.scoring_rule.toUpperCase() }}
                </el-tag>
                <el-tag v-if="row.is_rated" type="success" size="small" effect="plain">Rated</el-tag>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.status')" width="100">
            <template #default="{ row }">
              <el-tag :type="contestStatus(row).type" size="small">
                {{ t(contestStatus(row).labelKey) }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column v-if="isColumnVisible('startAt')" :label="t('common.fields.startAt')" width="180">
            <template #default="{ row }">
              <span class="tabular-nums meta">{{ formatDateTime(row.start_at) }}</span>
            </template>
          </el-table-column>
          <el-table-column v-if="isColumnVisible('duration')" :label="t('contests.table.duration')" width="100" align="right">
            <template #default="{ row }">
              <span class="tabular-nums meta">{{ durationText(row) }}</span>
            </template>
          </el-table-column>
          <el-table-column v-if="isColumnVisible('problemCount')" :label="t('contests.table.problemCount')" width="80" align="right">
            <template #default="{ row }">
              <span class="tabular-nums meta">{{ row.problem_count }}</span>
            </template>
          </el-table-column>
          <template #empty>
            <EmptyState
              compact
              :variant="loadError ? 'error' : 'empty'"
              @retry="fetchContests"
            />
          </template>
        </el-table>
      </div>

      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>
  </div>
</template>

<style scoped>
.table-wrap { overflow: hidden; }
.contest-title { font-weight: var(--fw-semibold); }
.meta { font-size: var(--fs-sm); color: var(--text-secondary); }
.pager { padding: var(--space-3) var(--space-4); display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
:deep(.clickable-row) { cursor: pointer; }
</style>
