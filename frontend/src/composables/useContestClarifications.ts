import { onBeforeUnmount, ref } from 'vue'
import { api, type ClarificationRow } from '@/api/client'

/**
 * Contest clarification feed: SSE with polling fallback. Private events are filtered
 * server-side; the client simply reloads the visible list on any event.
 */
export function useContestClarifications() {
  const items = ref<ClarificationRow[]>([])
  const pendingCount = ref(0)
  const loading = ref(false)
  const connected = ref(false)
  let source: EventSource | null = null
  let pollTimer: number | null = null
  let reconnectTimer: number | null = null
  let activeContestId = 0

  function stopPolling() {
    if (pollTimer !== null) {
      window.clearInterval(pollTimer)
      pollTimer = null
    }
  }

  function stopReconnect() {
    if (reconnectTimer !== null) {
      window.clearTimeout(reconnectTimer)
      reconnectTimer = null
    }
  }

  function stop() {
    if (source) {
      source.close()
      source = null
    }
    stopPolling()
    stopReconnect()
    connected.value = false
  }

  async function load(contestId: number) {
    activeContestId = contestId
    loading.value = true
    try {
      const { data } = await api.GET('/api/v1/contests/{id}/clarifications', {
        params: { path: { id: contestId } },
      })
      if (data) {
        items.value = data.items
        pendingCount.value = data.pending_count
      }
    } finally {
      loading.value = false
    }
  }

  function startPolling(contestId: number) {
    if (pollTimer !== null) return
    pollTimer = window.setInterval(() => {
      void load(contestId)
    }, 5000)
  }

  function openEventSource(contestId: number) {
    if (typeof EventSource === 'undefined') {
      startPolling(contestId)
      return
    }
    if (source) {
      source.close()
      source = null
    }
    const es = new EventSource(`/api/v1/contests/${contestId}/clarifications/events`, {
      withCredentials: true,
    })
    source = es
    es.onopen = () => {
      if (source === es) {
        connected.value = true
        stopPolling()
        stopReconnect()
      }
    }
    const refresh = () => {
      void load(contestId)
    }
    for (const name of [
      'clarification_created',
      'clarification_updated',
      'clarification_withdrawn',
      'refresh',
    ]) {
      es.addEventListener(name, refresh)
    }
    es.onerror = () => {
      es.close()
      if (source === es) source = null
      connected.value = false
      if (activeContestId === contestId) {
        startPolling(contestId)
        stopReconnect()
        reconnectTimer = window.setTimeout(() => {
          reconnectTimer = null
          if (activeContestId === contestId) openEventSource(contestId)
        }, 30000)
      }
    }
  }

  function subscribe(contestId: number) {
    stop()
    activeContestId = contestId
    void load(contestId)
    openEventSource(contestId)
  }

  onBeforeUnmount(stop)

  return { items, pendingCount, loading, connected, load, subscribe, stop }
}
