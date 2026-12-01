<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete, List } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ProblemListKind,
  type ProblemListSummary,
  type ProblemListVisibility,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const lists = ref<ProblemListSummary[]>([])

const dialogVisible = ref(false)
const editingId = ref<number | null>(null)
const saving = ref(false)
const form = reactive({
  slug: '',
  title: '',
  description: '',
  kind: 'official' as ProblemListKind,
  visibility: 'public' as ProblemListVisibility,
  is_featured: true,
  cover_theme: 'blue',
  sort_order: 10,
})

async function fetchLists() {
  loading.value = true
  try {
    if (auth.isAdmin) {
      const [offRes, crsRes] = await Promise.all([
        api.GET('/api/v1/problem-lists', { params: { query: { kind: 'official' } } }),
        api.GET('/api/v1/problem-lists', { params: { query: { kind: 'course' } } }),
      ])
      lists.value = [...(offRes.data ?? []), ...(crsRes.data ?? [])]
    } else {
      const { data } = await api.GET('/api/v1/problem-lists', {
        params: { query: { kind: 'course', mine: true } },
      })
      lists.value = data ?? []
    }
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editingId.value = null
  Object.assign(form, {
    slug: '',
    title: '',
    description: '',
    kind: auth.isAdmin ? 'official' : 'course',
    visibility: 'public',
    is_featured: auth.isAdmin,
    cover_theme: 'blue',
    sort_order: (lists.value.length + 1) * 10,
  })
  dialogVisible.value = true
}

function openEdit(row: ProblemListSummary) {
  editingId.value = row.id
  Object.assign(form, {
    slug: row.slug ?? '',
    title: row.title,
    description: row.description,
    kind: row.kind,
    visibility: row.visibility,
    is_featured: row.is_featured,
    cover_theme: row.cover_theme,
    sort_order: row.sort_order,
  })
  dialogVisible.value = true
}

async function handleSave() {
  if (!form.title.trim()) {
    ElMessage.warning(t('adminLists.messages.titleRequired'))
    return
  }
  saving.value = true
  try {
    if (editingId.value === null) {
      const { error } = await api.POST('/api/v1/problem-lists', {
        body: {
          slug: form.slug.trim() || null,
          title: form.title.trim(),
          description: form.description.trim(),
          kind: form.kind,
          visibility: form.visibility,
          is_featured: form.kind === 'official' ? form.is_featured : false,
          cover_theme: form.cover_theme,
          sort_order: form.sort_order,
        },
      })
      if (error) throw new Error(extractApiError(error, 'adminLists.messages.createFailed'))
      ElMessage.success(t('adminLists.messages.created'))
    } else {
      const { error } = await api.PATCH('/api/v1/problem-lists/{id}', {
        params: { path: { id: editingId.value } },
        body: {
          slug: auth.isAdmin ? form.slug.trim() || null : undefined,
          title: form.title.trim(),
          description: form.description.trim(),
          visibility: form.visibility,
          is_featured: auth.isAdmin && form.kind === 'official' ? form.is_featured : undefined,
          cover_theme: form.cover_theme,
          sort_order: auth.isAdmin ? form.sort_order : undefined,
        },
      })
      if (error) throw new Error(extractApiError(error, 'adminLists.messages.updateFailed'))
      ElMessage.success(t('adminLists.messages.updated'))
    }
    dialogVisible.value = false
    await fetchLists()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

async function handleDelete(row: ProblemListSummary) {
  try {
    await ElMessageBox.confirm(t('adminLists.messages.deleteConfirm', { title: row.title }), t('adminLists.messages.deleteTitle'), {
      type: 'warning',
    })
    const { error } = await api.DELETE('/api/v1/problem-lists/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.deleteFailed'))
    ElMessage.success(t('adminLists.messages.deleted'))
    await fetchLists()
  } catch (err: unknown) {
    if (err !== 'cancel') ElMessage.error(err instanceof Error ? err.message : t('common.hints.deleteFailed'))
  }
}

onMounted(fetchLists)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminLists.title') }}</h1>
        <p class="sub">
          {{ auth.isAdmin ? t('adminLists.subtitle.admin') : t('adminLists.subtitle.teacher') }}
        </p>
      </div>
      <el-button type="primary" :icon="Plus" @click="openCreate">{{ t('adminLists.actions.create') }}</el-button>
    </div>

    <div class="surface-card table-card">
      <div class="scroll-x">
      <el-table v-loading="loading" :data="lists" class="w-full">
          <el-table-column prop="id" label="#" width="70">
            <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
          </el-table-column>
          <el-table-column prop="title" :label="t('common.fields.title')" min-width="200">
            <template #default="{ row }">
              <div style="font-weight: 600">{{ row.title }}</div>
              <div v-if="row.slug" class="mono meta">{{ row.slug }}</div>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminLists.table.kind')" width="100">
            <template #default="{ row }">
              <el-tag :type="row.kind === 'official' ? 'primary' : 'success'" size="small">
                {{ row.kind === 'official' ? t('adminLists.kind.official') : t('adminLists.kind.course') }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminLists.table.featured')" width="90" align="center">
            <template #default="{ row }">
              <el-tag v-if="row.is_featured" type="warning" size="small">{{ t('adminLists.table.featuredTag') }}</el-tag>
              <span v-else class="meta">-</span>
            </template>
          </el-table-column>
          <el-table-column prop="problem_count" :label="t('adminLists.table.problemCount')" width="76" align="center" />
          <el-table-column prop="sort_order" :label="t('adminLists.table.sortOrder')" width="76" align="center" />
          <el-table-column :label="t('common.fields.actions')" width="240" align="right">
            <template #default="{ row }">
              <el-button size="small" :icon="List" @click="router.push(`/lists/${row.id}`)">
                {{ t('adminLists.actions.arrange') }}
              </el-button>
              <el-button size="small" :icon="Edit" @click="openEdit(row)">{{ t('common.actions.edit') }}</el-button>
              <el-button size="small" type="danger" plain :icon="Delete" :title="t('common.actions.delete')" :aria-label="t('common.actions.delete')" @click="handleDelete(row)" />
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>

    <el-dialog v-model="dialogVisible" :title="editingId ? t('adminLists.dialog.edit') : t('adminLists.dialog.create')" width="500px">
      <el-form label-position="top">
        <el-form-item :label="t('adminLists.form.title')" required>
          <el-input v-model="form.title" maxlength="80" />
        </el-form-item>
        <el-form-item v-if="auth.isAdmin" :label="t('adminLists.form.slug')">
          <el-input v-model="form.slug" :placeholder="t('adminLists.form.slugPlaceholder')" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminLists.form.kind')">
            <el-select v-model="form.kind" :disabled="editingId !== null" class="w-full">
              <el-option v-if="auth.isAdmin" :label="t('adminLists.kind.official')" value="official" />
              <el-option :label="t('adminLists.kind.course')" value="course" />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('adminLists.form.visibility')">
            <el-select v-model="form.visibility" class="w-full">
              <el-option :label="t('adminLists.visibility.public')" value="public" />
              <el-option :label="t('adminLists.visibility.unlisted')" value="unlisted" />
              <el-option :label="t('adminLists.visibility.private')" value="private" />
            </el-select>
          </el-form-item>
        </div>
        <el-form-item :label="t('adminLists.form.description')">
          <el-input v-model="form.description" type="textarea" :rows="3" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminLists.form.coverTheme')">
            <el-select v-model="form.cover_theme" class="w-full">
              <el-option :label="t('adminLists.theme.blue')" value="blue" />
              <el-option :label="t('adminLists.theme.emerald')" value="emerald" />
              <el-option :label="t('adminLists.theme.purple')" value="purple" />
              <el-option :label="t('adminLists.theme.amber')" value="amber" />
              <el-option :label="t('adminLists.theme.rose')" value="rose" />
              <el-option :label="t('adminLists.theme.cyan')" value="cyan" />
            </el-select>
          </el-form-item>
          <el-form-item v-if="auth.isAdmin" :label="t('adminLists.form.sortOrder')">
            <el-input-number v-model="form.sort_order" class="w-full" />
          </el-form-item>
        </div>
        <el-form-item v-if="auth.isAdmin && form.kind === 'official'">
          <el-checkbox v-model="form.is_featured">{{ t('adminLists.form.featured') }}</el-checkbox>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">{{ t('common.actions.save') }}</el-button>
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
  margin-bottom: 16px;
}
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); }
.table-card { overflow: hidden; }
.meta { font-size: var(--fs-xs); color: var(--text-secondary); }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
