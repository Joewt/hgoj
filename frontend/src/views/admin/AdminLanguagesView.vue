<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type LanguageRow } from '@/api/client'

const loading = ref(false)
const items = ref<LanguageRow[]>([])

async function fetchLanguages() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/languages')
    if (data) items.value = data
  } finally {
    loading.value = false
  }
}

async function toggleEnabled(row: LanguageRow, enabled: boolean) {
  const { error } = await api.PATCH('/api/v1/admin/languages/{id}', {
    params: { path: { id: row.id } },
    body: { enabled },
  })
  if (error) {
    ElMessage.error(extractApiError(error, '更新失败'))
    await fetchLanguages()
    return
  }
  row.enabled = enabled
  ElMessage.success(`${row.name} 已${enabled ? '启用' : '禁用'}`)
}

onMounted(fetchLanguages)
</script>

<template>
  <div>
    <h1 class="title">编程语言配置</h1>
    <p class="sub">语言 ID 沿用 HUSTOJ 编号体系；首期默认支持 C++ / Java / Python / Go</p>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column prop="id" label="ID" width="76">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="name" label="名称" width="160" />
        <el-table-column prop="code" label="代码标识" width="140">
          <template #default="{ row }"><span class="mono">{{ row.code }}</span></template>
        </el-table-column>
        <el-table-column prop="extension" label="扩展名" width="110">
          <template #default="{ row }"><span class="mono">.{{ row.extension }}</span></template>
        </el-table-column>
        <el-table-column label="启用" width="120">
          <template #default="{ row }">
            <el-switch
              :model-value="row.enabled"
              @update:model-value="(val: string | number | boolean) => toggleEnabled(row, Boolean(val))"
            />
          </template>
        </el-table-column>
      </el-table>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: 13px; color: var(--text-secondary); }
.table-card { overflow: hidden; max-width: 720px; }
</style>
