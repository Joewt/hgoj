<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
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
import MarkdownEditor from '@/components/MarkdownEditor.vue'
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
import PageHeader from '@/components/ui/PageHeader.vue'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const isAdmin = computed(() => auth.isAdmin)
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
const initialSolutionsLocked = ref(false)
const saving = ref(false)
const importingFps = ref(false)
const fpsInputRef = ref<HTMLInputElement | null>(null)
const importingPackage = ref(false)
const importInputRef = ref<HTMLInputElement | null>(null)
const importPreviewOpen = ref(false)
const importingPreview = ref(false)
const importApplying = ref(false)
const importToken = ref('')
const importPreview = ref<{
  package_sha256?: string
  problems: { title: string; format: string; test_case_count: number; has_checker: boolean; solution_count: number; subtask_count: number; warnings: string[]; skipped: string[] }[]
  warnings: string[]
} | null>(null)
const importApplyResult = ref<{
  importedCount: number
  failed: { title: string; error: string }[]
  warnings: string[]
} | null>(null)
const packageInputRef = ref<HTMLInputElement | null>(null)
const form = reactive({
  title: '',
  difficulty: 0,
  bank_id: null as number | null,
  tag_ids: [] as number[],
  time_limit_ms: 1000,
  memory_limit_kb: 262144,
  is_special_judge: false,
  is_visible: true,
  solutions_locked: false,
  statement_md: '',
  input_md: '',
  output_md: '',
  sample_input: '',
  sample_output: '',
  samples: [] as { input: string; output: string; explanation: string }[],
  hint_md: '',
  source: '',
})

const tagGroups = computed(() => {
  const map = new Map<string, TagRow[]>()
  for (const tag of tags.value) {
    const arr = map.get(tag.group_name) ?? []
    arr.push(tag)
    map.set(tag.group_name, arr)
  }
  return Array.from(map.entries()).map(([group, list]) => ({ group, list }))
})

async function fetchTaxonomy() {
  const [bRes, tRes] = isAdmin.value
    ? await Promise.all([api.GET('/api/v1/admin/problem-banks'), api.GET('/api/v1/admin/tags')])
    : await Promise.all([api.GET('/api/v1/problem-banks'), api.GET('/api/v1/tags')])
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
  if (page.value === 1) {
    fetchList()
  } else {
    page.value = 1
  }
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
    if (error || !data) throw new Error(extractApiError(error, 'adminProblems.batch.failed'))
    ElMessage.success(t('adminProblems.batch.success', { count: data.updated_count }))
    batchVisible.value = false
    selectedRows.value = []
    await fetchList()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('adminProblems.batch.failed'))
  } finally {
    batchSaving.value = false
  }
}

function openCreate() {
  editingId.value = null
  const mainBank = banks.value.find((b) => b.slug === 'main') ?? banks.value[0]
  initialSolutionsLocked.value = false
  Object.assign(form, {
    title: '',
    difficulty: 0,
    bank_id: mainBank?.id ?? null,
    tag_ids: [],
    time_limit_ms: 1000,
    memory_limit_kb: 262144,
    is_special_judge: false,
    is_visible: true,
    solutions_locked: false,
    statement_md: '',
    input_md: '',
    output_md: '',
    sample_input: '',
    sample_output: '',
    samples: [{ input: '', output: '', explanation: '' }],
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
    ElMessage.error(extractApiError(error, 'adminProblems.form.loadFailed'))
    return
  }
  editingId.value = id
  initialSolutionsLocked.value = data.solutions_locked
  Object.assign(form, {
    title: data.title,
    difficulty: data.difficulty,
    bank_id: data.bank_id ?? null,
    tag_ids: (data.tags ?? []).map((tag) => tag.id),
    time_limit_ms: data.time_limit_ms,
    memory_limit_kb: data.memory_limit_kb,
    is_special_judge: data.is_special_judge,
    is_visible: data.is_visible,
    solutions_locked: data.solutions_locked,
    statement_md: data.statement_md,
    input_md: data.input_md,
    output_md: data.output_md,
    sample_input: data.sample_input,
    sample_output: data.sample_output,
    samples:
      Array.isArray(data.samples) && data.samples.length > 0
        ? data.samples.map((s) => ({
            input: s.input ?? '',
            output: s.output ?? '',
            explanation: s.explanation ?? '',
          }))
        : data.sample_input || data.sample_output
          ? [{ input: data.sample_input, output: data.sample_output, explanation: '' }]
          : [],
    hint_md: data.hint_md,
    source: data.source ?? '',
  })
  dialogVisible.value = true
}

function addSampleRow() {
  if (form.samples.length >= 20) return
  form.samples.push({ input: '', output: '', explanation: '' })
}

function removeSampleRow(idx: number) {
  form.samples.splice(idx, 1)
}

function moveSampleRow(idx: number, delta: number) {
  const next = idx + delta
  if (next < 0 || next >= form.samples.length) return
  const [item] = form.samples.splice(idx, 1)
  if (item) form.samples.splice(next, 0, item)
}

async function handleSave() {
  saving.value = true
  try {
    const cleanedSamples = form.samples.filter(
      (s) => s.input.length > 0 || s.output.length > 0 || s.explanation.trim().length > 0,
    )
    const firstSample = cleanedSamples[0]
    const { solutions_locked: locked, ...problemForm } = form
    const payload = {
      ...problemForm,
      sample_input: firstSample?.input ?? '',
      sample_output: firstSample?.output ?? '',
      samples: cleanedSamples,
      source: form.source.trim() || null,
    }
    const wasCreate = editingId.value === null
    let savedId: number | null = editingId.value
    if (wasCreate) {
      const { data, error } = await api.POST('/api/v1/admin/problems', {
        body: payload,
      })
      if (error || !data) throw new Error(extractApiError(error, 'adminProblems.form.createFailed'))
      savedId = data.id
      // Switch dialog into edit mode immediately so a retry on lock update never creates a duplicate problem
      editingId.value = savedId
    } else {
      const { error } = await api.PATCH('/api/v1/admin/problems/{id}', {
        params: { path: { id: editingId.value! } },
        body: payload,
      })
      if (error) throw new Error(extractApiError(error, 'adminProblems.form.updateFailed'))
    }
    if (savedId !== null && locked !== initialSolutionsLocked.value) {
      const { error: lockError } = await api.PATCH('/api/v1/admin/problems/{id}/solutions-lock', {
        params: { path: { id: savedId } },
        body: { locked },
      })
      if (lockError) {
        await fetchList()
        throw new Error(extractApiError(lockError, 'adminProblems.form.lockUpdateFailed'))
      }
      initialSolutionsLocked.value = locked
    }
    ElMessage.success(t(wasCreate ? 'adminProblems.form.createSuccess' : 'adminProblems.form.updateSuccess'))
    dialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminProblems.form.saveFailed'))
  } finally {
    saving.value = false
  }
}

async function handleDelete(row: ProblemSummary) {
  try {
    await ElMessageBox.confirm(
      t('adminProblems.remove.confirm', { id: row.id, title: row.title }),
      t('adminProblems.remove.title'),
      {
        type: 'warning',
      },
    )
    const { error } = await api.DELETE('/api/v1/admin/problems/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'adminProblems.remove.failed'))
    ElMessage.success(t('adminProblems.remove.success'))
    await fetchList()
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('adminProblems.remove.failed'))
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
    ElMessage.success(t('adminProblems.fps.importSuccess', { count: res.imported_count }))
    await fetchList()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('adminProblems.fps.importFailed'))
  } finally {
    importingFps.value = false
    input.value = ''
  }
}

function exportFps(id: number) {
  window.open(`/api/v1/admin/problems/${id}/export/fps`, '_blank')
}

async function exportPackage(id: number) {
  const { data, error } = await api.POST('/api/v1/admin/problems/{id}/export/package/ticket', {
    params: { path: { id } },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'adminProblems.package.exportFailed'))
    return
  }
  window.open(data.url, '_blank', 'noopener')
}

async function onImportSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  importingPreview.value = true
  try {
    const res = await uploadMultipart<{ token: string; problems: any[]; warnings: string[] }>(
      '/api/v1/admin/problems/import/preview',
      file,
      'file',
    )
    importToken.value = res.token
    importPreview.value = res
    importApplyResult.value = null
    importPreviewOpen.value = true
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('adminProblems.import.failed'))
  } finally {
    importingPreview.value = false
    input.value = ''
  }
}

async function applyImport() {
  if (!importToken.value) return
  importApplying.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/problems/import/apply', {
      body: { token: importToken.value },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'adminProblems.import.failed'))
      return
    }
    importApplyResult.value = {
      importedCount: data.imported.length,
      failed: data.failed ?? [],
      warnings: data.warnings ?? [],
    }
    if (data.failed.length > 0 || data.warnings.length > 0) {
      ElMessage.warning(
        t('adminProblems.import.partialFailed', {
          imported: data.imported.length,
          failed: data.failed.length,
        }),
      )
    } else {
      ElMessage.success(t('adminProblems.import.imported', { count: data.imported.length }))
      importPreviewOpen.value = false
    }
    await fetchList()
  } finally {
    importApplying.value = false
  }
}

async function onPackageSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  importingPackage.value = true
  try {
    const { data: ticket, error } = await api.POST('/api/v1/admin/problems/import/package/ticket')
    if (error || !ticket) throw new Error(extractApiError(error, 'adminProblems.package.ticketFailed'))
    const result = await new Promise<{ problem_id: number; title: string }>((resolve, reject) => {
      const form = new FormData()
      form.append('file', file, file.name)
      const xhr = new XMLHttpRequest()
      xhr.open('POST', ticket.url)
      xhr.setRequestHeader('Authorization', `Bearer ${ticket.ticket}`)
      xhr.onerror = () => reject(new Error(t('adminProblems.package.importFailed')))
      xhr.onload = () => {
        let body: unknown = null
        try {
          body = JSON.parse(xhr.responseText)
        } catch {
          body = null
        }
        if (xhr.status >= 200 && xhr.status < 300) {
          resolve(body as { problem_id: number; title: string })
        } else {
          reject(new Error(extractApiError(body as never, 'adminProblems.package.importFailed')))
        }
      }
      xhr.send(form)
    })
    ElMessage.success(t('adminProblems.package.importSuccess', { id: result.problem_id }))
    await fetchList()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('adminProblems.package.importFailed'))
  } finally {
    importingPackage.value = false
    input.value = ''
  }
}

watch(page, fetchList)
onMounted(async () => {
  await fetchTaxonomy()
  await fetchList()
})
</script>

<template>
  <div>
    <PageHeader sticky :title="t('adminProblems.title')" :subtitle="t('adminProblems.subtitle')">
      <template #actions>
        <input
          ref="fpsInputRef"
          type="file"
          accept=".xml"
          hidden
          :disabled="importingFps"
          @change="onFpsSelected"
        />
        <input
          ref="packageInputRef"
          type="file"
          accept=".zip"
          hidden
          :disabled="importingPackage"
          @change="onPackageSelected"
        />
        <el-button :icon="Upload" :loading="importingFps" @click="fpsInputRef?.click()">
          {{ t('adminProblems.actions.importFps') }}
        </el-button>
        <el-button :icon="Upload" :loading="importingPackage" @click="packageInputRef?.click()">
          {{ t('adminProblems.actions.importPackage') }}
        </el-button>
        <input
          ref="importInputRef"
          type="file"
          accept=".zip"
          hidden
          :disabled="importingPreview"
          @change="onImportSelected"
        />
        <el-button :icon="Upload" :loading="importingPreview" @click="importInputRef?.click()">
          {{ t('adminProblems.actions.importBundle') }}
        </el-button>
        <el-button type="primary" :icon="Plus" @click="openCreate">
          {{ t('adminProblems.actions.create') }}
        </el-button>
      </template>
    </PageHeader>

    <div class="surface-card filter-bar">
      <el-input
        v-model="q"
        :placeholder="t('adminProblems.filters.searchPlaceholder')"
        clearable
        style="width: 220px"
        @keyup.enter="handleFilterChange"
        @clear="handleFilterChange"
      />
      <el-select
        v-model="filterBank"
        clearable
        :placeholder="t('adminProblems.filters.bankPlaceholder')"
        style="width: 140px"
        @change="handleFilterChange"
      >
        <el-option v-for="b in banks" :key="b.id" :label="b.name" :value="b.slug" />
      </el-select>
      <el-select
        v-model="filterDifficulty"
        clearable
        :placeholder="t('adminProblems.filters.difficultyPlaceholder')"
        style="width: 120px"
        @change="handleFilterChange"
      >
        <el-option v-for="d in DIFFICULTY_OPTIONS" :key="d.code" :label="t(d.labelKey)" :value="d.code" />
      </el-select>
      <el-select
        v-model="filterTag"
        clearable
        filterable
        :placeholder="t('adminProblems.filters.tagPlaceholder')"
        style="width: 150px"
        @change="handleFilterChange"
      >
        <el-option-group v-for="g in tagGroups" :key="g.group" :label="g.group">
          <el-option v-for="tag in g.list" :key="tag.id" :label="tag.name" :value="tag.slug" />
        </el-option-group>
      </el-select>

      <div v-if="isAdmin && selectedRows.length > 0" class="batch-bar">
        <span class="batch-hint">{{ t('adminProblems.batch.selected', { count: selectedRows.length }) }}</span>
        <el-button size="small" type="primary" plain :icon="PriceTag" @click="openBatchDialog">
          {{ t('adminProblems.batch.open') }}
        </el-button>
      </div>
    </div>

    <div class="surface-card table-card">
      <div class="scroll-x">
      <el-table
          v-loading="loading"
          :data="items" class="w-full"
          @selection-change="onSelectionChange"
        >
          <el-table-column v-if="isAdmin" type="selection" width="44" />
          <el-table-column prop="id" label="#" width="72">
            <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
          </el-table-column>
          <el-table-column prop="title" :label="t('adminProblems.table.titleAndTags')" min-width="240">
            <template #default="{ row }">
              <div class="admin-title-cell">
                <span class="admin-title-text">{{ row.title }}</span>
                <div v-if="row.tags && row.tags.length > 0" class="admin-tag-row">
                  <span v-for="tag in row.tags.slice(0, 4)" :key="tag.id" class="mini-tag">
                    {{ tag.name }}
                  </span>
                  <span v-if="row.tags.length > 4" class="mini-tag">+{{ row.tags.length - 4 }}</span>
                </div>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.bank')" width="110">
            <template #default="{ row }">
              <span class="meta-text">{{ row.bank?.name ?? t('adminProblems.table.unassignedBank') }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.difficulty')" width="88" align="center">
            <template #default="{ row }">
              <DifficultyBadge :difficulty="row.difficulty" compact />
            </template>
          </el-table-column>
          <el-table-column :label="t('adminProblems.visibility.label')" width="82">
            <template #default="{ row }">
              <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
                {{ row.is_visible ? t('adminProblems.visibility.public') : t('adminProblems.visibility.hidden') }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminProblems.table.testCases')" width="76" align="center">
            <template #default="{ row }"><span class="tabular-nums">{{ row.test_case_count }}</span></template>
          </el-table-column>
          <el-table-column :label="t('common.fields.actions')" width="380" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="FolderOpened" @click="router.push(`/admin/problems/${row.id}/data`)">
                {{ t('adminProblems.actions.data') }}
              </el-button>
              <el-button size="small" :icon="Download" @click="exportFps(row.id)">FPS</el-button>
              <el-button size="small" :icon="Download" @click="exportPackage(row.id)">{{ t('adminProblems.actions.exportPackage') }}</el-button>
              <el-button size="small" :icon="Edit" @click="openEdit(row.id)">{{ t('common.actions.edit') }}</el-button>
              <el-button size="small" type="danger" plain :icon="Delete" :title="t('common.actions.delete')" :aria-label="t('common.actions.delete')" @click="handleDelete(row)" />
            </template>
          </el-table-column>
        </el-table>
      </div>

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
    <el-dialog
      v-model="dialogVisible"
      :title="editingId ? t('adminProblems.form.editTitle', { id: editingId }) : t('adminProblems.form.createTitle')"
      width="780px"
    >
      <el-form label-position="top">
        <el-form-item :label="t('common.fields.title')">
          <el-input v-model="form.title" :placeholder="t('adminProblems.form.titlePlaceholder')" />
        </el-form-item>

        <div class="grid-3">
          <el-form-item :label="t('adminProblems.form.bank')">
            <el-select v-model="form.bank_id" clearable :placeholder="t('adminProblems.form.bankPlaceholder')" class="w-full">
              <el-option v-for="b in banks" :key="b.id" :label="b.name" :value="b.id" />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('adminProblems.form.difficulty')">
            <el-select v-model="form.difficulty" class="w-full">
              <el-option
                v-for="d in DIFFICULTY_OPTIONS"
                :key="d.value"
                :label="t(d.labelKey)"
                :value="d.value"
              />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('adminProblems.form.switches')">
            <div style="display: flex; gap: 16px; padding-top: 4px">
              <el-checkbox v-model="form.is_visible">{{ t('adminProblems.form.publicVisible') }}</el-checkbox>
              <el-checkbox v-model="form.is_special_judge">SPJ</el-checkbox>
              <el-checkbox v-model="form.solutions_locked">{{ t('adminProblems.form.solutionsLocked') }}</el-checkbox>
            </div>
          </el-form-item>
        </div>

        <el-form-item :label="t('adminProblems.form.tags')">
          <el-select
            v-model="form.tag_ids"
            multiple
            filterable
            :placeholder="t('adminProblems.form.tagsPlaceholder')" class="w-full"
          >
            <el-option-group v-for="g in tagGroups" :key="g.group" :label="g.group">
              <el-option v-for="tag in g.list" :key="tag.id" :label="tag.name" :value="tag.id" />
            </el-option-group>
          </el-select>
        </el-form-item>

        <div class="grid-2">
          <el-form-item :label="t('adminProblems.form.timeLimit')">
            <el-input-number v-model="form.time_limit_ms" :min="100" :max="300000" :step="500" class="w-full" />
          </el-form-item>
          <el-form-item :label="t('adminProblems.form.memoryLimit')">
            <el-input-number v-model="form.memory_limit_kb" :min="1024" :max="1048576" :step="65536" class="w-full" />
          </el-form-item>
        </div>

        <el-form-item :label="t('adminProblems.form.statement')">
          <MarkdownEditor v-model="form.statement_md" :rows="6" purpose="problem" :scope-id="editingId" :placeholder="t('adminProblems.form.statementPlaceholder')" />
        </el-form-item>

        <div class="grid-2">
          <el-form-item :label="t('adminProblems.form.inputFormat')">
            <MarkdownEditor v-model="form.input_md" :rows="4" purpose="problem" :scope-id="editingId" :placeholder="t('adminProblems.form.inputFormatPlaceholder')" />
          </el-form-item>
          <el-form-item :label="t('adminProblems.form.outputFormat')">
            <MarkdownEditor v-model="form.output_md" :rows="4" purpose="problem" :scope-id="editingId" :placeholder="t('adminProblems.form.outputFormatPlaceholder')" />
          </el-form-item>
        </div>

        <div class="samples-editor">
          <div class="samples-editor-head">
            <span class="samples-editor-title">{{ t('adminProblems.form.samplesTitle') }}</span>
            <el-button size="small" plain :disabled="form.samples.length >= 20" @click="addSampleRow">
              + {{ t('adminProblems.form.addSample') }}
            </el-button>
          </div>
          <p v-if="form.samples.length === 0" class="samples-empty-hint">
            {{ t('adminProblems.form.samplesEmptyHint') }}
          </p>
          <div v-for="(sample, idx) in form.samples" :key="idx" class="sample-editor-card">
            <div class="sample-editor-card-head">
              <span class="sample-editor-label">
                {{ t('adminProblems.form.sampleGroupLabel', { index: idx + 1 }) }}
              </span>
              <div class="sample-editor-actions">
                <el-button size="small" text :disabled="idx === 0" @click="moveSampleRow(idx, -1)">
                  {{ t('adminProblems.form.moveUp') }}
                </el-button>
                <el-button
                  size="small"
                  text
                  :disabled="idx === form.samples.length - 1"
                  @click="moveSampleRow(idx, 1)"
                >
                  {{ t('adminProblems.form.moveDown') }}
                </el-button>
                <el-button size="small" text type="danger" @click="removeSampleRow(idx)">
                  {{ t('adminProblems.form.removeSample') }}
                </el-button>
              </div>
            </div>
            <div class="grid-2">
              <el-form-item :label="t('adminProblems.form.sampleInput')">
                <el-input v-model="sample.input" type="textarea" :rows="3" class="mono" />
              </el-form-item>
              <el-form-item :label="t('adminProblems.form.sampleOutput')">
                <el-input v-model="sample.output" type="textarea" :rows="3" class="mono" />
              </el-form-item>
            </div>
            <el-form-item :label="t('adminProblems.form.sampleExplanation')">
              <el-input
                v-model="sample.explanation"
                :placeholder="t('adminProblems.form.sampleExplanationPlaceholder')"
                maxlength="2000"
              />
            </el-form-item>
          </div>
        </div>

        <div class="grid-2">
          <el-form-item :label="t('adminProblems.form.hint')">
            <MarkdownEditor v-model="form.hint_md" :rows="3" purpose="problem" :scope-id="editingId" :placeholder="t('adminProblems.form.hintPlaceholder')" />
          </el-form-item>
          <el-form-item :label="t('adminProblems.form.source')">
            <el-input v-model="form.source" />
          </el-form-item>
        </div>
      </el-form>

      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">{{ t('common.actions.save') }}</el-button>
      </template>
    </el-dialog>

    <!-- Batch Update Dialog -->
    <el-dialog
      v-model="batchVisible"
      :title="t('adminProblems.batch.title', { count: selectedRows.length })"
      width="540px"
    >
      <el-form label-position="top">
        <el-form-item>
          <el-checkbox v-model="batchForm.applyBank">{{ t('adminProblems.batch.applyBank') }}</el-checkbox>
          <el-select
            v-if="batchForm.applyBank"
            v-model="batchForm.bank_id"
            :placeholder="t('adminProblems.batch.bankPlaceholder')"
            style="width: 100%; margin-top: 8px"
          >
            <el-option v-for="b in banks" :key="b.id" :label="b.name" :value="b.id" />
          </el-select>
        </el-form-item>

        <el-form-item>
          <el-checkbox v-model="batchForm.applyDifficulty">{{ t('adminProblems.batch.applyDifficulty') }}</el-checkbox>
          <el-select
            v-if="batchForm.applyDifficulty"
            v-model="batchForm.difficulty"
            style="width: 100%; margin-top: 8px"
          >
            <el-option v-for="d in DIFFICULTY_OPTIONS" :key="d.value" :label="t(d.labelKey)" :value="d.value" />
          </el-select>
        </el-form-item>

        <el-form-item>
          <el-checkbox v-model="batchForm.applyVisible">{{ t('adminProblems.batch.applyVisible') }}</el-checkbox>
          <el-radio-group v-if="batchForm.applyVisible" v-model="batchForm.is_visible" style="margin-left: 16px">
            <el-radio :value="true">{{ t('adminProblems.visibility.public') }}</el-radio>
            <el-radio :value="false">{{ t('adminProblems.visibility.hidden') }}</el-radio>
          </el-radio-group>
        </el-form-item>

        <el-form-item :label="t('adminProblems.batch.tagLabel')">
          <el-radio-group v-model="batchForm.tagAction">
            <el-radio value="none">{{ t('adminProblems.batch.tagNone') }}</el-radio>
            <el-radio value="add">{{ t('adminProblems.batch.tagAdd') }}</el-radio>
            <el-radio value="remove">{{ t('adminProblems.batch.tagRemove') }}</el-radio>
            <el-radio value="replace">{{ t('adminProblems.batch.tagReplace') }}</el-radio>
          </el-radio-group>
          <el-select
            v-if="batchForm.tagAction !== 'none'"
            v-model="batchForm.tag_ids"
            multiple
            filterable
            :placeholder="t('adminProblems.batch.tagPlaceholder')"
            style="width: 100%; margin-top: 8px"
          >
            <el-option-group v-for="g in tagGroups" :key="g.group" :label="g.group">
              <el-option v-for="tag in g.list" :key="tag.id" :label="tag.name" :value="tag.id" />
            </el-option-group>
          </el-select>
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="batchVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="batchSaving" @click="handleBatchSave">{{ t('adminProblems.batch.submit') }}</el-button>
      </template>
    </el-dialog>
    <el-dialog v-model="importPreviewOpen" :title="t('adminProblems.import.title')" width="760px">
      <p class="hint">{{ t('adminProblems.import.hint') }}</p>
      <p v-if="importPreview?.package_sha256" class="hint mono">
        {{ t('adminProblems.import.packageHash') }}: {{ importPreview.package_sha256 }}
      </p>
      <el-table :data="importPreview?.problems ?? []" size="small">
        <el-table-column prop="title" :label="t('adminProblems.fields.title')" min-width="200" />
        <el-table-column prop="format" :label="t('adminProblems.import.format')" width="100" />
        <el-table-column prop="test_case_count" :label="t('adminProblems.import.tests')" width="90" align="right" />
        <el-table-column prop="solution_count" :label="t('adminProblems.import.solutions')" width="100" align="right" />
        <el-table-column prop="subtask_count" :label="t('adminProblems.import.subtasks')" width="100" align="right" />
        <el-table-column :label="t('adminProblems.import.spj')" width="70">
          <template #default="{ row }">{{ row.has_checker ? '✓' : '-' }}</template>
        </el-table-column>
      </el-table>
      <div v-if="importPreview?.warnings?.length" class="import-warnings">
        <div v-for="w in importPreview.warnings" :key="w" class="warn">⚠ {{ w }}</div>
      </div>
      <div v-for="(p, idx) in importPreview?.problems ?? []" :key="idx" class="import-warnings">
        <div v-for="w in p.warnings" :key="w" class="warn">⚠ {{ w }}</div>
        <div v-for="w in p.skipped" :key="w" class="skip">↷ {{ w }}</div>
      </div>
      <div v-if="importApplyResult" class="import-warnings">
        <div v-for="w in importApplyResult.warnings" :key="w" class="warn">⚠ {{ w }}</div>
        <div v-for="f in importApplyResult.failed" :key="f.title" class="warn">
          ✕ {{ f.title }}: {{ f.error }}
        </div>
      </div>
      <template #footer>
        <el-button @click="importPreviewOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button
          v-if="!importApplyResult"
          type="primary"
          :loading="importApplying"
          @click="applyImport"
        >
          {{ t('adminProblems.import.apply') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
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
  font-size: var(--fs-sm);
  font-weight: 600;
  color: var(--brand-primary);
}
.table-card { overflow: hidden; }
.admin-title-cell { display: flex; flex-direction: column; gap: 4px; }
.admin-title-text { font-weight: 500; }
.admin-tag-row { display: flex; flex-wrap: wrap; gap: 4px; }
.mini-tag {
  font-size: var(--fs-2xs);
  padding: 1px 6px;
  border-radius: var(--radius-xs);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  border: 1px solid var(--border-default);
}
.meta-text { font-size: var(--fs-sm); color: var(--text-secondary); }
.pager { padding: var(--space-3) var(--space-4); display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
.grid-3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
.samples-editor {
  margin-bottom: var(--space-4);
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
}
.samples-editor-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-3);
}
.samples-editor-title {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}
.samples-empty-hint {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.sample-editor-card {
  padding: var(--space-3);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  margin-bottom: var(--space-3);
}
.sample-editor-card:last-child {
  margin-bottom: 0;
}
.sample-editor-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-2);
}
.sample-editor-label {
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}
.sample-editor-actions {
  display: flex;
  gap: var(--space-1);
}
</style>
