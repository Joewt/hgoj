import { defineStore } from 'pinia'
import { ref } from 'vue'
import { api, type NotificationRow } from '@/api/client'

const POLL_INTERVAL_MS = 60_000

export const useNotificationsStore = defineStore('notifications', () => {
  const unreadCount = ref(0)
  const recent = ref<NotificationRow[]>([])
  const loadingRecent = ref(false)
  let pollTimer: ReturnType<typeof setInterval> | null = null
  let listenersBound = false

  async function refreshUnreadCount(): Promise<number> {
    try {
      const { data, error } = await api.GET('/api/v1/notifications/unread-count')
      if (!error && data) {
        unreadCount.value = data.unread_count
      }
    } catch {
      // ignore transient network failures during background polling
    }
    return unreadCount.value
  }

  async function fetchRecent(limit = 8): Promise<NotificationRow[]> {
    loadingRecent.value = true
    try {
      const { data, error } = await api.GET('/api/v1/notifications', {
        params: { query: { page: 1, page_size: limit } },
      })
      if (!error && data) {
        recent.value = data.items
      }
      return recent.value
    } finally {
      loadingRecent.value = false
    }
  }

  async function markRead(id: number): Promise<boolean> {
    const { error } = await api.POST('/api/v1/notifications/{id}/read', {
      params: { path: { id } },
    })
    if (error) return false
    const target = recent.value.find((n) => n.id === id)
    if (target && !target.is_read) {
      target.is_read = true
      unreadCount.value = Math.max(0, unreadCount.value - 1)
    } else if (!target) {
      await refreshUnreadCount()
    }
    return true
  }

  async function markAllRead(kind?: string): Promise<number> {
    const { data, error } = await api.POST('/api/v1/notifications/read-all', {
      body: kind ? { kind } : {},
    })
    if (error || !data) return 0
    for (const item of recent.value) {
      if (!kind || item.kind === kind) {
        item.is_read = true
      }
    }
    await refreshUnreadCount()
    return data.marked_count
  }

  function handleVisibilityOrFocus() {
    if (typeof document !== 'undefined' && document.visibilityState === 'visible') {
      void refreshUnreadCount()
    }
  }

  function startPolling() {
    if (pollTimer !== null) return
    void refreshUnreadCount()
    pollTimer = setInterval(() => {
      if (typeof document === 'undefined' || document.visibilityState === 'visible') {
        void refreshUnreadCount()
      }
    }, POLL_INTERVAL_MS)
    if (!listenersBound && typeof window !== 'undefined') {
      window.addEventListener('focus', handleVisibilityOrFocus)
      document.addEventListener('visibilitychange', handleVisibilityOrFocus)
      listenersBound = true
    }
  }

  function stopPolling() {
    if (pollTimer !== null) {
      clearInterval(pollTimer)
      pollTimer = null
    }
    if (listenersBound && typeof window !== 'undefined') {
      window.removeEventListener('focus', handleVisibilityOrFocus)
      document.removeEventListener('visibilitychange', handleVisibilityOrFocus)
      listenersBound = false
    }
  }

  function reset() {
    stopPolling()
    unreadCount.value = 0
    recent.value = []
  }

  return {
    unreadCount,
    recent,
    loadingRecent,
    refreshUnreadCount,
    fetchRecent,
    markRead,
    markAllRead,
    startPolling,
    stopPolling,
    reset,
  }
})
