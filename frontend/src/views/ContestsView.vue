<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { api, type ContestRow } from '@/api/client'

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

function contestStatus(c: ContestRow): { label: string; type: 'info' | 'success' | 'warning' } {
  const now = Date.now()
  const s = new Date(c.start_at).getTime()
  const e = new Date(c.end_at).getTime()
  if (now < s) return { label: '未开始', type: 'warning' }
  if (now <= e) return { label: '进行中', type: 'success' }
  return { label: '已结束', type: 'info' }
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
        <h1 class="page-title">比赛</h1>
        <p class="page-sub">支持 ACM 实时罚时榜与 OI 部分分赛制</p>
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
        <el-table-column prop="title" label="比赛名称" min-width="240">
          <template #default="{ row }">
            <div style="display: flex; align-items: center; gap: 8px">
              <span style="font-weight: 600">{{ row.title }}</span>
              <el-tag size="small" effect="plain">{{ row.scoring_rule.toUpperCase() }}</el-tag>
            </div>
          </template>
        </el-table-column>
        <el-table-column label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="contestStatus(row).type" size="small">
              {{ contestStatus(row).label }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="开始时间" width="180">
          <template #default="{ row }">
            <span class="tabular-nums meta">{{ new Date(row.start_at).toLocaleString() }}</span>
          </template>
        </el-table-column>
        <el-table-column label="时长" width="100" align="right">
          <template #default="{ row }">
            <span class="tabular-nums meta">{{ durationText(row) }}</span>
          </template>
        </el-table-column>
        <el-table-column label="题数" width="80" align="right">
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
