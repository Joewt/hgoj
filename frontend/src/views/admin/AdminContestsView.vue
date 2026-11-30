<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Edit, Delete, List, Top, Bottom } from '@element-plus/icons-vue'
import { api, extractApiError, type ContestRow, type LanguageRow } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import { useAuthStore } from '@/stores/auth'
import ProblemSelector, { type ProblemOption } from '@/components/selectors/ProblemSelector.vue'

const { t } = useI18n()
const auth = useAuthStore()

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
const assignedProblems = ref<{ problem_id: number | null; label: string; ordinal: number }[]>([])
const initialProblemOptions = ref<ProblemOption[]>([])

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
      if (error) throw new Error(extractApiError(error, 'adminContests.messages.createFailed'))
      ElMessage.success(t('adminContests.messages.created'))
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
      if (error) throw new Error(extractApiError(error, 'adminContests.messages.updateFailed'))
      ElMessage.success(t('adminContests.messages.updated'))
    }
    dialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

async function openProblemsDialog(row: ContestRow) {
  probsContestId.value = row.id
  const { data } = await api.GET('/api/v1/contests/{id}/problems', {
    params: { path: { id: row.id } },
  })
  const rows = data ?? []
  initialProblemOptions.value = rows.map((p) => ({
    id: p.problem_id,
    title: p.title,
  }))
  assignedProblems.value = rows.map((p, idx) => ({
    problem_id: p.problem_id,
    label: p.label,
    ordinal: idx + 1,
  }))
  probsDialogVisible.value = true
}

function addProblemRow() {
  const idx = assignedProblems.value.length
  const nextChar = idx < 26 ? String.fromCharCode(65 + idx) : `P${idx + 1}`
  assignedProblems.value.push({
    problem_id: null,
    label: nextChar,
    ordinal: idx + 1,
  })
}

function moveProblemRow(idx: number, delta: -1 | 1) {
  const target = idx + delta
  if (target < 0 || target >= assignedProblems.value.length) return
  const arr = [...assignedProblems.value]
  const [moved] = arr.splice(idx, 1)
  arr.splice(target, 0, moved)
  assignedProblems.value = arr
}

function otherSelectedProblemIds(currentIdx: number): number[] {
  return assignedProblems.value
    .filter((_, idx) => idx !== currentIdx)
    .map((p) => p.problem_id)
    .filter((id): id is number => typeof id === 'number' && id > 0)
}

async function saveProblems() {
  if (probsContestId.value === null) return
  const seenIds = new Set<number>()
  const seenLabels = new Set<string>()
  for (const item of assignedProblems.value) {
    const lbl = item.label.trim().toUpperCase()
    if (!lbl || lbl.length > 3) {
      ElMessage.warning(t('adminContests.problemsDialog.invalidLabel'))
      return
    }
    if (seenLabels.has(lbl)) {
      ElMessage.warning(t('adminContests.problemsDialog.duplicateLabel', { label: lbl }))
      return
    }
    seenLabels.add(lbl)
    if (typeof item.problem_id !== 'number' || item.problem_id <= 0) {
      ElMessage.warning(t('adminContests.problemsDialog.missingProblem'))
      return
    }
    if (seenIds.has(item.problem_id)) {
      ElMessage.warning(t('adminContests.problemsDialog.duplicateProblem', { id: item.problem_id }))
      return
    }
    seenIds.add(item.problem_id)
  }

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
    if (error) throw new Error(extractApiError(error, 'adminContests.messages.saveProblemsFailed'))
    ElMessage.success(t('adminContests.messages.problemsSaved'))
    probsDialogVisible.value = false
    await fetchList()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    savingProbs.value = false
  }
}

async function handleDelete(row: ContestRow) {
  try {
    await ElMessageBox.confirm(
      t('adminContests.deleteConfirm.message', { id: row.id, title: row.title }),
      t('adminContests.deleteConfirm.title'),
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/admin/contests/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.deleteFailed'))
    ElMessage.success(t('adminContests.messages.deleted'))
    await fetchList()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('common.hints.deleteFailed'))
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
        <h1 class="title">{{ t('adminContests.title') }}</h1>
        <p class="sub">{{ t('adminContests.subtitle') }}</p>
      </div>
      <el-button type="primary" :icon="Plus" @click="openCreate">{{ t('adminContests.create') }}</el-button>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column prop="id" label="#" width="75">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="title" :label="t('common.fields.title')" min-width="200">
          <template #default="{ row }">
            <div style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap">
              <span>{{ row.title }}</span>
              <el-tag v-if="row.has_password" type="danger" size="small" effect="plain">{{ t('common.fields.password') }}</el-tag>
              <el-tag v-if="row.freeze_minutes > 0" type="warning" size="small" effect="plain">{{ t('adminContests.tags.freeze', { minutes: row.freeze_minutes }) }}</el-tag>
              <el-tag v-if="row.hide_other_submissions" type="info" size="small" effect="plain">{{ t('adminContests.tags.hideOthers') }}</el-tag>
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminContests.table.scoring')" width="80">
          <template #default="{ row }"><el-tag size="small">{{ row.scoring_rule.toUpperCase() }}</el-tag></template>
        </el-table-column>
        <el-table-column :label="t('common.fields.time')" width="290">
          <template #default="{ row }">
            <span class="tabular-nums" style="font-size: 12.5px">
              {{ formatDateTime(row.start_at) }} ~ {{ formatDateTime(row.end_at) }}
            </span>
          </template>
        </el-table-column>
        <el-table-column prop="problem_count" :label="t('adminContests.table.problemCount')" width="70" align="center" />
        <el-table-column :label="t('common.fields.actions')" width="250" align="right">
          <template #default="{ row }">
            <el-button size="small" :icon="List" @click="openProblemsDialog(row)">{{ t('adminContests.actions.assignProblems') }}</el-button>
            <el-button size="small" :icon="Edit" @click="openEdit(row)">{{ t('common.actions.edit') }}</el-button>
            <el-button size="small" type="danger" plain :icon="Delete" @click="handleDelete(row)" />
          </template>
        </el-table-column>
      </el-table>
      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>

    <el-dialog
      v-model="dialogVisible"
      :title="editingId ? t('adminContests.dialog.editTitle', { id: editingId }) : t('adminContests.dialog.createTitle')"
      width="660px"
    >
      <el-form label-position="top">
        <el-form-item :label="t('common.fields.title')"><el-input v-model="form.title" /></el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('common.fields.startAt')">
            <input v-model="form.start_at" type="datetime-local" class="native-dt" />
          </el-form-item>
          <el-form-item :label="t('common.fields.endAt')">
            <input v-model="form.end_at" type="datetime-local" class="native-dt" />
          </el-form-item>
        </div>
        <div class="grid-2">
          <el-form-item :label="t('adminContests.dialog.scoringRule')">
            <el-radio-group v-model="form.scoring_rule">
              <el-radio-button value="acm">ACM</el-radio-button>
              <el-radio-button value="oi">OI</el-radio-button>
            </el-radio-group>
          </el-form-item>
          <el-form-item :label="t('adminContests.dialog.examVisibility')">
            <div style="display: flex; gap: 16px; flex-wrap: wrap">
              <el-checkbox v-model="form.is_visible">{{ t('adminContests.dialog.isPublic') }}</el-checkbox>
              <el-checkbox v-model="form.hide_other_submissions">{{ t('adminContests.dialog.hideOtherSubmissions') }}</el-checkbox>
            </div>
          </el-form-item>
        </div>
        <div class="grid-2">
          <el-form-item
            :label="form.has_password ? t('adminContests.dialog.passwordExisting') : t('adminContests.dialog.passwordNew')"
          >
            <el-input
              v-model="form.password"
              type="password"
              show-password
              :disabled="form.clear_password"
              :placeholder="t('adminContests.dialog.passwordPlaceholder')"
            />
            <el-checkbox v-if="editingId && form.has_password" v-model="form.clear_password" style="margin-top: 4px">
              {{ t('adminContests.dialog.clearPassword') }}
            </el-checkbox>
          </el-form-item>
          <el-form-item :label="t('adminContests.dialog.freezeMinutes')">
            <el-input-number v-model="form.freeze_minutes" :min="0" :max="10080" style="width: 100%" />
          </el-form-item>
        </div>
        <el-form-item :label="t('adminContests.dialog.allowedLanguages')">
          <el-select
            v-model="form.allowed_language_ids"
            multiple
            clearable
            :placeholder="t('adminContests.dialog.allowedLanguagesPlaceholder')"
            style="width: 100%"
          >
            <el-option v-for="lang in languages" :key="lang.id" :label="lang.name" :value="lang.id" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminContests.dialog.descriptionMd')">
          <el-input v-model="form.description_md" type="textarea" :rows="4" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="handleSave">{{ t('common.actions.save') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="probsDialogVisible"
      :title="t('adminContests.problemsDialog.title', { id: probsContestId })"
      width="680px"
    >
      <p v-if="assignedProblems.length === 0" class="probs-empty">
        {{ t('adminContests.problemsDialog.emptyHint') }}
      </p>
      <div v-for="(item, idx) in assignedProblems" :key="idx" class="prob-assign-row">
        <el-input v-model="item.label" maxlength="3" placeholder="A" style="width: 72px; flex-shrink: 0" />
        <div style="flex: 1; min-width: 0">
          <ProblemSelector
            v-model="item.problem_id"
            :scope="auth.isAdmin ? 'admin' : 'public'"
            :disabled-ids="otherSelectedProblemIds(idx)"
            :initial-options="initialProblemOptions"
          />
        </div>
        <div class="prob-row-actions">
          <el-button
            size="small"
            text
            :icon="Top"
            :disabled="idx === 0"
            :title="t('common.actions.moveUp')"
            @click="moveProblemRow(idx, -1)"
          />
          <el-button
            size="small"
            text
            :icon="Bottom"
            :disabled="idx === assignedProblems.length - 1"
            :title="t('common.actions.moveDown')"
            @click="moveProblemRow(idx, 1)"
          />
          <el-button type="danger" size="small" text @click="assignedProblems.splice(idx, 1)">
            {{ t('common.actions.remove') }}
          </el-button>
        </div>
      </div>
      <el-button plain size="small" :icon="Plus" @click="addProblemRow">{{ t('adminContests.problemsDialog.addProblem') }}</el-button>
      <template #footer>
        <el-button @click="probsDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="savingProbs" @click="saveProblems">{{ t('adminContests.problemsDialog.save') }}</el-button>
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
.prob-row-actions { display: flex; align-items: center; gap: 2px; flex-shrink: 0; }
.probs-empty { margin: 0 0 12px; font-size: 13px; color: var(--text-secondary); }
</style>
