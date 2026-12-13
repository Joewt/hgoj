<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type NotificationRow } from '@/api/client'
import { useNotificationsStore } from '@/stores/notifications'
import { formatDateTime } from '@/i18n/datetime'
import SectionHeader from '../SectionHeader.vue'

const { t, te } = useI18n()
const router = useRouter()
const notifStore = useNotificationsStore()

const activeKind = ref<string>('all')
const unreadOnly = ref(false)
const page = ref(1)
const pageSize = 20
const total = ref(0)
const loading = ref(false)
const markingAll = ref(false)
const items = ref<NotificationRow[]>([])

const KIND_TABS = [
  'all',
  'comment_reply',
  'solution_tipped',
  'solution_featured',
  'content_moderated',
  'points_changed',
  'avatar_approved',
  'avatar_rejected',
  'security_alert',
] as const

function kindLabel(kind: string): string {
  const key = `notifications.kinds.${kind}`
  return te(key) ? t(key) : kind
}

function formatMessage(item: NotificationRow): string {
  const params =
    item.payload && typeof item.payload === 'object'
      ? (item.payload as Record<string, unknown>)
      : {}
  return te(item.i18n_key) ? t(item.i18n_key, params) : t('notifications.events.fallback')
}

async function fetchList() {
  loading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/notifications', {
      params: {
        query: {
          unread_only: unreadOnly.value || undefined,
          kind: activeKind.value === 'all' ? undefined : activeKind.value,
          page: page.value,
          page_size: pageSize,
        },
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'notifications.loadFailed'))
      return
    }
    items.value = data.items
    total.value = data.total
  } finally {
    loading.value = false
  }
}

async function handleOpen(item: NotificationRow) {
  if (!item.is_read) {
    const ok = await notifStore.markRead(item.id)
    if (ok) {
      item.is_read = true
    }
  }
  if (item.link_path && item.link_path.startsWith('/')) {
    await router.push(item.link_path)
  }
}

async function handleMarkOneRead(item: NotificationRow) {
  if (item.is_read) return
  const ok = await notifStore.markRead(item.id)
  if (ok) {
    item.is_read = true
  }
}

async function handleMarkAllRead() {
  markingAll.value = true
  try {
    const kind = activeKind.value === 'all' ? undefined : activeKind.value
    const count = await notifStore.markAllRead(kind)
    ElMessage.success(t('notifications.markAllSuccess', { count }))
    await fetchList()
  } finally {
    markingAll.value = false
  }
}

async function handleDelete(item: NotificationRow) {
  const { error } = await api.DELETE('/api/v1/notifications/{id}', {
    params: { path: { id: item.id } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  ElMessage.success(t('notifications.deleted'))
  await notifStore.refreshUnreadCount()
  await fetchList()
}

watch([activeKind, unreadOnly], () => {
  page.value = 1
  void fetchList()
})

onMounted(() => {
  void fetchList()
  void notifStore.refreshUnreadCount()
})
</script>

<template>
  <section>
    <SectionHeader :title="t('notifications.title')" :subtitle="t('notifications.subtitle')">
      <template #actions>
        <el-button
          size="small"
          plain
          :loading="markingAll"
          :disabled="notifStore.unreadCount === 0"
          @click="handleMarkAllRead"
        >
          {{ t('notifications.markAllRead') }}
        </el-button>
      </template>
    </SectionHeader>

    <div class="filter-row">
      <div class="kind-pills">
        <button
          v-for="k in KIND_TABS"
          :key="k"
          type="button"
          class="kind-pill"
          :class="{ active: activeKind === k }"
          @click="activeKind = k"
        >
          {{ kindLabel(k) }}
        </button>
      </div>
      <el-checkbox v-model="unreadOnly">{{ t('notifications.unreadOnly') }}</el-checkbox>
    </div>

    <div v-loading="loading" class="surface-card notif-list">
      <div v-if="!loading && items.length === 0" class="notif-empty">
        {{ unreadOnly ? t('notifications.emptyUnread') : t('notifications.empty') }}
      </div>

      <div
        v-for="item in items"
        :key="item.id"
        class="notif-row"
        :class="{ unread: !item.is_read }"
      >
        <div class="notif-content" @click="handleOpen(item)">
          <div class="notif-meta">
            <span v-if="!item.is_read" class="unread-dot" />
            <el-tag size="small" effect="plain" type="info">{{ kindLabel(item.kind) }}</el-tag>
            <span class="notif-time">{{ formatDateTime(item.created_at) }}</span>
          </div>
          <p class="notif-msg">{{ formatMessage(item) }}</p>
        </div>
        <div class="notif-actions">
          <el-button
            v-if="!item.is_read"
            size="small"
            text
            type="primary"
            @click="handleMarkOneRead(item)"
          >
            {{ t('notifications.markRead') }}
          </el-button>
          <el-button size="small" text type="danger" @click="handleDelete(item)">
            {{ t('notifications.delete') }}
          </el-button>
        </div>
      </div>

      <div v-if="total > pageSize" class="notif-pager">
        <el-pagination
          v-model:current-page="page"
          :page-size="pageSize"
          :total="total"
          layout="total, prev, pager, next"
          @current-change="fetchList"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.filter-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
  flex-wrap: wrap;
}

.kind-pills {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.kind-pill {
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-pill);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  cursor: pointer;
  transition: all var(--duration-fast) var(--ease-standard);
}

.kind-pill.active {
  border-color: var(--brand-primary);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
}

.notif-list {
  overflow: hidden;
}

.notif-empty {
  padding: var(--space-8);
  text-align: center;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.notif-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  padding: var(--space-4);
  border-bottom: 1px solid var(--border-default);
}

.notif-row:last-child {
  border-bottom: none;
}

.notif-row.unread {
  background: var(--accent-blue-bg);
}

.notif-content {
  min-width: 0;
  flex: 1;
  cursor: pointer;
}

.notif-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-1);
}

.unread-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--brand-primary);
}

.notif-time {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}

.notif-msg {
  margin: 0;
  font-size: var(--fs-sm);
  color: var(--text-primary);
  line-height: var(--lh-normal);
}

.notif-actions {
  display: flex;
  flex: none;
  gap: var(--space-1);
}

.notif-pager {
  padding: var(--space-3) var(--space-4);
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}
</style>
