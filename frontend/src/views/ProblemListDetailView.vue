<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Back,
  CircleCheckFilled,
  WarningFilled,
  Plus,
  Edit,
  Delete,
  Top,
  Bottom,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ProblemListDetail,
  type ProblemListItem,
  type ProblemListVisibility,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import ProblemSelector from '@/components/selectors/ProblemSelector.vue'
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import { loadHideTagsPref } from '@/utils/difficulty'

const { t } = useI18n()
const { tagName: tagLabel } = useCatalogLabels()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const listId = computed(() => Number(route.params.id))
const loading = ref(true)
const detail = ref<ProblemListDetail | null>(null)
const hideTags = ref(loadHideTagsPref())

const editVisible = ref(false)
const savingEdit = ref(false)
const editForm = reactive({
  title: '',
  description: '',
  visibility: 'private' as ProblemListVisibility,
  cover_theme: 'blue',
})

const addVisible = ref(false)
const addingItems = ref(false)
const addMode = ref<'search' | 'paste'>('search')
const addForm = reactive({
  problemIds: [] as number[],
  problemIdsText: '',
  section_title: '',
  note: '',
})

const existingProblemIds = computed(() =>
  (detail.value?.items ?? []).map((item) => item.problem_id),
)

const canManage = computed(() => {
  if (!detail.value || !auth.user) return false
  if (auth.isAdmin) return true
  return (
    detail.value.list.owner_id === auth.user.id &&
    detail.value.list.kind !== 'official'
  )
})

const progressPct = computed(() => {
  const l = detail.value?.list
  if (!l || l.problem_count === 0) return 0
  return Math.round((l.solved_count / l.problem_count) * 100)
})

const groupedSections = computed(() => {
  const items = detail.value?.items ?? []
  const hasSections = items.some((i) => i.section_title && i.section_title.trim().length > 0)
  if (!hasSections) {
    return [{ title: '', items }]
  }
  const groups: { title: string; items: ProblemListItem[] }[] = []
  for (const item of items) {
    const sec = item.section_title?.trim() || t('lists.detail.ungrouped')
    const last = groups[groups.length - 1]
    if (last && last.title === sec) {
      last.items.push(item)
    } else {
      groups.push({ title: sec, items: [item] })
    }
  }
  return groups
})

async function fetchDetail() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/problem-lists/{id}', {
      params: { path: { id: listId.value } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'lists.hints.loadFailed'))
      router.replace('/lists')
      return
    }
    detail.value = data
  } finally {
    loading.value = false
  }
}

function openEdit() {
  if (!detail.value) return
  editForm.title = detail.value.list.title
  editForm.description = detail.value.list.description
  editForm.visibility = detail.value.list.visibility
  editForm.cover_theme = detail.value.list.cover_theme
  editVisible.value = true
}

async function saveEdit() {
  savingEdit.value = true
  try {
    const { error } = await api.PATCH('/api/v1/problem-lists/{id}', {
      params: { path: { id: listId.value } },
      body: {
        title: editForm.title.trim(),
        description: editForm.description.trim(),
        visibility: editForm.visibility,
        cover_theme: editForm.cover_theme,
      },
    })
    if (error) throw new Error(extractApiError(error, 'lists.hints.updateFailed'))
    ElMessage.success(t('lists.hints.updateSuccess'))
    editVisible.value = false
    await fetchDetail()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('lists.hints.updateFailed'))
  } finally {
    savingEdit.value = false
  }
}

async function handleDeleteList() {
  if (!detail.value) return
  try {
    await ElMessageBox.confirm(
      t('lists.confirmDelete', { title: detail.value.list.title }),
      t('lists.confirmDeleteTitle'),
      { type: 'warning' },
    )
    const { error } = await api.DELETE('/api/v1/problem-lists/{id}', {
      params: { path: { id: listId.value } },
    })
    if (error) throw new Error(extractApiError(error, 'lists.hints.deleteFailed'))
    ElMessage.success(t('lists.hints.deleteSuccess'))
    router.replace('/lists')
  } catch (err: unknown) {
    if (err !== 'cancel') {
      ElMessage.error(err instanceof Error ? err.message : t('lists.hints.deleteFailed'))
    }
  }
}

async function handleAddItems() {
  const ids =
    addMode.value === 'search'
      ? addForm.problemIds.filter((n) => Number.isInteger(n) && n > 0)
      : addForm.problemIdsText
          .split(/[\s,，]+/)
          .map((s) => Number(s.trim()))
          .filter((n) => Number.isInteger(n) && n > 0)
  const uniqueIds = Array.from(new Set(ids))
  if (uniqueIds.length === 0) {
    ElMessage.warning(t('lists.detail.invalidProblemIds'))
    return
  }
  addingItems.value = true
  try {
    const { error } = await api.POST('/api/v1/problem-lists/{id}/items', {
      params: { path: { id: listId.value } },
      body: {
        items: uniqueIds.map((pid) => ({
          problem_id: pid,
          section_title: addForm.section_title.trim() || null,
          note: addForm.note.trim() || null,
        })),
      },
    })
    if (error) throw new Error(extractApiError(error, 'lists.hints.addFailed'))
    ElMessage.success(t('lists.hints.addSuccess'))
    addVisible.value = false
    addForm.problemIds = []
    addForm.problemIdsText = ''
    addForm.section_title = ''
    addForm.note = ''
    await fetchDetail()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('lists.hints.addFailed'))
  } finally {
    addingItems.value = false
  }
}

async function removeItem(problemId: number, e: Event) {
  e.stopPropagation()
  const { error } = await api.DELETE('/api/v1/problem-lists/{id}/items/{problem_id}', {
    params: { path: { id: listId.value, problem_id: problemId } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'lists.hints.removeFailed'))
    return
  }
  ElMessage.success(t('lists.hints.removeSuccess'))
  await fetchDetail()
}

async function moveItem(problemId: number, delta: -1 | 1, e: Event) {
  e.stopPropagation()
  if (!detail.value) return
  const arr = [...detail.value.items]
  const idx = arr.findIndex((i) => i.problem_id === problemId)
  const target = idx + delta
  if (idx < 0 || target < 0 || target >= arr.length) return
  const [moved] = arr.splice(idx, 1)
  arr.splice(target, 0, moved)

  const { data, error } = await api.PUT('/api/v1/problem-lists/{id}/items/order', {
    params: { path: { id: listId.value } },
    body: {
      items: arr.map((item, i) => ({
        problem_id: item.problem_id,
        ordinal: (i + 1) * 10,
        section_title: item.section_title ?? null,
        note: item.note ?? null,
      })),
    },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'lists.hints.reorderFailed'))
    return
  }
  detail.value = data
}

function acRate(row: ProblemListItem): string {
  if (!row.submission_count) return '0.0%'
  return `${((row.accepted_count / row.submission_count) * 100).toFixed(1)}%`
}

onMounted(fetchDetail)
</script>

<template>
  <div v-loading="loading" class="page-container">
    <template v-if="detail">
      <div class="back-row">
        <el-button text :icon="Back" @click="router.push('/lists')">{{ t('lists.detail.back') }}</el-button>
      </div>

      <div class="surface-card hero-card" :class="`theme-${detail.list.cover_theme}`">
        <div class="hero-main">
          <div>
            <div class="hero-badges">
              <el-tag size="small" effect="plain">
                {{
                  detail.list.kind === 'official'
                    ? t('lists.kind.officialShort')
                    : detail.list.kind === 'course'
                      ? t('lists.kind.course')
                      : t('lists.kind.personal')
                }}
              </el-tag>
              <el-tag v-if="detail.list.visibility === 'private'" size="small" type="info">
                {{ t('lists.visibility.private') }}
              </el-tag>
            </div>
            <h1 class="hero-title">{{ detail.list.title }}</h1>
            <p class="hero-desc">{{ detail.list.description || t('lists.detail.descriptionFallback') }}</p>
          </div>

          <div v-if="canManage" class="hero-actions">
            <el-button type="primary" size="small" :icon="Plus" @click="addVisible = true">
              {{ t('lists.detail.addProblems') }}
            </el-button>
            <el-button size="small" :icon="Edit" @click="openEdit">{{ t('common.actions.edit') }}</el-button>
            <el-button
              v-if="!detail.list.is_default_favorite"
              size="small"
              type="danger"
              plain
              :icon="Delete"
              @click="handleDeleteList"
            >
              {{ t('common.actions.delete') }}
            </el-button>
          </div>
        </div>

        <div class="hero-progress">
          <div class="progress-text tabular-nums">
            <span>{{ t('lists.detail.problemCount', { count: detail.list.problem_count }) }}</span>
            <span v-if="auth.isLoggedIn">
              {{
                t('lists.detail.completed', {
                  solved: detail.list.solved_count,
                  total: detail.list.problem_count,
                  percent: progressPct,
                })
              }}
            </span>
          </div>
          <div class="progress-track">
            <div class="progress-fill" :style="{ width: `${progressPct}%` }" />
          </div>
        </div>
      </div>

      <div v-if="detail.items.length === 0" class="surface-card empty-box">
        {{ t('lists.detail.empty') }}
      </div>

      <div v-for="(sec, sIdx) in groupedSections" :key="sIdx" class="surface-card section-card">
        <div v-if="sec.title" class="section-header">{{ sec.title }}</div>
        <el-table
          :data="sec.items"
          style="width: 100%"
          row-class-name="clickable-row"
          @row-click="(row: ProblemListItem) => router.push(`/problems/${row.problem_id}`)"
        >
          <el-table-column :label="t('common.fields.status')" width="56" align="center">
            <template #default="{ row }">
              <el-icon v-if="row.user_status === 'solved'" color="var(--verdict-ac)" :size="18">
                <CircleCheckFilled />
              </el-icon>
              <el-icon v-else-if="row.user_status === 'attempted'" color="var(--verdict-tle)" :size="18">
                <WarningFilled />
              </el-icon>
              <span v-else class="status-empty">-</span>
            </template>
          </el-table-column>

          <el-table-column prop="problem_id" label="#" width="72">
            <template #default="{ row }">
              <span class="mono tabular-nums id-text">{{ row.problem_id }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.problem')" min-width="260">
            <template #default="{ row }">
              <div class="title-cell">
                <div class="title-line">
                  <span class="problem-title">{{ row.title }}</span>
                  <el-tag v-if="row.is_special_judge" size="small" type="warning" effect="plain">
                    SPJ
                  </el-tag>
                </div>
                <div v-if="row.note" class="item-note">{{ row.note }}</div>
                <div v-if="!hideTags && row.tags && row.tags.length > 0" class="row-tags">
                  <span v-for="tag in row.tags.slice(0, 4)" :key="tag.id" class="mini-tag">
                    {{ tagLabel(tag) }}
                  </span>
                </div>
              </div>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.difficulty')" width="90" align="center">
            <template #default="{ row }">
              <DifficultyBadge :difficulty="row.difficulty" />
            </template>
          </el-table-column>

          <el-table-column :label="t('lists.detail.acceptanceRate')" width="120" align="right">
            <template #default="{ row }">
              <span class="tabular-nums meta-text">{{ acRate(row) }}</span>
            </template>
          </el-table-column>

          <el-table-column v-if="canManage" :label="t('lists.detail.manage')" width="136" align="right">
            <template #default="{ row }">
              <el-button size="small" text :icon="Top" :title="t('common.actions.moveUp')" @click="moveItem(row.problem_id, -1, $event)" />
              <el-button size="small" text :icon="Bottom" :title="t('common.actions.moveDown')" @click="moveItem(row.problem_id, 1, $event)" />
              <el-button size="small" text type="danger" :icon="Delete" :title="t('common.actions.remove')" @click="removeItem(row.problem_id, $event)" />
            </template>
          </el-table-column>
        </el-table>
      </div>
    </template>

    <!-- Edit List Dialog -->
    <el-dialog v-model="editVisible" :title="t('lists.detail.editTitle')" width="460px">
      <el-form label-position="top">
        <el-form-item :label="t('common.fields.title')" required>
          <el-input v-model="editForm.title" maxlength="80" />
        </el-form-item>
        <el-form-item :label="t('lists.form.description')">
          <el-input v-model="editForm.description" type="textarea" :rows="3" />
        </el-form-item>
        <el-form-item :label="t('lists.form.visibility')">
          <el-select v-model="editForm.visibility" style="width: 100%">
            <el-option :label="t('lists.visibility.public')" value="public" />
            <el-option :label="t('lists.visibility.unlisted')" value="unlisted" />
            <el-option :label="t('lists.visibility.private')" value="private" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="editVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="savingEdit" @click="saveEdit">{{ t('common.actions.save') }}</el-button>
      </template>
    </el-dialog>

    <!-- Add Items Dialog -->
    <el-dialog v-model="addVisible" :title="t('lists.detail.addDialogTitle')" width="520px">
      <el-form label-position="top">
        <el-form-item>
          <el-radio-group v-model="addMode" size="small">
            <el-radio-button value="search">{{ t('lists.detail.addModeSearch') }}</el-radio-button>
            <el-radio-button value="paste">{{ t('lists.detail.addModePaste') }}</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item
          v-if="addMode === 'search'"
          :label="t('lists.detail.selectProblemsLabel')"
          required
        >
          <ProblemSelector
            v-model="addForm.problemIds"
            multiple
            :scope="auth.isAdmin ? 'admin' : 'public'"
            :disabled-ids="existingProblemIds"
            :placeholder="t('lists.detail.selectProblemsPlaceholder')"
          />
        </el-form-item>
        <el-form-item v-else :label="t('lists.detail.problemIdsLabel')" required>
          <el-input
            v-model="addForm.problemIdsText"
            type="textarea"
            :rows="3"
            :placeholder="t('lists.detail.problemIdsPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('lists.detail.sectionLabel')">
          <el-input
            v-model="addForm.section_title"
            :placeholder="t('lists.detail.sectionPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('lists.detail.noteLabel')">
          <el-input v-model="addForm.note" :placeholder="t('lists.detail.notePlaceholder')" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="addVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="addingItems" @click="handleAddItems">
          {{ t('common.actions.add') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.back-row {
  margin-bottom: 10px;
}

.hero-card {
  padding: 20px 22px;
  margin-bottom: 16px;
  border-top-width: 4px;
}

.hero-card.theme-blue { border-top-color: #2563eb; }
.hero-card.theme-emerald { border-top-color: #16a34a; }
.hero-card.theme-purple { border-top-color: #7c3aed; }
.hero-card.theme-amber { border-top-color: #d97706; }
.hero-card.theme-rose { border-top-color: #e11d48; }
.hero-card.theme-cyan { border-top-color: #0284c7; }

.hero-main {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 16px;
  flex-wrap: wrap;
}

.hero-badges {
  display: flex;
  gap: 8px;
  margin-bottom: 8px;
}

.hero-title {
  margin: 0;
  font-size: 22px;
  font-weight: 800;
}

.hero-desc {
  margin: 6px 0 0;
  font-size: 14px;
  color: var(--text-secondary);
}

.hero-actions {
  display: flex;
  gap: 8px;
}

.hero-progress {
  margin-top: 16px;
}

.progress-text {
  display: flex;
  justify-content: space-between;
  font-size: 12.5px;
  color: var(--text-secondary);
  margin-bottom: 6px;
}

.progress-track {
  height: 7px;
  border-radius: 999px;
  background: var(--bg-subtle);
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--verdict-ac);
  transition: width 0.3s;
}

.section-card {
  margin-bottom: 14px;
  overflow: hidden;
}

.section-header {
  padding: 12px 16px;
  font-size: 14px;
  font-weight: 700;
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border-default);
}

.empty-box {
  padding: 36px;
  text-align: center;
  color: var(--text-secondary);
}

.id-text {
  font-weight: 600;
  color: var(--text-secondary);
}

.title-cell {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.title-line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.problem-title {
  font-weight: 500;
}

.item-note {
  font-size: 12px;
  color: var(--text-secondary);
}

.row-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.mini-tag {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--bg-subtle);
  color: var(--text-secondary);
  border: 1px solid var(--border-default);
}

.meta-text {
  font-size: 13px;
  color: var(--text-secondary);
}

.status-empty {
  color: var(--text-secondary);
  opacity: 0.4;
}

:deep(.clickable-row) {
  cursor: pointer;
}
</style>
