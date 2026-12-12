<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Monitor } from '@element-plus/icons-vue'
import { api, extractApiError, type ActiveSessionItem } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()

const loading = ref(false)
const revokingAll = ref(false)
const revokingId = ref<string | null>(null)
const sessions = ref<ActiveSessionItem[]>([])

const hasOtherSessions = computed(() => sessions.value.some((s) => !s.is_current))

function authMethodLabel(method: string): string {
  const key = `profile.security.sessions.authMethods.${method}`
  const translated = t(key)
  return translated === key ? method : translated
}

async function fetchSessions() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/auth/sessions')
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'profile.security.sessions.loadFailed'))
      return
    }
    sessions.value = data.items
  } finally {
    loading.value = false
  }
}

async function handleRevokeOne(item: ActiveSessionItem) {
  try {
    await ElMessageBox.confirm(
      t('profile.security.sessions.revokeOneConfirm', { device: item.device_label }),
      t('profile.security.sessions.title'),
      { type: 'warning' },
    )
  } catch {
    return
  }
  revokingId.value = item.public_id
  try {
    const { error } = await api.DELETE('/api/v1/auth/sessions/{public_id}', {
      params: { path: { public_id: item.public_id } },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
      return
    }
    ElMessage.success(t('profile.security.sessions.revokeOneSuccess'))
    await fetchSessions()
  } finally {
    revokingId.value = null
  }
}

async function handleRevokeOthers() {
  try {
    await ElMessageBox.confirm(
      t('profile.security.sessions.revokeOthersConfirm'),
      t('profile.security.sessions.revokeOthers'),
      { type: 'warning' },
    )
  } catch {
    return
  }
  revokingAll.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/sessions/revoke-others')
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
      return
    }
    ElMessage.success(
      t('profile.security.sessions.revokeOthersSuccess', { count: data.revoked_count }),
    )
    await fetchSessions()
  } finally {
    revokingAll.value = false
  }
}

onMounted(() => {
  void fetchSessions()
})

defineExpose({ fetchSessions })
</script>

<template>
  <div class="block">
    <div class="sessions-header">
      <div>
        <h3 class="block-title">{{ t('profile.security.sessions.title') }}</h3>
        <p class="hint">{{ t('profile.security.sessions.hint') }}</p>
      </div>
      <el-button
        v-if="hasOtherSessions"
        size="small"
        type="danger"
        plain
        :loading="revokingAll"
        @click="handleRevokeOthers"
      >
        {{ t('profile.security.sessions.revokeOthers') }}
      </el-button>
    </div>

    <div v-loading="loading" class="surface-card sessions-list">
      <div v-if="!loading && sessions.length === 0" class="sessions-empty">
        {{ t('profile.security.sessions.empty') }}
      </div>
      <div
        v-for="item in sessions"
        :key="item.public_id"
        class="session-row"
        :class="{ 'is-current': item.is_current }"
      >
        <div class="session-main">
          <div class="session-title-row">
            <el-icon class="session-icon"><Monitor /></el-icon>
            <span class="session-device">{{ item.device_label }}</span>
            <el-tag v-if="item.is_current" size="small" type="success" effect="plain">
              {{ t('profile.security.sessions.currentBadge') }}
            </el-tag>
            <el-tag size="small" effect="plain" type="info">
              {{
                item.client_type === 'desktop'
                  ? t('profile.security.sessions.clientDesktop')
                  : t('profile.security.sessions.clientWeb')
              }}
            </el-tag>
            <el-tag size="small" effect="plain">
              {{ authMethodLabel(item.auth_method) }}
            </el-tag>
          </div>
          <div class="session-meta">
            <span v-if="item.ip">{{ t('profile.security.sessions.ipLabel', { ip: item.ip }) }}</span>
            <span>{{ t('profile.security.sessions.lastSeen', { time: formatDateTime(item.last_seen_at) }) }}</span>
            <span>{{ t('profile.security.sessions.createdAt', { time: formatDateTime(item.created_at) }) }}</span>
          </div>
        </div>
        <div v-if="!item.is_current" class="session-actions">
          <el-button
            size="small"
            text
            type="danger"
            :loading="revokingId === item.public_id"
            @click="handleRevokeOne(item)"
          >
            {{ t('profile.security.sessions.revokeOne') }}
          </el-button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.block {
  margin-bottom: var(--space-8);
}

.sessions-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  flex-wrap: wrap;
}

.block-title {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
}

.hint {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.sessions-list {
  overflow: hidden;
}

.sessions-empty {
  padding: var(--space-6);
  text-align: center;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.session-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  padding: var(--space-4);
  border-bottom: 1px solid var(--border-default);
}

.session-row:last-child {
  border-bottom: none;
}

.session-row.is-current {
  background: var(--bg-subtle);
}

.session-main {
  min-width: 0;
  flex: 1;
}

.session-title-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-1);
}

.session-icon {
  color: var(--text-secondary);
}

.session-device {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.session-meta {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
