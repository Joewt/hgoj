<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete } from '@element-plus/icons-vue'
import { api, extractApiError, type AnnouncementRow } from '@/api/client'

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
      if (error) throw new Error(extractApiError(error, '发布失败'))
      ElMessage.success('公告已发布')
    } else {
      const { error } = await api.PATCH('/api/v1/admin/announcements/{id}', {
        params: { path: { id: editingId.value } },
        body: form,
      })
      if (error) throw new Error(extractApiError(error, '更新失败'))
      ElMessage.success('公告已更新')
    }
    dialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '保存失败')
  } finally {
    saving.value = false
  }
}

async function handleDelete(row: AnnouncementRow) {
  try {
    await ElMessageBox.confirm(`确认删除公告 "${row.title}"？`, '删除确认', { type: 'warning' })
    const { error } = await api.DELETE('/api/v1/admin/announcements/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '删除失败'))
    ElMessage.success('已删除')
    await fetchList()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : '删除失败')
  }
}

onMounted(fetchList)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">公告管理</h1>
        <p class="sub">首页公告发布、置顶与可见性控制</p>
      </div>
      <el-button type="primary" :icon="Plus" @click="openCreate">发布公告</el-button>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column prop="id" label="#" width="72" />
        <el-table-column prop="title" label="标题" min-width="240" />
        <el-table-column label="状态" width="140">
          <template #default="{ row }">
            <el-tag v-if="row.is_pinned" size="small" type="warning" style="margin-right: 6px">置顶</el-tag>
            <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
              {{ row.is_visible ? '可见' : '隐藏' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="发布时间" width="180">
          <template #default="{ row }">{{ new Date(row.published_at).toLocaleString() }}</template>
        </el-table-column>
        <el-table-column label="操作" width="160" align="right">
          <template #default="{ row }">
            <el-button size="small" :icon="Edit" @click="openEdit(row)">编辑</el-button>
            <el-button size="small" type="danger" plain :icon="Delete" @click="handleDelete(row)" />
          </template>
        </el-table-column>
      </el-table>
    </div>

    <el-dialog v-model="dialogVisible" :title="editingId ? '编辑公告' : '发布公告'" width="620px">
      <el-form label-position="top">
        <el-form-item label="标题"><el-input v-model="form.title" /></el-form-item>
        <el-form-item label="内容 (Markdown)">
          <el-input v-model="form.content_md" type="textarea" :rows="6" />
        </el-form-item>
        <div style="display: flex; gap: 20px">
          <el-checkbox v-model="form.is_pinned">置顶</el-checkbox>
          <el-checkbox v-model="form.is_visible">公开可见</el-checkbox>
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
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; }
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.table-card { overflow: hidden; }
</style>
