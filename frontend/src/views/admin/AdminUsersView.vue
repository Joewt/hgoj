<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Key } from '@element-plus/icons-vue'
import { api, extractApiError, type AdminUserItem } from '@/api/client'

const loading = ref(false)
const items = ref<AdminUserItem[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const q = ref('')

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
        <el-button type="primary" @click="page = 1; fetchUsers()">搜索</el-button>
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
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; flex-wrap: wrap; gap: 12px; }
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 0; font-size: 13px; color: var(--text-secondary); }
.table-card { overflow: hidden; }
.pager { padding: 12px 16px; display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
</style>
