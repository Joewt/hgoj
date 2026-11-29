<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { UploadFilled, Download, Back } from '@element-plus/icons-vue'
import {
  api,
  uploadMultipart,
  type SpjUploadResponse,
  type TestDataInfo,
} from '@/api/client'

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
    ElMessage.success(`上传成功，共解析 ${res.test_case_count} 组有效测试点`)
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '上传失败')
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
      ElMessage.success('SPJ 编译成功并已启用')
      await loadData()
    } else {
      ElMessage.error('SPJ 编译失败，请查看编译器输出')
    }
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '上传 SPJ 失败')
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
      <div style="display: flex; align-items: center; gap: 10px">
        <el-button :icon="Back" text @click="router.push('/admin/problems')">返回题目列表</el-button>
        <h1 class="title">题目 #{{ problemId }} 测试数据与 SPJ</h1>
      </div>
      <el-button v-if="info && info.files.length" :icon="Download" @click="downloadZip">
        下载当前数据包
      </el-button>
    </div>

    <div class="cards-grid">
      <div class="surface-card panel">
        <h3>上传测试数据 (.zip)</h3>
        <p class="hint">压缩包需包含成对的 <code>.in</code> / <code>.out</code> 文件（上限 64MB），将安全校验并原子替换旧数据。</p>
        <label class="upload-box">
          <el-icon :size="28" color="var(--brand-primary)"><UploadFilled /></el-icon>
          <span>{{ uploadingZip ? '正在解压与校验...' : '点击选择 .zip 文件上传' }}</span>
          <input type="file" accept=".zip" hidden :disabled="uploadingZip" @change="onZipSelected" />
        </label>
      </div>

      <div class="surface-card panel">
        <h3>Special Judge (spj.c / spj.cc / tpj.cc)</h3>
        <p class="hint">
          上传 <code>spj.c</code> / <code>spj.cc</code>（HUSTOJ 协议）或 <code>tpj.cc</code>（Codeforces <code>testlib.h</code> 协议，支持 exit code 7 部分分），服务端将自动编译并记录 SHA-256 校验和。
          当前状态：
          <el-tag :type="info?.has_spj_binary ? 'success' : 'info'" size="small">
            {{ info?.has_spj_binary ? '已编译就绪' : '未配置' }}
          </el-tag>
        </p>
        <label class="upload-box">
          <el-icon :size="28" color="var(--verdict-tle)"><UploadFilled /></el-icon>
          <span>{{ uploadingSpj ? '正在编译 SPJ...' : '点击选择 spj.c / spj.cc / tpj.cc 上传并编译' }}</span>
          <input type="file" accept=".c,.cc,.cpp" hidden :disabled="uploadingSpj" @change="onSpjSelected" />
        </label>
        <pre v-if="spjResult && spjResult.compiler_output" class="diag mono">{{ spjResult.compiler_output }}</pre>
      </div>
    </div>

    <div v-if="info" class="surface-card panel" style="margin-top: 18px">
      <h3>当前文件清单（已配对测试点：{{ info.test_case_count }} 组）</h3>
      <div v-if="info.paired_cases.length" class="cases-chips">
        <el-tag v-for="c in info.paired_cases" :key="c" size="small" effect="plain" class="mono">{{ c }}</el-tag>
      </div>
      <el-table :data="info.files" size="small" style="margin-top: 12px">
        <el-table-column prop="name" label="文件名">
          <template #default="{ row }"><span class="mono">{{ row.name }}</span></template>
        </el-table-column>
        <el-table-column prop="size_bytes" label="大小 (Bytes)" width="160" align="right">
          <template #default="{ row }"><span class="tabular-nums">{{ row.size_bytes }}</span></template>
        </el-table-column>
      </el-table>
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
.title { margin: 0; font-size: 20px; font-weight: 700; }
.cards-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
  gap: 16px;
}
.panel { padding: 18px 20px; }
.panel h3 { margin: 0 0 8px; font-size: 15px; font-weight: 700; }
.hint { margin: 0 0 14px; font-size: 13px; color: var(--text-secondary); line-height: 1.6; }
.upload-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 26px 16px;
  border: 1.5px dashed var(--border-default);
  border-radius: 10px;
  background: var(--bg-subtle);
  cursor: pointer;
  font-size: 13.5px;
  color: var(--text-secondary);
}
.upload-box:hover { border-color: var(--brand-primary); color: var(--text-primary); }
.diag {
  margin: 12px 0 0;
  padding: 10px;
  border-radius: 8px;
  background: var(--bg-subtle);
  font-size: 12px;
  white-space: pre-wrap;
}
.cases-chips { display: flex; flex-wrap: wrap; gap: 6px; }
</style>
