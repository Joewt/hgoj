export interface DifficultyMeta {
  value: number
  code: 'unrated' | 'intro' | 'easy' | 'medium' | 'hard'
  /** i18n 文案键，展示时通过 t(labelKey) 获取当前语言名称 */
  labelKey: string
  colorVar: string
  bgVar: string
}

export const DIFFICULTY_OPTIONS: DifficultyMeta[] = [
  {
    value: 0,
    code: 'unrated',
    labelKey: 'common.difficulty.unrated',
    colorVar: 'var(--diff-unrated)',
    bgVar: 'var(--diff-unrated-bg)',
  },
  {
    value: 100,
    code: 'intro',
    labelKey: 'common.difficulty.intro',
    colorVar: 'var(--diff-intro)',
    bgVar: 'var(--diff-intro-bg)',
  },
  {
    value: 200,
    code: 'easy',
    labelKey: 'common.difficulty.easy',
    colorVar: 'var(--diff-easy)',
    bgVar: 'var(--diff-easy-bg)',
  },
  {
    value: 300,
    code: 'medium',
    labelKey: 'common.difficulty.medium',
    colorVar: 'var(--diff-medium)',
    bgVar: 'var(--diff-medium-bg)',
  },
  {
    value: 400,
    code: 'hard',
    labelKey: 'common.difficulty.hard',
    colorVar: 'var(--diff-hard)',
    bgVar: 'var(--diff-hard-bg)',
  },
]

export const RATED_DIFFICULTIES = DIFFICULTY_OPTIONS.filter((d) => d.value > 0)

export function getDifficultyMeta(value?: number | null): DifficultyMeta {
  const v = value ?? 0
  if (v <= 0) return DIFFICULTY_OPTIONS[0]
  if (v <= 149) return DIFFICULTY_OPTIONS[1]
  if (v <= 249) return DIFFICULTY_OPTIONS[2]
  if (v <= 349) return DIFFICULTY_OPTIONS[3]
  return DIFFICULTY_OPTIONS[4]
}

export const HIDE_TAGS_STORAGE_KEY = 'hgoj_hide_tags'

export function loadHideTagsPref(): boolean {
  return localStorage.getItem(HIDE_TAGS_STORAGE_KEY) === '1'
}

export function saveHideTagsPref(hide: boolean) {
  localStorage.setItem(HIDE_TAGS_STORAGE_KEY, hide ? '1' : '0')
}