/**
 * 桌面客户端（HGOJ Desktop / Tauri 2）运行态探测、安全外链、独立工作台窗口与本地 IPC 封装。
 * 在普通 Web 浏览器中 `isDesktop()` 恒返回 `false`，零副作用。
 */

export interface WorkspaceFileEntry {
  name: string
  path: string
  size: number
  is_main: boolean
}

export interface WorkspaceInitResponse {
  workspace_id: string
  root_dir: string
  main_file: string
  files: WorkspaceFileEntry[]
  migrated_from_legacy: boolean
}

export interface CompileDiagnostic {
  file: string
  line: number
  column: number
  severity: 'error' | 'warning' | 'info' | string
  message: string
}

export interface LocalCompileResult {
  ok: boolean
  command: string
  stdout: string
  stderr: string
  elapsed_ms: number
  diagnostics: CompileDiagnostic[]
  binary_path: string | null
  temp_dir: string | null
  fallback_to_cloud: boolean
  missing_pack?: string | null
  error: string | null
}

export interface ProcessRunOutput {
  exit_code: number | null
  stdout: string
  stderr: string
  stdout_truncated: boolean
  stderr_truncated: boolean
  timed_out: boolean
  memory_exceeded: boolean
  elapsed_ms: number
  peak_memory_kb: number | null
}

export interface LocalRunResult {
  compile: LocalCompileResult
  run: ProcessRunOutput | null
}

export interface CltStatus {
  required: boolean
  installed: boolean
  sdk_path: string | null
  lldb_dap_path: string | null
}

export interface PackStatus {
  pack: string
  languages: string[]
  install_mode: 'bundled' | 'on_demand' | string
  estimated_size_mb: number
  can_uninstall: boolean
  available: boolean
  integrity_ok: boolean
  source: string
  local_version: string | null
  judge_version: string
  version_mismatch: boolean
  compiler_path: string | null
  lsp_path: string | null
  dap_path: string | null
  formatter_path: string | null
  license: string
  source_url: string
  message: string | null
}

export interface ToolchainOverview {
  arch: string
  bundled_root: string
  writable_root: string
  env_override?: string | null
  clt: CltStatus
  packs: PackStatus[]
}

export interface ToolchainUpdateItem {
  pack: string
  current_version: string | null
  available_version: string
  url: string
  sha256: string
  size_bytes: number
  needs_update: boolean
}

export interface ToolchainUpdateCheckResult {
  ok: boolean
  manifest_url: string
  items: ToolchainUpdateItem[]
  message: string
}

export interface DesktopWorkbenchSettings {
  default_language: string
  timeout_secs: number
  memory_limit_mb: number
  lsp_enabled: boolean
  terminal_shell?: string | null
  toolchains_manifest_url?: string | null
}

export function formatDesktopError(e: unknown, fallback = 'Operation failed'): string {
  if (typeof e === 'string' && e.trim()) return e
  if (e instanceof Error && e.message) return e.message
  return fallback
}

export type DesktopSyncMessage =
  | { type: 'submission_created'; problemId: number; submissionId: number }
  | { type: 'theme_changed'; mode: string; theme?: string }
  | { type: 'locale_changed'; locale: string }

export const DESKTOP_CHANNEL_NAME = 'hgoj-desktop'

export function isDesktop(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__HGOJ_DESKTOP__)
}

export function desktopVersion(): string | null {
  if (typeof window === 'undefined') return null
  return window.__HGOJ_DESKTOP__?.version ?? null
}

export function desktopClientName(): string {
  const ver = desktopVersion()
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent : ''
  let os = 'Desktop'
  if (/Mac OS X|Macintosh/i.test(ua)) os = 'macOS'
  else if (/Windows/i.test(ua)) os = 'Windows'
  else if (/Linux/i.test(ua)) os = 'Linux'
  return ver ? `HGOJ Desktop ${ver} (${os})` : `HGOJ Desktop (${os})`
}

export async function invokeDesktop<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const invoke = typeof window !== 'undefined' ? window.__TAURI_INTERNALS__?.invoke : undefined
  if (typeof invoke !== 'function') {
    throw new Error('Desktop IPC bridge unavailable')
  }
  return invoke<T>(cmd, args)
}

/** 调用桌面外壳 `open_external_url`，用系统默认浏览器打开当前站点指定路径。 */
export async function openExternalInDesktop(pathOrUrl: string): Promise<boolean> {
  if (typeof window === 'undefined') return false
  const invoke = window.__TAURI_INTERNALS__?.invoke
  if (typeof invoke === 'function') {
    await invoke('open_external_url', { pathOrUrl })
    return true
  }
  return false
}

export async function openWorkbenchInDesktop(params: {
  kind: 'problem' | 'contest'
  problemId?: number
  contestId?: number
  label?: string
  title?: string
}): Promise<boolean> {
  if (!isDesktop()) return false
  await invokeDesktop('open_workbench', {
    kind: params.kind,
    problemId: params.problemId ?? null,
    contestId: params.contestId ?? null,
    label: params.label ?? null,
    title: params.title ?? null,
  })
  return true
}

export async function closeAllWorkbenchesInDesktop(): Promise<void> {
  if (!isDesktop()) return
  try {
    await invokeDesktop('close_all_workbenches')
  } catch {
    // ignore if unavailable
  }
}

export function broadcastDesktopMessage(msg: DesktopSyncMessage): void {
  if (!isDesktop() || typeof BroadcastChannel === 'undefined') return
  try {
    const ch = new BroadcastChannel(DESKTOP_CHANNEL_NAME)
    ch.postMessage(msg)
    ch.close()
  } catch {
    // ignore
  }
}

/** 客户端轻量检测 C/C++ 本地相对 `#include "..."`（不依赖 IPC，方便单测与即时提示）。 */
export function detectLocalIncludesClient(langCode: string, source: string): string[] {
  if (langCode !== 'c' && langCode !== 'cpp') return []
  const found: string[] = []
  for (const line of source.split(/\r?\n/)) {
    const match = /^\s*#include\s+"([^"]+)"/.exec(line)
    if (match) {
      const h = match[1].trim()
      if (h && !found.includes(h)) found.push(h)
    }
  }
  return found
}

export interface OutputDiffSummary {
  kind: 'exact' | 'whitespace' | 'mismatch'
  diffCount: number
  rows: Array<{ line: number; actual: string; expected: string; same: boolean }>
}

/** 逐行比对程序输出与样例期望输出（区分完全一致、仅空白差异、实质内容差异）。 */
export function diffOutputs(actual: string, expected: string): OutputDiffSummary {
  const normActual = actual.replace(/\r\n/g, '\n')
  const normExpected = expected.replace(/\r\n/g, '\n')
  const aLines = normActual.split('\n')
  const eLines = normExpected.split('\n')
  const maxLen = Math.max(aLines.length, eLines.length)
  const rows: OutputDiffSummary['rows'] = []
  let diffCount = 0
  for (let i = 0; i < maxLen; i += 1) {
    const a = aLines[i] ?? ''
    const e = eLines[i] ?? ''
    const same = a === e
    if (!same) diffCount += 1
    rows.push({ line: i + 1, actual: a, expected: e, same })
  }
  if (diffCount === 0) {
    return { kind: 'exact', diffCount: 0, rows }
  }
  const trimActual = normActual
    .split('\n')
    .map((l) => l.trimEnd())
    .join('\n')
    .trimEnd()
  const trimExpected = normExpected
    .split('\n')
    .map((l) => l.trimEnd())
    .join('\n')
    .trimEnd()
  if (trimActual === trimExpected) {
    return { kind: 'whitespace', diffCount, rows }
  }
  return { kind: 'mismatch', diffCount, rows }
}

/** 构造同源桌面 WS 地址（自动复用当前页 `http://127.0.0.1:<port>`，可选携带一次性握手票据）。 */
export function buildDesktopWsUrl(channel: 'pty' | 'lsp' | 'dap', ticket?: string): string {
  const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
  const base = `${proto}//${window.location.host}/desktop/ws/${channel}`
  return ticket ? `${base}?ticket=${encodeURIComponent(ticket)}` : base
}

/** 签发一次性桌面 WS 握手票据并构造连接地址（兼容 macOS WKWebView 不在 `ws://` 携带 SameSite=Strict Cookie 的场景）。 */
export async function resolveDesktopWsUrl(channel: 'pty' | 'lsp' | 'dap'): Promise<string> {
  if (isDesktop()) {
    try {
      const ticket = await invokeDesktop<string>('wb_issue_ws_ticket')
      if (ticket) {
        return buildDesktopWsUrl(channel, ticket)
      }
    } catch {
      // fallback to cookie-authenticated ws url (e.g. unit test mocks)
    }
  }
  return buildDesktopWsUrl(channel)
}
