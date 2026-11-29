<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { Search, CircleCheckFilled, WarningFilled } from '@element-plus/icons-vue'
import { api, type ProblemSummary } from '@/api/client'

const router = useRouter()
const loading = ref(false)
const queryText = ref('')
const page = ref(1)
const pageSize = ref(20)
const total = ref(0)
const items = ref<ProblemSummary[]>([])

async function fetchProblems() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/problems', {
      params: {
        query: {
          q: queryText.value.trim() || undefined,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

function handleSearch() {
  page.value = 1
  fetchProblems()
}

function acRate(row: ProblemSummary): string {
  if (!row.submission_count) return '0.0%'
  return `${((row.accepted_count / row.submission_count) * 100).toFixed(1)}%`
}

watch(page, fetchProblems)
onMounted(fetchProblems)
</script>

<template>
  <div class="page-container">
    <div class="header-row">
      <div>
        <h1 class="page-title">题库</h1>
        <p class="page-subtitle">选择题目进入编程面板，支持实时判题状态推送</p>
      </div>
      <div class="search-bar">
        <el-input
          v-model="queryText"
          placeholder="搜索题号或标题..."
          clearable
          style="width: 280px"
          @keyup.enter="handleSearch"
          @clear="handleSearch"
        >
          <template #prefix>
            <el-icon><Search /></el-icon>
          </template>
        </el-input>
        <el-button type="primary" @click="handleSearch">搜索</el-button>
      </div>
    </div>

    <div class="surface-card table-wrap">
      <el-table
        v-loading="loading"
        :data="items"
        style="width: 100%"
        row-class-name="clickable-row"
        @row-click="(row: ProblemSummary) => router.push(`/problems/${row.id}`)"
      >
        <el-table-column label="状态" width="64" align="center">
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

        <el-table-column prop="id" label="#" width="84">
          <template #default="{ row }">
            <span class="mono tabular-nums id-text">{{ row.id }}</span>
          </template>
        </el-table-column>

        <el-table-column prop="title" label="题目">
          <template #default="{ row }">
            <div class="title-cell">
              <span class="problem-title">{{ row.title }}</span>
              <el-tag v-if="row.is_special_judge" size="small" type="warning" effect="plain">SPJ</el-tag>
            </div>
          </template>
        </el-table-column>

        <el-table-column label="时空限制" width="160">
          <template #default="{ row }">
            <span class="meta-text tabular-nums">
              {{ row.time_limit_ms }} ms / {{ Math.round(row.memory_limit_kb / 1024) }} MB
            </span>
          </template>
        </el-table-column>

        <el-table-column label="通过 / 提交" width="160" align="right">
          <template #default="{ row }">
            <span class="tabular-nums meta-text">
              {{ row.accepted_count }} / {{ row.submission_count }} ({{ acRate(row) }})
            </span>
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-row">
        <el-pagination
          v-model:current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          background
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.header-row {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 18px;
  flex-wrap: wrap;
}

.page-title {
  margin: 0;
  font-size: 22px;
  font-weight: 700;
}

.page-subtitle {
  margin: 4px 0 0;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.search-bar {
  display: flex;
  gap: 8px;
}

.table-wrap {
  overflow: hidden;
}

.id-text {
  font-weight: 600;
  color: var(--text-secondary);
}

.title-cell {
  display: flex;
  align-items: center;
  gap: 8px;
}

.problem-title {
  font-weight: 500;
  color: var(--text-primary);
}

.meta-text {
  font-size: 13px;
  color: var(--text-secondary);
}

.status-empty {
  color: var(--text-secondary);
  opacity: 0.4;
}

.pagination-row {
  padding: 14px 16px;
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}

:deep(.clickable-row) {
  cursor: pointer;
}
</style>
