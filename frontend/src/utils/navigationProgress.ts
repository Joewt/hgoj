import { computed, ref } from 'vue'

/**
 * 路由导航进度状态。
 *
 * 页面组件均为懒加载，弱网下点击导航后旧页面会停留数秒且没有任何反馈，
 * 用户会以为「点了没反应」。此状态驱动顶部进度条，给出即时反馈。
 */
const active = ref(false)

/** 进度条最短可见时长，避免快速导航时闪一下。 */
const MIN_VISIBLE_MS = 160

let startedAt = 0
let hideTimer: ReturnType<typeof setTimeout> | null = null

export const navigationPending = computed(() => active.value)

export function startNavigation() {
  if (hideTimer) {
    clearTimeout(hideTimer)
    hideTimer = null
  }
  startedAt = Date.now()
  active.value = true
}

export function finishNavigation() {
  if (!active.value) return
  const wait = Math.max(0, MIN_VISIBLE_MS - (Date.now() - startedAt))
  hideTimer = setTimeout(() => {
    active.value = false
    hideTimer = null
  }, wait)
}
