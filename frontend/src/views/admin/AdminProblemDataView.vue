<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { UploadFilled, Download, Back } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  uploadMultipart,
  type SpjUploadResponse,
  type TestDataInfo,
} from '@/api/client'

const { t } = useI18n()

const route = useRoute()
const router = useRouter()
const problemId = computed(() => Number(route.params.id))

const loading = ref(false)
const uploadingZip = ref(false)
const uploadingSpj = ref(false)
const info = ref<TestDataInfo | null>(null)
const spjResult = ref<SpjUploadResponse | null>(null)

async function loadData() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/problems/{id}/testdata', {
      params: { path: { id: problemId.value } },
    })
    if (data) info.value = data
  } finally {
    loading.value = false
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
        </el-table>
      </div>
    </div>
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
</style>
