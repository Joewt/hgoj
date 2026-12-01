<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Delete, Plus } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminUserItem,
  type ContestParticipantRow,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const props = defineProps<{
  modelValue: boolean
  contestId: number | null
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
  (e: 'changed'): void
}>()

const { t } = useI18n()
const auth = useAuthStore()
const loading = ref(false)
const saving = ref(false)
const rows = ref<ContestParticipantRow[]>([])
const userOptions = ref<AdminUserItem[]>([])
const searchingUsers = ref(false)

const addForm = reactive({
  user_id: null as number | null,
  is_starred: true,
  is_disqualified: false,
  remark: '',
})

async function fetchParticipants() {
  if (!props.contestId) return
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/contests/{id}/participants', {
      params: { path: { id: props.contestId } },
    })
    rows.value = data ?? []
  } finally {
    loading.value = false
  }
}

async function searchUsers(q: string) {
  if (!auth.isAdmin) return
  searchingUsers.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/users', {
      params: { query: { q: q.trim() || undefined, page: 1, page_size: 20 } },
    })
    userOptions.value = data?.items ?? []
  } finally {
    searchingUsers.value = false
  }
}

async function handleAdd() {
  if (!props.contestId || !addForm.user_id) {
    ElMessage.warning(t('adminContests.participants.selectUserHint'))
    return
  }
  saving.value = true
  try {
    const { error } = await api.PUT('/api/v1/admin/contests/{id}/participants/{user_id}', {
      params: { path: { id: props.contestId, user_id: addForm.user_id } },
      body: {
        is_starred: addForm.is_starred,
        is_disqualified: addForm.is_disqualified,
        remark: addForm.remark.trim(),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('common.hints.saveSuccess'))
    addForm.user_id = null
    addForm.remark = ''
    await fetchParticipants()
    emit('changed')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

async function toggleRow(row: ContestParticipantRow, field: 'is_starred' | 'is_disqualified', val: boolean) {
  if (!props.contestId) return
  const { error } = await api.PUT('/api/v1/admin/contests/{id}/participants/{user_id}', {
    params: { path: { id: props.contestId, user_id: row.user_id } },
    body: {
      is_starred: field === 'is_starred' ? val : row.is_starred,
      is_disqualified: field === 'is_disqualified' ? val : row.is_disqualified,
      remark: row.remark,
    },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.saveFailed'))
    return
  }
  await fetchParticipants()
  emit('changed')
}

async function handleRemove(row: ContestParticipantRow) {
  if (!props.contestId) return
  const { error } = await api.DELETE('/api/v1/admin/contests/{id}/participants/{user_id}', {
    params: { path: { id: props.contestId, user_id: row.user_id } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.deleteFailed'))
    return
  }
  ElMessage.success(t('adminContests.participants.removed'))
  await fetchParticipants()
  emit('changed')
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      fetchParticipants()
      if (auth.isAdmin) searchUsers('')
    }
  },
)
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="t('adminContests.participants.title', { id: contestId ?? '' })"
    width="700px"
    @update:model-value="(v: boolean) => emit('update:modelValue', v)"
  >
    <p class="hint">{{ t('adminContests.participants.desc') }}</p>

    <div class="add-row">
      <el-select
        v-if="auth.isAdmin"
        v-model="addForm.user_id"
        filterable
        remote
        clearable
        :remote-method="searchUsers"
        :loading="searchingUsers"
        :placeholder="t('adminContests.participants.searchUser')"
        style="width: 220px"
      >
        <el-option
          v-for="u in userOptions"
          :key="u.id"
          :label="`${u.nickname} (@${u.username})`"
          :value="u.id"
        />
      </el-select>
      <el-input-number
        v-else
        v-model="addForm.user_id"
        :min="1"
        :controls="false"
        :placeholder="t('adminContests.participants.userIdPlaceholder')"
        style="width: 140px"
      />
      <el-checkbox v-model="addForm.is_starred">{{ t('adminContests.participants.starred') }}</el-checkbox>
      <el-checkbox v-model="addForm.is_disqualified">{{ t('adminContests.participants.disqualified') }}</el-checkbox>
      <el-input
        v-model="addForm.remark"
        :placeholder="t('adminContests.participants.remarkPlaceholder')"
        style="flex: 1; min-width: 130px"
      />
      <el-button type="primary" :icon="Plus" :loading="saving" @click="handleAdd">
        {{ t('common.actions.add') }}
      </el-button>
    </div>

    <el-table v-loading="loading" :data="rows" class="w-full" size="small">
      <el-table-column :label="t('common.fields.user')" min-width="180">
        <template #default="{ row }">
          <strong>{{ row.nickname }}</strong>
          <span class="sub"> @{{ row.username }}</span>
        </template>
      </el-table-column>
      <el-table-column :label="t('adminContests.participants.starred')" width="90" align="center">
        <template #default="{ row }">
          <el-switch
            :model-value="row.is_starred"
            size="small"
            @change="(v: string | number | boolean) => toggleRow(row, 'is_starred', Boolean(v))"
          />
        </template>
      </el-table-column>
      <el-table-column :label="t('adminContests.participants.disqualified')" width="110" align="center">
        <template #default="{ row }">
          <el-switch
            :model-value="row.is_disqualified"
            size="small"
            @change="(v: string | number | boolean) => toggleRow(row, 'is_disqualified', Boolean(v))"
          />
        </template>
      </el-table-column>
      <el-table-column prop="remark" :label="t('adminContests.participants.remark')" min-width="140" />
      <el-table-column :label="t('common.fields.actions')" width="80" align="right">
        <template #default="{ row }">
          <el-button type="danger" text size="small" :icon="Delete" :aria-label="t('common.actions.remove')" :title="t('common.actions.remove')" @click="handleRemove(row)" />
        </template>
      </el-table-column>
    </el-table>
  </el-dialog>
</template>

<style scoped>
.hint {
  margin: 0 0 12px;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.add-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.sub {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
