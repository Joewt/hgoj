export const SPLIT_RATIO_KEY = 'hgoj_problem_split_ratio'
export const RESULT_HEIGHT_KEY = 'hgoj_problem_result_height'
export const SIDEBAR_COLLAPSED_KEY = 'hgoj_problem_sidebar_collapsed'

export const SPLIT_MIN = 28
export const SPLIT_MAX = 70
export const SPLIT_DEFAULT = 52

export const RESULT_MIN = 20
export const RESULT_MAX = 44
export const RESULT_DEFAULT = 32

export function clampSplitRatio(value: number): number {
  if (!Number.isFinite(value)) return SPLIT_DEFAULT
  return Math.min(SPLIT_MAX, Math.max(SPLIT_MIN, value))
}

export function clampResultHeight(value: number): number {
  if (!Number.isFinite(value)) return RESULT_DEFAULT
  return Math.min(RESULT_MAX, Math.max(RESULT_MIN, value))
}

/** 读取 localStorage 中的数字并按范围收敛；缺失、非法或存储不可用时回退默认值。 */
export function readStoredNumber(
  key: string,
  fallback: number,
  min: number,
  max: number,
): number {
  try {
    const raw = localStorage.getItem(key)
    if (raw === null || raw.trim() === '') return fallback
    const parsed = Number(raw)
    if (!Number.isFinite(parsed)) return fallback
    return Math.min(max, Math.max(min, parsed))
  } catch {
    return fallback
  }
}

/** 写入数字字符串；隐私模式或存储配额异常时静默忽略。 */
export function writeStoredNumber(key: string, value: number): void {
  try {
    localStorage.setItem(key, String(value))
  } catch {
    // localStorage 不可用时保持当前会话状态即可
  }
}

export function readSplitRatio(): number {
  return readStoredNumber(SPLIT_RATIO_KEY, SPLIT_DEFAULT, SPLIT_MIN, SPLIT_MAX)
}

export function writeSplitRatio(value: number): void {
  writeStoredNumber(SPLIT_RATIO_KEY, clampSplitRatio(value))
}

export function readResultHeight(): number {
  return readStoredNumber(RESULT_HEIGHT_KEY, RESULT_DEFAULT, RESULT_MIN, RESULT_MAX)
}

export function writeResultHeight(value: number): void {
  writeStoredNumber(RESULT_HEIGHT_KEY, clampResultHeight(value))
}

/**
 * v3.22.0 题库统计栏默认折叠状态：
 * - `≥1280px` 默认展开；
 * - `1024–1279.98px` 默认折叠；
 * - `<1024px` 不显示切换按钮（该值不影响单列布局）。
 */
export function defaultSidebarCollapsed(viewportWidth: number): boolean {
  if (!Number.isFinite(viewportWidth)) return true
  return viewportWidth < 1280
}

/** 读取统计栏折叠偏好；只接受用户显式写入的 '1' / '0'，缺失或非法时按视口取默认值。 */
export function readSidebarCollapsed(viewportWidth: number): boolean {
  try {
    const raw = localStorage.getItem(SIDEBAR_COLLAPSED_KEY)
    if (raw === '1') return true
    if (raw === '0') return false
  } catch {
    // localStorage 不可用时使用默认值
  }
  return defaultSidebarCollapsed(viewportWidth)
}

/** 写入统计栏折叠偏好；仅在用户显式切换时调用。 */
export function writeSidebarCollapsed(collapsed: boolean): void {
  try {
    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, collapsed ? '1' : '0')
  } catch {
    // localStorage 不可用时保持当前会话状态即可
  }
}
