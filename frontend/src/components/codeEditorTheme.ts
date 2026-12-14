/**
 * CodeMirror theme bridge: surfaces and syntax colours come from `--code-*` design tokens, so a
 * theme switch only reconfigures the editor instead of recreating it.
 *
 * Classic keeps the v3.19.x look: default highlighting on light, `oneDark` + token-aligned surface
 * on dark. Every other theme uses the token-driven highlight style.
 */
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'
import { EditorView } from '@codemirror/view'
import { oneDark } from '@codemirror/theme-one-dark'
import type { Extension } from '@codemirror/state'
import type { ThemeId } from '@/constants/themes'

function legacySurfaceTheme(dark: boolean): Extension {
  return EditorView.theme(
    {
      '&': { backgroundColor: 'var(--bg-surface)', color: 'var(--text-primary)' },
      '.cm-gutters': {
        backgroundColor: 'var(--bg-subtle)',
        color: 'var(--text-secondary)',
        borderRight: '1px solid var(--border-default)',
      },
    },
    { dark },
  )
}

function surfaceTheme(dark: boolean): Extension {
  return EditorView.theme(
    {
      '&': {
        backgroundColor: 'var(--code-bg)',
        color: 'var(--code-text)',
      },
      '.cm-content': {
        caretColor: 'var(--code-text)',
      },
      '.cm-gutters': {
        backgroundColor: 'var(--code-gutter-bg)',
        color: 'var(--code-gutter-text)',
        borderRight: '1px solid var(--border-default)',
      },
      '.cm-activeLine': {
        backgroundColor: 'var(--code-active-line)',
      },
      '.cm-activeLineGutter': {
        backgroundColor: 'var(--code-active-line)',
        color: 'var(--code-text)',
      },
      '.cm-selectionBackground, .cm-content ::selection': {
        backgroundColor: 'var(--code-selection)',
      },
      '&.cm-focused .cm-selectionBackground': {
        backgroundColor: 'var(--code-selection)',
      },
      '.cm-cursor, .cm-dropCursor': {
        borderLeftColor: 'var(--code-text)',
      },
      '.cm-matchingBracket, .cm-nonmatchingBracket': {
        backgroundColor: 'var(--code-selection)',
      },
      '.cm-tooltip': {
        backgroundColor: 'var(--bg-surface)',
        color: 'var(--text-primary)',
        border: '1px solid var(--border-default)',
      },
    },
    { dark },
  )
}

const tokenHighlight = HighlightStyle.define([
  { tag: [t.keyword, t.modifier, t.controlKeyword, t.moduleKeyword], color: 'var(--code-keyword)' },
  { tag: [t.string, t.special(t.string), t.regexp, t.escape], color: 'var(--code-string)' },
  { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: 'var(--code-comment)' },
  { tag: [t.number, t.bool, t.atom, t.null], color: 'var(--code-number)' },
  {
    tag: [t.function(t.variableName), t.function(t.propertyName), t.labelName],
    color: 'var(--code-function)',
  },
  { tag: [t.typeName, t.className, t.namespace], color: 'var(--code-type)' },
  { tag: [t.operator, t.operatorKeyword, t.compareOperator], color: 'var(--code-operator)' },
  { tag: [t.punctuation, t.bracket, t.separator], color: 'var(--code-punctuation)' },
  { tag: [t.variableName, t.propertyName, t.self, t.definition(t.name)], color: 'var(--code-variable)' },
  { tag: t.invalid, color: 'var(--code-invalid)' },
  { tag: t.strong, fontWeight: 'bold' },
  { tag: t.emphasis, fontStyle: 'italic' },
  { tag: t.strikethrough, textDecoration: 'line-through' },
])

/** Resolve the extension set for a theme + light/dark pair. */
export function editorThemeExtension(themeId: ThemeId, dark: boolean): Extension {
  if (themeId === 'classic') {
    // Classic keeps the v3.19.x editor exactly: default light highlighting, oneDark + the
    // original surface alignment on dark.
    const surface = legacySurfaceTheme(dark)
    return dark ? [oneDark, surface] : [surface]
  }
  return [surfaceTheme(dark), syntaxHighlighting(tokenHighlight)]
}
