<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { ArrowDown, Download, Key, Lock, Message, Plus, Search, View } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminUserItem,
  type GeneratedUserCredential,
} from '@/api/client'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import { useAuthStore } from '@/stores/auth'
import { formatDateTime } from '@/i18n/datetime'
import UserPasskeysDialog from './components/UserPasskeysDialog.vue'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const items = ref<AdminUserItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const q = ref('')
const roleFilter = ref<'' | 'user' | 'teacher' | 'admin'>('')
const activeFilter = ref<'' | 'true' | 'false'>('')
const emailFilter = ref<'' | 'true' | 'false'>('')
const sortBy = ref<'id' | 'created_at' | 'last_login' | 'points' | 'lifetime' | 'rating'>('id')
const sortOrder = ref<'asc' | 'desc'>('desc')

const sortOptions = ['id', 'created_at', 'last_login', 'points', 'lifetime', 'rating'] as const

const batchDialogVisible = ref(false)
const batchSaving = ref(false)
const generatedUsers = ref<GeneratedUserCredential[]>([])
const batchForm = reactive({
  prefix: 'team',
  start: 1,
  count: 20,
  school: '',
  email_domain: 'contest.hgoj.local',
})

const editEmailDialogVisible = ref(false)
const editEmailSaving = ref(false)
const editEmailTarget = ref<AdminUserItem | null>(null)
const editEmailForm = reactive({
  email: '',
  email_verified: false,
})

const passkeysDialogVisible = ref(false)
const passkeysTarget = ref<AdminUserItem | null>(null)

function boolParam(value: string | undefined | null): boolean | undefined {
  if (value === 'true') return true
  if (value === 'false') return false
  return undefined
}

async function fetchUsers() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/users', {
      params: {
        query: {
          q: q.value.trim() || undefined,
          role: roleFilter.value || undefined,
          active: boolParam(activeFilter.value),
          email_verified: boolParam(emailFilter.value),
          sort: sortBy.value,
          order: sortOrder.value,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
  } finally {
    loading.value = false
  }
}

function applyFilters() {
  if (page.value === 1) {
    void fetchUsers()
  } else {
    page.value = 1
  }
}

function resetFilters() {
  const hadWatchedFilterChange =
    roleFilter.value !== '' ||
    activeFilter.value !== '' ||
    emailFilter.value !== '' ||
    sortBy.value !== 'id' ||
    sortOrder.value !== 'desc'
  q.value = ''
  roleFilter.value = ''
  activeFilter.value = ''
  emailFilter.value = ''
  sortBy.value = 'id'
  sortOrder.value = 'desc'
  // `q` is not in the filter watcher, so trigger a refresh whenever no watched ref changed.
  if (!hadWatchedFilterChange) applyFilters()
}

function openDetail(row: AdminUserItem) {
  void router.push({ name: 'admin-user-detail', params: { id: row.id } })
}

function openPasskeysDialog(row: AdminUserItem) {
  passkeysTarget.value = row
  passkeysDialogVisible.value = true
}

function handlePasskeysChanged(payload: { userId: number; count: number }) {
  const row = items.value.find((u) => u.id === payload.userId)
  if (row) {
    row.passkey_count = payload.count
  }
}

function openEditEmailDialog(row: AdminUserItem) {
  editEmailTarget.value = row
  editEmailForm.email = row.email
  editEmailForm.email_verified = false
  editEmailDialogVisible.value = true
}

async function handleSaveEmail() {
  const target = editEmailTarget.value
  if (!target) return
  const nextEmail = editEmailForm.email.trim()
  if (!nextEmail || !nextEmail.includes('@')) {
    ElMessage.warning(t('adminUsers.editEmail.invalidEmail'))
    return
  }
  editEmailSaving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/users/{id}', {
      params: { path: { id: target.id } },
      body: {
        email: nextEmail,
        email_verified: editEmailForm.email_verified,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'adminUsers.messages.emailFailed'))
    }
    Object.assign(target, data)
    editEmailDialogVisible.value = false
    ElMessage.success(t('adminUsers.messages.emailUpdated'))
    if (auth.user?.id === target.id) {
      await auth.fetchMe()
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.messages.emailFailed'))
  } finally {
    editEmailSaving.value = false
  }
}

function openBatchDialog() {
  generatedUsers.value = []
  batchDialogVisible.value = true
}

async function handleBatchGenerate() {
  batchSaving.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/users/batch-generate', {
      body: {
        prefix: batchForm.prefix.trim(),
        start: batchForm.start,
        count: batchForm.count,
        school: batchForm.school.trim() || null,
        email_domain: batchForm.email_domain.trim() || null,
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminUsers.messages.batchFailed'))
    generatedUsers.value = data.users
    ElMessage.success(t('adminUsers.messages.batchSuccess', { count: data.created_count }))
    await fetchUsers()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.messages.batchFailed'))
  } finally {
    batchSaving.value = false
  }
}

function downloadGeneratedCsv() {
  if (!generatedUsers.value.length) return
  const esc = (s: string) => (/[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s)
  const lines = [
    [
      t('common.fields.id'),
      t('common.fields.username'),
      t('common.fields.nickname'),
      t('adminUsers.batch.initialPassword'),
      t('common.fields.email'),
    ].join(','),
  ]
  for (const u of generatedUsers.value) {
    lines.push([String(u.id), esc(u.username), esc(u.nickname), esc(u.password), esc(u.email)].join(','))
  }
  const blob = new Blob(['\uFEFF' + lines.join('\r\n') + '\r\n'], { type: 'text/csv;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `hgoj-batch-users-${batchForm.prefix}.csv`
  a.click()
  URL.revokeObjectURL(url)
}

async function changeRole(row: AdminUserItem, role: 'user' | 'teacher' | 'admin') {
  const { data, error } = await api.PATCH('/api/v1/admin/users/{id}', {
    params: { path: { id: row.id } },
    body: { role },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'adminUsers.messages.roleFailed'))
    await fetchUsers()
    return
  }
  Object.assign(row, data)
  ElMessage.success(t('adminUsers.messages.roleUpdated'))
}

async function toggleActive(row: AdminUserItem, isActive: boolean) {
  const { data, error } = await api.PATCH('/api/v1/admin/users/{id}', {
    params: { path: { id: row.id } },
    body: { is_active: isActive },
  })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'adminUsers.messages.statusFailed'))
    await fetchUsers()
    return
  }
  Object.assign(row, data)
  ElMessage.success(isActive ? t('adminUsers.messages.enabled') : t('adminUsers.messages.disabled'))
}

async function resetPassword(row: AdminUserItem) {
  try {
    await ElMessageBox.confirm(
      t('adminUsers.reset.message', { username: row.username }),
      t('adminUsers.actions.resetPassword'),
      { type: 'warning' },
    )
    const { data, error } = await api.POST('/api/v1/admin/users/{id}/reset-password', {
      params: { path: { id: row.id } },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminUsers.messages.resetFailed'))
    await ElMessageBox.alert(
      t('adminUsers.reset.tempPassword', { password: data.temporary_password }),
      t('adminUsers.reset.done'),
      { confirmButtonText: t('adminUsers.reset.copyAndClose') },
    )
    await navigator.clipboard.writeText(data.temporary_password).catch(() => {})
    ElMessage.success(t('adminUsers.messages.tempPasswordCopied'))
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  }
}

function handleRowCommand(command: string, row: AdminUserItem) {
  if (command === 'passkeys') openPasskeysDialog(row)
  else if (command === 'email') openEditEmailDialog(row)
  else if (command === 'reset') void resetPassword(row)
}

watch(page, fetchUsers)
watch([pageSize, sortBy, sortOrder, roleFilter, activeFilter, emailFilter], applyFilters)
onMounted(fetchUsers)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminUsers.title') }}</h1>
        <p class="sub">{{ t('adminUsers.subtitle') }}</p>
      </div>
      <div class="cluster">
        <el-button type="primary" :icon="Plus" @click="openBatchDialog">
          {{ t('adminUsers.batchButton') }}
        </el-button>
      </div>
    </div>

    <div class="surface-card filters-card">
      <div class="filter-grid">
        <el-input
          v-model="q"
          :placeholder="t('adminUsers.searchPlaceholder')"
          clearable
          :prefix-icon="Search"
          class="filter-search"
          @keyup.enter="applyFilters"
          @clear="applyFilters"
        />
        <el-select v-model="roleFilter" clearable :placeholder="t('adminUsers.filters.allRoles')">
          <el-option value="user" :label="t('adminUsers.roles.user')" />
          <el-option value="teacher" :label="t('adminUsers.roles.teacher')" />
          <el-option value="admin" :label="t('adminUsers.roles.admin')" />
        </el-select>
        <el-select v-model="activeFilter" clearable :placeholder="t('adminUsers.filters.allStatuses')">
          <el-option value="true" :label="t('adminUsers.filters.activeOnly')" />
          <el-option value="false" :label="t('adminUsers.filters.inactiveOnly')" />
        </el-select>
        <el-select v-model="emailFilter" clearable :placeholder="t('adminUsers.filters.allEmail')">
          <el-option value="true" :label="t('adminUsers.filters.verified')" />
          <el-option value="false" :label="t('adminUsers.filters.unverified')" />
        </el-select>
        <el-select v-model="sortBy" :placeholder="t('adminUsers.filters.sort')">
          <el-option
            v-for="sort in sortOptions"
            :key="sort"
            :value="sort"
            :label="t(`adminUsers.filters.sorts.${sort}`)"
          />
        </el-select>
        <el-select v-model="sortOrder">
          <el-option value="desc" :label="t('adminUsers.filters.orderDesc')" />
          <el-option value="asc" :label="t('adminUsers.filters.orderAsc')" />
        </el-select>
        <el-button type="primary" plain :icon="Search" @click="applyFilters">
          {{ t('common.actions.search') }}
        </el-button>
        <el-button @click="resetFilters">{{ t('adminUsers.filters.reset') }}</el-button>
      </div>
    </div>

    <div class="surface-card table-card">
      <div class="scroll-x">
        <el-table
          v-loading="loading"
          :data="items"
          :empty-text="t('adminUsers.empty')"
          class="w-full"
        >
          <el-table-column :label="t('adminUsers.table.user')" min-width="210">
            <template #default="{ row }">
              <div class="user-cell">
                <router-link :to="{ name: 'admin-user-detail', params: { id: row.id } }" class="user-link">
                  {{ row.nickname }}
                </router-link>
                <el-tag v-if="row.is_muted" size="small" type="danger" effect="plain">
                  {{ t('adminUsers.table.muted') }}
                </el-tag>
              </div>
              <div class="user-sub mono">
                <span>#{{ row.id }} · {{ row.username }}</span>
              </div>
              <div v-if="row.last_login_at" class="user-sub muted-count tabular-nums">
                {{ formatDateTime(row.last_login_at, false) }}
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.email')" min-width="220">
            <template #default="{ row }">
              <div class="email-cell">
                <span class="truncate" :title="row.email">{{ row.email }}</span>
                <el-tag size="small" effect="plain" :type="row.email_verified ? 'success' : 'warning'">
                  {{
                    row.email_verified
                      ? t('profile.settings.verified')
                      : t('profile.settings.unverified')
                  }}
                </el-tag>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.role')" width="112">
            <template #default="{ row }">
              <el-select
                size="small"
                :model-value="row.role"
                @update:model-value="(val: 'user' | 'teacher' | 'admin') => changeRole(row, val)"
              >
                <el-option value="user" :label="t('adminUsers.roles.user')" />
                <el-option value="teacher" :label="t('adminUsers.roles.teacher')" />
                <el-option value="admin" :label="t('adminUsers.roles.admin')" />
              </el-select>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.level')" width="136">
            <template #default="{ row }">
              <div class="level-cell">
                <GrowthLevelBadge :lifetime-points="row.lifetime_points" />
                <span class="level-exp tabular-nums">{{ row.lifetime_points }}</span>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.points')" width="84" align="right">
            <template #default="{ row }">
              <span class="mono tabular-nums">{{ row.points_balance }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.solved')" width="100" align="center">
            <template #default="{ row }">
              <span class="tabular-nums">
                <b>{{ row.solved_count }}</b>
                <span class="muted-count"> / {{ row.submission_count }}</span>
              </span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.lists')" width="76" align="center">
            <template #default="{ row }">
              <span class="tabular-nums">{{ row.problem_list_count }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.passkeys')" width="88" align="center">
            <template #default="{ row }">
              <el-button
                v-if="row.passkey_count > 0"
                link
                type="primary"
                size="small"
                @click="openPasskeysDialog(row)"
              >
                <span class="tabular-nums">{{ row.passkey_count }}</span>
              </el-button>
              <span v-else class="muted-count tabular-nums">0</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.active')" width="76" align="center">
            <template #default="{ row }">
              <el-switch
                :model-value="row.is_active"
                @update:model-value="(val: string | number | boolean) => toggleActive(row, Boolean(val))"
              />
            </template>
          </el-table-column>
          <el-table-column :label="t('adminUsers.table.actions')" width="150" align="right">
            <template #default="{ row }">
              <div class="action-group">
                <el-button size="small" type="primary" plain :icon="View" @click="openDetail(row)">
                  {{ t('adminUsers.actions.detail') }}
                </el-button>
                <el-dropdown trigger="click" @command="(cmd: string) => handleRowCommand(cmd, row)">
                  <el-button size="small" :icon="ArrowDown">
                    {{ t('adminUsers.actions.more') }}
                  </el-button>
                  <template #dropdown>
                    <el-dropdown-menu>
                      <el-dropdown-item command="passkeys" :icon="Key">
                        {{ t('adminUsers.actions.passkeys') }}
                      </el-dropdown-item>
                      <el-dropdown-item command="email" :icon="Message">
                        {{ t('adminUsers.actions.editEmail') }}
                      </el-dropdown-item>
                      <el-dropdown-item command="reset" :icon="Lock">
                        {{ t('adminUsers.actions.resetPassword') }}
                      </el-dropdown-item>
                    </el-dropdown-menu>
                  </template>
                </el-dropdown>
              </div>
            </template>
          </el-table-column>
        </el-table>
      </div>
      <div class="pager">
        <el-pagination
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, pager, next"
          background
        />
      </div>
    </div>

    <el-dialog v-model="batchDialogVisible" :title="t('adminUsers.batch.title')" width="680px">
      <el-form label-position="top">
        <div class="grid-3">
          <el-form-item :label="t('adminUsers.batch.prefix')">
            <el-input v-model="batchForm.prefix" :placeholder="t('adminUsers.batch.prefixPlaceholder')" />
          </el-form-item>
          <el-form-item :label="t('adminUsers.batch.start')">
            <el-input-number v-model="batchForm.start" :min="0" :max="9999" class="w-full" />
          </el-form-item>
          <el-form-item :label="t('adminUsers.batch.count')">
            <el-input-number v-model="batchForm.count" :min="1" :max="200" class="w-full" />
          </el-form-item>
        </div>
        <div class="grid-2">
          <el-form-item :label="t('adminUsers.batch.school')">
            <el-input v-model="batchForm.school" :placeholder="t('adminUsers.batch.schoolPlaceholder')" />
          </el-form-item>
          <el-form-item :label="t('adminUsers.batch.emailDomain')">
            <el-input v-model="batchForm.email_domain" placeholder="contest.hgoj.local" />
          </el-form-item>
        </div>
      </el-form>

      <div v-if="generatedUsers.length" class="generated-block">
        <div class="generated-head">
          <strong class="text-sm">{{ t('adminUsers.batch.generatedList') }}</strong>
          <el-button size="small" type="success" :icon="Download" @click="downloadGeneratedCsv">
            {{ t('adminUsers.batch.exportCsv') }}
          </el-button>
        </div>
        <div class="scroll-x">
          <el-table :data="generatedUsers" size="small" max-height="260">
            <el-table-column prop="username" :label="t('common.fields.username')" width="140" />
            <el-table-column prop="password" :label="t('adminUsers.batch.initialPassword')" width="150">
              <template #default="{ row }"><span class="mono">{{ row.password }}</span></template>
            </el-table-column>
            <el-table-column prop="email" :label="t('common.fields.email')" />
          </el-table>
        </div>
      </div>

      <template #footer>
        <el-button @click="batchDialogVisible = false">{{ t('common.actions.close') }}</el-button>
        <el-button type="primary" :loading="batchSaving" @click="handleBatchGenerate">
          {{ t('adminUsers.batch.generateNow') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="editEmailDialogVisible" :title="t('adminUsers.editEmail.title')" width="460px">
      <el-form v-if="editEmailTarget" label-position="top" @submit.prevent="handleSaveEmail">
        <el-form-item :label="t('common.fields.username')">
          <span class="mono">{{ editEmailTarget.username }}</span>
        </el-form-item>
        <el-form-item :label="t('adminUsers.editEmail.currentEmail')">
          <span class="muted-email">{{ editEmailTarget.email }}</span>
        </el-form-item>
        <el-form-item :label="t('adminUsers.editEmail.newEmail')">
          <el-input
            v-model="editEmailForm.email"
            maxlength="128"
            :placeholder="t('adminUsers.editEmail.newEmailPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('adminUsers.editEmail.markVerified')">
          <el-switch v-model="editEmailForm.email_verified" />
          <div class="dialog-hint">{{ t('adminUsers.editEmail.markVerifiedHint') }}</div>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="editEmailDialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="editEmailSaving" @click="handleSaveEmail">
          {{ t('common.actions.saveChanges') }}
        </el-button>
      </template>
    </el-dialog>

    <UserPasskeysDialog
      v-model="passkeysDialogVisible"
      :user="passkeysTarget"
      @changed="handlePasskeysChanged"
    />
  </div>
</template>

<style scoped>
.top-bar {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  margin-bottom: var(--space-4);
  flex-wrap: wrap;
  gap: var(--space-3);
}
.title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}
.sub {
  margin: var(--space-1) 0 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.cluster {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.filters-card {
  padding: var(--space-4);
  margin-bottom: var(--space-4);
}
.filter-grid {
  display: grid;
  grid-template-columns: minmax(200px, 1.6fr) repeat(5, minmax(110px, 1fr)) auto auto;
  gap: var(--space-3);
  align-items: center;
}
.table-card {
  overflow: hidden;
}
.pager {
  padding: var(--space-3) var(--space-4);
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}
.grid-3 {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: var(--space-3);
}
.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: var(--space-3);
}
.email-cell {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}
.user-cell {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.user-link {
  color: var(--text-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.user-handle {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.user-sub {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: 2px;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.level-cell {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.level-exp {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.action-group {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}
.muted-count {
  color: var(--text-tertiary);
  font-size: var(--fs-xs);
}
.muted-email {
  color: var(--text-secondary);
  font-size: var(--fs-sm);
}
.dialog-hint {
  width: 100%;
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}
.generated-block {
  margin-top: var(--space-3);
}
.generated-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: var(--space-2);
}
@media (max-width: 1279.98px) {
  .filter-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
@media (max-width: 767.98px) {
  .filter-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .grid-3,
  .grid-2 {
    grid-template-columns: 1fr;
  }
}
</style>
