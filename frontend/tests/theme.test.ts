import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { i18n, setI18nLanguage } from '@/i18n'
import {
  DEFAULT_THEME_ID,
  THEME_IDS,
  THEME_META,
  THEME_STORAGE_KEYS,
  isThemeId,
  normalizeThemeId,
} from '@/constants/themes'
import { useThemeStore } from '@/stores/theme'
import ThemePreviewCard from '@/components/ThemePreviewCard.vue'
import ThemePanel from '@/components/ThemePanel.vue'
import AppearanceSection from '@/views/profile/sections/AppearanceSection.vue'

function setupMatchMedia(matches = false) {
  Object.defineProperty(window, 'matchMedia', {
    configurable: true,
    writable: true,
    value: vi.fn((query: string) => ({
      matches,
      media: query,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  })
}

beforeEach(() => {
  setActivePinia(createPinia())
  localStorage.clear()
  document.documentElement.classList.remove('dark')
  document.documentElement.removeAttribute('data-theme')
  document.head.innerHTML = '<meta name="theme-color" content="#ffffff">'
  setI18nLanguage('zh-CN')
  setupMatchMedia(false)
})

describe('theme constants', () => {
  it('locks the built-in theme ids and fallbacks', () => {
    expect(THEME_IDS).toEqual(['classic', 'geek', 'paper', 'solarized', 'nord'])
    expect(DEFAULT_THEME_ID).toBe('classic')
    expect(isThemeId('nord')).toBe(true)
    expect(isThemeId('neon')).toBe(false)
    expect(normalizeThemeId('solarized')).toBe('solarized')
    expect(normalizeThemeId('neon')).toBe('classic')
    expect(normalizeThemeId(undefined, 'paper')).toBe('paper')
    expect(THEME_STORAGE_KEYS).toEqual({
      mode: 'hgoj_theme',
      explicit: 'hgoj_theme_id',
      site: 'hgoj_site_theme',
    })
  })

  it('provides complete bilingual metadata for every theme', () => {
    for (const id of THEME_IDS) {
      const meta = THEME_META[id]
      expect(meta.id).toBe(id)
      expect(i18n.global.te(meta.nameKey)).toBe(true)
      expect(i18n.global.te(meta.descriptionKey)).toBe(true)
      expect(meta.metaColorLight).toMatch(/^#[0-9a-f]{6}$/i)
      expect(meta.metaColorDark).toMatch(/^#[0-9a-f]{6}$/i)
    }
  })
})

describe('useThemeStore theme dimension', () => {
  it('follows the cached site default when there is no explicit choice', () => {
    localStorage.setItem('hgoj_site_theme', 'paper')
    const store = useThemeStore()
    store.initTheme()

    expect(store.themeId).toBe('paper')
    expect(store.siteTheme).toBe('paper')
    expect(store.explicitTheme).toBe(false)
    expect(document.documentElement.getAttribute('data-theme')).toBe('paper')
  })

  it('keeps an explicit choice while refreshing the site default cache', () => {
    localStorage.setItem('hgoj_theme_id', 'nord')
    localStorage.setItem('hgoj_site_theme', 'paper')
    const store = useThemeStore()
    store.initTheme()

    expect(store.themeId).toBe('nord')
    expect(store.explicitTheme).toBe(true)

    store.applySiteDefault('geek')
    expect(store.siteTheme).toBe('geek')
    expect(store.themeId).toBe('nord')
    expect(localStorage.getItem('hgoj_site_theme')).toBe('geek')
  })

  it('falls back to classic for invalid cached values', () => {
    localStorage.setItem('hgoj_theme_id', 'neon')
    localStorage.setItem('hgoj_site_theme', 'unknown')
    const store = useThemeStore()
    store.initTheme()

    expect(store.themeId).toBe('classic')
    expect(store.explicitTheme).toBe(false)
  })

  it('sets an explicit theme, applies root attributes, and restores following', () => {
    const store = useThemeStore()
    store.initTheme()

    store.setTheme('solarized')
    expect(store.themeId).toBe('solarized')
    expect(store.explicitTheme).toBe(true)
    expect(localStorage.getItem('hgoj_theme_id')).toBe('solarized')
    expect(document.documentElement.getAttribute('data-theme')).toBe('solarized')

    store.followSiteDefault()
    expect(store.explicitTheme).toBe(false)
    expect(localStorage.getItem('hgoj_theme_id')).toBeNull()
    expect(store.themeId).toBe(store.siteTheme)
  })

  it('applies a fetched site default only when following', () => {
    const store = useThemeStore()
    store.initTheme()

    store.applySiteDefault('geek')
    expect(store.themeId).toBe('geek')
    expect(document.documentElement.getAttribute('data-theme')).toBe('geek')

    store.setTheme('nord')
    store.applySiteDefault('paper')
    expect(store.themeId).toBe('nord')
    expect(localStorage.getItem('hgoj_site_theme')).toBe('paper')
  })

  it('updates meta theme-color per theme and mode, and syncs remote windows', () => {
    const store = useThemeStore()
    store.initTheme()

    store.setTheme('geek')
    const meta = document.querySelector('meta[name="theme-color"]')
    expect(meta?.getAttribute('content')).toBe('#f4f4f4')

    store.setMode('dark')
    expect(meta?.getAttribute('content')).toBe('#0a0a0a')
    expect(document.documentElement.style.colorScheme).toBe('dark')

    store.syncRemote('light', 'nord')
    expect(store.themeId).toBe('nord')
    // Remote sync applies the other window's resolved theme without changing the explicit flag.
    expect(store.explicitTheme).toBe(true)
    expect(meta?.getAttribute('content')).toBe('#eceff4')
  })
})

describe('theme preview surface', () => {
  it('renders light and dark previews scoped to the requested theme', () => {
    const card = mount(ThemePreviewCard, {
      props: { themeId: 'geek', selected: true, current: true },
      global: { plugins: [i18n] },
    })

    const previews = card.findAll('[data-theme-preview="geek"]')
    expect(previews).toHaveLength(2)
    expect(previews[1].classes()).toContain('dark')
    expect(card.attributes('aria-pressed')).toBe('true')
    expect(card.text()).toContain(i18n.global.t('appearance.themes.geek.name'))
    expect(card.text()).toContain(i18n.global.t('appearance.current'))
  })

  it('renders the five themes with three mode buttons in the panel', () => {
    const panel = mount(ThemePanel, { global: { plugins: [i18n] } })
    expect(panel.findAll('.theme-card')).toHaveLength(5)
    expect(panel.findAll('.mode-btn')).toHaveLength(3)
    expect(panel.find('.follow-btn').exists()).toBe(true)
  })

  it('applies mode and theme selections through the panel controls', async () => {
    const store = useThemeStore()
    store.initTheme()
    const panel = mount(ThemePanel, { global: { plugins: [i18n] } })

    await panel.findAll('.mode-btn')[1].trigger('click')
    expect(store.mode).toBe('dark')

    await panel.findAll('.theme-card')[1].trigger('click')
    expect(store.themeId).toBe('geek')
    expect(store.explicitTheme).toBe(true)
    expect(localStorage.getItem('hgoj_theme_id')).toBe('geek')
  })

  it('renders the dedicated profile appearance section with the same panel', () => {
    const section = mount(AppearanceSection, { global: { plugins: [i18n] } })
    expect(section.find('h2').text()).toBe(i18n.global.t('appearance.title'))
    expect(section.findAll('.theme-card')).toHaveLength(5)
    expect(section.find('.mode-btn').exists()).toBe(true)
  })
})
