<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { api, type ContestRow } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const router = useRouter()
const loading = ref(false)
const items = ref<ContestRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)

async function fetchContests() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/contests', {
      params: { query: { page: page.value, page_size: pageSize.value } },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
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
    <div class="head-row">
      <div>
        <h1 class="page-title">{{ t('contests.title') }}</h1>
        <p class="page-sub">{{ t('contests.subtitle') }}</p>
      </div>
    </div>

    <div class="surface-card table-wrap">
      <el-table
        v-loading="loading"
        :data="items"
        style="width: 100%"
        row-class-name="clickable-row"
        @row-click="(row: ContestRow) => router.push(`/contests/${row.id}`)"
      >
        <el-table-column prop="id" label="#" width="80">
          <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="title" :label="t('contests.table.name')" min-width="240">
          <template #default="{ row }">
            <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap">
              <span style="font-weight: 600">{{ row.title }}</span>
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
        <el-table-column :label="t('common.fields.startAt')" width="180">
          <template #default="{ row }">
            <span class="tabular-nums meta">{{ formatDateTime(row.start_at) }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('contests.table.duration')" width="100" align="right">
          <template #default="{ row }">
            <span class="tabular-nums meta">{{ durationText(row) }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('contests.table.problemCount')" width="80" align="right">
          <template #default="{ row }">
            <span class="tabular-nums meta">{{ row.problem_count }}</span>
          </template>
        </el-table-column>
      </el-table>

      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>
  </div>
</template>

<style scoped>
.head-row { margin-bottom: 18px; }
.page-title { margin: 0; font-size: 22px; font-weight: 700; }
.page-sub { margin: 4px 0 0; font-size: 13.5px; color: var(--text-secondary); }
.table-wrap { overflow: hidden; }
.meta { font-size: 13px; color: var(--text-secondary); }
.pager { padding: 14px 16px; display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
:deep(.clickable-row) { cursor: pointer; }
</style>
