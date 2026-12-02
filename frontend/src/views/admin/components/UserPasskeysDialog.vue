<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Delete } from '@element-plus/icons-vue'
import { api, extractApiError, type AdminUserItem, type PasskeyItem } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import { formatPasskeyEnvironment } from '@/utils/passkey'

const props = defineProps<{
  modelValue: boolean
  user: AdminUserItem | null
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  changed: [payload: { userId: number; count: number }]
}>()

const { t } = useI18n()
const loading = ref(false)
const clearing = ref(false)
const deletingId = ref<number | null>(null)
const items = ref<PasskeyItem[]>([])

async function fetchUserPasskeys() {
  if (!props.user) {
    items.value = []
    return
  }
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/users/{id}/passkeys', {
      params: { path: { id: props.user.id } },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'adminUsers.passkeys.loadFailed'))
    }
    items.value = data.items
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.passkeys.loadFailed'))
  } finally {
    loading.value = false
  }
}

async function handleDeleteOne(item: PasskeyItem) {
  if (!props.user) return
  try {
    await ElMessageBox.confirm(
      t('adminUsers.passkeys.deleteConfirm', {
        username: props.user.username,
        name: item.name,
      }),
      t('profile.security.passkeys.deleteConfirmTitle'),
      { type: 'warning' },
    )
    deletingId.value = item.id
    const { error } = await api.DELETE('/api/v1/admin/users/{id}/passkeys/{passkey_id}', {
      params: { path: { id: props.user.id, passkey_id: item.id } },
    })
    if (error) {
      throw new Error(extractApiError(error, 'adminUsers.passkeys.deleteFailed'))
    }
    items.value = items.value.filter((p) => p.id !== item.id)
    emit('changed', { userId: props.user.id, count: items.value.length })
    ElMessage.success(t('adminUsers.passkeys.deleted'))
  } catch (e: unknown) {
    if (e === 'cancel' || e === 'close') return
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.passkeys.deleteFailed'))
  } finally {
    deletingId.value = null
  }
}

async function handleClearAll() {
  if (!props.user || items.value.length === 0) return
  try {
    await ElMessageBox.confirm(
      t('adminUsers.passkeys.clearConfirm', {
        username: props.user.username,
        count: items.value.length,
      }),
      t('adminUsers.passkeys.clearAll'),
      { type: 'warning' },
    )
    clearing.value = true
    const { data, error } = await api.DELETE('/api/v1/admin/users/{id}/passkeys', {
      params: { path: { id: props.user.id } },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'adminUsers.passkeys.clearFailed'))
    }
    items.value = []
    emit('changed', { userId: props.user.id, count: 0 })
    ElMessage.success(t('adminUsers.passkeys.cleared', { count: data.deleted }))
  } catch (e: unknown) {
    if (e === 'cancel' || e === 'close') return
    ElMessage.error(e instanceof Error ? e.message : t('adminUsers.passkeys.clearFailed'))
  } finally {
    clearing.value = false
  }
}

watch(
  () => [props.modelValue, props.user?.id] as const,
  ([open]) => {
    if (open) {
      void fetchUserPasskeys()
    }
  },
)
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="t('adminUsers.passkeys.title', { username: user?.username ?? '' })"
    width="760px"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div v-loading="loading" class="dlg-body">
      <div class="dlg-toolbar">
        <span class="dlg-count">{{ t('adminUsers.passkeys.count', { count: items.length }) }}</span>
        <el-button
          v-if="items.length > 0"
          type="danger"
          plain
          size="small"
          :icon="Delete"
          :loading="clearing"
          @click="handleClearAll"
        >
          {{ t('adminUsers.passkeys.clearAll') }}
        </el-button>
      </div>

      <div v-if="!loading && items.length === 0" class="dlg-empty">
        {{ t('adminUsers.passkeys.empty') }}
      </div>

      <div v-else class="scroll-x">
        <el-table :data="items" size="small" class="w-full">
          <el-table-column :label="t('adminUsers.passkeys.colName')" min-width="210">
            <template #default="{ row }">
              <div class="name-cell">
                <span class="pk-name">{{ row.name }}</span>
                <el-tag size="small" effect="plain">
                  {{ row.provider_name || t('profile.security.passkeys.providerUnknown') }}
                </el-tag>
              </div>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminUsers.passkeys.colEnv')" width="140">
            <template #default="{ row }">
              <span class="muted">
                {{ formatPasskeyEnvironment(row.device_os, row.device_browser) || '—' }}
              </span>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminUsers.passkeys.colSync')" width="104" align="center">
            <template #default="{ row }">
              <el-tag
                size="small"
                effect="plain"
                :type="row.backup_state ? 'success' : 'info'"
              >
                {{
                  row.backup_state
                    ? t('profile.security.passkeys.synced')
                    : t('profile.security.passkeys.deviceBound')
                }}
              </el-tag>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminUsers.passkeys.colTime')" min-width="180">
            <template #default="{ row }">
              <div class="time-cell tabular-nums">
                <div>{{ t('profile.security.passkeys.createdAt', { time: formatDateTime(row.created_at, false) }) }}</div>
                <div class="muted">
                  {{
                    row.last_used_at
                      ? t('profile.security.passkeys.lastUsedAt', { time: formatDateTime(row.last_used_at, false) })
                      : t('profile.security.passkeys.neverUsed')
                  }}
                </div>
              </div>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.actions')" width="96" align="right">
            <template #default="{ row }">
              <el-button
                size="small"
                type="danger"
                plain
                :loading="deletingId === row.id"
                @click="handleDeleteOne(row)"
              >
                {{ t('profile.security.passkeys.delete') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>

    <template #footer>
      <el-button @click="emit('update:modelValue', false)">{{ t('common.actions.close') }}</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.dlg-body {
  min-height: 120px;
}

.dlg-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: var(--space-3);
}

.dlg-count {
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.dlg-empty {
  padding: var(--space-6) var(--space-4);
  text-align: center;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  border: 1px dashed var(--border-default);
  border-radius: var(--radius-md);
}

.name-cell {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.pk-name {
  font-weight: var(--fw-medium);
  color: var(--text-primary);
}

.time-cell {
  font-size: var(--fs-xs);
  line-height: var(--lh-normal);
}

.muted {
  color: var(--text-secondary);
}
</style>
