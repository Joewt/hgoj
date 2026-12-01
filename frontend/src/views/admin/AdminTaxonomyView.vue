<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete } from '@element-plus/icons-vue'
import { api, extractApiError, type ProblemBankRow, type TagRow } from '@/api/client'

const { t } = useI18n()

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

// 标签大类是写入数据库的字典值（历史数据为中文），这里只保存 value，展示文案走 i18n
const TAG_GROUPS: { value: string; labelKey: string }[] = [
  { value: '基础算法', labelKey: 'adminTaxonomy.tagGroups.algorithms' },
  { value: '数据结构', labelKey: 'adminTaxonomy.tagGroups.dataStructures' },
  { value: '动态规划', labelKey: 'adminTaxonomy.tagGroups.dynamicProgramming' },
  { value: '搜索', labelKey: 'adminTaxonomy.tagGroups.search' },
  { value: '图论', labelKey: 'adminTaxonomy.tagGroups.graph' },
  { value: '数学与数论', labelKey: 'adminTaxonomy.tagGroups.math' },
  { value: '字符串与几何', labelKey: 'adminTaxonomy.tagGroups.stringGeometry' },
  { value: '其他', labelKey: 'adminTaxonomy.tagGroups.other' },
]
const DEFAULT_TAG_GROUP = TAG_GROUPS[0].value

// Tag dialog
const tagDialog = ref(false)
const editingTagId = ref<number | null>(null)
const savingTag = ref(false)
const tagForm = reactive({
  slug: '',
  name: '',
  group_name: DEFAULT_TAG_GROUP,
  color: '#0284c7',
  sort_order: 100,
})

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
      if (error) throw new Error(extractApiError(error, 'adminTaxonomy.hints.createBankFailed'))
      ElMessage.success(t('adminTaxonomy.hints.bankCreated'))
    } else {
      const { error } = await api.PATCH('/api/v1/admin/problem-banks/{id}', {
        params: { path: { id: editingBankId.value } },
        body: { ...bankForm },
      })
      if (error) throw new Error(extractApiError(error, 'adminTaxonomy.hints.updateBankFailed'))
      ElMessage.success(t('adminTaxonomy.hints.bankUpdated'))
    }
    bankDialog.value = false
    await fetchAll()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('common.hints.saveFailed'))
  } finally {
    savingBank.value = false
  }
}

async function deleteBank(row: ProblemBankRow) {
  try {
    await ElMessageBox.confirm(
      t('adminTaxonomy.confirm.bank', { name: row.name }),
      t('adminTaxonomy.confirm.title'),
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/admin/problem-banks/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.deleteFailed'))
    ElMessage.success(t('adminTaxonomy.hints.deleted'))
    await fetchAll()
  } catch (err: unknown) {
    if (err !== 'cancel') ElMessage.error(err instanceof Error ? err.message : t('common.hints.deleteFailed'))
  }
}

function openCreateTag() {
  editingTagId.value = null
  Object.assign(tagForm, {
    slug: '',
    name: '',
    group_name: DEFAULT_TAG_GROUP,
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
      if (error) throw new Error(extractApiError(error, 'adminTaxonomy.hints.createTagFailed'))
      ElMessage.success(t('adminTaxonomy.hints.tagCreated'))
    } else {
      const { error } = await api.PATCH('/api/v1/admin/tags/{id}', {
        params: { path: { id: editingTagId.value } },
        body: { ...tagForm },
      })
      if (error) throw new Error(extractApiError(error, 'adminTaxonomy.hints.updateTagFailed'))
      ElMessage.success(t('adminTaxonomy.hints.tagUpdated'))
    }
    tagDialog.value = false
    await fetchAll()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('common.hints.saveFailed'))
  } finally {
    savingTag.value = false
  }
}

async function deleteTag(row: TagRow) {
  try {
    await ElMessageBox.confirm(t('adminTaxonomy.confirm.tag', { name: row.name }), t('adminTaxonomy.confirm.title'), {
      type: 'warning',
    })
    const { error } = await api.DELETE('/api/v1/admin/tags/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.deleteFailed'))
    ElMessage.success(t('adminTaxonomy.hints.deleted'))
    await fetchAll()
  } catch (err: unknown) {
    if (err !== 'cancel') ElMessage.error(err instanceof Error ? err.message : t('common.hints.deleteFailed'))
  }
}

onMounted(fetchAll)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminTaxonomy.title') }}</h1>
        <p class="sub">{{ t('adminTaxonomy.subtitle') }}</p>
      </div>
      <div class="actions">
        <el-button v-if="activeTab === 'banks'" type="primary" :icon="Plus" @click="openCreateBank">
          {{ t('adminTaxonomy.actions.createBank') }}
        </el-button>
        <el-button v-else type="primary" :icon="Plus" @click="openCreateTag">
          {{ t('adminTaxonomy.actions.createTag') }}
        </el-button>
      </div>
    </div>

    <div class="surface-card panel-card">
      <el-tabs v-model="activeTab" style="padding: 0 16px">
        <el-tab-pane :label="t('adminTaxonomy.tabs.tags', { count: tags.length })" name="tags">
          <div class="scroll-x">
          <el-table v-loading="loading" :data="tags" class="w-full">
              <el-table-column prop="name" :label="t('adminTaxonomy.tags.columns.name')" min-width="140">
                <template #default="{ row }">
                  <span class="tag-preview">
                    <span class="dot" :style="{ backgroundColor: row.color }" />
                    <strong>{{ row.name }}</strong>
                  </span>
                </template>
              </el-table-column>
              <el-table-column prop="slug" :label="t('adminTaxonomy.tags.columns.slug')" width="160">
                <template #default="{ row }"><span class="mono meta">{{ row.slug }}</span></template>
              </el-table-column>
              <el-table-column prop="group_name" :label="t('adminTaxonomy.tags.columns.group')" width="130">
                <template #default="{ row }">
                  <el-tag size="small" effect="plain">{{ row.group_name }}</el-tag>
                </template>
              </el-table-column>
              <el-table-column prop="problem_count" :label="t('adminTaxonomy.tags.columns.problemCount')" width="100" align="center" />
              <el-table-column prop="sort_order" :label="t('adminTaxonomy.fields.sortOrder')" width="96" align="center" />
              <el-table-column :label="t('common.fields.actions')" width="150" align="right">
                <template #default="{ row }">
                  <el-button size="small" :icon="Edit" @click="openEditTag(row)">{{ t('common.actions.edit') }}</el-button>
                  <el-button size="small" type="danger" plain :icon="Delete" :title="t('common.actions.delete')" :aria-label="t('common.actions.delete')" @click="deleteTag(row)" />
                </template>
              </el-table-column>
            </el-table>
          </div>
        </el-tab-pane>

        <el-tab-pane :label="t('adminTaxonomy.tabs.banks', { count: banks.length })" name="banks">
          <div class="scroll-x">
          <el-table v-loading="loading" :data="banks" class="w-full">
              <el-table-column prop="name" :label="t('adminTaxonomy.fields.bankName')" width="150" />
              <el-table-column prop="slug" :label="t('adminTaxonomy.banks.columns.slug')" width="130">
                <template #default="{ row }"><span class="mono meta">{{ row.slug }}</span></template>
              </el-table-column>
              <el-table-column prop="description" :label="t('adminTaxonomy.fields.summary')" min-width="220" />
              <el-table-column prop="problem_count" :label="t('adminTaxonomy.banks.columns.problemCount')" width="84" align="center" />
              <el-table-column prop="sort_order" :label="t('adminTaxonomy.banks.columns.sort')" width="80" align="center" />
              <el-table-column :label="t('adminTaxonomy.banks.columns.visible')" width="80" align="center">
                <template #default="{ row }">
                  <el-tag :type="row.is_visible ? 'success' : 'info'" size="small">
                    {{ row.is_visible ? t('adminTaxonomy.banks.shown') : t('adminTaxonomy.banks.hidden') }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('common.fields.actions')" width="150" align="right">
                <template #default="{ row }">
                  <el-button size="small" :icon="Edit" @click="openEditBank(row)">{{ t('common.actions.edit') }}</el-button>
                  <el-button size="small" type="danger" plain :icon="Delete" :title="t('common.actions.delete')" :aria-label="t('common.actions.delete')" @click="deleteBank(row)" />
                </template>
              </el-table-column>
            </el-table>
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>

    <!-- Bank Dialog -->
    <el-dialog v-model="bankDialog" :title="editingBankId ? t('adminTaxonomy.bankDialog.editTitle') : t('adminTaxonomy.bankDialog.createTitle')" width="460px">
      <el-form label-position="top">
        <el-form-item :label="t('adminTaxonomy.fields.slugLabel')" required>
          <el-input v-model="bankForm.slug" :placeholder="t('adminTaxonomy.bankDialog.slugPlaceholder')" />
        </el-form-item>
        <el-form-item :label="t('adminTaxonomy.fields.bankName')" required>
          <el-input v-model="bankForm.name" :placeholder="t('adminTaxonomy.bankDialog.namePlaceholder')" />
        </el-form-item>
        <el-form-item :label="t('adminTaxonomy.fields.summary')">
          <el-input v-model="bankForm.description" type="textarea" :rows="2" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminTaxonomy.fields.sortOrder')">
            <el-input-number v-model="bankForm.sort_order" class="w-full" />
          </el-form-item>
          <el-form-item :label="t('adminTaxonomy.fields.visibility')">
            <el-switch v-model="bankForm.is_visible" :active-text="t('adminTaxonomy.fields.visibleOnSite')" />
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="bankDialog = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="savingBank" @click="saveBank">{{ t('common.actions.save') }}</el-button>
      </template>
    </el-dialog>

    <!-- Tag Dialog -->
    <el-dialog v-model="tagDialog" :title="editingTagId ? t('adminTaxonomy.tagDialog.editTitle') : t('adminTaxonomy.tagDialog.createTitle')" width="460px">
      <el-form label-position="top">
        <el-form-item :label="t('adminTaxonomy.fields.slugLabel')" required>
          <el-input v-model="tagForm.slug" :placeholder="t('adminTaxonomy.tagDialog.slugPlaceholder')" />
        </el-form-item>
        <el-form-item :label="t('adminTaxonomy.fields.tagName')" required>
          <el-input v-model="tagForm.name" :placeholder="t('adminTaxonomy.tagDialog.namePlaceholder')" />
        </el-form-item>
        <el-form-item :label="t('adminTaxonomy.fields.group')">
          <el-select v-model="tagForm.group_name" allow-create filterable class="w-full">
            <el-option v-for="g in TAG_GROUPS" :key="g.value" :label="t(g.labelKey)" :value="g.value" />
          </el-select>
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminTaxonomy.fields.color')">
            <!-- style-allow: example hex placeholder for data-driven tag color -->
            <el-input v-model="tagForm.color" placeholder="#0284c7" />
          </el-form-item>
          <el-form-item :label="t('adminTaxonomy.fields.sortOrder')">
            <el-input-number v-model="tagForm.sort_order" class="w-full" />
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="tagDialog = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="savingTag" @click="saveTag">{{ t('common.actions.save') }}</el-button>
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
.panel-card { padding-bottom: 14px; overflow: hidden; }
.tag-preview { display: inline-flex; align-items: center; gap: 7px; }
.dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
.meta { font-size: var(--fs-xs); color: var(--text-secondary); }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
