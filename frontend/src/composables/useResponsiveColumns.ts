import { computed } from 'vue'
import { useBreakpoint } from './useBreakpoint'

export type ColumnPriority = 'primary' | 'secondary'

export interface ResponsiveColumnDef<T extends string = string> {
  key: T
  priority: ColumnPriority
}

export function useResponsiveColumns<T extends string>(
  columns: readonly ResponsiveColumnDef<T>[],
  opts: { hideBelow?: 'md' | 'lg' } = {},
) {
  const { isMobile, isDesktop } = useBreakpoint()
  const hideBelow = opts.hideBelow ?? 'md'

  const hideSecondary = computed(() =>
    hideBelow === 'lg' ? !isDesktop.value : isMobile.value,
  )

  const visibleKeys = computed(() => {
    const set = new Set<T>()
    for (const col of columns) {
      if (col.priority === 'primary' || !hideSecondary.value) {
        set.add(col.key)
      }
    }
    return set
  })

  function isColumnVisible(key: T): boolean {
    return visibleKeys.value.has(key)
  }

  return {
    hideSecondary,
    visibleKeys,
    isColumnVisible,
  }
}
