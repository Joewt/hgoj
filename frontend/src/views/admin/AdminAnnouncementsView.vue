<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete } from '@element-plus/icons-vue'
import { api, extractApiError, type AnnouncementRow } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import MarkdownEditor from '@/components/MarkdownEditor.vue'

const { t } = useI18n()
const loading = ref(false)
const items = ref<AnnouncementRow[]>([])
const dialogVisible = ref(false)
const editingId = ref<number | null>(null)
const saving = ref(false)
const form = reactive({
  title: '',
  content_md: '',
  is_pinned: false,
  is_visible: true,
})

async function fetchList() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/announcements', {
      params: { query: { page: 1, page_size: 50 } },
    })
    if (data) items.value = data.items
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editingId.value = null
  Object.assign(form, { title: '', content_md: '', is_pinned: false, is_visible: true })
  dialogVisible.value = true
}

function openEdit(row: AnnouncementRow) {
  editingId.value = row.id
  Object.assign(form, {
    title: row.title,
    content_md: row.content_md,
    is_pinned: row.is_pinned,
    is_visible: row.is_visible,
  })
  dialogVisible.value = true
}

async function handleSave() {
  saving.value = true
  try {
    if (editingId.value === null) {
      const { error } = await api.POST('/api/v1/admin/announcements', { body: form })
      if (error) throw new Error(extractApiError(error, 'adminAnnouncements.messages.publishFailed'))
      ElMessage.success(t('adminAnnouncements.messages.published'))
    } else {
      const { error } = await api.PATCH('/api/v1/admin/announcements/{id}', {
        params: { path: { id: editingId.value } },
        body: form,
      })
      if (error) throw new Error(extractApiError(error, 'adminAnnouncements.messages.updateFailed'))
      ElMessage.success(t('adminAnnouncements.messages.updated'))
    }
    dialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

async function handleDelete(row: AnnouncementRow) {
  try {
    await ElMessageBox.confirm(
      t('adminAnnouncements.messages.deleteConfirm', { title: row.title }),
      t('adminAnnouncements.messages.deleteTitle'),
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/admin/announcements/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.deleteFailed'))
    ElMessage.success(t('adminAnnouncements.messages.deleted'))
    await fetchList()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('common.hints.deleteFailed'))
  }
}

onMounted(fetchList)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminAnnouncements.title') }}</h1>
        <p class="sub">{{ t('adminAnnouncements.subtitle') }}</p>
      </div>
      <el-button type="primary" :icon="Plus" @click="openCreate">{{ t('adminAnnouncements.actions.create') }}</el-button>
    </div>

    <div class="surface-card table-card">
      <div class="scroll-x">
      <el-table v-loading="loading" :data="items" class="w-full">
          <el-table-column prop="id" label="#" width="72" />
          <el-table-column prop="title" :label="t('common.fields.title')" min-width="240" />
          <el-table-column :label="t('common.fields.status')" width="140">
            <template #default="{ row }">
              <el-tag v-if="row.is_pinned" size="small" type="warning" style="margin-right: 6px">{{ t('adminAnnouncements.pinned') }}</el-tag>
              <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
                {{ row.is_visible ? t('adminAnnouncements.status.visible') : t('adminAnnouncements.status.hidden') }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAnnouncements.publishedAt')" width="180">
            <template #default="{ row }">{{ formatDateTime(row.published_at) }}</template>
          </el-table-column>
          <el-table-column :label="t('common.fields.actions')" width="160" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="Edit" @click="openEdit(row)">{{ t('common.actions.edit') }}</el-button>
              <el-button size="small" type="danger" plain :icon="Delete" :title="t('common.actions.delete')" :aria-label="t('common.actions.delete')" @click="handleDelete(row)" />
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>

    <el-dialog v-model="dialogVisible" :title="editingId ? t('adminAnnouncements.dialog.edit') : t('adminAnnouncements.dialog.create')" width="620px">
      <el-form label-position="top">
        <el-form-item :label="t('common.fields.title')"><el-input v-model="form.title" /></el-form-item>
        <el-form-item :label="t('adminAnnouncements.form.content')">
          <MarkdownEditor v-model="form.content_md" :rows="8" purpose="announcement" :scope-id="editingId" />
        </el-form-item>
        <div style="display: flex; gap: 20px">
          <el-checkbox v-model="form.is_pinned">{{ t('adminAnnouncements.form.isPinned') }}</el-checkbox>
          <el-checkbox v-model="form.is_visible">{{ t('adminAnnouncements.form.isVisible') }}</el-checkbox>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">{{ t('common.actions.save') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; }
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); }
.table-card { overflow: hidden; }
</style>
