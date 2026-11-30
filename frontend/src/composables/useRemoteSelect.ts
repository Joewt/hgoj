import { computed, onBeforeUnmount, ref } from 'vue'

export interface RemotePageResult<T> {
  items: T[]
  total: number
}

export interface UseRemoteSelectOptions<T extends { id: number }> {
  pageSize?: number
  maxLoaded?: number
  debounceMs?: number
  fetchPage: (query: string, page: number, pageSize: number) => Promise<RemotePageResult<T>>
  fetchById?: (id: number) => Promise<T | null>
  onFirstPageLoaded?: (items: T[], total: number, query: string) => void
}

export function useRemoteSelect<T extends { id: number }>(opts: UseRemoteSelectOptions<T>) {
  const pageSize = opts.pageSize ?? 20
  const maxLoaded = opts.maxLoaded ?? 100
  const debounceMs = opts.debounceMs ?? 250

  const items = ref<T[]>([]) as { value: T[] }
  const total = ref(0)
  const page = ref(1)
  const query = ref('')
  const loading = ref(false)
  const loadingMore = ref(false)
  const initialized = ref(false)
  const cacheMap = ref<Record<number, T>>({}) as { value: Record<number, T> }

  let reqSeq = 0
  let debounceTimer: number | null = null
  const pendingById = new Set<number>()

  const hasMore = computed(
    () => items.value.length < total.value && items.value.length < maxLoaded,
  )
  const reachedCap = computed(
    () => items.value.length >= maxLoaded && items.value.length < total.value,
  )

  function remember(list: T[]) {
    if (!list.length) return
    const next = { ...cacheMap.value }
    for (const item of list) {
      next[item.id] = item
    }
    cacheMap.value = next
  }

  function seedOptions(list: T[]) {
    if (!list.length) return
    const next = { ...cacheMap.value }
    for (const item of list) {
      if (!next[item.id]) {
        next[item.id] = item
      }
    }
    cacheMap.value = next
  }

  async function loadPage(q: string, targetPage: number, append: boolean) {
    const mySeq = ++reqSeq
    if (append) {
      loadingMore.value = true
    } else {
      loading.value = true
    }
    try {
      const res = await opts.fetchPage(q, targetPage, pageSize)
      if (mySeq !== reqSeq) return
      remember(res.items)
      if (append) {
        const seen = new Set(items.value.map((i) => i.id))
        const merged = [...items.value]
        for (const item of res.items) {
          if (!seen.has(item.id)) {
            seen.add(item.id)
            merged.push(item)
          }
        }
        items.value = merged
      } else {
        items.value = res.items
      }
      total.value = res.total
      page.value = targetPage
      initialized.value = true
      if (!append) {
        opts.onFirstPageLoaded?.(res.items, res.total, q)
      }
    } finally {
      if (mySeq === reqSeq) {
        loading.value = false
        loadingMore.value = false
      }
    }
  }

  function searchImmediate(q: string) {
    if (debounceTimer !== null) {
      window.clearTimeout(debounceTimer)
      debounceTimer = null
    }
    query.value = q
    void loadPage(q, 1, false)
  }

  function handleRemoteSearch(q: string) {
    query.value = q
    if (debounceTimer !== null) {
      window.clearTimeout(debounceTimer)
    }
    debounceTimer = window.setTimeout(() => {
      debounceTimer = null
      void loadPage(q, 1, false)
    }, debounceMs)
  }

  function handleVisibleChange(visible: boolean) {
    if (visible && !initialized.value) {
      searchImmediate('')
    } else if (!visible && query.value !== '') {
      // Reset search filter when dropdown closes so next open starts from default list
      query.value = ''
      initialized.value = false
    }
  }

  async function loadMore() {
    if (loading.value || loadingMore.value || !hasMore.value) return
    await loadPage(query.value, page.value + 1, true)
  }

  async function ensureSelectedLoaded(ids: number[]) {
    if (!opts.fetchById) return
    const missing = ids.filter(
      (id) => Number.isInteger(id) && id > 0 && !cacheMap.value[id] && !pendingById.has(id),
    )
    if (missing.length === 0) return

    for (const id of missing) {
      pendingById.add(id)
    }
    try {
      const results: (T | null)[] = await Promise.all(
        missing.map(async (id): Promise<T | null> => {
          try {
            return await opts.fetchById!(id)
          } catch {
            return null
          } finally {
            pendingById.delete(id)
          }
        }),
      )
      const found: T[] = []
      for (const r of results) {
        if (r !== null) found.push(r)
      }
      remember(found)
    } finally {
      for (const id of missing) {
        pendingById.delete(id)
      }
    }
  }

  function getDisplayOptions(selectedIds: number[]): T[] {
    const inPage = new Set(items.value.map((i) => i.id))
    const extras: T[] = []
    for (const id of selectedIds) {
      if (!inPage.has(id) && cacheMap.value[id]) {
        extras.push(cacheMap.value[id])
        inPage.add(id)
      }
    }
    return extras.length ? [...extras, ...items.value] : items.value
  }

  function getCachedById(id: number | null | undefined): T | null {
    if (id == null) return null
    return cacheMap.value[id] ?? null
  }

  function reset(clearCache = false) {
    reqSeq++
    if (debounceTimer !== null) {
      window.clearTimeout(debounceTimer)
      debounceTimer = null
    }
    items.value = []
    total.value = 0
    page.value = 1
    query.value = ''
    initialized.value = false
    loading.value = false
    loadingMore.value = false
    if (clearCache) {
      cacheMap.value = {}
    }
  }

  onBeforeUnmount(() => {
    if (debounceTimer !== null) {
      window.clearTimeout(debounceTimer)
      debounceTimer = null
    }
  })

  return {
    items,
    total,
    loading,
    loadingMore,
    hasMore,
    reachedCap,
    initialized,
    cacheMap,
    seedOptions,
    searchImmediate,
    handleRemoteSearch,
    handleVisibleChange,
    loadMore,
    ensureSelectedLoaded,
    getDisplayOptions,
    getCachedById,
    reset,
  }
}
