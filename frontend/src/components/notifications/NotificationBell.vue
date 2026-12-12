<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Bell } from '@element-plus/icons-vue'
import { ElMessage } from 'element-plus'
import type { NotificationRow } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useNotificationsStore } from '@/stores/notifications'
import { formatDateTime } from '@/i18n/datetime'

const { t, te } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const store = useNotificationsStore()

const popoverVisible = ref(false)
const markingAll = ref(false)

const badgeValue = computed(() => {
  if (store.unreadCount <= 0) return ''
  return store.unreadCount > 99 ? '99+' : String(store.unreadCount)
})

function formatMessage(item: NotificationRow): string {
  const params =
    item.payload && typeof item.payload === 'object'
      ? (item.payload as Record<string, unknown>)
      : {}
  if (te(item.i18n_key)) {
    return t(item.i18n_key, params)
  }
  return t('notifications.events.fallback')
}

async function onShow() {
  await store.fetchRecent(8)
}

async function handleClickItem(item: NotificationRow) {
  popoverVisible.value = false
  if (!item.is_read) {
    await store.markRead(item.id)
  }
  if (item.link_path && item.link_path.startsWith('/')) {
    await router.push(item.link_path)
  }
}

async function handleMarkAllRead() {
  markingAll.value = true
  try {
    const count = await store.markAllRead()
    if (count > 0) {
      ElMessage.success(t('notifications.markAllSuccess', { count }))
    }
  } finally {
    markingAll.value = false
  }
}

function goViewAll() {
  popoverVisible.value = false
  void router.push('/profile/notifications')
}

watch(
  () => auth.isLoggedIn,
  (loggedIn) => {
    if (loggedIn) {
      store.startPolling()
    } else {
      store.reset()
    }
  },
  { immediate: true },
)

onMounted(() => {
  if (auth.isLoggedIn) {
    store.startPolling()
  }
})

onBeforeUnmount(() => {
  store.stopPolling()
})
</script>

<template>
  <el-popover
    v-if="auth.isLoggedIn"
    v-model:visible="popoverVisible"
    placement="bottom-end"
    :width="360"
    trigger="click"
    @show="onShow"
  >
    <template #reference>
      <button
        type="button"
        class="bell-trigger"
        :aria-label="t('notifications.bellLabel')"
        :title="t('notifications.bellLabel')"
      >
        <el-icon><Bell /></el-icon>
        <span v-if="badgeValue" class="bell-badge tabular-nums">{{ badgeValue }}</span>
      </button>
    </template>

    <div class="notif-popover">
      <div class="notif-pop-header">
        <span class="notif-pop-title">{{ t('notifications.title') }}</span>
        <el-button
          v-if="store.unreadCount > 0"
          size="small"
          text
          type="primary"
          :loading="markingAll"
          @click="handleMarkAllRead"
        >
          {{ t('notifications.markAllRead') }}
        </el-button>
      </div>

      <div v-loading="store.loadingRecent" class="notif-pop-list">
        <div v-if="!store.loadingRecent && store.recent.length === 0" class="notif-pop-empty">
          {{ t('notifications.empty') }}
        </div>
        <button
          v-for="item in store.recent"
          :key="item.id"
          type="button"
          class="notif-pop-item"
          :class="{ unread: !item.is_read }"
          @click="handleClickItem(item)"
        >
          <span v-if="!item.is_read" class="unread-dot" />
          <div class="notif-pop-body">
            <p class="notif-pop-text">{{ formatMessage(item) }}</p>
            <span class="notif-pop-time">{{ formatDateTime(item.created_at) }}</span>
          </div>
        </button>
      </div>

      <div class="notif-pop-footer">
        <el-button size="small" text type="primary" @click="goViewAll">
          {{ t('notifications.viewAll') }} →
        </el-button>
      </div>
    </div>
  </el-popover>
</template>

<style scoped>
.bell-trigger {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-standard),
    background var(--duration-fast) var(--ease-standard);
}

.bell-trigger:hover {
  color: var(--text-primary);
  background: var(--bg-subtle);
}

.bell-badge {
  position: absolute;
  top: 2px;
  right: 1px;
  min-width: 16px;
  height: 16px;
  padding: 0 var(--space-1);
  border-radius: var(--radius-pill);
  background: var(--verdict-wa);
  color: var(--text-on-brand);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  line-height: 16px;
  text-align: center;
}

.notif-popover {
  display: flex;
  flex-direction: column;
}

.notif-pop-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-bottom: var(--space-2);
  border-bottom: 1px solid var(--border-default);
}

.notif-pop-title {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.notif-pop-list {
  max-height: 340px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
}

.notif-pop-empty {
  padding: var(--space-6) var(--space-3);
  text-align: center;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.notif-pop-item {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
  width: 100%;
  text-align: left;
  padding: var(--space-3) var(--space-2);
  border: none;
  border-bottom: 1px solid var(--border-default);
  background: transparent;
  cursor: pointer;
  transition: background var(--duration-fast) var(--ease-standard);
}

.notif-pop-item:hover {
  background: var(--bg-subtle);
}

.notif-pop-item.unread {
  background: var(--accent-blue-bg);
}

.unread-dot {
  flex: none;
  width: 7px;
  height: 7px;
  margin-top: 6px;
  border-radius: 50%;
  background: var(--brand-primary);
}

.notif-pop-body {
  min-width: 0;
  flex: 1;
}

.notif-pop-text {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-xs);
  color: var(--text-primary);
  line-height: var(--lh-normal);
  word-break: break-word;
}

.notif-pop-time {
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}

.notif-pop-footer {
  padding-top: var(--space-2);
  text-align: center;
}
</style>
