export interface DifficultyMeta {
  value: number
  code: 'unrated' | 'intro' | 'easy' | 'medium' | 'hard'
  label: string
  colorVar: string
  bgVar: string
}

export const DIFFICULTY_OPTIONS: DifficultyMeta[] = [
  {
    value: 0,
    code: 'unrated',
    label: '未评定',
    colorVar: 'var(--diff-unrated)',
    bgVar: 'var(--diff-unrated-bg)',
  },
  {
    value: 100,
    code: 'intro',
    label: '入门',
    colorVar: 'var(--diff-intro)',
    bgVar: 'var(--diff-intro-bg)',
  },
  {
    value: 200,
    code: 'easy',
    label: '简单',
    colorVar: 'var(--diff-easy)',
    bgVar: 'var(--diff-easy-bg)',
  },
  {
    value: 300,
    code: 'medium',
    label: '中等',
    colorVar: 'var(--diff-medium)',
    bgVar: 'var(--diff-medium-bg)',
  },
  {
    value: 400,
    code: 'hard',
    label: '困难',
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
