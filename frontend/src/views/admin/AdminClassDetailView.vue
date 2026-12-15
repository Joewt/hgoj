<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Back } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ClassCoTeacherRow,
  type ClassInviteLinkRow,
  type ClassMemberRow,
  type ClassRow,
  type HomeworkMatrixResponse,
  type HomeworkRow,
} from '@/api/client'
import PageHeader from '@/components/ui/PageHeader.vue'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const classId = computed(() => Number(route.params.id))
const loading = ref(false)
const activeTab = ref('members')

const classRow = ref<ClassRow | null>(null)
const members = ref<ClassMemberRow[]>([])
const homeworks = ref<HomeworkRow[]>([])
const coTeachers = ref<ClassCoTeacherRow[]>([])
const links = ref<ClassInviteLinkRow[]>([])

const importOpen = ref(false)
const importCsv = ref('')
const importPreview = ref<{ student_no: string; real_name: string; username: string; status: string; message: string }[]>([])
const importResult = ref<{ student_no: string; username: string; real_name: string; password: string | null; status: string }[]>([])
const importing = ref(false)

const homeworkOpen = ref(false)
const homeworkForm = reactive<{
  title: string
  description_md: string
  start_at: Date | string | null
  due_at: Date | string | null
  allow_late: boolean
}>({ title: '', description_md: '', start_at: null, due_at: null, allow_late: true })
const editingHomework = ref<HomeworkRow | null>(null)

const problemsOpen = ref(false)
const problemRows = ref<{ problem_id: number; points: number; ordinal: number }[]>([])
const problemsHomework = ref<HomeworkRow | null>(null)

const matrixOpen = ref(false)
const matrix = ref<HomeworkMatrixResponse | null>(null)
const extensionDrafts = reactive<Record<number, Date | string | null>>({})

const coTeacherOpen = ref(false)
const coTeacherId = ref<number | null>(null)
const linkOpen = ref(false)
const linkForm = reactive<{ expires_at: Date | string | null; max_uses: number | null }>({
  expires_at: null,
  max_uses: null,
})

function toIsoDate(val: Date | string | null | undefined): string {
  if (!val) return ''
  const d = val instanceof Date ? val : new Date(val)
  return Number.isNaN(d.getTime()) ? '' : d.toISOString()
}

function inviteUrlFor(token: string): string {
  return `${window.location.origin}/classes/join/${token}`
}

async function copyInviteUrl(token: string) {
  try {
    await navigator.clipboard.writeText(inviteUrlFor(token))
    ElMessage.success(t('common.hints.copySuccess'))
  } catch {
    ElMessage.error(t('common.hints.copyFailed'))
  }
}

async function loadAll() {
  loading.value = true
  try {
    const [cls, mem, hw, ct, lk] = await Promise.all([
      api.GET('/api/v1/classes/{id}', { params: { path: { id: classId.value } } }),
      api.GET('/api/v1/classes/{id}/members', { params: { path: { id: classId.value } } }),
      api.GET('/api/v1/classes/{id}/homeworks', { params: { path: { id: classId.value } } }),
      api.GET('/api/v1/classes/{id}/co-teachers', { params: { path: { id: classId.value } } }),
      api.GET('/api/v1/classes/{id}/invite-links', { params: { path: { id: classId.value } } }),
    ])
    classRow.value = cls.data ?? null
    members.value = mem.data ?? []
    homeworks.value = hw.data ?? []
    coTeachers.value = ct.data ?? []
    links.value = lk.data ?? []
  } finally {
    loading.value = false
  }
}

async function previewImport() {
  importing.value = true
  try {
    const { data, error } = await api.POST('/api/v1/classes/{id}/members/import/preview', {
      params: { path: { id: classId.value } },
      body: { csv: importCsv.value },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'classes.importHint'))
      return
    }
    importPreview.value = data.rows
  } finally {
    importing.value = false
  }
}

async function applyImport() {
  importing.value = true
  try {
    const { data, error } = await api.POST('/api/v1/classes/{id}/members/import', {
      params: { path: { id: classId.value } },
      body: { csv: importCsv.value },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'classes.importHint'))
      return
    }
    importResult.value = data.rows.map((row) => ({ ...row, password: row.password ?? null }))
    ElMessage.success(t('classes.importResult', { count: data.created_count }))
    await loadAll()
  } finally {
    importing.value = false
  }
}

async function removeMember(row: ClassMemberRow) {
  await ElMessageBox.confirm(t('classes.remove'), { type: 'warning' })
  const { error } = await api.DELETE('/api/v1/classes/{id}/members/{user_id}', {
    params: { path: { id: classId.value, user_id: row.user_id } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.remove'))
    return
  }
  ElMessage.success(t('classes.removed'))
  await loadAll()
}

async function saveMember(row: ClassMemberRow) {
  const { error } = await api.PATCH('/api/v1/classes/{id}/members/{user_id}', {
    params: { path: { id: classId.value, user_id: row.user_id } },
    body: { student_no: row.student_no, real_name: row.real_name },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.save'))
    return
  }
  ElMessage.success(t('classes.save'))
}

function openHomework(hw?: HomeworkRow) {
  editingHomework.value = hw ?? null
  homeworkForm.title = hw?.title ?? ''
  homeworkForm.description_md = hw?.description_md ?? ''
  homeworkForm.start_at = hw ? new Date(hw.start_at) : new Date()
  homeworkForm.due_at = hw ? new Date(hw.due_at) : new Date(Date.now() + 7 * 86400000)
  homeworkForm.allow_late = hw?.allow_late ?? true
  homeworkOpen.value = true
}

async function saveHomework() {
  const body = {
    title: homeworkForm.title,
    description_md: homeworkForm.description_md,
    start_at: toIsoDate(homeworkForm.start_at),
    due_at: toIsoDate(homeworkForm.due_at),
    allow_late: homeworkForm.allow_late,
  }
  if (editingHomework.value) {
    const { error } = await api.PATCH('/api/v1/classes/{id}/homeworks/{hid}', {
      params: { path: { id: classId.value, hid: editingHomework.value.id } },
      body,
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'classes.createFailed'))
      return
    }
  } else {
    const { error } = await api.POST('/api/v1/classes/{id}/homeworks', {
      params: { path: { id: classId.value } },
      body,
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'classes.createFailed'))
      return
    }
  }
  ElMessage.success(t('classes.homeworkCreated'))
  homeworkOpen.value = false
  await loadAll()
}

async function deleteHomework(hw: HomeworkRow) {
  await ElMessageBox.confirm(t('classes.remove'), { type: 'warning' })
  const { error } = await api.DELETE('/api/v1/classes/{id}/homeworks/{hid}', {
    params: { path: { id: classId.value, hid: hw.id } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.remove'))
    return
  }
  await loadAll()
}

async function openProblems(hw: HomeworkRow) {
  problemsHomework.value = hw
  const { data } = await api.GET('/api/v1/classes/{id}/homeworks/{hid}/problems', {
    params: { path: { id: classId.value, hid: hw.id } },
  })
  problemRows.value = (data ?? []).map((p) => ({ problem_id: p.problem_id, points: p.points, ordinal: p.ordinal }))
  problemsOpen.value = true
}

async function saveProblems() {
  if (!problemsHomework.value) return
  const { error } = await api.PUT('/api/v1/classes/{id}/homeworks/{hid}/problems', {
    params: { path: { id: classId.value, hid: problemsHomework.value.id } },
    body: { problems: problemRows.value },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.save'))
    return
  }
  problemsOpen.value = false
  await loadAll()
}

async function saveExtension(userId: number) {
  if (!matrix.value) return
  const iso = toIsoDate(extensionDrafts[userId])
  if (!iso) return
  const { error } = await api.PUT('/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}', {
    params: { path: { id: classId.value, hid: matrix.value.homework.id, user_id: userId } },
    body: { extended_due_at: iso },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.extension'))
    return
  }
  ElMessage.success(t('classes.extensionSaved'))
  await openMatrix(matrix.value.homework)
}

async function clearExtension(userId: number) {
  if (!matrix.value) return
  const { error } = await api.DELETE('/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}', {
    params: { path: { id: classId.value, hid: matrix.value.homework.id, user_id: userId } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.extension'))
    return
  }
  extensionDrafts[userId] = null
  ElMessage.success(t('common.hints.deleteSuccess'))
  await openMatrix(matrix.value.homework)
}

async function openMatrix(hw: HomeworkRow) {
  const { data } = await api.GET('/api/v1/classes/{id}/homeworks/{hid}/matrix', {
    params: { path: { id: classId.value, hid: hw.id } },
  })
  matrix.value = data ?? null
  for (const key of Object.keys(extensionDrafts)) {
    delete extensionDrafts[Number(key)]
  }
  for (const row of data?.members ?? []) {
    extensionDrafts[row.user_id] = row.extended_due_at ? new Date(row.extended_due_at) : null
  }
  matrixOpen.value = true
}

function matrixCellFor(
  row: HomeworkMatrixResponse['members'][number],
  problemId: number,
) {
  return row.cells.find((c) => c.problem_id === problemId) ?? null
}

function matrixCellTooltip(cell: HomeworkMatrixResponse['members'][number]['cells'][number] | null): string {
  if (!cell) return ''
  const parts: string[] = []
  if (cell.first_ac_at) parts.push(`${t('classes.onTimeScore')}: ${formatDateTime(cell.first_ac_at)}`)
  if (cell.late_ac_at) parts.push(`${t('classes.lateScore')}: ${formatDateTime(cell.late_ac_at)}`)
  return parts.join(' / ')
}

function exportClass() {
  window.open(`/api/v1/classes/${classId.value}/export.csv`, '_blank')
}

function exportHomework(hw: HomeworkRow) {
  window.open(`/api/v1/classes/${classId.value}/homeworks/${hw.id}/export.csv`, '_blank')
}

async function resetCode() {
  const { data, error } = await api.POST('/api/v1/classes/{id}/invite/reset', {
    params: { path: { id: classId.value } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.resetCode'))
    return
  }
  if (classRow.value && data) classRow.value.invite_code = (data as { invite_code: string }).invite_code
  ElMessage.success(t('classes.resetCode'))
}

async function createLink() {
  const { error } = await api.POST('/api/v1/classes/{id}/invite-links', {
    params: { path: { id: classId.value } },
    body: {
      expires_at: toIsoDate(linkForm.expires_at) || null,
      max_uses: linkForm.max_uses,
    },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.createLink'))
    return
  }
  linkOpen.value = false
  ElMessage.success(t('classes.linkCreated'))
  await loadAll()
}

async function revokeLink(link: ClassInviteLinkRow) {
  await api.DELETE('/api/v1/classes/{id}/invite-links/{link_id}', {
    params: { path: { id: classId.value, link_id: link.id } },
  })
  await loadAll()
}

async function addCoTeacher() {
  if (!coTeacherId.value) return
  const { error } = await api.POST('/api/v1/classes/{id}/co-teachers', {
    params: { path: { id: classId.value } },
    body: { user_id: coTeacherId.value },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'classes.addCoTeacher'))
    return
  }
  coTeacherOpen.value = false
  coTeacherId.value = null
  ElMessage.success(t('classes.added'))
  await loadAll()
}

async function removeCoTeacher(row: ClassCoTeacherRow) {
  await api.DELETE('/api/v1/classes/{id}/co-teachers/{user_id}', {
    params: { path: { id: classId.value, user_id: row.user_id } },
  })
  await loadAll()
}

function csvCell(v: string): string {
  const safe = /^[=+\-@\t\r]/.test(v) ? `'${v}` : v
  return /[,"\n\r]/.test(safe) ? `"${safe.replace(/"/g, '""')}"` : safe
}

function downloadCredentials() {
  const lines = ['student_no,real_name,username,password']
  for (const row of importResult.value) {
    if (row.status !== 'created') continue
    lines.push(
      [row.student_no, row.real_name, row.username, row.password ?? ''].map(csvCell).join(','),
    )
  }
  const blob = new Blob([`\uFEFF${lines.join('\n')}`], { type: 'text/csv;charset=utf-8' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = `${classRow.value?.slug ?? 'class'}-credentials.csv`
  a.click()
  URL.revokeObjectURL(a.href)
}

onMounted(loadAll)
</script>

<template>
  <div v-loading="loading">
    <PageHeader
      :title="classRow?.name ?? t('classes.classDetail')"
      :subtitle="classRow ? `${classRow.slug} · ${t('classes.inviteCode')}: ${classRow.invite_code}` : ''"
      sticky
    >
      <template #actions>
        <el-button :icon="Back" text @click="router.push('/admin/classes')">{{ t('classes.backToList') }}</el-button>
        <el-button @click="exportClass">{{ t('classes.exportCsv') }}</el-button>
      </template>
    </PageHeader>

    <div class="surface-card content-card">
      <el-tabs v-model="activeTab">
        <el-tab-pane :label="t('classes.tabs.members')" name="members">
          <div class="toolbar">
            <el-button type="primary" @click="importOpen = true">{{ t('classes.importTitle') }}</el-button>
          </div>
          <el-table :data="members" size="small">
            <el-table-column prop="student_no" :label="t('classes.studentNo')" width="140">
              <template #default="{ row }"><el-input v-model="row.student_no" size="small" /></template>
            </el-table-column>
            <el-table-column prop="real_name" :label="t('classes.realName')" width="150">
              <template #default="{ row }"><el-input v-model="row.real_name" size="small" /></template>
            </el-table-column>
            <el-table-column prop="username" :label="t('classes.username')" />
            <el-table-column prop="nickname" :label="t('common.fields.nickname')" />
            <el-table-column :label="t('classes.actions')" width="180">
              <template #default="{ row }">
                <el-button size="small" text @click="saveMember(row)">{{ t('classes.save') }}</el-button>
                <el-button size="small" text type="danger" @click="removeMember(row)">{{ t('classes.remove') }}</el-button>
              </template>
            </el-table-column>
          </el-table>
        </el-tab-pane>

        <el-tab-pane :label="t('classes.tabs.homeworks')" name="homeworks">
          <div class="toolbar">
            <el-button type="primary" @click="openHomework()">{{ t('classes.createHomework') }}</el-button>
          </div>
          <el-table :data="homeworks" size="small">
            <el-table-column prop="title" :label="t('classes.homeworkTitle')" min-width="200" />
            <el-table-column :label="t('classes.startAt')" width="180">
              <template #default="{ row }">{{ formatDateTime(row.start_at) }}</template>
            </el-table-column>
            <el-table-column :label="t('classes.dueAt')" width="180">
              <template #default="{ row }">{{ formatDateTime(row.due_at) }}</template>
            </el-table-column>
            <el-table-column prop="problem_count" :label="t('classes.problem')" width="90" align="right" />
            <el-table-column prop="total_points" :label="t('classes.points')" width="90" align="right" />
            <el-table-column :label="t('classes.actions')" width="320">
              <template #default="{ row }">
                <el-button size="small" text @click="openHomework(row)">{{ t('common.actions.edit') }}</el-button>
                <el-button size="small" text @click="openProblems(row)">{{ t('classes.problem') }}</el-button>
                <el-button size="small" text @click="openMatrix(row)">{{ t('classes.matrix') }}</el-button>
                <el-button size="small" text @click="exportHomework(row)">{{ t('classes.exportCsv') }}</el-button>
                <el-button size="small" text type="danger" @click="deleteHomework(row)">{{ t('classes.remove') }}</el-button>
              </template>
            </el-table-column>
          </el-table>
          <div v-if="!homeworks.length" class="empty">{{ t('classes.noHomeworks') }}</div>
        </el-tab-pane>

        <el-tab-pane :label="t('classes.tabs.coTeachers')" name="coTeachers">
          <div class="toolbar">
            <el-button type="primary" @click="coTeacherOpen = true">{{ t('classes.addCoTeacher') }}</el-button>
          </div>
          <el-table :data="coTeachers" size="small">
            <el-table-column prop="username" :label="t('classes.username')" />
            <el-table-column prop="nickname" :label="t('common.fields.nickname')" />
            <el-table-column :label="t('classes.actions')" width="120">
              <template #default="{ row }">
                <el-button size="small" text type="danger" @click="removeCoTeacher(row)">{{ t('classes.remove') }}</el-button>
              </template>
            </el-table-column>
          </el-table>
        </el-tab-pane>

        <el-tab-pane :label="t('classes.tabs.invite')" name="invite">
          <div class="invite-block">
            <div>
              <span class="label">{{ t('classes.inviteCode') }}</span>
              <span class="mono code">{{ classRow?.invite_code }}</span>
            </div>
            <el-button @click="resetCode">{{ t('classes.resetCode') }}</el-button>
          </div>
          <div class="toolbar">
            <el-button type="primary" @click="linkOpen = true">{{ t('classes.createLink') }}</el-button>
          </div>
          <el-table :data="links" size="small">
            <el-table-column prop="token" :label="t('classes.inviteLinks')" min-width="280">
              <template #default="{ row }">
                <span class="mono">{{ inviteUrlFor(row.token) }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('classes.linkExpires')" width="180">
              <template #default="{ row }">{{ row.expires_at ? formatDateTime(row.expires_at) : '-' }}</template>
            </el-table-column>
            <el-table-column :label="t('classes.linkMaxUses')" width="130" align="right">
              <template #default="{ row }">
                <span class="tabular-nums">{{ row.used_count }} / {{ row.max_uses ?? '∞' }}</span>
              </template>
            </el-table-column>
            <el-table-column :label="t('classes.actions')" width="160">
              <template #default="{ row }">
                <el-button size="small" text @click="copyInviteUrl(row.token)">{{ t('common.actions.copy') }}</el-button>
                <el-button size="small" text type="danger" @click="revokeLink(row)">{{ t('classes.revoke') }}</el-button>
              </template>
            </el-table-column>
          </el-table>
        </el-tab-pane>
      </el-tabs>
    </div>

    <el-dialog v-model="importOpen" :title="t('classes.importTitle')" width="720px">
      <p class="hint">{{ t('classes.importHint') }}</p>
      <el-input v-model="importCsv" type="textarea" :rows="8" class="mono" />
      <el-table v-if="importPreview.length" :data="importPreview" size="small" class="preview-table">
        <el-table-column prop="student_no" :label="t('classes.studentNo')" width="130" />
        <el-table-column prop="real_name" :label="t('classes.realName')" width="130" />
        <el-table-column prop="username" :label="t('classes.username')" />
        <el-table-column :label="t('classes.importPreview')" width="130">
          <template #default="{ row }">{{ t(`classes.importStatus.${row.status}`) }}</template>
        </el-table-column>
      </el-table>
      <el-table v-if="importResult.length" :data="importResult" size="small" class="preview-table">
        <el-table-column prop="username" :label="t('classes.username')" />
        <el-table-column prop="password" :label="t('common.fields.password')" />
        <el-table-column :label="t('classes.importPreview')" width="120">
          <template #default="{ row }">{{ t(`classes.importStatus.${row.status}`) }}</template>
        </el-table-column>
      </el-table>
      <p v-if="importResult.length" class="hint warn">{{ t('classes.credentialsHint') }}</p>
      <template #footer>
        <el-button @click="importOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button v-if="importResult.length" @click="downloadCredentials">{{ t('classes.exportCsv') }}</el-button>
        <el-button :loading="importing" @click="previewImport">{{ t('classes.importPreview') }}</el-button>
        <el-button type="primary" :loading="importing" @click="applyImport">{{ t('classes.importApply') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="homeworkOpen" :title="t('classes.createHomework')" width="640px">
      <el-form label-position="top">
        <el-form-item :label="t('classes.homeworkTitle')"><el-input v-model="homeworkForm.title" /></el-form-item>
        <el-form-item :label="t('classes.homeworkDescription')">
          <el-input v-model="homeworkForm.description_md" type="textarea" :rows="3" />
        </el-form-item>
        <el-form-item :label="t('classes.startAt')">
          <el-date-picker v-model="homeworkForm.start_at" type="datetime" />
        </el-form-item>
        <el-form-item :label="t('classes.dueAt')">
          <el-date-picker v-model="homeworkForm.due_at" type="datetime" />
        </el-form-item>
        <el-form-item :label="t('classes.allowLate')"><el-switch v-model="homeworkForm.allow_late" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="homeworkOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" @click="saveHomework">{{ t('classes.save') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="problemsOpen" :title="t('classes.problem')" width="640px">
      <div v-for="(row, idx) in problemRows" :key="idx" class="problem-row">
        <el-input-number v-model="row.problem_id" :min="1" controls-position="right" />
        <el-input-number v-model="row.points" :min="1" controls-position="right" />
        <el-button text type="danger" @click="problemRows.splice(idx, 1)">{{ t('classes.remove') }}</el-button>
      </div>
      <el-button size="small" @click="problemRows.push({ problem_id: 1, points: 100, ordinal: problemRows.length })">
        + {{ t('classes.problem') }}
      </el-button>
      <template #footer>
        <el-button @click="problemsOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" @click="saveProblems">{{ t('classes.save') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="matrixOpen" :title="t('classes.matrixTitle', { title: matrix?.homework.title ?? '' })" width="90%">
      <div v-if="matrix" class="scroll-x">
        <el-table :data="matrix.members" size="small">
          <el-table-column prop="student_no" :label="t('classes.studentNo')" width="120" />
          <el-table-column prop="real_name" :label="t('classes.realName')" width="120" />
          <el-table-column prop="username" :label="t('classes.username')" width="160" />
          <el-table-column
            v-for="p in matrix.problems"
            :key="p.problem_id"
            :label="`${p.title} (${p.points})`"
            width="150"
          >
            <template #default="{ row }">
              <div class="matrix-cell" :title="matrixCellTooltip(matrixCellFor(row, p.problem_id))">
                <span class="tabular-nums">{{ matrixCellFor(row, p.problem_id)?.score ?? 0 }}</span>
                <el-tag
                  v-if="matrixCellFor(row, p.problem_id)?.late"
                  size="small"
                  type="warning"
                  effect="plain"
                >
                  {{ t('homework.status.late') }}
                </el-tag>
              </div>
            </template>
          </el-table-column>
          <el-table-column prop="on_time_score" :label="t('classes.onTimeScore')" width="120" align="right" />
          <el-table-column prop="late_score" :label="t('classes.lateScore')" width="120" align="right" />
          <el-table-column prop="late_count" :label="t('classes.lateCount')" width="110" align="right" />
          <el-table-column :label="t('classes.extension')" width="280">
            <template #default="{ row }">
              <div class="ext-cell">
                <el-date-picker
                  v-model="extensionDrafts[row.user_id]"
                  type="datetime"
                  size="small"
                />
                <el-button size="small" text @click="saveExtension(row.user_id)">
                  {{ t('classes.save') }}
                </el-button>
                <el-button
                  v-if="row.extended_due_at"
                  size="small"
                  text
                  type="danger"
                  @click="clearExtension(row.user_id)"
                >
                  {{ t('common.actions.clear') }}
                </el-button>
              </div>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </el-dialog>

    <el-dialog v-model="coTeacherOpen" :title="t('classes.addCoTeacher')" width="420px">
      <el-input-number v-model="coTeacherId" :min="1" :label="t('classes.userId')" />
      <template #footer>
        <el-button @click="coTeacherOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" @click="addCoTeacher">{{ t('classes.addCoTeacher') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="linkOpen" :title="t('classes.createLink')" width="420px">
      <el-form label-position="top">
        <el-form-item :label="t('classes.linkExpires')">
          <el-date-picker v-model="linkForm.expires_at" type="datetime" />
        </el-form-item>
        <el-form-item :label="t('classes.linkMaxUses')">
          <el-input-number v-model="linkForm.max_uses" :min="1" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="linkOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" @click="createLink">{{ t('classes.createLink') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.content-card { padding: var(--space-4); }
.ext-cell { display: flex; align-items: center; gap: 4px; }
.matrix-cell { display: inline-flex; align-items: center; gap: 6px; }
.toolbar { display: flex; justify-content: flex-end; margin-bottom: var(--space-3); }
.hint { color: var(--text-secondary); font-size: var(--fs-sm); margin: 0 0 var(--space-2); }
.hint.warn { color: var(--accent-amber); }
.empty { padding: var(--space-6) 0; text-align: center; color: var(--text-secondary); }
.preview-table { margin-top: var(--space-3); }
.problem-row { display: flex; gap: var(--space-2); align-items: center; margin-bottom: var(--space-2); }
.invite-block { display: flex; align-items: center; gap: var(--space-3); margin-bottom: var(--space-3); }
.code { font-size: var(--fs-lg); font-weight: 700; }
.label { color: var(--text-secondary); margin-right: var(--space-2); }
</style>
