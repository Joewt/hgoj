<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Key, Plus, Download } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminUserItem,
  type GeneratedUserCredential,
} from '@/api/client'

const loading = ref(false)
const items = ref<AdminUserItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const q = ref('')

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
    if (error || !data) throw new Error(extractApiError(error, '批量生成失败'))
    generatedUsers.value = data.users
    ElMessage.success(`成功生成 ${data.created_count} 个账号，请立即导出密码清单`)
    await fetchUsers()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '批量生成失败')
  } finally {
    batchSaving.value = false
  }
}

function downloadGeneratedCsv() {
  if (!generatedUsers.value.length) return
  const esc = (s: string) => (/[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s)
  const lines = ['ID,用户名,昵称,初始密码,邮箱']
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

async function fetchUsers() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/users', {
      params: { query: { q: q.value.trim() || undefined, page: page.value, page_size: pageSize.value } },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

async function changeRole(row: AdminUserItem, role: 'user' | 'teacher' | 'admin') {
  const { error } = await api.PATCH('/api/v1/admin/users/{id}', {
    params: { path: { id: row.id } },
    body: { role },
  })
  if (error) {
    ElMessage.error(extractApiError(error, '更新角色失败'))
    await fetchUsers()
    return
  }
  row.role = role
  ElMessage.success('角色已更新')
}

async function toggleActive(row: AdminUserItem, isActive: boolean) {
  const { error } = await api.PATCH('/api/v1/admin/users/{id}', {
    params: { path: { id: row.id } },
    body: { is_active: isActive },
  })
  if (error) {
    ElMessage.error(extractApiError(error, '更新状态失败'))
    await fetchUsers()
    return
  }
  row.is_active = isActive
  ElMessage.success(isActive ? '账号已启用' : '账号已禁用并注销会话')
}

async function resetPassword(row: AdminUserItem) {
  try {
    await ElMessageBox.confirm(
      `确认重置用户 ${row.username} 的密码？将生成一次性密码并强制该用户下次登录改密。`,
      '重置密码',
      { type: 'warning' },
    )
    const { data, error } = await api.POST('/api/v1/admin/users/{id}/reset-password', {
      params: { path: { id: row.id } },
    })
    if (error || !data) throw new Error(extractApiError(error, '重置失败'))
    await ElMessageBox.alert(
      `一次性临时密码（仅显示一次）：${data.temporary_password}`,
      '密码已重置',
      { confirmButtonText: '复制并关闭' },
    )
    await navigator.clipboard.writeText(data.temporary_password).catch(() => {})
    ElMessage.success('临时密码已复制')
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : '操作失败')
  }
}

watch(page, fetchUsers)
onMounted(fetchUsers)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">用户管理</h1>
        <p class="sub">管理用户角色（User / Teacher / Admin）、启停状态与一次性重置密码</p>
      </div>
      <div style="display: flex; gap: 8px">
        <el-input v-model="q" placeholder="搜索用户名/邮箱/昵称" clearable style="width: 240px" @keyup.enter="page = 1; fetchUsers()" />
        <el-button @click="page = 1; fetchUsers()">搜索</el-button>
        <el-button type="primary" :icon="Plus" @click="openBatchDialog">批量生成账号</el-button>
      </div>
    </div>

    <div class="surface-card table-card">
      <el-table v-loading="loading" :data="items" style="width: 100%">
        <el-table-column prop="id" label="#" width="72">
          <template #default="{ row }"><span class="mono">{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column prop="username" label="用户名" width="140" />
        <el-table-column prop="nickname" label="昵称" width="140" />
        <el-table-column prop="email" label="邮箱" min-width="180" />
        <el-table-column label="角色" width="135">
          <template #default="{ row }">
            <el-select
              size="small"
              :model-value="row.role"
              @update:model-value="(val: 'user' | 'teacher' | 'admin') => changeRole(row, val)"
            >
              <el-option value="user" label="User" />
              <el-option value="teacher" label="Teacher" />
              <el-option value="admin" label="Admin" />
            </el-select>
          </template>
        </el-table-column>
        <el-table-column label="启用" width="84" align="center">
          <template #default="{ row }">
            <el-switch
              :model-value="row.is_active"
              @update:model-value="(val: string | number | boolean) => toggleActive(row, Boolean(val))"
            />
          </template>
        </el-table-column>
        <el-table-column label="操作" width="130" align="right">
          <template #default="{ row }">
            <el-button size="small" :icon="Key" @click="resetPassword(row)">重置密码</el-button>
          </template>
        </el-table-column>
      </el-table>
      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>

    <el-dialog v-model="batchDialogVisible" title="批量生成比赛/考试账号" width="680px">
      <el-form label-position="top">
        <div class="grid-3">
          <el-form-item label="用户名前缀">
            <el-input v-model="batchForm.prefix" placeholder="例如 team" />
          </el-form-item>
          <el-form-item label="起始编号">
            <el-input-number v-model="batchForm.start" :min="0" :max="9999" style="width: 100%" />
          </el-form-item>
          <el-form-item label="生成数量 (1-200)">
            <el-input-number v-model="batchForm.count" :min="1" :max="200" style="width: 100%" />
          </el-form-item>
        </div>
        <div class="grid-2">
          <el-form-item label="学校/班级（可选）">
            <el-input v-model="batchForm.school" placeholder="例如 计科2401" />
          </el-form-item>
          <el-form-item label="占位邮箱域名">
            <el-input v-model="batchForm.email_domain" placeholder="contest.hgoj.local" />
          </el-form-item>
        </div>
      </el-form>

      <div v-if="generatedUsers.length" style="margin-top: 12px">
        <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px">
          <strong style="font-size: 13.5px">已生成账号清单（初始密码仅展示本次，请及时导出）</strong>
          <el-button size="small" type="success" :icon="Download" @click="downloadGeneratedCsv">
            导出 CSV
          </el-button>
        </div>
        <el-table :data="generatedUsers" size="small" max-height="260">
          <el-table-column prop="username" label="用户名" width="140" />
          <el-table-column prop="password" label="初始密码" width="150">
            <template #default="{ row }"><span class="mono">{{ row.password }}</span></template>
          </el-table-column>
          <el-table-column prop="email" label="邮箱" />
        </el-table>
      </div>

      <template #footer>
        <el-button @click="batchDialogVisible = false">关闭</el-button>
        <el-button type="primary" :loading="batchSaving" @click="handleBatchGenerate">立即生成</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; flex-wrap: wrap; gap: 12px; }
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.table-card { overflow: hidden; }
.pager { padding: 12px 16px; display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
.grid-3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.grid-2 { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
</style>
