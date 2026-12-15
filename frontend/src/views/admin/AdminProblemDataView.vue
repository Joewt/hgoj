<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { UploadFilled, Download, Back } from '@element-plus/icons-vue'
import CodeEditor from '@/components/CodeEditor.vue'
import {
  api,
  extractApiError,
  uploadMultipart,
  type LanguageRow,
  type SpjUploadResponse,
  type TestDataInfo,
} from '@/api/client'

interface SubtaskDraft {
  key: string
  points: number
  depends_on: string[]
  cases: string[]
}

const { t } = useI18n()

const route = useRoute()
const router = useRouter()
const problemId = computed(() => Number(route.params.id))

const loading = ref(false)
const uploadingZip = ref(false)
const uploadingSpj = ref(false)
const info = ref<TestDataInfo | null>(null)
const spjResult = ref<SpjUploadResponse | null>(null)
const subtasks = ref<SubtaskDraft[]>([])
const savingSubtasks = ref(false)

const fileOpen = ref(false)
const fileLoading = ref(false)
const fileSaving = ref(false)
const currentFile = ref('')
const fileContent = ref('')
const fileSha = ref<string | null>(null)
const fileTooLarge = ref(false)
const fileConflict = ref(false)

const languages = ref<LanguageRow[]>([])
const solutions = ref<
  { tag: string; language_id: number; language_code?: string; source: string; is_primary: boolean }[]
>([])
const solutionOpen = ref(false)
const solutionSaving = ref(false)
const solutionForm = ref({ tag: 'main', language_id: 1, source: '', is_primary: true })

const regenOpen = ref(false)
const regenLoading = ref(false)
const regenTargetFile = ref('')
const regenTag = ref('')
const regenJobs = ref<
  {
    id: number
    input_name: string
    status: string
    result: string | null
    time_ms: number | null
    memory_kb: number | null
    output: string | null
    error_message: string | null
    testdata_sha256: string | null
  }[]
>([])

const selectedSolutionLangCode = computed(
  () => languages.value.find((l) => l.id === solutionForm.value.language_id)?.code ?? 'cpp',
)

function languageLabel(languageId: number, code?: string): string {
  const found = languages.value.find((l) => l.id === languageId)
  return found ? found.name : code ?? String(languageId)
}

async function loadData() {
  loading.value = true
  try {
    const [tdRes, langRes] = await Promise.all([
      api.GET('/api/v1/admin/problems/{id}/testdata', {
        params: { path: { id: problemId.value } },
      }),
      api.GET('/api/v1/languages'),
    ])
    if (tdRes.data) info.value = tdRes.data
    if (langRes.data) languages.value = langRes.data
    await loadSubtasks()
    await loadSolutions()
  } finally {
    loading.value = false
  }
}

async function loadSubtasks() {
  const { data } = await api.GET('/api/v1/admin/problems/{id}/subtasks', {
    params: { path: { id: problemId.value } },
  })
  subtasks.value = (data?.subtasks ?? []).map((s) => ({
    key: s.key,
    points: s.points,
    depends_on: [...(s.depends_on ?? [])],
    cases: [...(s.cases ?? [])],
  }))
}

function addSubtask() {
  const index = subtasks.value.length + 1
  subtasks.value.push({ key: `sub${index}`, points: 10, depends_on: [], cases: [] })
}

function removeSubtask(index: number) {
  subtasks.value.splice(index, 1)
}

async function editFile(name: string) {
  fileLoading.value = true
  fileOpen.value = true
  currentFile.value = name
  fileContent.value = ''
  fileSha.value = null
  fileTooLarge.value = false
  fileConflict.value = false
  try {
    const { data, error } = await api.GET('/api/v1/admin/problems/{id}/testdata/files/{name}', {
      params: { path: { id: problemId.value, name } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'adminProblemData.files.loadFailed'))
      return
    }
    fileContent.value = data.content
    fileSha.value = data.testdata_sha256 ?? null
    fileTooLarge.value = data.too_large
  } finally {
    fileLoading.value = false
  }
}

async function saveFile() {
  const ifMatch = fileSha.value || 'empty'
  fileSaving.value = true
  fileConflict.value = false
  try {
    const res = await api.PUT('/api/v1/admin/problems/{id}/testdata/files/{name}', {
      params: { path: { id: problemId.value, name: currentFile.value } },
      body: fileContent.value,
      headers: { 'If-Match': ifMatch },
    })
    const status = res.response.status
    const { data, error } = res
    if (error || !data) {
      if (status === 409) fileConflict.value = true
      ElMessage.error(extractApiError(error, 'adminProblemData.files.conflict'))
      return
    }
    info.value = data
    fileSha.value = data.testdata_sha256 ?? null
    fileOpen.value = false
    ElMessage.success(t('adminProblemData.files.saved'))
    if (data.stale_submissions > 0) {
      ElMessage.warning(t('adminProblemData.files.staleHint', { count: data.stale_submissions }))
    }
  } finally {
    fileSaving.value = false
  }
}

async function deleteFile(name: string) {
  if (!info.value?.testdata_sha256) return
  try {
    await ElMessageBox.confirm(t('common.hints.confirmDelete'), { type: 'warning' })
  } catch {
    return
  }
  const { data, error } = await api.DELETE('/api/v1/admin/problems/{id}/testdata/files/{name}', {
    params: { path: { id: problemId.value, name } },
    headers: { 'If-Match': info.value.testdata_sha256 },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'adminProblemData.files.conflict'))
    return
  }
  info.value = data
  ElMessage.success(t('adminProblemData.files.deleted'))
  if (data.stale_submissions > 0) {
    ElMessage.warning(t('adminProblemData.files.staleHint', { count: data.stale_submissions }))
  }
}

async function openRegen(name: string) {
  regenTargetFile.value = name
  regenOpen.value = true
  regenTag.value = solutions.value.find((s) => s.is_primary)?.tag ?? solutions.value[0]?.tag ?? ''
  await loadRegenJobs()
}

async function loadRegenJobs() {
  regenLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/problems/{id}/regen-jobs', {
      params: { path: { id: problemId.value } },
    })
    regenJobs.value = (data ?? []).map((job) => ({
      id: job.id,
      input_name: job.input_name,
      status: job.status,
      result: job.result ?? null,
      time_ms: job.time_ms ?? null,
      memory_kb: job.memory_kb ?? null,
      output: job.output ?? null,
      error_message: job.error_message ?? null,
      testdata_sha256: job.testdata_sha256 ?? null,
    }))
  } finally {
    regenLoading.value = false
  }
}

async function startRegen(name: string) {
  const { error } = await api.POST('/api/v1/admin/problems/{id}/testdata/files/{name}/regenerate', {
    params: { path: { id: problemId.value, name } },
    body: { tag: regenTag.value || null },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'adminProblemData.regen.failed'))
    return
  }
  ElMessage.success(t('adminProblemData.regen.queued'))
  await loadRegenJobs()
}

async function applyRegen(jobId: number) {
  const { data, error } = await api.POST('/api/v1/admin/problems/{id}/regen-jobs/{job_id}/apply', {
    params: { path: { id: problemId.value, job_id: jobId } },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'adminProblemData.regen.applyFailed'))
    return
  }
  info.value = data
  ElMessage.success(t('adminProblemData.regen.applied'))
  if (data.stale_submissions > 0) {
    ElMessage.warning(t('adminProblemData.files.staleHint', { count: data.stale_submissions }))
  }
  await loadRegenJobs()
}

async function loadSolutions() {
  const { data } = await api.GET('/api/v1/admin/problems/{id}/model-solutions', {
    params: { path: { id: problemId.value } },
  })
  solutions.value = (data ?? []).map((s) => ({
    tag: s.tag,
    language_id: s.language_id,
    language_code: s.language_code,
    source: s.source,
    is_primary: s.is_primary,
  }))
}

function editSolution(row?: { tag: string; language_id: number; source: string; is_primary: boolean }) {
  solutionForm.value = row
    ? { ...row }
    : { tag: 'main', language_id: 1, source: '', is_primary: solutions.value.length === 0 }
  solutionOpen.value = true
}

async function saveSolution() {
  solutionSaving.value = true
  try {
    const { error } = await api.PUT('/api/v1/admin/problems/{id}/model-solutions/{tag}', {
      params: { path: { id: problemId.value, tag: solutionForm.value.tag } },
      body: {
        language_id: solutionForm.value.language_id,
        source: solutionForm.value.source,
        is_primary: solutionForm.value.is_primary,
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'adminProblemData.solutions.saveFailed'))
      return
    }
    solutionOpen.value = false
    await loadSolutions()
  } finally {
    solutionSaving.value = false
  }
}

async function deleteSolution(tag: string) {
  try {
    await ElMessageBox.confirm(t('common.hints.confirmDelete'), { type: 'warning' })
  } catch {
    return
  }
  await api.DELETE('/api/v1/admin/problems/{id}/model-solutions/{tag}', {
    params: { path: { id: problemId.value, tag } },
  })
  await loadSolutions()
}

async function saveSubtasks() {
  savingSubtasks.value = true
  try {
    const { error } = await api.PUT('/api/v1/admin/problems/{id}/subtasks', {
      params: { path: { id: problemId.value } },
      body: { subtasks: subtasks.value },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'adminProblemData.subtasks.saveFailed'))
      return
    }
    ElMessage.success(t('adminProblemData.subtasks.saved'))
    await loadSubtasks()
  } finally {
    savingSubtasks.value = false
  }
}

async function onZipSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  uploadingZip.value = true
  try {
    const res = await uploadMultipart<TestDataInfo>(
      `/api/v1/admin/problems/${problemId.value}/testdata`,
      file,
      'file',
    )
    info.value = res
    ElMessage.success(t('adminProblemData.hints.uploadSuccess', { count: res.test_case_count }))
  } catch (err: unknown) {
    ElMessage.error(extractApiError(err, 'adminProblemData.hints.uploadFailed'))
  } finally {
    uploadingZip.value = false
    input.value = ''
  }
}

async function onSpjSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  uploadingSpj.value = true
  try {
    const res = await uploadMultipart<SpjUploadResponse>(
      `/api/v1/admin/problems/${problemId.value}/spj`,
      file,
      'file',
    )
    spjResult.value = res
    if (res.compiled) {
      ElMessage.success(t('adminProblemData.hints.spjCompiled'))
      await loadData()
    } else {
      ElMessage.error(t('adminProblemData.hints.spjCompileFailed'))
    }
  } catch (err: unknown) {
    ElMessage.error(extractApiError(err, 'adminProblemData.hints.spjUploadFailed'))
  } finally {
    uploadingSpj.value = false
    input.value = ''
  }
}

function downloadZip() {
  window.open(`/api/v1/admin/problems/${problemId.value}/testdata/download`, '_blank')
}

onMounted(loadData)
</script>

<template>
  <div v-loading="loading">
    <div class="head-row">
      <div class="cluster">
        <el-button :icon="Back" text @click="router.push('/admin/problems')">
          {{ t('adminProblemData.actions.backToList') }}
        </el-button>
        <h1 class="title">{{ t('adminProblemData.title', { id: problemId }) }}</h1>
      </div>
      <el-button v-if="info && info.files.length" :icon="Download" @click="downloadZip">
        {{ t('adminProblemData.actions.downloadPackage') }}
      </el-button>
    </div>

    <div class="cards-grid">
      <div class="surface-card panel">
        <h3>{{ t('adminProblemData.upload.testdataTitle') }}</h3>
        <p class="hint">
          <i18n-t keypath="adminProblemData.upload.testdataHint">
            <template #inFile><code>.in</code></template>
            <template #outFile><code>.out</code></template>
          </i18n-t>
        </p>
        <label class="upload-box">
          <el-icon :size="28" color="var(--brand-primary)"><UploadFilled /></el-icon>
          <span>
            {{
              uploadingZip
                ? t('adminProblemData.upload.zipUploading')
                : t('adminProblemData.upload.zipIdle')
            }}
          </span>
          <input type="file" accept=".zip" hidden :disabled="uploadingZip" @change="onZipSelected" />
        </label>
      </div>

      <div class="surface-card panel">
        <h3>{{ t('adminProblemData.upload.spjTitle') }}</h3>
        <p class="hint">
          <i18n-t keypath="adminProblemData.upload.spjHint">
            <template #spjC><code>spj.c</code></template>
            <template #spjCc><code>spj.cc</code></template>
            <template #tpjCc><code>tpj.cc</code></template>
            <template #testlib><code>testlib.h</code></template>
          </i18n-t>
          {{ t('adminProblemData.upload.spjStatus') }}
          <el-tag :type="info?.has_spj_binary ? 'success' : 'info'" size="small">
            {{
              info?.has_spj_binary
                ? t('adminProblemData.upload.spjReady')
                : t('adminProblemData.upload.spjNotConfigured')
            }}
          </el-tag>
        </p>
        <label class="upload-box">
          <el-icon :size="28" color="var(--verdict-tle)"><UploadFilled /></el-icon>
          <span>
            {{
              uploadingSpj
                ? t('adminProblemData.upload.spjUploading')
                : t('adminProblemData.upload.spjIdle')
            }}
          </span>
          <input type="file" accept=".c,.cc,.cpp" hidden :disabled="uploadingSpj" @change="onSpjSelected" />
        </label>
        <pre v-if="spjResult && spjResult.compiler_output" class="diag mono">{{ spjResult.compiler_output }}</pre>
      </div>
    </div>

    <div v-if="info" class="surface-card panel" style="margin-top: 18px">
      <h3>{{ t('adminProblemData.files.title', { count: info.test_case_count }) }}</h3>
      <div v-if="info.paired_cases.length" class="cases-chips">
        <el-tag v-for="c in info.paired_cases" :key="c" size="small" effect="plain" class="mono">{{ c }}</el-tag>
      </div>
      <div class="scroll-x">
      <el-table :data="info.files" size="small" style="margin-top: 12px">
          <el-table-column prop="name" :label="t('adminProblemData.files.name')">
            <template #default="{ row }"><span class="mono">{{ row.name }}</span></template>
          </el-table-column>
          <el-table-column
            prop="size_bytes"
            :label="t('adminProblemData.files.size')"
            width="160"
            align="right"
          >
            <template #default="{ row }"><span class="tabular-nums">{{ row.size_bytes }}</span></template>
          </el-table-column>
          <el-table-column :label="t('adminProblemData.files.actions')" width="240">
            <template #default="{ row }">
              <template v-if="row.name.endsWith('.in') || row.name.endsWith('.out')">
                <el-button size="small" text @click="editFile(row.name)">
                  {{ t('adminProblemData.files.edit') }}
                </el-button>
                <el-button v-if="row.name.endsWith('.in')" size="small" text @click="openRegen(row.name)">
                  {{ t('adminProblemData.files.regenerate') }}
                </el-button>
                <el-button size="small" text type="danger" @click="deleteFile(row.name)">
                  {{ t('adminProblemData.files.delete') }}
                </el-button>
              </template>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>

    <div v-if="info" class="surface-card panel subtask-panel">
      <div class="subtask-title-row">
        <h3>{{ t('adminProblemData.subtasks.title') }}</h3>
        <div class="cluster">
          <el-button size="small" @click="addSubtask">{{ t('adminProblemData.subtasks.add') }}</el-button>
          <el-button size="small" type="primary" :loading="savingSubtasks" @click="saveSubtasks">
            {{ t('adminProblemData.subtasks.save') }}
          </el-button>
        </div>
      </div>
      <p class="hint">{{ t('adminProblemData.subtasks.hint') }}</p>
      <div v-if="!subtasks.length" class="hint">{{ t('adminProblemData.subtasks.empty') }}</div>
      <div v-for="(sub, idx) in subtasks" :key="idx" class="subtask-row">
        <el-input v-model="sub.key" class="subtask-key" :placeholder="t('adminProblemData.subtasks.key')" />
        <el-input-number v-model="sub.points" :min="1" :max="10000" controls-position="right" />
        <el-select v-model="sub.depends_on" multiple collapse-tags :placeholder="t('adminProblemData.subtasks.dependsOn')">
          <el-option
            v-for="other in subtasks.filter((s) => s.key !== sub.key && s.key)"
            :key="other.key"
            :label="other.key"
            :value="other.key"
          />
        </el-select>
        <el-select v-model="sub.cases" multiple collapse-tags class="subtask-cases" :placeholder="t('adminProblemData.subtasks.cases')">
          <el-option v-for="c in info.paired_cases" :key="c" :label="c" :value="c" />
        </el-select>
        <el-button text type="danger" @click="removeSubtask(idx)">
          {{ t('adminProblemData.subtasks.remove') }}
        </el-button>
      </div>
    </div>

    <div v-if="info" class="surface-card panel solution-panel">
      <div class="subtask-title-row">
        <h3>{{ t('adminProblemData.solutions.title') }}</h3>
        <el-button size="small" type="primary" @click="editSolution()">
          {{ t('adminProblemData.solutions.add') }}
        </el-button>
      </div>
      <p class="hint">{{ t('adminProblemData.solutions.hint') }}</p>
      <el-table :data="solutions" size="small">
        <el-table-column prop="tag" :label="t('adminProblemData.solutions.tag')" width="140">
          <template #default="{ row }"><span class="mono">{{ row.tag }}</span></template>
        </el-table-column>
        <el-table-column :label="t('common.fields.language')" width="140">
          <template #default="{ row }">{{ languageLabel(row.language_id, row.language_code) }}</template>
        </el-table-column>
        <el-table-column :label="t('adminProblemData.solutions.primary')" width="110">
          <template #default="{ row }">
            <el-tag v-if="row.is_primary" type="success" size="small">{{ t('adminProblemData.solutions.primary') }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminProblemData.files.actions')" width="180">
          <template #default="{ row }">
            <el-button size="small" text @click="editSolution(row)">{{ t('adminProblemData.files.edit') }}</el-button>
            <el-button size="small" text type="danger" @click="deleteSolution(row.tag)">
              {{ t('adminProblemData.files.delete') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <el-dialog v-model="fileOpen" :title="currentFile" width="80%" top="6vh">
      <div v-loading="fileLoading">
        <p v-if="fileTooLarge" class="hint">{{ t('adminProblemData.files.tooLarge') }}</p>
        <div v-else class="editor-box">
          <CodeEditor v-model="fileContent" language-code="text" :font-size="13" />
        </div>
      </div>
      <template #footer>
        <el-button v-if="fileConflict" type="warning" plain @click="editFile(currentFile)">
          {{ t('adminProblemData.files.reload') }}
        </el-button>
        <el-button @click="fileOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="fileSaving" :disabled="fileTooLarge" @click="saveFile">
          {{ t('adminProblemData.files.save') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="solutionOpen" :title="t('adminProblemData.solutions.title')" width="70%" top="6vh">
      <el-form label-position="top">
        <el-form-item :label="t('adminProblemData.solutions.tag')"><el-input v-model="solutionForm.tag" /></el-form-item>
        <el-form-item :label="t('common.fields.language')">
          <el-select v-model="solutionForm.language_id" class="w-full">
            <el-option
              v-for="lang in languages"
              :key="lang.id"
              :label="lang.name"
              :value="lang.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminProblemData.solutions.primary')">
          <el-switch v-model="solutionForm.is_primary" />
        </el-form-item>
        <div class="editor-box">
          <CodeEditor v-model="solutionForm.source" :language-code="selectedSolutionLangCode" :font-size="13" />
        </div>
      </el-form>
      <template #footer>
        <el-button @click="solutionOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="solutionSaving" @click="saveSolution">
          {{ t('adminProblemData.solutions.save') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="regenOpen" :title="t('adminProblemData.regen.title')" width="80%" top="6vh">
      <div class="cluster regen-toolbar">
        <span v-if="regenTargetFile" class="mono">{{ regenTargetFile }}</span>
        <el-input v-model="regenTag" :placeholder="t('adminProblemData.regen.tag')" class="regen-tag" />
        <el-button
          v-if="regenTargetFile"
          type="primary"
          :loading="regenLoading"
          @click="startRegen(regenTargetFile)"
        >
          {{ t('adminProblemData.regen.run') }}
        </el-button>
        <el-button :loading="regenLoading" @click="loadRegenJobs">{{ t('common.actions.refresh') }}</el-button>
      </div>
      <div v-loading="regenLoading">
        <div v-for="job in regenJobs" :key="job.id" class="regen-job">
          <div class="regen-head">
            <span class="mono">#{{ job.id }} · {{ job.input_name }}</span>
            <el-tag size="small">{{ job.status }}</el-tag>
            <el-tag v-if="job.result" size="small" type="info">{{ job.result }}</el-tag>
            <span v-if="job.time_ms != null" class="hint tabular-nums">
              {{ job.time_ms }} ms<template v-if="job.memory_kb != null"> · {{ Math.round(job.memory_kb / 1024) }} MB</template>
            </span>
            <el-button
              v-if="job.status === 'finished' && job.output"
              size="small"
              type="primary"
              @click="applyRegen(job.id)"
            >
              {{ t('adminProblemData.regen.apply') }}
            </el-button>
          </div>
          <pre v-if="job.output" class="diag mono">{{ job.output.slice(0, 4000) }}</pre>
          <p v-if="job.error_message" class="err-text">{{ job.error_message }}</p>
        </div>
        <div v-if="!regenJobs.length" class="hint">{{ t('adminProblemData.regen.empty') }}</div>
      </div>
      <template #footer>
        <el-button @click="regenOpen = false">{{ t('common.actions.close') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 18px;
}
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.cards-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
  gap: 16px;
}
.panel { padding: 18px 20px; }
.panel h3 { margin: 0 0 8px; font-size: var(--fs-md); font-weight: 700; }
.hint { margin: 0 0 14px; font-size: var(--fs-sm); color: var(--text-secondary); line-height: 1.6; }
.upload-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 26px 16px;
  border: 1.5px dashed var(--border-default);
  border-radius: var(--radius-lg);
  background: var(--bg-subtle);
  cursor: pointer;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.upload-box:hover { border-color: var(--brand-primary); color: var(--text-primary); }
.diag {
  margin: 12px 0 0;
  padding: 10px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  font-size: var(--fs-xs);
  white-space: pre-wrap;
}
.cases-chips { display: flex; flex-wrap: wrap; gap: 6px; }
.subtask-panel { margin-top: 18px; }
.subtask-title-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.subtask-row {
  display: grid;
  grid-template-columns: 160px 130px minmax(160px, 1fr) minmax(220px, 1.4fr) auto;
  gap: 10px;
  align-items: center;
  margin-top: 10px;
}
@media (max-width: 1024px) {
  .subtask-row { grid-template-columns: 1fr; }
}
.solution-panel { margin-top: 18px; }
.editor-box { height: 46vh; border: 1px solid var(--border-default); border-radius: var(--radius-md); overflow: hidden; }
.regen-toolbar { margin-bottom: var(--space-3); }
.regen-tag { max-width: 220px; }
.regen-job { padding: var(--space-2) 0; border-bottom: 1px solid var(--border-default); }
.regen-head { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.subtask-key { min-width: 0; }
.subtask-cases { min-width: 0; }
</style>
