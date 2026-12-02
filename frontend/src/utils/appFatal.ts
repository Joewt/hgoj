import { ref } from 'vue'

/**
 * 全局致命错误状态。
 *
 * 路由导航失败（典型场景：发布后旧 chunk 已被删除、弱网导致动态 import 超时）时，
 * 页面会停在「空白但无任何提示」的状态。此状态用于渲染整页兜底，避免白屏。
 */
export const fatalError = ref(false)

const RELOAD_GUARD_KEY = 'hgoj:auto-reload-at'
const RELOAD_GUARD_WINDOW_MS = 60_000

export function markFatalError() {
  fatalError.value = true
}

export function clearFatalError() {
  fatalError.value = false
}

/** 是否为动态 import / chunk / 样式预加载失败（版本更新或网络抖动）。 */
export function isChunkLoadError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error ?? '')
  return /dynamically imported module|Importing a module script failed|error loading dynamically imported module|Failed to fetch|Loading chunk|Unable to preload CSS|preload/i.test(
    message,
  )
}

/**
 * 整页重载以拉取最新 index.html 与 chunk。
 * 60 秒内只自动重载一次，防止资源确实损坏时无限刷新；返回是否已触发重载。
 */
export function autoReloadOnce(): boolean {
  try {
    const last = Number(sessionStorage.getItem(RELOAD_GUARD_KEY) ?? 0)
    if (Number.isFinite(last) && Date.now() - last < RELOAD_GUARD_WINDOW_MS) return false
    sessionStorage.setItem(RELOAD_GUARD_KEY, String(Date.now()))
  } catch {
    // 隐私模式或存储被禁用时退化为直接重载一次
  }
  window.location.reload()
  return true
}
