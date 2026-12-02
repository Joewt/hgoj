export interface GrowthLevelMeta {
  level: number
  code: 'novice' | 'apprentice' | 'solver' | 'specialist' | 'veteran' | 'master' | 'legend'
  labelKey: string
  color: string
  minPoints: number
  nextLevelPoints: number | null
}

/**
 * 7-tier growth level thresholds (kept in sync with backend `growth_level_for` in `hgoj-domain`).
 * Thresholds (v3.9.1+): 0 / 150 / 600 / 2000 / 5500 / 14000 / 36000
 * Step increments:      +150 / +450 / +1400 / +3500 / +8500 / +22000
 */
export const GROWTH_LEVEL_TIERS: readonly GrowthLevelMeta[] = [
  { level: 0, code: 'novice', labelKey: 'points.levels.novice', color: 'var(--level-0)', minPoints: 0, nextLevelPoints: 150 },
  { level: 1, code: 'apprentice', labelKey: 'points.levels.apprentice', color: 'var(--level-1)', minPoints: 150, nextLevelPoints: 600 },
  { level: 2, code: 'solver', labelKey: 'points.levels.solver', color: 'var(--level-2)', minPoints: 600, nextLevelPoints: 2000 },
  { level: 3, code: 'specialist', labelKey: 'points.levels.specialist', color: 'var(--level-3)', minPoints: 2000, nextLevelPoints: 5500 },
  { level: 4, code: 'veteran', labelKey: 'points.levels.veteran', color: 'var(--level-4)', minPoints: 5500, nextLevelPoints: 14000 },
  { level: 5, code: 'master', labelKey: 'points.levels.master', color: 'var(--level-5)', minPoints: 14000, nextLevelPoints: 36000 },
  { level: 6, code: 'legend', labelKey: 'points.levels.legend', color: 'var(--level-6)', minPoints: 36000, nextLevelPoints: null },
] as const

export function getGrowthLevel(lifetimePoints: number): GrowthLevelMeta {
  const pts = Math.max(0, lifetimePoints || 0)
  for (let i = GROWTH_LEVEL_TIERS.length - 1; i >= 0; i--) {
    const tier = GROWTH_LEVEL_TIERS[i]
    if (tier && pts >= tier.minPoints) {
      return tier
    }
  }
  return GROWTH_LEVEL_TIERS[0]!
}
