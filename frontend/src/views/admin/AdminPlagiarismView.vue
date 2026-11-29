<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { Search, View } from '@element-plus/icons-vue'
import { api, extractApiError, type PlagiarismMatchRow } from '@/api/client'

const loading = ref(false)
const items = ref<PlagiarismMatchRow[]>([])
const contestId = ref<string>('')
const problemId = ref<string>('')
const minSimilarity = ref<number>(75)

const compareVisible = ref(false)
const compareLoading = ref(false)
const activeMatch = ref<PlagiarismMatchRow | null>(null)
const leftSource = ref('')
const rightSource = ref('')

async function fetchMatches() {
  loading.value = true
  try {
    const cid = contestId.value.trim() ? Number(contestId.value.trim()) : undefined
    const pid = problemId.value.trim() ? Number(problemId.value.trim()) : undefined
    const { data, error } = await api.GET('/api/v1/admin/plagiarism', {
      params: {
        query: {
          contest_id: Number.isFinite(cid) ? cid : undefined,
          problem_id: Number.isFinite(pid) ? pid : undefined,
          min_similarity: minSimilarity.value,
          limit: 100,
        },
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, '加载查重记录失败'))
      return
    }
    items.value = data ?? []
  } finally {
    loading.value = false
  }
}

async function openCompare(row: PlagiarismMatchRow) {
  activeMatch.value = row
  leftSource.value = ''
  rightSource.value = ''
  compareVisible.value = true
  compareLoading.value = true
  try {
    const [aRes, bRes] = await Promise.all([
      api.GET('/api/v1/submissions/{id}/source', { params: { path: { id: row.submission_id } } }),
      api.GET('/api/v1/submissions/{id}/source', {
        params: { path: { id: row.matched_submission_id } },
      }),
    ])
    leftSource.value = aRes.data?.source ?? '（无权查看该提交源码）'
    rightSource.value = bRes.data?.source ?? '（无权查看该提交源码）'
  } finally {
    compareLoading.value = false
  }
}

onMounted(fetchMatches)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">代码查重 (SIM)</h1>
        <p class="sub">基于 Token 归一化 5-gram Dice 相似度算法自动检测疑似雷同 AC 提交（教师仅可查看自己比赛内的记录）</p>
      </div>
      <div class="filters">
        <el-input v-model="contestId" placeholder="比赛 ID" clearable style="width: 110px" />
        <el-input v-model="problemId" placeholder="题目 ID" clearable style="width: 110px" />
        <el-input-number
          v-model="minSimilarity"
          :min="50"
          :max="100"
          :step="5"
          style="width: 120px"
          controls-position="right"
        />
        <el-button type="primary" :icon="Search" @click="fetchMatches">筛选</el-button>
      </div>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column label="相似度" width="100" align="center">
          <template #default="{ row }">
            <el-tag
              :type="row.similarity_pct >= 90 ? 'danger' : row.similarity_pct >= 80 ? 'warning' : 'info'"
              effect="dark"
              size="small"
            >
              {{ row.similarity_pct }}%
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="当前提交" min-width="190">
          <template #default="{ row }">
            <span class="mono">#{{ row.submission_id }}</span>
            <span style="margin-left: 8px; font-weight: 600">{{ row.nickname }}</span>
            <span class="sub-id">@{{ row.username }}</span>
          </template>
        </el-table-column>
        <el-table-column label="雷同源提交" min-width="190">
          <template #default="{ row }">
            <span class="mono">#{{ row.matched_submission_id }}</span>
            <span style="margin-left: 8px; font-weight: 600">{{ row.matched_nickname }}</span>
            <span class="sub-id">@{{ row.matched_username }}</span>
          </template>
        </el-table-column>
        <el-table-column label="题目 / 比赛" width="160">
          <template #default="{ row }">
            <span class="mono">P{{ row.problem_id }}</span>
            <span v-if="row.contest_id" class="mono sub-id"> / C{{ row.contest_id }}</span>
          </template>
        </el-table-column>
        <el-table-column label="检测时间" width="180">
          <template #default="{ row }">
            <span class="tabular-nums" style="font-size: 12.5px">
              {{ new Date(row.created_at).toLocaleString() }}
            </span>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="120" align="right">
          <template #default="{ row }">
            <el-button size="small" type="primary" plain :icon="View" @click="openCompare(row)">
              并排对比
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <el-dialog
      v-model="compareVisible"
      :title="activeMatch ? `代码雷同对比 · 相似度 ${activeMatch.similarity_pct}%` : '代码对比'"
      width="920px"
    >
      <div v-loading="compareLoading" class="diff-grid">
        <div class="code-col">
          <div class="code-head">
            <span class="mono">#{{ activeMatch?.submission_id }}</span>
            <span>{{ activeMatch?.nickname }} (@{{ activeMatch?.username }})</span>
          </div>
          <pre class="code-pre mono">{{ leftSource }}</pre>
        </div>
        <div class="code-col">
          <div class="code-head">
            <span class="mono">#{{ activeMatch?.matched_submission_id }}</span>
            <span>{{ activeMatch?.matched_nickname }} (@{{ activeMatch?.matched_username }})</span>
          </div>
          <pre class="code-pre mono">{{ rightSource }}</pre>
        </div>
      </div>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; gap: 12px; margin-bottom: 18px; flex-wrap: wrap; }
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.filters { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
.table-card { overflow: hidden; }
.sub-id { margin-left: 6px; font-size: 12px; color: var(--text-secondary); }
.diff-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
.code-col { border: 1px solid var(--border-default); border-radius: 8px; overflow: hidden; background: var(--bg-subtle); }
.code-head { padding: 8px 12px; border-bottom: 1px solid var(--border-default); display: flex; gap: 8px; font-size: 12.5px; font-weight: 600; background: var(--bg-surface); }
.code-pre { margin: 0; padding: 12px; font-size: 12.5px; line-height: 1.55; max-height: 460px; overflow: auto; white-space: pre; }
</style>
