<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type ClassRow } from '@/api/client'
import PageHeader from '@/components/ui/PageHeader.vue'

const { t } = useI18n()
const router = useRouter()
const loading = ref(false)
const classes = ref<ClassRow[]>([])
const dialogOpen = ref(false)
const saving = ref(false)
const form = reactive({ slug: '', name: '', description: '' })

async function load() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/classes')
    classes.value = data ?? []
  } finally {
    loading.value = false
  }
}

async function createClass() {
  saving.value = true
  try {
    const { data, error } = await api.POST('/api/v1/classes', {
      body: { slug: form.slug, name: form.name, description: form.description },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'classes.createFailed'))
      return
    }
    ElMessage.success(t('classes.created'))
    dialogOpen.value = false
    form.slug = ''
    form.name = ''
    form.description = ''
    await load()
    void router.push(`/admin/classes/${data.id}`)
  } finally {
    saving.value = false
  }
}

onMounted(load)
</script>

<template>
  <div>
    <PageHeader :title="t('classes.title')" :subtitle="t('classes.subtitle')" sticky>
      <template #actions>
        <el-button type="primary" @click="dialogOpen = true">{{ t('classes.create') }}</el-button>
      </template>
    </PageHeader>

    <div class="surface-card content-card">
      <el-table
        v-loading="loading"
        :data="classes"
        row-class-name="clickable-row"
        @row-click="(row: ClassRow) => router.push(`/admin/classes/${row.id}`)"
      >
        <el-table-column prop="name" :label="t('classes.name')" min-width="220">
          <template #default="{ row }">
            <div class="cluster">
              <span class="class-name">{{ row.name }}</span>
              <el-tag size="small" effect="plain" class="mono">{{ row.slug }}</el-tag>
              <el-tag v-if="row.is_archived" size="small" type="info">{{ t('classes.status.closed') }}</el-tag>
            </div>
          </template>
        </el-table-column>
        <el-table-column prop="owner_nickname" :label="t('classes.owner')" width="160" />
        <el-table-column prop="member_count" :label="t('classes.members')" width="100" align="right" />
        <el-table-column prop="homework_count" :label="t('classes.homeworks')" width="100" align="right" />
        <el-table-column :label="t('classes.role')" width="120">
          <template #default="{ row }">{{ t(`classes.roles.${row.my_role}`) }}</template>
        </el-table-column>
      </el-table>
      <div v-if="!loading && !classes.length" class="empty">{{ t('classes.empty') }}</div>
    </div>

    <el-dialog v-model="dialogOpen" :title="t('classes.create')" width="520px">
      <el-form label-position="top">
        <el-form-item :label="t('classes.slug')">
          <el-input v-model="form.slug" placeholder="cs2026" />
        </el-form-item>
        <el-form-item :label="t('classes.name')">
          <el-input v-model="form.name" />
        </el-form-item>
        <el-form-item :label="t('classes.description')">
          <el-input v-model="form.description" type="textarea" :rows="3" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="createClass">{{ t('classes.create') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.content-card { padding: var(--space-4); }
.class-name { font-weight: var(--fw-semibold); }
.empty { padding: var(--space-8) 0; text-align: center; color: var(--text-secondary); }
:deep(.clickable-row) { cursor: pointer; }
</style>
