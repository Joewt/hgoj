<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type LanguageRow } from '@/api/client'

const { t } = useI18n()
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
    ElMessage.error(extractApiError(error, 'adminLanguages.hints.updateFailed'))
    await fetchLanguages()
    return
  }
  row.enabled = enabled
  ElMessage.success(t(enabled ? 'adminLanguages.hints.enabled' : 'adminLanguages.hints.disabled', { name: row.name }))
}

onMounted(fetchLanguages)
</script>

<template>
  <div>
    <h1 class="title">{{ t('adminLanguages.title') }}</h1>
    <p class="sub">{{ t('adminLanguages.subtitle') }}</p>

    <div class="surface-card table-card">
      <div class="scroll-x">
      <el-table v-loading="loading" :data="items" class="w-full">
          <el-table-column prop="id" :label="t('common.fields.id')" width="76">
            <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
          </el-table-column>
          <el-table-column prop="name" :label="t('common.fields.name')" width="160" />
          <el-table-column prop="code" :label="t('adminLanguages.columns.code')" width="140">
            <template #default="{ row }"><span class="mono">{{ row.code }}</span></template>
          </el-table-column>
          <el-table-column prop="extension" :label="t('adminLanguages.columns.extension')" width="110">
            <template #default="{ row }"><span class="mono">.{{ row.extension }}</span></template>
          </el-table-column>
          <el-table-column :label="t('adminLanguages.columns.enabled')" width="120">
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
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: var(--fs-sm); color: var(--text-secondary); }
.table-card { overflow: hidden; max-width: 720px; }
</style>
