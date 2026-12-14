/**
 * Built-in theme identifiers and presentation metadata.
 *
 * The ids mirror `hgoj_domain::ThemeId`; both lists are locked by tests. Colours here are only
 * first-paint fallbacks for `meta[name=theme-color]` and mirror `--meta-theme-color` in
 * `styles/tokens.css` / `styles/themes/*.css` — never use them for component styling.
 */

export const THEME_IDS = ['classic', 'geek', 'paper', 'solarized', 'nord'] as const

export type ThemeId = (typeof THEME_IDS)[number]

export const DEFAULT_THEME_ID: ThemeId = 'classic'

export const THEME_STORAGE_KEYS = {
  mode: 'hgoj_theme',
  explicit: 'hgoj_theme_id',
  site: 'hgoj_site_theme',
} as const

export interface ThemeMeta {
  id: ThemeId
  /** i18n key under the `appearance` namespace. */
  nameKey: string
  descriptionKey: string
  /** Browser address/status bar colour, mirrors the theme tokens. */
  metaColorLight: string
  metaColorDark: string
}

export const THEME_META: Record<ThemeId, ThemeMeta> = {
  classic: {
    id: 'classic',
    nameKey: 'appearance.themes.classic.name',
    descriptionKey: 'appearance.themes.classic.description',
    metaColorLight: '#ffffff',
    metaColorDark: '#111827',
  },
  geek: {
    id: 'geek',
    nameKey: 'appearance.themes.geek.name',
    descriptionKey: 'appearance.themes.geek.description',
    metaColorLight: '#f4f4f4',
    metaColorDark: '#0a0a0a',
  },
  paper: {
    id: 'paper',
    nameKey: 'appearance.themes.paper.name',
    descriptionKey: 'appearance.themes.paper.description',
    metaColorLight: '#f6f1e7',
    metaColorDark: '#1b1815',
  },
  solarized: {
    id: 'solarized',
    nameKey: 'appearance.themes.solarized.name',
    descriptionKey: 'appearance.themes.solarized.description',
    metaColorLight: '#fdf6e3',
    metaColorDark: '#002b36',
  },
  nord: {
    id: 'nord',
    nameKey: 'appearance.themes.nord.name',
    descriptionKey: 'appearance.themes.nord.description',
    metaColorLight: '#eceff4',
    metaColorDark: '#2e3440',
  },
}

export function isThemeId(value: unknown): value is ThemeId {
  return typeof value === 'string' && (THEME_IDS as readonly string[]).includes(value)
}

/** Normalize any persisted/API value; unknown values fall back to `classic`. */
export function normalizeThemeId(value: unknown, fallback: ThemeId = DEFAULT_THEME_ID): ThemeId {
  return isThemeId(value) ? value : fallback
}
