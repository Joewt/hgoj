#!/usr/bin/env node
/**
 * i18n 键覆盖率检查：
 * 1. 加载 zh-CN 命名空间语言包，构建完整键集合；
 * 2. 扫描 src 下所有 .vue/.ts 中的 t() / $t() / labelKey / keypath 静态键；
 * 3. 任一使用中的键在基准语言包缺失即失败（防止出现页面上直接显示 `nav.logout` 之类的键名）。
 *
 * 动态键（如 `common.role.${role}`、`errors.codes.${code}`）无法静态解析，按前缀白名单忽略。
 */
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

import { createI18n } from 'vue-i18n'

const HERE = path.dirname(fileURLToPath(import.meta.url))
const SRC = path.resolve(HERE, '../src')
const LOCALES_DIR = path.join(SRC, 'i18n/locales')
const LOCALES = ['zh-CN', 'en-US']

const ALLOWED_DYNAMIC_PREFIXES = [
  'common.role.',
  'common.verdict.',
  'common.verdictShort.',
  'errors.codes.',
  'catalog.',
]

function flatten(value, prefix, into) {
  for (const [key, child] of Object.entries(value)) {
    const full = prefix ? `${prefix}.${key}` : key
    if (child && typeof child === 'object') flatten(child, full, into)
    else into.set(full, child)
  }
}

async function loadLocaleCatalog(locale) {
  const dir = path.join(LOCALES_DIR, locale)
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'hgoj-i18n-'))
  const entries = new Map()
  const files = fs
    .readdirSync(dir)
    .filter((file) => file.endsWith('.ts') && file !== 'index.ts')
  for (const file of files) {
    const ns = file.replace(/\.ts$/, '')
    let source = fs.readFileSync(path.join(dir, file), 'utf8')
    source = source.replace(/^import .*$/gm, '').replace(/export default/, 'const messages =')
    source += '\nexport default messages\n'
    const out = path.join(tmp, `${ns}.mjs`)
    fs.writeFileSync(out, source)
    const mod = await import(pathToFileURL(out).href)
    flatten(mod.default, ns, entries)
  }
  fs.rmSync(tmp, { recursive: true, force: true })
  return entries
}

function checkMessageCompilation(locale, entries) {
  const errors = []
  for (const [key, val] of entries) {
    if (typeof val !== 'string') continue
    const i18n = createI18n({
      legacy: false,
      locale,
      messages: { [locale]: { __check__: val } },
      warnHtmlMessage: false,
    })
    try {
      i18n.global.t('__check__')
    } catch (e) {
      errors.push({ key, val, message: e instanceof Error ? e.message.split('\n')[0] : String(e) })
    }
  }
  return errors
}

function walk(dir, acc) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules' || entry.name === 'locales') continue
      walk(full, acc)
    } else if (/\.(vue|ts)$/.test(entry.name)) {
      acc.push(full)
    }
  }
  return acc
}

function collectUsedKeys(files) {
  const used = new Map()
  const patterns = [
    /\bt\(\s*['"]([A-Za-z0-9_.-]+)['"]/g,
    /\$t\(\s*['"]([A-Za-z0-9_.-]+)['"]/g,
    /labelKey:\s*['"]([A-Za-z0-9_.-]+)['"]/g,
    /keypath="([A-Za-z0-9_.-]+)"/g,
    /extractApiError\([^)]*?,\s*['"]([A-Za-z0-9_.-]+)['"]/g,
  ]
  for (const file of files) {
    const source = fs.readFileSync(file, 'utf8')
    const rel = path.relative(SRC, file)
    for (const pattern of patterns) {
      let match
      while ((match = pattern.exec(source))) {
        const key = match[1]
        if (!key.includes('.')) continue
        if (ALLOWED_DYNAMIC_PREFIXES.some((prefix) => key.startsWith(prefix))) continue
        if (!used.has(key)) used.set(key, new Set())
        used.get(key).add(rel)
      }
    }
  }
  return used
}

const catalogs = new Map()
for (const locale of LOCALES) {
  catalogs.set(locale, await loadLocaleCatalog(locale))
}

const zhCatalog = catalogs.get('zh-CN')
const used = collectUsedKeys(walk(SRC, []))
const missing = [...used.entries()].filter(([key]) => !zhCatalog.has(key))

let hasError = false
if (missing.length > 0) {
  hasError = true
  console.error(`✗ i18n 键检查失败：${missing.length} 个使用中的键在 zh-CN 语言包中不存在`)
  for (const [key, files] of missing) {
    console.error(`  - ${key}  <- ${[...files].join(', ')}`)
  }
  console.error('请在 frontend/src/i18n/locales/zh-CN 与 en-US 同名命名空间中补齐键。')
}

for (const locale of LOCALES) {
  const compileErrors = checkMessageCompilation(locale, catalogs.get(locale))
  if (compileErrors.length > 0) {
    hasError = true
    console.error(`✗ i18n 语法检查失败（${locale}）：${compileErrors.length} 个文案编译报错`)
    for (const err of compileErrors) {
      console.error(`  - ${err.key}: ${JSON.stringify(err.val)} => ${err.message}`)
    }
  }
}

if (hasError) process.exit(1)

console.log(
  `✓ i18n 检查通过：${used.size} 个静态键均存在于 ${zhCatalog.size} 个语言包键中，且 ${LOCALES.join('/')} 文案编译无误`,
)