<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Plus,
  FolderOpened,
  Edit,
  Delete,
  Upload,
  Download,
  PriceTag,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  uploadMultipart,
  type FpsImportResponse,
  type ProblemBankRow,
  type ProblemSummary,
  type TagRow,
} from '@/api/client'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import { DIFFICULTY_OPTIONS } from '@/utils/difficulty'

const router = useRouter()
const loading = ref(false)
const items = ref<ProblemSummary[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)

// Filters
const q = ref('')
const filterBank = ref('')
const filterDifficulty = ref('')
const filterTag = ref('')

// Taxonomy options
const banks = ref<ProblemBankRow[]>([])
const tags = ref<TagRow[]>([])

// Selection & batch dialog
const selectedRows = ref<ProblemSummary[]>([])
const batchVisible = ref(false)
const batchSaving = ref(false)
const batchForm = reactive({
  applyBank: false,
  bank_id: null as number | null,
  applyDifficulty: false,
  difficulty: 100,
  applyVisible: false,
  is_visible: true,
  tagAction: 'none' as 'none' | 'add' | 'remove' | 'replace',
  tag_ids: [] as number[],
})

const dialogVisible = ref(false)
const editingId = ref<number | null>(null)
const saving = ref(false)
const importingFps = ref(false)
const fpsInputRef = ref<HTMLInputElement | null>(null)
const form = reactive({
  title: '',
  difficulty: 0,
  bank_id: null as number | null,
  tag_ids: [] as number[],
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

const tagGroups = computed(() => {
  const map = new Map<string, TagRow[]>()
  for (const t of tags.value) {
    const arr = map.get(t.group_name) ?? []
    arr.push(t)
    map.set(t.group_name, arr)
  }
  return Array.from(map.entries()).map(([group, list]) => ({ group, list }))
})

async function fetchTaxonomy() {
  const [bRes, tRes] = await Promise.all([
    api.GET('/api/v1/admin/problem-banks'),
    api.GET('/api/v1/admin/tags'),
  ])
  if (bRes.data) banks.value = bRes.data
  if (tRes.data) tags.value = tRes.data
}

async function fetchList() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/problems', {
      params: {
        query: {
          q: q.value.trim() || undefined,
          bank: filterBank.value || undefined,
          difficulty: filterDifficulty.value || undefined,
          tags: filterTag.value || undefined,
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

function handleFilterChange() {
  page.value = 1
  fetchList()
}

function onSelectionChange(rows: ProblemSummary[]) {
  selectedRows.value = rows
}

function openBatchDialog() {
  if (selectedRows.value.length === 0) return
  batchForm.applyBank = false
  batchForm.bank_id = banks.value[0]?.id ?? null
  batchForm.applyDifficulty = false
  batchForm.difficulty = 200
  batchForm.applyVisible = false
  batchForm.is_visible = true
  batchForm.tagAction = 'none'
  batchForm.tag_ids = []
  batchVisible.value = true
}

async function handleBatchSave() {
  if (selectedRows.value.length === 0) return
  const body: {
    problem_ids: number[]
    bank_id?: number | null
    difficulty?: number | null
    is_visible?: boolean | null
    add_tag_ids?: number[] | null
    remove_tag_ids?: number[] | null
    replace_tag_ids?: number[] | null
  } = {
    problem_ids: selectedRows.value.map((r) => r.id),
  }
  if (batchForm.applyBank) body.bank_id = batchForm.bank_id
  if (batchForm.applyDifficulty) body.difficulty = batchForm.difficulty
  if (batchForm.applyVisible) body.is_visible = batchForm.is_visible
  if (batchForm.tagAction === 'add') body.add_tag_ids = batchForm.tag_ids
  if (batchForm.tagAction === 'remove') body.remove_tag_ids = batchForm.tag_ids
  if (batchForm.tagAction === 'replace') body.replace_tag_ids = batchForm.tag_ids

  batchSaving.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/problems/batch', { body })
    if (error || !data) throw new Error(extractApiError(error, '批量操作失败'))
    ElMessage.success(`已更新 ${data.updated_count} 道题目`)
    batchVisible.value = false
    selectedRows.value = []
    await fetchList()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '批量操作失败')
  } finally {
    batchSaving.value = false
  }
}

function openCreate() {
  editingId.value = null
  const mainBank = banks.value.find((b) => b.slug === 'main') ?? banks.value[0]
  Object.assign(form, {
    title: '',
    difficulty: 0,
    bank_id: mainBank?.id ?? null,
    tag_ids: [],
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
    difficulty: data.difficulty,
    bank_id: data.bank_id ?? null,
    tag_ids: (data.tags ?? []).map((t) => t.id),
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
onMounted(async () => {
  await fetchTaxonomy()
  await fetchList()
})
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">题目管理</h1>
        <p class="sub">管理题面、分区与 4 级难度、算法标签、批量打标、测试数据及 FPS 导入导出</p>
      </div>
      <div class="actions">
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

    <div class="surface-card filter-bar">
      <el-input
        v-model="q"
        placeholder="搜索题号 / 标题 / 来源"
        clearable
        style="width: 220px"
        @keyup.enter="handleFilterChange"
        @clear="handleFilterChange"
      />
      <el-select
        v-model="filterBank"
        clearable
        placeholder="题库分区"
        style="width: 140px"
        @change="handleFilterChange"
      >
        <el-option v-for="b in banks" :key="b.id" :label="b.name" :value="b.slug" />
      </el-select>
      <el-select
        v-model="filterDifficulty"
        clearable
        placeholder="难度"
        style="width: 120px"
        @change="handleFilterChange"
      >
        <el-option v-for="d in DIFFICULTY_OPTIONS" :key="d.code" :label="d.label" :value="d.code" />
      </el-select>
      <el-select
        v-model="filterTag"
        clearable
        filterable
        placeholder="算法标签"
        style="width: 150px"
        @change="handleFilterChange"
      >
        <el-option-group v-for="g in tagGroups" :key="g.group" :label="g.group">
          <el-option v-for="t in g.list" :key="t.id" :label="t.name" :value="t.slug" />
        </el-option-group>
      </el-select>

      <div v-if="selectedRows.length > 0" class="batch-bar">
        <span class="batch-hint">已选 {{ selectedRows.length }} 题</span>
        <el-button size="small" type="primary" plain :icon="PriceTag" @click="openBatchDialog">
          批量分类 / 打标
        </el-button>
      </div>
    </div>

    <div class="surface-card table-card">
      <el-table
        v-loading="loading"
        :data="items"
        style="width: 100%"
        @selection-change="onSelectionChange"
      >
        <el-table-column type="selection" width="44" />
        <el-table-column prop="id" label="#" width="72">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="title" label="标题与标签" min-width="240">
          <template #default="{ row }">
            <div class="admin-title-cell">
              <span class="admin-title-text">{{ row.title }}</span>
              <div v-if="row.tags && row.tags.length > 0" class="admin-tag-row">
                <span v-for="t in row.tags.slice(0, 4)" :key="t.id" class="mini-tag">
                  {{ t.name }}
                </span>
                <span v-if="row.tags.length > 4" class="mini-tag">+{{ row.tags.length - 4 }}</span>
              </div>
            </div>
          </template>
        </el-table-column>
        <el-table-column label="分区" width="110">
          <template #default="{ row }">
            <span class="meta-text">{{ row.bank?.name ?? '未分区' }}</span>
          </template>
        </el-table-column>
        <el-table-column label="难度" width="88" align="center">
          <template #default="{ row }">
            <DifficultyBadge :difficulty="row.difficulty" compact />
          </template>
        </el-table-column>
        <el-table-column label="可见性" width="82">
          <template #default="{ row }">
            <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
              {{ row.is_visible ? '公开' : '隐藏' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="测试点" width="76" align="center">
          <template #default="{ row }"><span class="tabular-nums">{{ row.test_case_count }}</span></template>
        </el-table-column>
        <el-table-column label="操作" width="290" align="right">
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
        <el-pagination
          v-model:current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          background
        />
      </div>
    </div>

    <!-- Single Problem Create / Edit Dialog -->
    <el-dialog v-model="dialogVisible" :title="editingId ? `编辑题目 #${editingId}` : '新建题目'" width="780px">
      <el-form label-position="top">
        <el-form-item label="标题">
          <el-input v-model="form.title" placeholder="例如：A + B Problem" />
        </el-form-item>

        <div class="grid-3">
          <el-form-item label="所属分区">
            <el-select v-model="form.bank_id" clearable placeholder="选择分区" style="width: 100%">
              <el-option v-for="b in banks" :key="b.id" :label="b.name" :value="b.id" />
            </el-select>
          </el-form-item>
          <el-form-item label="难度分级">
            <el-select v-model="form.difficulty" style="width: 100%">
              <el-option
                v-for="d in DIFFICULTY_OPTIONS"
                :key="d.value"
                :label="d.label"
                :value="d.value"
              />
            </el-select>
          </el-form-item>
          <el-form-item label="开关">
            <div style="display: flex; gap: 16px; padding-top: 4px">
              <el-checkbox v-model="form.is_visible">公开可见</el-checkbox>
              <el-checkbox v-model="form.is_special_judge">SPJ</el-checkbox>
            </div>
          </el-form-item>
        </div>

        <el-form-item label="算法标签（可多选）">
          <el-select
            v-model="form.tag_ids"
            multiple
            filterable
            placeholder="选择考察的算法与知识点标签"
            style="width: 100%"
          >
            <el-option-group v-for="g in tagGroups" :key="g.group" :label="g.group">
              <el-option v-for="t in g.list" :key="t.id" :label="t.name" :value="t.id" />
            </el-option-group>
          </el-select>
        </el-form-item>

        <div class="grid-2">
          <el-form-item label="时间限制 (ms)">
            <el-input-number v-model="form.time_limit_ms" :min="100" :max="300000" :step="500" style="width: 100%" />
          </el-form-item>
          <el-form-item label="内存限制 (KB)">
            <el-input-number v-model="form.memory_limit_kb" :min="1024" :max="1048576" :step="65536" style="width: 100%" />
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

    <!-- Batch Update Dialog -->
    <el-dialog v-model="batchVisible" :title="`批量分类 / 打标（已选 ${selectedRows.length} 题）`" width="540px">
      <el-form label-position="top">
        <el-form-item>
          <el-checkbox v-model="batchForm.applyBank">批量设置题库分区</el-checkbox>
          <el-select
            v-if="batchForm.applyBank"
            v-model="batchForm.bank_id"
            placeholder="选择目标分区"
            style="width: 100%; margin-top: 8px"
          >
            <el-option v-for="b in banks" :key="b.id" :label="b.name" :value="b.id" />
          </el-select>
        </el-form-item>

        <el-form-item>
          <el-checkbox v-model="batchForm.applyDifficulty">批量设置难度分级</el-checkbox>
          <el-select
            v-if="batchForm.applyDifficulty"
            v-model="batchForm.difficulty"
            style="width: 100%; margin-top: 8px"
          >
            <el-option v-for="d in DIFFICULTY_OPTIONS" :key="d.value" :label="d.label" :value="d.value" />
          </el-select>
        </el-form-item>

        <el-form-item>
          <el-checkbox v-model="batchForm.applyVisible">批量设置可见性</el-checkbox>
          <el-radio-group v-if="batchForm.applyVisible" v-model="batchForm.is_visible" style="margin-left: 16px">
            <el-radio :value="true">公开</el-radio>
            <el-radio :value="false">隐藏</el-radio>
          </el-radio-group>
        </el-form-item>

        <el-form-item label="标签批量操作">
          <el-radio-group v-model="batchForm.tagAction">
            <el-radio value="none">不修改</el-radio>
            <el-radio value="add">追加标签</el-radio>
            <el-radio value="remove">移除标签</el-radio>
            <el-radio value="replace">覆盖标签</el-radio>
          </el-radio-group>
          <el-select
            v-if="batchForm.tagAction !== 'none'"
            v-model="batchForm.tag_ids"
            multiple
            filterable
            placeholder="选择目标标签"
            style="width: 100%; margin-top: 8px"
          >
            <el-option-group v-for="g in tagGroups" :key="g.group" :label="g.group">
              <el-option v-for="t in g.list" :key="t.id" :label="t.name" :value="t.id" />
            </el-option-group>
          </el-select>
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="batchVisible = false">取消</el-button>
        <el-button type="primary" :loading="batchSaving" @click="handleBatchSave">应用批量修改</el-button>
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
  margin-bottom: 14px;
  flex-wrap: wrap;
}
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.actions { display: flex; gap: 8px; }
.filter-bar {
  padding: 12px 14px;
  margin-bottom: 14px;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.batch-bar {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 10px;
}
.batch-hint {
  font-size: 13px;
  font-weight: 600;
  color: var(--brand-primary);
}
.table-card { overflow: hidden; }
.admin-title-cell { display: flex; flex-direction: column; gap: 4px; }
.admin-title-text { font-weight: 500; }
.admin-tag-row { display: flex; flex-wrap: wrap; gap: 4px; }
.mini-tag {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--bg-subtle);
  color: var(--text-secondary);
  border: 1px solid var(--border-default);
}
.meta-text { font-size: 13px; color: var(--text-secondary); }
.pager { padding: 12px 16px; display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
.grid-3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
