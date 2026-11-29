<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete } from '@element-plus/icons-vue'
import { api, extractApiError, type ProblemBankRow, type TagRow } from '@/api/client'

const activeTab = ref<'banks' | 'tags'>('tags')
const loading = ref(false)
const banks = ref<ProblemBankRow[]>([])
const tags = ref<TagRow[]>([])

// Bank dialog
const bankDialog = ref(false)
const editingBankId = ref<number | null>(null)
const savingBank = ref(false)
const bankForm = reactive({
  slug: '',
  name: '',
  description: '',
  sort_order: 10,
  is_visible: true,
})

// Tag dialog
const tagDialog = ref(false)
const editingTagId = ref<number | null>(null)
const savingTag = ref(false)
const tagForm = reactive({
  slug: '',
  name: '',
  group_name: '基础算法',
  color: '#0284c7',
  sort_order: 100,
})

const presetGroups = ['基础算法', '数据结构', '动态规划', '搜索', '图论', '数学与数论', '字符串与几何', '其他']

async function fetchAll() {
  loading.value = true
  try {
    const [bRes, tRes] = await Promise.all([
      api.GET('/api/v1/admin/problem-banks'),
      api.GET('/api/v1/admin/tags'),
    ])
    if (bRes.data) banks.value = bRes.data
    if (tRes.data) tags.value = tRes.data
  } finally {
    loading.value = false
  }
}

function openCreateBank() {
  editingBankId.value = null
  Object.assign(bankForm, {
    slug: '',
    name: '',
    description: '',
    sort_order: (banks.value.length + 1) * 10,
    is_visible: true,
  })
  bankDialog.value = true
}

function openEditBank(row: ProblemBankRow) {
  editingBankId.value = row.id
  Object.assign(bankForm, {
    slug: row.slug,
    name: row.name,
    description: row.description,
    sort_order: row.sort_order,
    is_visible: row.is_visible,
  })
  bankDialog.value = true
}

async function saveBank() {
  savingBank.value = true
  try {
    if (editingBankId.value === null) {
      const { error } = await api.POST('/api/v1/admin/problem-banks', { body: { ...bankForm } })
      if (error) throw new Error(extractApiError(error, '创建分区失败'))
      ElMessage.success('分区已创建')
    } else {
      const { error } = await api.PATCH('/api/v1/admin/problem-banks/{id}', {
        params: { path: { id: editingBankId.value } },
        body: { ...bankForm },
      })
      if (error) throw new Error(extractApiError(error, '更新分区失败'))
      ElMessage.success('分区已更新')
    }
    bankDialog.value = false
    await fetchAll()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '保存失败')
  } finally {
    savingBank.value = false
  }
}

async function deleteBank(row: ProblemBankRow) {
  try {
    await ElMessageBox.confirm(
      `确认删除分区「${row.name}」？所属题目将自动迁移至默认主题库。`,
      '删除确认',
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/admin/problem-banks/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '删除失败'))
    ElMessage.success('已删除')
    await fetchAll()
  } catch (err: unknown) {
    if (err !== 'cancel') ElMessage.error(err instanceof Error ? err.message : '删除失败')
  }
}

function openCreateTag() {
  editingTagId.value = null
  Object.assign(tagForm, {
    slug: '',
    name: '',
    group_name: '基础算法',
    color: '#0284c7',
    sort_order: 100,
  })
  tagDialog.value = true
}

function openEditTag(row: TagRow) {
  editingTagId.value = row.id
  Object.assign(tagForm, {
    slug: row.slug,
    name: row.name,
    group_name: row.group_name,
    color: row.color,
    sort_order: row.sort_order,
  })
  tagDialog.value = true
}

async function saveTag() {
  savingTag.value = true
  try {
    if (editingTagId.value === null) {
      const { error } = await api.POST('/api/v1/admin/tags', { body: { ...tagForm } })
      if (error) throw new Error(extractApiError(error, '创建标签失败'))
      ElMessage.success('标签已创建')
    } else {
      const { error } = await api.PATCH('/api/v1/admin/tags/{id}', {
        params: { path: { id: editingTagId.value } },
        body: { ...tagForm },
      })
      if (error) throw new Error(extractApiError(error, '更新标签失败'))
      ElMessage.success('标签已更新')
    }
    tagDialog.value = false
    await fetchAll()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '保存失败')
  } finally {
    savingTag.value = false
  }
}

async function deleteTag(row: TagRow) {
  try {
    await ElMessageBox.confirm(`确认删除算法标签「${row.name}」？`, '删除确认', {
      type: 'warning',
    })
    const { error } = await api.DELETE('/api/v1/admin/tags/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '删除失败'))
    ElMessage.success('已删除')
    await fetchAll()
  } catch (err: unknown) {
    if (err !== 'cancel') ElMessage.error(err instanceof Error ? err.message : '删除失败')
  }
}

onMounted(fetchAll)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">分类与标签管理</h1>
        <p class="sub">维护题库一级分区与两层算法标签字典（分组、配色、排序）</p>
      </div>
      <div class="actions">
        <el-button v-if="activeTab === 'banks'" type="primary" :icon="Plus" @click="openCreateBank">
          新建分区
        </el-button>
        <el-button v-else type="primary" :icon="Plus" @click="openCreateTag">
          新建标签
        </el-button>
      </div>
    </div>

    <div class="surface-card panel-card">
      <el-tabs v-model="activeTab" style="padding: 0 16px">
        <el-tab-pane :label="`算法标签 (${tags.length})`" name="tags">
          <el-table v-loading="loading" :data="tags" style="width: 100%">
            <el-table-column prop="name" label="标签名" min-width="140">
              <template #default="{ row }">
                <span class="tag-preview">
                  <span class="dot" :style="{ backgroundColor: row.color }" />
                  <strong>{{ row.name }}</strong>
                </span>
              </template>
            </el-table-column>
            <el-table-column prop="slug" label="Slug" width="160">
              <template #default="{ row }"><span class="mono meta">{{ row.slug }}</span></template>
            </el-table-column>
            <el-table-column prop="group_name" label="所属大类" width="130">
              <template #default="{ row }">
                <el-tag size="small" effect="plain">{{ row.group_name }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="problem_count" label="关联题数" width="100" align="center" />
            <el-table-column prop="sort_order" label="排序权重" width="96" align="center" />
            <el-table-column label="操作" width="150" align="right">
              <template #default="{ row }">
                <el-button size="small" :icon="Edit" @click="openEditTag(row)">编辑</el-button>
                <el-button size="small" type="danger" plain :icon="Delete" @click="deleteTag(row)" />
              </template>
            </el-table-column>
          </el-table>
        </el-tab-pane>

        <el-tab-pane :label="`题库分区 (${banks.length})`" name="banks">
          <el-table v-loading="loading" :data="banks" style="width: 100%">
            <el-table-column prop="name" label="分区名称" width="150" />
            <el-table-column prop="slug" label="Slug" width="130">
              <template #default="{ row }"><span class="mono meta">{{ row.slug }}</span></template>
            </el-table-column>
            <el-table-column prop="description" label="简介" min-width="220" />
            <el-table-column prop="problem_count" label="题数" width="84" align="center" />
            <el-table-column prop="sort_order" label="排序" width="80" align="center" />
            <el-table-column label="可见" width="80" align="center">
              <template #default="{ row }">
                <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
                  {{ row.is_visible ? '显示' : '隐藏' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column label="操作" width="150" align="right">
              <template #default="{ row }">
                <el-button size="small" :icon="Edit" @click="openEditBank(row)">编辑</el-button>
                <el-button size="small" type="danger" plain :icon="Delete" @click="deleteBank(row)" />
              </template>
            </el-table-column>
          </el-table>
        </el-tab-pane>
      </el-tabs>
    </div>

    <!-- Bank Dialog -->
    <el-dialog v-model="bankDialog" :title="editingBankId ? '编辑题库分区' : '新建题库分区'" width="460px">
      <el-form label-position="top">
        <el-form-item label="Slug（小写字母/数字/连字符）" required>
          <el-input v-model="bankForm.slug" placeholder="例如：contest" />
        </el-form-item>
        <el-form-item label="分区名称" required>
          <el-input v-model="bankForm.name" placeholder="例如：竞赛真题" />
        </el-form-item>
        <el-form-item label="简介">
          <el-input v-model="bankForm.description" type="textarea" :rows="2" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item label="排序权重">
            <el-input-number v-model="bankForm.sort_order" style="width: 100%" />
          </el-form-item>
          <el-form-item label="可见性">
            <el-switch v-model="bankForm.is_visible" active-text="前台可见" />
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="bankDialog = false">取消</el-button>
        <el-button type="primary" :loading="savingBank" @click="saveBank">保存</el-button>
      </template>
    </el-dialog>

    <!-- Tag Dialog -->
    <el-dialog v-model="tagDialog" :title="editingTagId ? '编辑算法标签' : '新建算法标签'" width="460px">
      <el-form label-position="top">
        <el-form-item label="Slug（小写字母/数字/连字符）" required>
          <el-input v-model="tagForm.slug" placeholder="例如：segment-tree" />
        </el-form-item>
        <el-form-item label="标签名称" required>
          <el-input v-model="tagForm.name" placeholder="例如：线段树" />
        </el-form-item>
        <el-form-item label="所属大类">
          <el-select v-model="tagForm.group_name" allow-create filterable style="width: 100%">
            <el-option v-for="g in presetGroups" :key="g" :label="g" :value="g" />
          </el-select>
        </el-form-item>
        <div class="grid-2">
          <el-form-item label="点缀色">
            <el-input v-model="tagForm.color" placeholder="#0284c7" />
          </el-form-item>
          <el-form-item label="排序权重">
            <el-input-number v-model="tagForm.sort_order" style="width: 100%" />
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="tagDialog = false">取消</el-button>
        <el-button type="primary" :loading="savingTag" @click="saveTag">保存</el-button>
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
.panel-card { padding-bottom: 14px; overflow: hidden; }
.tag-preview { display: inline-flex; align-items: center; gap: 7px; }
.dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
.meta { font-size: 12.5px; color: var(--text-secondary); }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
