<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, FolderOpened, Edit, Delete, Upload, Download } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  uploadMultipart,
  type FpsImportResponse,
  type ProblemSummary,
} from '@/api/client'

const router = useRouter()
const loading = ref(false)
const items = ref<ProblemSummary[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const q = ref('')

const dialogVisible = ref(false)
const editingId = ref<number | null>(null)
const saving = ref(false)
const importingFps = ref(false)
const fpsInputRef = ref<HTMLInputElement | null>(null)
const form = reactive({
  title: '',
  time_limit_ms: 1000,
  memory_limit_kb: 262144,
  is_special_judge: false,
  is_visible: true,
  statement_md: '',
  input_md: '',
  output_md: '',
  sample_input: '',
  sample_output: '',
  hint_md: '',
  source: '',
})

async function fetchList() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/problems', {
      params: { query: { q: q.value.trim() || undefined, page: page.value, page_size: pageSize.value } },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editingId.value = null
  Object.assign(form, {
    title: '',
    time_limit_ms: 1000,
    memory_limit_kb: 262144,
    is_special_judge: false,
    is_visible: true,
    statement_md: '',
    input_md: '',
    output_md: '',
    sample_input: '',
    sample_output: '',
    hint_md: '',
    source: '',
  })
  dialogVisible.value = true
}

async function openEdit(id: number) {
  const { data, error } = await api.GET('/api/v1/problems/{id}', {
    params: { path: { id } },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, '加载题目失败'))
    return
  }
  editingId.value = id
  Object.assign(form, {
    title: data.title,
    time_limit_ms: data.time_limit_ms,
    memory_limit_kb: data.memory_limit_kb,
    is_special_judge: data.is_special_judge,
    is_visible: data.is_visible,
    statement_md: data.statement_md,
    input_md: data.input_md,
    output_md: data.output_md,
    sample_input: data.sample_input,
    sample_output: data.sample_output,
    hint_md: data.hint_md,
    source: data.source ?? '',
  })
  dialogVisible.value = true
}

async function handleSave() {
  saving.value = true
  try {
    if (editingId.value === null) {
      const { error } = await api.POST('/api/v1/admin/problems', {
        body: {
          ...form,
          source: form.source.trim() || null,
        },
      })
      if (error) throw new Error(extractApiError(error, '创建失败'))
      ElMessage.success('题目创建成功')
    } else {
      const { error } = await api.PATCH('/api/v1/admin/problems/{id}', {
        params: { path: { id: editingId.value } },
        body: {
          ...form,
          source: form.source.trim() || null,
        },
      })
      if (error) throw new Error(extractApiError(error, '更新失败'))
      ElMessage.success('题目已更新')
    }
    dialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '保存失败')
  } finally {
    saving.value = false
  }
}

async function handleDelete(row: ProblemSummary) {
  try {
    await ElMessageBox.confirm(`确认删除题目 #${row.id} ${row.title}？`, '删除确认', {
      type: 'warning',
    })
    const { error } = await api.DELETE('/api/v1/admin/problems/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '删除失败'))
    ElMessage.success('已删除')
    await fetchList()
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : '删除失败')
    }
  }
}

async function onFpsSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  importingFps.value = true
  try {
    const res = await uploadMultipart<FpsImportResponse>(
      '/api/v1/admin/problems/import/fps',
      file,
      'file',
    )
    ElMessage.success(`成功导入 ${res.imported_count} 道 FPS 题目`)
    await fetchList()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : 'FPS 导入失败')
  } finally {
    importingFps.value = false
    input.value = ''
  }
}

function exportFps(id: number) {
  window.open(`/api/v1/admin/problems/${id}/export/fps`, '_blank')
}

watch(page, fetchList)
onMounted(fetchList)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">题目管理</h1>
        <p class="sub">管理题面、时空限制、测试数据、SPJ 及 FPS 题库导入导出</p>
      </div>
      <div class="actions">
        <el-input
          v-model="q"
          placeholder="搜索题号/标题"
          clearable
          style="width: 220px"
          @keyup.enter="page = 1; fetchList()"
        />
        <input
          ref="fpsInputRef"
          type="file"
          accept=".xml"
          hidden
          :disabled="importingFps"
          @change="onFpsSelected"
        />
        <el-button :icon="Upload" :loading="importingFps" @click="fpsInputRef?.click()">
          导入 FPS XML
        </el-button>
        <el-button type="primary" :icon="Plus" @click="openCreate">新建题目</el-button>
      </div>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column prop="id" label="#" width="80">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="title" label="标题" min-width="220" />
        <el-table-column label="可见性" width="90">
          <template #default="{ row }">
            <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
              {{ row.is_visible ? '公开' : '隐藏' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="测试点" width="90" align="center">
          <template #default="{ row }"><span class="tabular-nums">{{ row.test_case_count }}</span></template>
        </el-table-column>
        <el-table-column label="SPJ" width="76" align="center">
          <template #default="{ row }">
            <el-tag v-if="row.is_special_judge" type="warning" size="small">SPJ</el-tag>
            <span v-else>-</span>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="320" align="right">
          <template #default="{ row }">
            <el-button size="small" :icon="FolderOpened" @click="router.push(`/admin/problems/${row.id}/data`)">
              数据
            </el-button>
            <el-button size="small" :icon="Download" @click="exportFps(row.id)">FPS</el-button>
            <el-button size="small" :icon="Edit" @click="openEdit(row.id)">编辑</el-button>
            <el-button size="small" type="danger" plain :icon="Delete" @click="handleDelete(row)" />
          </template>
        </el-table-column>
      </el-table>

      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>

    <el-dialog v-model="dialogVisible" :title="editingId ? `编辑题目 #${editingId}` : '新建题目'" width="760px">
      <el-form label-position="top">
        <el-form-item label="标题">
          <el-input v-model="form.title" placeholder="例如：A + B Problem" />
        </el-form-item>

        <div class="grid-3">
          <el-form-item label="时间限制 (ms)">
            <el-input-number v-model="form.time_limit_ms" :min="100" :max="300000" :step="500" style="width: 100%" />
          </el-form-item>
          <el-form-item label="内存限制 (KB)">
            <el-input-number v-model="form.memory_limit_kb" :min="1024" :max="1048576" :step="65536" style="width: 100%" />
          </el-form-item>
          <el-form-item label="开关">
            <div style="display: flex; gap: 16px; padding-top: 4px">
              <el-checkbox v-model="form.is_visible">公开可见</el-checkbox>
              <el-checkbox v-model="form.is_special_judge">SPJ</el-checkbox>
            </div>
          </el-form-item>
        </div>

        <el-form-item label="题目描述 (Markdown / LaTeX)">
          <el-input v-model="form.statement_md" type="textarea" :rows="4" />
        </el-form-item>

        <div class="grid-2">
          <el-form-item label="输入格式 (Markdown)">
            <el-input v-model="form.input_md" type="textarea" :rows="3" />
          </el-form-item>
          <el-form-item label="输出格式 (Markdown)">
            <el-input v-model="form.output_md" type="textarea" :rows="3" />
          </el-form-item>
        </div>

        <div class="grid-2">
          <el-form-item label="样例输入">
            <el-input v-model="form.sample_input" type="textarea" :rows="3" class="mono" />
          </el-form-item>
          <el-form-item label="样例输出">
            <el-input v-model="form.sample_output" type="textarea" :rows="3" class="mono" />
          </el-form-item>
        </div>

        <div class="grid-2">
          <el-form-item label="提示 (可选)">
            <el-input v-model="form.hint_md" type="textarea" :rows="2" />
          </el-form-item>
          <el-form-item label="来源 (可选)">
            <el-input v-model="form.source" />
          </el-form-item>
        </div>
      </el-form>

      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">保存</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
}
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.actions { display: flex; gap: 8px; }
.table-card { overflow: hidden; }
.pager { padding: 12px 16px; display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
.grid-3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
