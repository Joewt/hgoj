export const SPLIT_RATIO_KEY = 'hgoj_problem_split_ratio'
export const RESULT_HEIGHT_KEY = 'hgoj_problem_result_height'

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
