import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { BREAKPOINTS } from '@/constants/breakpoints'

export function useBreakpoint() {
  const width = ref(typeof window !== 'undefined' ? window.innerWidth : BREAKPOINTS.xl)

  let mqlMd: MediaQueryList | null = null
  let mqlLg: MediaQueryList | null = null

  function update() {
    if (typeof window !== 'undefined') {
      width.value = window.innerWidth
    }
  }

  onMounted(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return
    update()
    mqlMd = window.matchMedia(`(max-width: ${BREAKPOINTS.md - 0.02}px)`)
    mqlLg = window.matchMedia(`(max-width: ${BREAKPOINTS.lg - 0.02}px)`)
    mqlMd.addEventListener('change', update)
    mqlLg.addEventListener('change', update)
    window.addEventListener('resize', update, { passive: true })
  })

  onBeforeUnmount(() => {
    mqlMd?.removeEventListener('change', update)
    mqlLg?.removeEventListener('change', update)
    if (typeof window !== 'undefined') {
      window.removeEventListener('resize', update)
    }
  })

  const isMobile = computed(() => width.value < BREAKPOINTS.md)
  const isTablet = computed(() => width.value >= BREAKPOINTS.md && width.value < BREAKPOINTS.lg)
  const isDesktop = computed(() => width.value >= BREAKPOINTS.lg)

  return {
    width,
    isMobile,
    isTablet,
    isDesktop,
  }
}
