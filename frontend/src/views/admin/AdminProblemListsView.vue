<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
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
    ElMessage.warning('请输入题单标题')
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
      if (error) throw new Error(extractApiError(error, '创建失败'))
      ElMessage.success('题单已创建')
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
      if (error) throw new Error(extractApiError(error, '更新失败'))
      ElMessage.success('题单已更新')
    }
    dialogVisible.value = false
    await fetchLists()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '保存失败')
  } finally {
    saving.value = false
  }
}

async function handleDelete(row: ProblemListSummary) {
  try {
    await ElMessageBox.confirm(`确认删除题单「${row.title}」？`, '删除确认', {
      type: 'warning',
    })
    const { error } = await api.DELETE('/api/v1/problem-lists/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '删除失败'))
    ElMessage.success('已删除')
    await fetchLists()
  } catch (err: unknown) {
    if (err !== 'cancel') ElMessage.error(err instanceof Error ? err.message : '删除失败')
  }
}

onMounted(fetchLists)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">专题与课程题单管理</h1>
        <p class="sub">
          {{ auth.isAdmin ? '维护题库首页推荐的官方专题题单与课程题单' : '创建与编排本人名下的课程练习题单' }}
        </p>
      </div>
      <el-button type="primary" :icon="Plus" @click="openCreate">新建题单</el-button>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="lists" style="width: 100%">
        <el-table-column prop="id" label="#" width="70">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="title" label="标题" min-width="200">
          <template #default="{ row }">
            <div style="font-weight: 600">{{ row.title }}</div>
            <div v-if="row.slug" class="mono meta">{{ row.slug }}</div>
          </template>
        </el-table-column>
        <el-table-column label="类型" width="100">
          <template #default="{ row }">
            <el-tag :type="row.kind === 'official' ? 'primary' : 'success'" size="small">
              {{ row.kind === 'official' ? '官方专题' : '课程题单' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="首页推荐" width="90" align="center">
          <template #default="{ row }">
            <el-tag v-if="row.is_featured" type="warning" size="small">精选</el-tag>
            <span v-else class="meta">-</span>
          </template>
        </el-table-column>
        <el-table-column prop="problem_count" label="题数" width="76" align="center" />
        <el-table-column prop="sort_order" label="排序" width="76" align="center" />
        <el-table-column label="操作" width="240" align="right">
          <template #default="{ row }">
            <el-button size="small" :icon="List" @click="router.push(`/lists/${row.id}`)">
              编排题目
            </el-button>
            <el-button size="small" :icon="Edit" @click="openEdit(row)">编辑</el-button>
            <el-button size="small" type="danger" plain :icon="Delete" @click="handleDelete(row)" />
          </template>
        </el-table-column>
      </el-table>
    </div>

    <el-dialog v-model="dialogVisible" :title="editingId ? '编辑题单' : '新建题单'" width="500px">
      <el-form label-position="top">
        <el-form-item label="题单标题" required>
          <el-input v-model="form.title" maxlength="80" />
        </el-form-item>
        <el-form-item v-if="auth.isAdmin" label="Slug（可选，便于脚本幂等引用）">
          <el-input v-model="form.slug" placeholder="例如：beginner-essentials" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item label="题单类型">
            <el-select v-model="form.kind" :disabled="editingId !== null" style="width: 100%">
              <el-option v-if="auth.isAdmin" label="官方专题" value="official" />
              <el-option label="课程题单" value="course" />
            </el-select>
          </el-form-item>
          <el-form-item label="可见性">
            <el-select v-model="form.visibility" style="width: 100%">
              <el-option label="公开" value="public" />
              <el-option label="仅链接可见" value="unlisted" />
              <el-option label="仅自己可见" value="private" />
            </el-select>
          </el-form-item>
        </div>
        <el-form-item label="简介">
          <el-input v-model="form.description" type="textarea" :rows="3" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item label="卡片主题色">
            <el-select v-model="form.cover_theme" style="width: 100%">
              <el-option label="科技蓝" value="blue" />
              <el-option label="翠绿" value="emerald" />
              <el-option label="极光紫" value="purple" />
              <el-option label="琥珀橙" value="amber" />
              <el-option label="玫红" value="rose" />
              <el-option label="天青" value="cyan" />
            </el-select>
          </el-form-item>
          <el-form-item v-if="auth.isAdmin" label="排序权重">
            <el-input-number v-model="form.sort_order" style="width: 100%" />
          </el-form-item>
        </div>
        <el-form-item v-if="auth.isAdmin && form.kind === 'official'">
          <el-checkbox v-model="form.is_featured">展示在题库首页「精选专题」卡片区</el-checkbox>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">保存</el-button>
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
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.table-card { overflow: hidden; }
.meta { font-size: 12px; color: var(--text-secondary); }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
