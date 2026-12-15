import { onBeforeUnmount, ref } from 'vue'
import { api, type JudgeCaseDetail, type SubmissionEvent } from '@/api/client'

export function useSubmissionEvents() {
  const event = ref<SubmissionEvent | null>(null)
  const streaming = ref(false)
  let source: EventSource | null = null
  let pollTimer: number | null = null

  function stop() {
    if (source) {
      source.close()
      source = null
    }
    if (pollTimer !== null) {
      window.clearInterval(pollTimer)
      pollTimer = null
    }
    streaming.value = false
  }

  function mergeCaseDetails(existing: JudgeCaseDetail[], incoming: JudgeCaseDetail[]): JudgeCaseDetail[] {
    if (!incoming.length) return existing
    const map = new Map<string, JudgeCaseDetail>()
    for (const c of existing) map.set(c.case, c)
    for (const c of incoming) map.set(c.case, c)
    return Array.from(map.values())
  }

  function startPolling(submissionId: number, onFinished?: (ev: SubmissionEvent) => void) {
    pollTimer = window.setInterval(async () => {
      const { data } = await api.GET('/api/v1/submissions/{id}', {
        params: { path: { id: submissionId } },
      })
      if (!data) return
      const ev: SubmissionEvent = {
        id: data.id,
        status: data.status,
        result: data.result ?? null,
        time_ms: data.time_ms ?? null,
        memory_kb: data.memory_kb ?? null,
        pass_rate: data.pass_rate ?? null,
        score: data.score ?? null,
        score_max: data.score_max ?? null,
        subtask_scores: data.subtask_scores ?? [],
        judge_detail: data.judge_detail,
        compile_output: data.compile_output ?? null,
        runtime_output: data.runtime_output ?? null,
        error_message: data.error_message ?? null,
      }
      event.value = ev
      if (ev.status === 'finished' || ev.status === 'failed') {
        stop()
        onFinished?.(ev)
      }
    }, 1000)
  }

  function subscribe(submissionId: number, onFinished?: (ev: SubmissionEvent) => void) {
    stop()
    streaming.value = true
    event.value = {
      id: submissionId,
      status: 'queued',
      result: null,
      time_ms: null,
      memory_kb: null,
      pass_rate: null,
      score: null,
      score_max: null,
      subtask_scores: [],
      judge_detail: [],
      compile_output: null,
      runtime_output: null,
      error_message: null,
    }

    if (typeof EventSource === 'undefined') {
      startPolling(submissionId, onFinished)
      return
    }

    const es = new EventSource(`/api/v1/submissions/${submissionId}/events`, {
      withCredentials: true,
    })
    source = es

    es.addEventListener('status', (e: MessageEvent) => {
      try {
        const parsed = JSON.parse(e.data) as SubmissionEvent
        const prevDetails = event.value?.judge_detail ?? []
        event.value = {
          ...parsed,
          judge_detail: parsed.judge_detail.length ? parsed.judge_detail : prevDetails,
        }
      } catch {
        // ignore malformed chunk
      }
    })

    es.addEventListener('progress', (e: MessageEvent) => {
      try {
        const parsed = JSON.parse(e.data) as SubmissionEvent
        const prevDetails = event.value?.judge_detail ?? []
        event.value = {
          ...parsed,
          judge_detail: mergeCaseDetails(prevDetails, parsed.judge_detail),
        }
      } catch {
        // ignore malformed chunk
      }
    })

    es.addEventListener('finished', (e: MessageEvent) => {
      try {
        const parsed = JSON.parse(e.data) as SubmissionEvent
        event.value = parsed
        stop()
        onFinished?.(parsed)
      } catch {
        stop()
      }
    })

    es.onerror = () => {
      es.close()
      source = null
      if (streaming.value) {
        startPolling(submissionId, onFinished)
      }
    }
  }

  onBeforeUnmount(stop)

  return { event, streaming, subscribe, stop }
}
