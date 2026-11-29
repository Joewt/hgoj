<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete, List } from '@element-plus/icons-vue'
import { api, extractApiError, type ContestRow, type LanguageRow } from '@/api/client'

const loading = ref(false)
const items = ref<ContestRow[]>([])
const languages = ref<LanguageRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)

const dialogVisible = ref(false)
const editingId = ref<number | null>(null)
const saving = ref(false)
const form = reactive({
  title: '',
  description_md: '',
  start_at: '',
  end_at: '',
  scoring_rule: 'acm' as 'acm' | 'oi',
  is_public: true,
  is_visible: true,
  password: '',
  clear_password: false,
  has_password: false,
  freeze_minutes: 0,
  hide_other_submissions: false,
  allowed_language_ids: [] as number[],
})

const probsDialogVisible = ref(false)
const probsContestId = ref<number | null>(null)
const savingProbs = ref(false)
const assignedProblems = ref<{ problem_id: number; label: string; ordinal: number }[]>([])

async function fetchList() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/contests', {
      params: { query: { page: page.value, page_size: pageSize.value } },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

function toLocalInput(iso: string): string {
  const d = new Date(iso)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

function openCreate() {
  editingId.value = null
  const now = new Date()
  const end = new Date(now.getTime() + 3 * 3600 * 1000)
  Object.assign(form, {
    title: '',
    description_md: '',
    start_at: toLocalInput(now.toISOString()),
    end_at: toLocalInput(end.toISOString()),
    scoring_rule: 'acm',
    is_public: true,
    is_visible: true,
    password: '',
    clear_password: false,
    has_password: false,
    freeze_minutes: 0,
    hide_other_submissions: false,
    allowed_language_ids: [],
  })
  dialogVisible.value = true
}

function openEdit(row: ContestRow) {
  editingId.value = row.id
  Object.assign(form, {
    title: row.title,
    description_md: row.description_md,
    start_at: toLocalInput(row.start_at),
    end_at: toLocalInput(row.end_at),
    scoring_rule: row.scoring_rule,
    is_public: row.is_public,
    is_visible: row.is_visible,
    password: '',
    clear_password: false,
    has_password: row.has_password,
    freeze_minutes: row.freeze_minutes,
    hide_other_submissions: row.hide_other_submissions,
    allowed_language_ids: row.allowed_language_ids ? [...row.allowed_language_ids] : [],
  })
  dialogVisible.value = true
}

async function handleSave() {
  saving.value = true
  try {
    const allowedLangs =
      form.allowed_language_ids.length > 0 ? form.allowed_language_ids : null
    if (editingId.value === null) {
      const { error } = await api.POST('/api/v1/admin/contests', {
        body: {
          title: form.title,
          description_md: form.description_md,
          start_at: new Date(form.start_at).toISOString(),
          end_at: new Date(form.end_at).toISOString(),
          scoring_rule: form.scoring_rule,
          is_public: form.is_public,
          is_visible: form.is_visible,
          password: form.password.trim() || null,
          freeze_minutes: form.freeze_minutes,
          hide_other_submissions: form.hide_other_submissions,
          allowed_language_ids: allowedLangs,
        },
      })
      if (error) throw new Error(extractApiError(error, '创建失败'))
      ElMessage.success('比赛已创建')
    } else {
      const passwordField = form.clear_password
        ? ''
        : form.password.trim()
          ? form.password.trim()
          : undefined
      const { error } = await api.PATCH('/api/v1/admin/contests/{id}', {
        params: { path: { id: editingId.value } },
        body: {
          title: form.title,
          description_md: form.description_md,
          start_at: new Date(form.start_at).toISOString(),
          end_at: new Date(form.end_at).toISOString(),
          scoring_rule: form.scoring_rule,
          is_public: form.is_public,
          is_visible: form.is_visible,
          password: passwordField,
          freeze_minutes: form.freeze_minutes,
          hide_other_submissions: form.hide_other_submissions,
          allowed_language_ids: allowedLangs,
        },
      })
      if (error) throw new Error(extractApiError(error, '更新失败'))
      ElMessage.success('比赛已更新')
    }
    dialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '保存失败')
  } finally {
    saving.value = false
  }
}

async function openProblemsDialog(row: ContestRow) {
  probsContestId.value = row.id
  const { data } = await api.GET('/api/v1/contests/{id}/problems', {
    params: { path: { id: row.id } },
  })
  assignedProblems.value = (data ?? []).map((p, idx) => ({
    problem_id: p.problem_id,
    label: p.label,
    ordinal: idx + 1,
  }))
  probsDialogVisible.value = true
}

function addProblemRow() {
  const nextChar = String.fromCharCode(65 + assignedProblems.value.length)
  assignedProblems.value.push({
    problem_id: 1,
    label: nextChar,
    ordinal: assignedProblems.value.length + 1,
  })
}

async function saveProblems() {
  if (probsContestId.value === null) return
  savingProbs.value = true
  try {
    const payload = assignedProblems.value.map((p, idx) => ({
      problem_id: Number(p.problem_id),
      label: p.label.trim().toUpperCase(),
      ordinal: idx + 1,
    }))
    const { error } = await api.PUT('/api/v1/admin/contests/{id}/problems', {
      params: { path: { id: probsContestId.value } },
      body: { problems: payload },
    })
    if (error) throw new Error(extractApiError(error, '保存赛题失败'))
    ElMessage.success('赛题编排已保存')
    probsDialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '保存失败')
  } finally {
    savingProbs.value = false
  }
}

async function handleDelete(row: ContestRow) {
  try {
    await ElMessageBox.confirm(`确认删除比赛 #${row.id} ${row.title}？`, '删除确认', { type: 'warning' })
    const { error } = await api.DELETE('/api/v1/admin/contests/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '删除失败'))
    ElMessage.success('已删除')
    await fetchList()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : '删除失败')
  }
}

watch(page, fetchList)
onMounted(async () => {
  const [, langRes] = await Promise.all([fetchList(), api.GET('/api/v1/languages')])
  if (langRes.data) languages.value = langRes.data
})
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">比赛管理</h1>
        <p class="sub">管理员管理全量比赛，教师仅管理自己创建的比赛及赛题编排</p>
      </div>
      <el-button type="primary" :icon="Plus" @click="openCreate">新建比赛</el-button>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column prop="id" label="#" width="75">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="title" label="标题" min-width="200">
          <template #default="{ row }">
            <div style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap">
              <span>{{ row.title }}</span>
              <el-tag v-if="row.has_password" type="danger" size="small" effect="plain">密码</el-tag>
              <el-tag v-if="row.freeze_minutes > 0" type="warning" size="small" effect="plain">封榜 {{ row.freeze_minutes }}m</el-tag>
              <el-tag v-if="row.hide_other_submissions" type="info" size="small" effect="plain">防窥</el-tag>
            </div>
          </template>
        </el-table-column>
        <el-table-column label="赛制" width="80">
          <template #default="{ row }"><el-tag size="small">{{ row.scoring_rule.toUpperCase() }}</el-tag></template>
        </el-table-column>
        <el-table-column label="时间" width="290">
          <template #default="{ row }">
            <span class="tabular-nums" style="font-size: 12.5px">
              {{ new Date(row.start_at).toLocaleString() }} ~ {{ new Date(row.end_at).toLocaleString() }}
            </span>
          </template>
        </el-table-column>
        <el-table-column prop="problem_count" label="题数" width="70" align="center" />
        <el-table-column label="操作" width="250" align="right">
          <template #default="{ row }">
            <el-button size="small" :icon="List" @click="openProblemsDialog(row)">编排赛题</el-button>
            <el-button size="small" :icon="Edit" @click="openEdit(row)">编辑</el-button>
            <el-button size="small" type="danger" plain :icon="Delete" @click="handleDelete(row)" />
          </template>
        </el-table-column>
      </el-table>
      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>

    <el-dialog v-model="dialogVisible" :title="editingId ? `编辑比赛 #${editingId}` : '新建比赛'" width="660px">
      <el-form label-position="top">
        <el-form-item label="标题"><el-input v-model="form.title" /></el-form-item>
        <div class="grid-2">
          <el-form-item label="开始时间">
            <input v-model="form.start_at" type="datetime-local" class="native-dt" />
          </el-form-item>
          <el-form-item label="结束时间">
            <input v-model="form.end_at" type="datetime-local" class="native-dt" />
          </el-form-item>
        </div>
        <div class="grid-2">
          <el-form-item label="计分规则">
            <el-radio-group v-model="form.scoring_rule">
              <el-radio-button value="acm">ACM</el-radio-button>
              <el-radio-button value="oi">OI</el-radio-button>
            </el-radio-group>
          </el-form-item>
          <el-form-item label="考试与可见开关">
            <div style="display: flex; gap: 16px; flex-wrap: wrap">
              <el-checkbox v-model="form.is_visible">公开列表可见</el-checkbox>
              <el-checkbox v-model="form.hide_other_submissions">赛中隐藏他人提交</el-checkbox>
            </div>
          </el-form-item>
        </div>
        <div class="grid-2">
          <el-form-item :label="form.has_password ? '参赛密码（已设密码，留空则保持不变）' : '参赛密码（留空则无需密码）'">
            <el-input
              v-model="form.password"
              type="password"
              show-password
              :disabled="form.clear_password"
              placeholder="可选：设置私有比赛密码"
            />
            <el-checkbox v-if="editingId && form.has_password" v-model="form.clear_password" style="margin-top: 4px">
              清除现有密码，转为公开比赛
            </el-checkbox>
          </el-form-item>
          <el-form-item label="赛末封榜时长（分钟，0 表示不封榜）">
            <el-input-number v-model="form.freeze_minutes" :min="0" :max="10080" style="width: 100%" />
          </el-form-item>
        </div>
        <el-form-item label="限制允许语言（留空表示不限制）">
          <el-select
            v-model="form.allowed_language_ids"
            multiple
            clearable
            placeholder="默认允许全部已启用语言"
            style="width: 100%"
          >
            <el-option v-for="lang in languages" :key="lang.id" :label="lang.name" :value="lang.id" />
          </el-select>
        </el-form-item>
        <el-form-item label="比赛说明 (Markdown)">
          <el-input v-model="form.description_md" type="textarea" :rows="4" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">保存</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="probsDialogVisible" :title="`编排比赛 #${probsContestId} 题目`" width="540px">
      <div v-for="(item, idx) in assignedProblems" :key="idx" class="prob-assign-row">
        <el-input v-model="item.label" placeholder="A" style="width: 80px" />
        <el-input-number v-model="item.problem_id" :min="1" style="flex: 1" />
        <el-button type="danger" text @click="assignedProblems.splice(idx, 1)">移除</el-button>
      </div>
      <el-button plain size="small" :icon="Plus" @click="addProblemRow">添加题目</el-button>
      <template #footer>
        <el-button @click="probsDialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="savingProbs" @click="saveProblems">保存编排</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; }
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.table-card { overflow: hidden; }
.pager { padding: 12px 16px; display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
.grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
.native-dt {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border-radius: 4px;
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-primary);
}
.prob-assign-row { display: flex; gap: 10px; align-items: center; margin-bottom: 10px; }
</style>
