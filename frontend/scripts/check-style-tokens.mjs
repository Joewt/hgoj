#!/usr/bin/env node
/**
 * HGOJ Design System Style Token Gate (`pnpm style:check`)
 *
 * Rules:
 *   E001 Color literal (#hex, rgb/rgba, hsl/hsla) outside tokens.css & allowed blocks
 *   E002 Bare font-size: Npx (must use var(--fs-*))
 *   E003 Bare non-zero border-radius Npx (must use var(--radius-*), 0, or 50%)
 *   E004 Reference to an undefined CSS custom property var(--*)
 *   W001 Non-standard @media breakpoint width (warning only)
 *   M001 Total static inline `style="..."` count across templates > STYLE_INLINE_MAX (default 60)
 *
 * Exemptions:
 *   - Line or previous line contains `style-allow`
 *   - Block wrapped in `/* style-allow-block-start ... * /` .. `/* style-allow-block-end * /`
 */

import fs from 'node:fs'
import path from 'node:path'

const ROOT = path.resolve(import.meta.dirname, '..')
const SRC_DIR = path.join(ROOT, 'src')
const STYLE_INLINE_MAX = Number(process.env.STYLE_INLINE_MAX ?? 60)

const STANDARD_BREAKPOINTS = new Set([
  '639.98',
  '640',
  '767.98',
  '768',
  '1023.98',
  '1024',
  '1279.98',
  '1280',
])

const COLOR_RE = /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/gi
const FONT_SIZE_PX_RE = /font-size\s*:\s*\d+(?:\.\d+)?px\b/i
const BORDER_RADIUS_LINE_RE = /border(?:-[a-z]+)?-radius\s*:\s*([^;}{]+)/gi
const NONZERO_PX_RE = /\b(?!0(?:\.0+)?px\b)\d+(?:\.\d+)?px\b/i
const MEDIA_WIDTH_RE = /@media[^{]*\((?:max|min)-width\s*:\s*(\d+(?:\.\d+)?)px\)/gi
// Static `style="..."` (preceded by whitespace, NOT `:style=` or `v-bind:style=`)
const STATIC_INLINE_STYLE_RE = /(?<=[\s\n])style\s*=\s*"[^"]*"/g
const CUSTOM_PROP_DECL_RE = /(--[a-zA-Z0-9_-]+)\s*:/g
const CUSTOM_PROP_USE_RE = /var\(\s*(--[a-zA-Z0-9_-]+)/g

function walk(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) {
      walk(full, out)
    } else if (entry.name.endsWith('.vue') || entry.name.endsWith('.css')) {
      out.push(full)
    }
  }
  return out
}

function walkStyles(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) walkStyles(full, out)
    else if (entry.name.endsWith('.css')) out.push(full)
  }
  return out
}

function stripVarFallbacks(line) {
  // Remove `var(--name, fallback)` contents so fallback colors inside var() don't false-positive
  return line.replace(/var\([^)]*\)/g, 'var()')
}

function isLineAllowed(lines, idx) {
  const cur = lines[idx] ?? ''
  const prev = idx > 0 ? lines[idx - 1] : ''
  return cur.includes('style-allow') || prev.includes('style-allow')
}

function extractVueSections(src) {
  // Identify line ranges for <template> and <style> blocks
  const lines = src.split(/\r?\n/)
  const regions = []
  let mode = null
  let templateDepth = 0

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    if (mode === null) {
      if (/^\s*<template\b/.test(line)) {
        mode = 'template'
        templateDepth = 1
        regions.push({ idx: i, kind: 'template' })
        continue
      }
      if (/^\s*<style\b/.test(line)) {
        mode = 'style'
        regions.push({ idx: i, kind: 'style' })
        continue
      }
    } else if (mode === 'template') {
      const opens = (line.match(/<template\b/g) || []).length
      const closes = (line.match(/<\/template>/g) || []).length
      templateDepth += opens - closes
      regions.push({ idx: i, kind: 'template' })
      if (templateDepth <= 0) {
        mode = null
      }
    } else if (mode === 'style') {
      regions.push({ idx: i, kind: 'style' })
      if (/<\/style>/.test(line)) {
        mode = null
      }
    }
  }
  return { lines, regions }
}

const errors = []
const warnings = []
let staticInlineStyleCount = 0
const inlineStyleByFile = new Map()

const globalTokens = new Set()
const stylesDir = path.join(SRC_DIR, 'styles')
if (fs.existsSync(stylesDir)) {
  for (const file of walkStyles(stylesDir)) {
    const css = fs.readFileSync(file, 'utf8')
    let dm
    CUSTOM_PROP_DECL_RE.lastIndex = 0
    while ((dm = CUSTOM_PROP_DECL_RE.exec(css)) !== null) {
      globalTokens.add(dm[1])
    }
  }
}

for (const file of walk(SRC_DIR)) {
  const rel = path.relative(SRC_DIR, file).replace(/\\/g, '/')
  // tokens.css and styles/themes/*.css are token definition files (the only files allowed to
  // contain raw colour literals and theme overrides).
  if (rel === 'styles/tokens.css' || rel.startsWith('styles/themes/')) continue

  const raw = fs.readFileSync(file, 'utf8')
  const localTokens = new Set()
  let lm
  CUSTOM_PROP_DECL_RE.lastIndex = 0
  while ((lm = CUSTOM_PROP_DECL_RE.exec(raw)) !== null) {
    localTokens.add(lm[1])
  }
  const isCss = file.endsWith('.css')
  const { lines, regions } = isCss
    ? {
        lines: raw.split(/\r?\n/),
        regions: raw.split(/\r?\n/).map((_, idx) => ({ idx, kind: 'style' })),
      }
    : extractVueSections(raw)

  let inAllowBlock = false
  for (const { idx, kind } of regions) {
    const line = lines[idx]
    if (line.includes('style-allow-block-start')) {
      inAllowBlock = true
      continue
    }
    if (line.includes('style-allow-block-end')) {
      inAllowBlock = false
      continue
    }
    if (inAllowBlock || isLineAllowed(lines, idx)) continue

    const trimmed = line.trim()
    if (trimmed.startsWith('/*') || trimmed.startsWith('*') || trimmed.startsWith('//') || trimmed.startsWith('<!--')) {
      continue
    }

    CUSTOM_PROP_USE_RE.lastIndex = 0
    let vm
    while ((vm = CUSTOM_PROP_USE_RE.exec(line)) !== null) {
      const token = vm[1]
      if (!token.startsWith('--el-') && !globalTokens.has(token) && !localTokens.has(token)) {
        errors.push(`${rel}:${idx + 1} E004 Undefined CSS custom property: ${token}`)
      }
    }

    if (kind === 'template') {
      const staticMatches = line.match(STATIC_INLINE_STYLE_RE)
      if (staticMatches) {
        staticInlineStyleCount += staticMatches.length
        inlineStyleByFile.set(rel, (inlineStyleByFile.get(rel) ?? 0) + staticMatches.length)
      }
      // Check E001 color literals inside template attributes (e.g. :color="'#f59e0b'", style="color: #fff")
      // Ignore route paths / text like "#{{ row.id }}" by requiring #hex inside quotes or CSS context
      const cleaned = stripVarFallbacks(line)
      const templateColorRe = /(?:[:\s'"(])(#[0-9a-f]{3,8}\b|rgba?\([^)]*\)|hsla?\([^)]*\))/gi
      let m
      while ((m = templateColorRe.exec(cleaned)) !== null) {
        // Ignore HTML entities or anchor hashes like href="#section"
        if (m[1].startsWith('#') && !/^#(?:[0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(m[1])) {
          continue
        }
        // Ignore pure template text like `#123` unless inside an attribute value
        const before = cleaned.slice(0, m.index + 1)
        const inTag = before.lastIndexOf('<') > before.lastIndexOf('>')
        if (!inTag) continue
        errors.push(`${rel}:${idx + 1}:${m.index + 1} E001 Hardcoded color in template: ${m[1]}`)
      }
      if (FONT_SIZE_PX_RE.test(cleaned)) {
        errors.push(`${rel}:${idx + 1} E002 Bare font-size in template: ${trimmed.slice(0, 80)}`)
      }
      BORDER_RADIUS_LINE_RE.lastIndex = 0
      let br
      while ((br = BORDER_RADIUS_LINE_RE.exec(cleaned)) !== null) {
        if (NONZERO_PX_RE.test(br[1])) {
          errors.push(`${rel}:${idx + 1} E003 Bare border-radius in template: ${br[0]}`)
        }
      }
    } else if (kind === 'style') {
      const cleaned = stripVarFallbacks(line)
      COLOR_RE.lastIndex = 0
      let cm
      while ((cm = COLOR_RE.exec(cleaned)) !== null) {
        // Skip CSS ID selectors like `#app`
        if (cm[0].startsWith('#')) {
          if (!/^#(?:[0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(cm[0])) continue
          const before = cleaned.slice(0, cm.index).trimEnd()
          if (before === '' || before.endsWith('{') || before.endsWith(',')) continue
        }
        errors.push(`${rel}:${idx + 1}:${cm.index + 1} E001 Hardcoded color: ${cm[0]}`)
      }
      if (FONT_SIZE_PX_RE.test(cleaned)) {
        errors.push(`${rel}:${idx + 1} E002 Bare font-size: ${trimmed.slice(0, 80)}`)
      }
      BORDER_RADIUS_LINE_RE.lastIndex = 0
      let br
      while ((br = BORDER_RADIUS_LINE_RE.exec(cleaned)) !== null) {
        if (NONZERO_PX_RE.test(br[1])) {
          errors.push(`${rel}:${idx + 1} E003 Bare border-radius: ${br[0]}`)
        }
      }
      MEDIA_WIDTH_RE.lastIndex = 0
      let mm
      while ((mm = MEDIA_WIDTH_RE.exec(line)) !== null) {
        if (!STANDARD_BREAKPOINTS.has(mm[1])) {
          warnings.push(`${rel}:${idx + 1} W001 Non-standard breakpoint: ${mm[1]}px`)
        }
      }
    }
  }
}

if (staticInlineStyleCount > STYLE_INLINE_MAX) {
  const topFiles = [...inlineStyleByFile.entries()]
    .sort((a, b) => b[1] - a[1])
    .slice(0, 8)
    .map(([f, c]) => `${f}(${c})`)
    .join(', ')
  errors.push(
    `M001 Static inline style="..." count is ${staticInlineStyleCount} (max ${STYLE_INLINE_MAX}). Top files: ${topFiles}`,
  )
}

if (warnings.length > 0) {
  console.warn(`⚠ ${warnings.length} style warning(s):`)
  for (const w of warnings) console.warn(`  ${w}`)
}

if (errors.length > 0) {
  console.error(`✗ Style token check failed with ${errors.length} error(s) (static inline styles: ${staticInlineStyleCount}/${STYLE_INLINE_MAX}):`)
  for (const e of errors.slice(0, 60)) console.error(`  ${e}`)
  if (errors.length > 60) {
    console.error(`  ... and ${errors.length - 60} more error(s)`)
  }
  process.exit(1)
}

console.log(
  `✓ Style token check passed: 0 errors, ${warnings.length} warning(s), ${staticInlineStyleCount}/${STYLE_INLINE_MAX} static inline styles`,
)
