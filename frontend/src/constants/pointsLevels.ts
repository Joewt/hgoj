export interface GrowthLevelMeta {
  level: number
  code: 'novice' | 'apprentice' | 'solver' | 'specialist' | 'veteran' | 'master' | 'legend'
  labelKey: string
  color: string
  minPoints: number
  nextLevelPoints: number | null
}

export function getGrowthLevel(lifetimePoints: number): GrowthLevelMeta {
  const pts = Math.max(0, lifetimePoints || 0)
  if (pts < 10) {
    return { level: 0, code: 'novice', labelKey: 'points.levels.novice', color: 'var(--level-0)', minPoints: 0, nextLevelPoints: 10 }
  }
  if (pts < 50) {
    return { level: 1, code: 'apprentice', labelKey: 'points.levels.apprentice', color: 'var(--level-1)', minPoints: 10, nextLevelPoints: 50 }
  }
  if (pts < 200) {
    return { level: 2, code: 'solver', labelKey: 'points.levels.solver', color: 'var(--level-2)', minPoints: 50, nextLevelPoints: 200 }
  }
  if (pts < 500) {
    return { level: 3, code: 'specialist', labelKey: 'points.levels.specialist', color: 'var(--level-3)', minPoints: 200, nextLevelPoints: 500 }
  }
  if (pts < 1200) {
    return { level: 4, code: 'veteran', labelKey: 'points.levels.veteran', color: 'var(--level-4)', minPoints: 500, nextLevelPoints: 1200 }
  }
  if (pts < 3000) {
    return { level: 5, code: 'master', labelKey: 'points.levels.master', color: 'var(--level-5)', minPoints: 1200, nextLevelPoints: 3000 }
  }
  return { level: 6, code: 'legend', labelKey: 'points.levels.legend', color: 'var(--level-6)', minPoints: 3000, nextLevelPoints: null }
}
