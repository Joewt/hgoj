<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  CopyDocument,
  FolderOpened,
  FullScreen,
  MagicStick,
  Plus,
  Promotion,
  Setting,
  VideoPlay,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ContestRow,
  type CustomRunRow,
  type LanguageRow,
  type ProblemDetail,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useThemeStore, type ThemeMode } from '@/stores/theme'
import type { ThemeId } from '@/constants/themes'
import { useLocaleStore } from '@/stores/locale'
import { useSubmissionEvents } from '@/composables/useSubmissionEvents'
import MarkdownView from '@/components/MarkdownView.vue'
import ResultBadge from '@/components/ResultBadge.vue'
import TestcaseGrid from '@/components/TestcaseGrid.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { CODE_TEMPLATES } from '@/constants/codeTemplates'
import {
  DESKTOP_CHANNEL_NAME,
  broadcastDesktopMessage,
  detectLocalIncludesClient,
  diffOutputs,
  formatDesktopError,
  invokeDesktop,
  openExternalInDesktop,
  type CompileDiagnostic,
  type DesktopSyncMessage,
  type DesktopWorkbenchSettings,
  type LocalCompileResult,
  type LocalRunResult,
  type ToolchainOverview,
  type ToolchainUpdateCheckResult,
  type ToolchainUpdateItem,
  type WorkspaceFileEntry,
  type WorkspaceInitResponse,
} from '@/utils/desktop'
import WorkbenchEditor from './WorkbenchEditor.vue'
import WorkbenchTerminal from './WorkbenchTerminal.vue'
import WorkbenchDebugPanel from './WorkbenchDebugPanel.vue'

type LayoutPreset = 'default' | 'wideEditor' | 'wideProblem'
type BottomTab = 'test' | 'terminal' | 'debug' | 'problems' | 'submission'

const LAYOUT_STORAGE_KEY = 'hgoj_wb_layout'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const themeStore = useThemeStore()
const localeStore = useLocaleStore()
const { t } = useI18n()
const { event: liveEvent, streaming, subscribe, stop: stopSubmissionStream } = useSubmissionEvents()

const isContestMode = computed(() => Boolean(route.params.contestId && route.params.label))
const contestId = computed(() => (route.params.contestId ? Number(route.params.contestId) : null))
const contestLabel = computed(() =>
  typeof route.params.label === 'string' ? route.params.label : null,
)
const routeProblemId = computed(() => (route.params.problemId ? Number(route.params.problemId) : 0))

const workspaceId = computed(() => {
  if (isContestMode.value && contestId.value && contestLabel.value) {
    return `c-${contestId.value}-${contestLabel.value}`
  }
  return `p-${problem.value?.id || routeProblemId.value}`
})

const loading = ref(true)
const loadError = ref('')
const problem = ref<ProblemDetail | null>(null)
const contest = ref<ContestRow | null>(null)
const allLanguages = ref<LanguageRow[]>([])
const selectedLangId = ref<number>(Number(localStorage.getItem('hgoj_last_lang') || 1))
const fontSize = ref(14)

const languages = computed(() => {
  const allowed = contest.value?.allowed_language_ids
  if (isContestMode.value && Array.isArray(allowed) && allowed.length > 0) {
    const allowedSet = new Set(allowed)
    return allLanguages.value.filter((l) => allowedSet.has(l.id))
  }
  return allLanguages.value
})

const currentLang = computed(
  () => languages.value.find((l) => l.id === selectedLangId.value) ?? languages.value[0] ?? null,
)

// Workspace files
const files = ref<WorkspaceFileEntry[]>([])
const mainFile = ref('main.cpp')
const activeFile = ref('main.cpp')
const codeContent = ref('')
const dirty = ref(false)
const lspStatus = ref<'off' | 'indexing' | 'ready'>('off')
const breakpoints = ref<number[]>([])
const activeDebugLine = ref<number | null>(null)
const debugStatus = ref<'idle' | 'starting' | 'running' | 'stopped' | 'terminated'>('idle')

// Layout state
const layoutPreset = ref<LayoutPreset>('default')
const leftRatio = ref(40)
const bottomRatio = ref(38)
const activeBottomTab = ref<BottomTab>('test')

// Test & compile state
const stdinText = ref('')
const expectedText = ref('')
const compiling = ref(false)
const runningLocal = ref(false)
const runningAllSamples = ref(false)
interface BatchSampleResult {
  index: number
  input: string
  expected: string
  actual: string
  stderr: string
  passed: boolean
  whitespace: boolean
  exitCode: number | null
  error?: string
}
const batchResults = ref<BatchSampleResult[]>([])
const runningCloud = ref(false)
const formatting = ref(false)
const submitting = ref(false)
const lastCompile = ref<LocalCompileResult | null>(null)
const lastRun = ref<LocalRunResult | null>(null)
const cloudRun = ref<CustomRunRow | null>(null)
const compileDiagnostics = ref<CompileDiagnostic[]>([])
const lspDiagnostics = ref<CompileDiagnostic[]>([])
const showRawCompiler = ref(false)

// Toolchains dialog & desktop workbench preferences
const toolchainsVisible = ref(false)
const loadingToolchains = ref(false)
const checkingToolchainUpdates = ref(false)
const repairingPack = ref<string | null>(null)
const updatingPack = ref<string | null>(null)
const installingPack = ref<string | null>(null)
const uninstallingPack = ref<string | null>(null)
const toolchains = ref<ToolchainOverview | null>(null)
const toolchainUpdates = ref<Record<string, ToolchainUpdateItem>>({})
const wbPrefs = ref<DesktopWorkbenchSettings>({
  default_language: 'cpp',
  timeout_secs: 5,
  memory_limit_mb: 512,
  lsp_enabled: true,
})

const editorRef = ref<InstanceType<typeof WorkbenchEditor> | null>(null)
const debugPanelRef = ref<InstanceType<typeof WorkbenchDebugPanel> | null>(null)

let autosaveTimer: ReturnType<typeof setTimeout> | null = null
let syncChannel: BroadcastChannel | null = null
let cloudPollTimer: ReturnType<typeof setInterval> | null = null

const allDiagnostics = computed<CompileDiagnostic[]>(() => [
  ...compileDiagnostics.value,
  ...lspDiagnostics.value,
])

const diffSummary = computed(() => {
  const actual = lastRun.value?.run?.stdout
  if (actual == null || !expectedText.value.length) return null
  return diffOutputs(actual, expectedText.value)
})

const isSubmissionMasked = computed(() => {
  const ev = liveEvent.value as (typeof liveEvent.value & { is_masked?: boolean }) | null
  if (!ev) return false
  if (ev.is_masked) return true
  return isContestMode.value && ev.status === 'finished' && ev.result == null
})

const currentLangPackName = computed(() => {
  const code = currentLang.value?.code ?? 'cpp'
  if (code === 'c' || code === 'cpp') return 'gcc'
  return code
})

const missingOnDemandPack = computed(() => {
  const list = toolchains.value?.packs
  if (!list) return null
  const found = list.find((p) => p.pack === currentLangPackName.value)
  if (found && found.install_mode === 'on_demand' && !found.available) {
    return found
  }
  return null
})

const isBusyProcess = computed(
  () =>
    runningLocal.value ||
    runningAllSamples.value ||
    compiling.value ||
    debugStatus.value === 'starting' ||
    debugStatus.value === 'running' ||
    debugStatus.value === 'stopped',
)

const sampleList = computed(() => {
  const p = problem.value
  if (!p) return []
  if (Array.isArray(p.samples) && p.samples.length > 0) {
    return p.samples.map((s, idx) => ({
      index: idx + 1,
      input: s.input ?? '',
      output: s.output ?? '',
    }))
  }
  if (!p.sample_input && !p.sample_output) return []
  return [{ index: 1, input: p.sample_input ?? '', output: p.sample_output ?? '' }]
})

function loadSavedLayout() {
  try {
    const raw = localStorage.getItem(LAYOUT_STORAGE_KEY)
    if (!raw) return
    const parsed = JSON.parse(raw) as {
      preset?: LayoutPreset
      leftRatio?: number
      bottomRatio?: number
    }
    if (
      parsed.preset === 'default' ||
      parsed.preset === 'wideEditor' ||
      parsed.preset === 'wideProblem'
    ) {
      layoutPreset.value = parsed.preset
    }
    if (typeof parsed.leftRatio === 'number') {
      leftRatio.value = Math.min(65, Math.max(22, parsed.leftRatio))
    }
    if (typeof parsed.bottomRatio === 'number') {
      bottomRatio.value = Math.min(65, Math.max(20, parsed.bottomRatio))
    }
  } catch {
    // ignore corrupted layout storage
  }
}

function saveLayout() {
  try {
    localStorage.setItem(
      LAYOUT_STORAGE_KEY,
      JSON.stringify({
        preset: layoutPreset.value,
        leftRatio: leftRatio.value,
        bottomRatio: bottomRatio.value,
      }),
    )
  } catch {
    // ignore
  }
}

function applyLayoutPreset(preset: LayoutPreset) {
  layoutPreset.value = preset
  if (preset === 'default') {
    leftRatio.value = 40
    bottomRatio.value = 38
  } else if (preset === 'wideEditor') {
    leftRatio.value = 26
    bottomRatio.value = 30
  } else {
    leftRatio.value = 56
    bottomRatio.value = 34
  }
  saveLayout()
}

function toggleFullscreen() {
  if (typeof document === 'undefined') return
  if (document.fullscreenElement) {
    void document.exitFullscreen?.()
  } else {
    void document.documentElement.requestFullscreen?.()
  }
}

// Drag splitters
let draggingSplit: 'horizontal' | 'vertical' | null = null

function startDrag(kind: 'horizontal' | 'vertical') {
  draggingSplit = kind
  window.addEventListener('mousemove', onDrag)
  window.addEventListener('mouseup', stopDrag)
}

function onDrag(e: MouseEvent) {
  if (!draggingSplit) return
  if (draggingSplit === 'horizontal') {
    const pct = (e.clientX / window.innerWidth) * 100
    leftRatio.value = Math.min(65, Math.max(22, pct))
  } else {
    const pct = ((window.innerHeight - e.clientY) / window.innerHeight) * 100
    bottomRatio.value = Math.min(65, Math.max(20, pct))
  }
}

function stopDrag() {
  if (!draggingSplit) return
  draggingSplit = null
  window.removeEventListener('mousemove', onDrag)
  window.removeEventListener('mouseup', stopDrag)
  saveLayout()
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success(t('common.hints.copySuccess'))
  } catch {
    ElMessage.error(t('problemDetail.copy.failed'))
  }
}

function fillSample(sample: { input: string; output: string }) {
  stdinText.value = sample.input
  expectedText.value = sample.output
  activeBottomTab.value = 'test'
}

function legacyDraftKey(pid: number, langId: number): string {
  return `hgoj_draft_${pid}_${langId}`
}

async function initWorkspaceForCurrentLang() {
  const lang = currentLang.value
  const prob = problem.value
  if (!lang || !prob) return
  const starter = CODE_TEMPLATES[lang.code] ?? ''
  const legacyKey = legacyDraftKey(prob.id, lang.id)
  const legacyDraft = localStorage.getItem(legacyKey)
  try {
    const res = await invokeDesktop<WorkspaceInitResponse>('wb_init_workspace', {
      workspaceId: workspaceId.value,
      langCode: lang.code,
      starterCode: starter,
      legacyDraft: legacyDraft ?? null,
    })
    mainFile.value = res.main_file
    activeFile.value = res.main_file
    files.value = res.files
    const content = await invokeDesktop<string>('wb_read_file', {
      workspaceId: workspaceId.value,
      relPath: res.main_file,
    })
    codeContent.value = content
    dirty.value = false
    if (res.migrated_from_legacy) {
      ElMessage.info(t('workbench.migratedDraft'))
    }
  } catch {
    // Fallback when running inside browser test environment without Tauri backend
    mainFile.value = defaultMainFileName(lang.code)
    activeFile.value = mainFile.value
    files.value = [
      {
        name: mainFile.value,
        path: mainFile.value,
        size: (legacyDraft ?? starter).length,
        is_main: true,
      },
    ]
    codeContent.value = legacyDraft ?? starter
    dirty.value = false
  }
}

function defaultMainFileName(langCode: string): string {
  switch (langCode) {
    case 'c':
      return 'main.c'
    case 'cpp':
      return 'main.cpp'
    case 'java':
      return 'Main.java'
    case 'python':
      return 'main.py'
    case 'go':
      return 'main.go'
    case 'rust':
      return 'main.rs'
    default:
      return 'main.cpp'
  }
}

async function saveCurrentFile() {
  if (autosaveTimer) {
    clearTimeout(autosaveTimer)
    autosaveTimer = null
  }
  if (!activeFile.value) return
  try {
    await invokeDesktop('wb_write_file', {
      workspaceId: workspaceId.value,
      relPath: activeFile.value,
      content: codeContent.value,
    })
    dirty.value = false
  } catch {
    // ignore in non-tauri test environments
  }
}

function onCodeChange(nextVal: string) {
  codeContent.value = nextVal
  dirty.value = true
  if (autosaveTimer) clearTimeout(autosaveTimer)
  autosaveTimer = setTimeout(() => {
    void saveCurrentFile()
  }, 500)
}

async function switchFile(path: string) {
  if (path === activeFile.value) return
  if (dirty.value) await saveCurrentFile()
  try {
    const content = await invokeDesktop<string>('wb_read_file', {
      workspaceId: workspaceId.value,
      relPath: path,
    })
    activeFile.value = path
    codeContent.value = content
    dirty.value = false
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

async function refreshFileList() {
  try {
    files.value = await invokeDesktop<WorkspaceFileEntry[]>('wb_list_files', {
      workspaceId: workspaceId.value,
      mainFile: mainFile.value,
    })
  } catch {
    // ignore
  }
}

async function createNewFile() {
  try {
    const { value } = await ElMessageBox.prompt(
      t('workbench.files.newFilePrompt'),
      t('workbench.files.newFile'),
      { inputPattern: /^[^/\\]+$/, inputErrorMessage: t('workbench.files.newFilePrompt') },
    )
    const name = value.trim()
    if (!name) return
    if (dirty.value) await saveCurrentFile()
    await invokeDesktop('wb_write_file', {
      workspaceId: workspaceId.value,
      relPath: name,
      content: '',
    })
    await refreshFileList()
    activeFile.value = name
    codeContent.value = ''
    dirty.value = false
  } catch {
    // cancelled
  }
}

async function renameFile(entry: WorkspaceFileEntry) {
  try {
    const { value } = await ElMessageBox.prompt(
      t('workbench.files.renamePrompt'),
      t('workbench.files.rename'),
      { inputValue: entry.name },
    )
    const nextName = value.trim()
    if (!nextName || nextName === entry.name) return
    if (dirty.value) await saveCurrentFile()
    await invokeDesktop('wb_rename_file', {
      workspaceId: workspaceId.value,
      oldPath: entry.path,
      newPath: nextName,
    })
    if (entry.path === mainFile.value) mainFile.value = nextName
    if (entry.path === activeFile.value) activeFile.value = nextName
    await refreshFileList()
  } catch {
    // cancelled
  }
}

async function deleteFile(entry: WorkspaceFileEntry) {
  if (entry.is_main || entry.path === mainFile.value) {
    ElMessage.warning(t('workbench.files.cannotDeleteMain'))
    return
  }
  try {
    await ElMessageBox.confirm(
      t('workbench.files.deleteConfirm', { name: entry.name }),
      t('workbench.files.delete'),
      { type: 'warning' },
    )
    await invokeDesktop('wb_delete_file', {
      workspaceId: workspaceId.value,
      relPath: entry.path,
    })
    await refreshFileList()
    if (activeFile.value === entry.path) {
      await switchFile(mainFile.value)
    }
  } catch {
    // cancelled
  }
}

async function onLangChange(langId: number) {
  if (dirty.value) await saveCurrentFile()
  selectedLangId.value = langId
  localStorage.setItem('hgoj_last_lang', String(langId))
  breakpoints.value = []
  compileDiagnostics.value = []
  lspDiagnostics.value = []
  await initWorkspaceForCurrentLang()
}

function toggleBreakpoint(line: number) {
  if (breakpoints.value.includes(line)) {
    breakpoints.value = breakpoints.value.filter((l) => l !== line)
  } else {
    breakpoints.value = [...breakpoints.value, line].sort((a, b) => a - b)
  }
}

async function handleCompile() {
  if (!currentLang.value) return
  await saveCurrentFile()
  compiling.value = true
  activeBottomTab.value = 'test'
  try {
    const res = await invokeDesktop<LocalCompileResult>('wb_compile', {
      workspaceId: workspaceId.value,
      langCode: currentLang.value.code,
      mainFile: mainFile.value,
    })
    lastCompile.value = res
    compileDiagnostics.value = res.diagnostics ?? []
    if (!res.ok && res.diagnostics?.length) {
      activeBottomTab.value = 'problems'
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    compiling.value = false
  }
}

async function handleRunLocal() {
  if (runningAllSamples.value) return

  if (!currentLang.value) return
  await saveCurrentFile()
  runningLocal.value = true
  activeBottomTab.value = 'test'
  try {
    const res = await invokeDesktop<LocalRunResult>('wb_run_local', {
      workspaceId: workspaceId.value,
      langCode: currentLang.value.code,
      mainFile: mainFile.value,
      stdinText: stdinText.value,
      timeoutSecs: wbPrefs.value.timeout_secs,
      memoryLimitMb: wbPrefs.value.memory_limit_mb,
    })
    lastRun.value = res
    lastCompile.value = res.compile
    compileDiagnostics.value = res.compile.diagnostics ?? []
    if (!res.compile.ok && res.compile.diagnostics?.length) {
      activeBottomTab.value = 'problems'
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    runningLocal.value = false
  }
}

async function handleRunAllSamples() {
  if (runningLocal.value || runningAllSamples.value || !currentLang.value || sampleList.value.length === 0) return
  await saveCurrentFile()
  runningAllSamples.value = true
  activeBottomTab.value = 'test'
  batchResults.value = []
  lastRun.value = null
  try {
    for (const sample of sampleList.value) {
      try {
        const res = await invokeDesktop<LocalRunResult>('wb_run_local', {
          workspaceId: workspaceId.value,
          langCode: currentLang.value.code,
          mainFile: mainFile.value,
          stdinText: sample.input,
          timeoutSecs: wbPrefs.value.timeout_secs,
          memoryLimitMb: wbPrefs.value.memory_limit_mb,
        })
        lastCompile.value = res.compile
        compileDiagnostics.value = res.compile.diagnostics ?? []
        const actual = res.run?.stdout ?? ''
        const stderr = res.run?.stderr ?? ''
        const diff = diffOutputs(actual, sample.output)
        const exitCode = res.run?.exit_code ?? null
        const passed =
          res.compile.ok &&
          exitCode === 0 &&
          !res.run?.timed_out &&
          !res.run?.memory_exceeded &&
          diff.kind !== 'mismatch'
        let error: string | undefined
        if (!res.compile.ok) {
          error = res.compile.error ?? t('workbench.test.compileFailed')
        } else if (res.run?.timed_out) {
          error = t('workbench.test.timedOut')
        } else if (res.run?.memory_exceeded) {
          error = t('workbench.test.memoryExceeded')
        } else if (exitCode !== null && exitCode !== 0) {
          error = t('workbench.test.metrics', { code: exitCode, ms: res.run?.elapsed_ms ?? 0 })
        }
        batchResults.value = [
          ...batchResults.value,
          {
            index: sample.index,
            input: sample.input,
            expected: sample.output,
            actual,
            stderr,
            passed,
            whitespace: diff.kind === 'whitespace',
            exitCode,
            error,
          },
        ]
        if (!res.compile.ok) {
          if (res.compile.diagnostics?.length) activeBottomTab.value = 'problems'
          break
        }
      } catch (e: unknown) {
        batchResults.value = [
          ...batchResults.value,
          {
            index: sample.index,
            input: sample.input,
            expected: sample.output,
            actual: '',
            stderr: '',
            passed: false,
            whitespace: false,
            exitCode: null,
            error: e instanceof Error ? e.message : String(e),
          },
        ]
        break
      }
    }
  } finally {
    runningAllSamples.value = false
  }
}

function stopCloudPoll() {
  if (cloudPollTimer) {
    clearInterval(cloudPollTimer)
    cloudPollTimer = null
  }
}

async function readMainSubmissionSource(): Promise<string> {
  if (activeFile.value === mainFile.value) {
    return codeContent.value
  }
  try {
    return await invokeDesktop<string>('wb_read_file', {
      workspaceId: workspaceId.value,
      relPath: mainFile.value,
    })
  } catch {
    return codeContent.value
  }
}

async function handleCloudRun() {
  if (!auth.isLoggedIn) {
    ElMessage.warning(t('problemDetail.toolbar.submitLogin'))
    return
  }
  const source = await readMainSubmissionSource()
  if (!source.trim()) {
    ElMessage.warning(t('problemDetail.run.noCode'))
    return
  }
  stopCloudPoll()
  runningCloud.value = true
  activeBottomTab.value = 'test'
  try {
    const { data, error } = await api.POST('/api/v1/runs', {
      body: {
        language_id: selectedLangId.value,
        source,
        input_text: stdinText.value,
        contest_id: contestId.value ?? undefined,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'problemDetail.run.requestFailed'))
    }
    const runId = data.id
    cloudRun.value = {
      id: runId,
      user_id: auth.user?.id ?? 0,
      language_id: selectedLangId.value,
      status: data.status,
      result: null,
      time_ms: null,
      memory_kb: null,
      stdout_text: null,
      stderr_text: null,
      compile_output: null,
      error_message: null,
      created_at: new Date().toISOString(),
      finished_at: null,
    }
    let polls = 0
    cloudPollTimer = setInterval(async () => {
      polls += 1
      const res = await api.GET('/api/v1/runs/{id}', { params: { path: { id: runId } } })
      if (res.data) {
        cloudRun.value = res.data
        if (res.data.status === 'finished' || res.data.status === 'failed') {
          stopCloudPoll()
          runningCloud.value = false
        }
      }
      if (polls >= 60) {
        stopCloudPoll()
        runningCloud.value = false
      }
    }, 500)
  } catch (e: unknown) {
    runningCloud.value = false
    ElMessage.error(e instanceof Error ? e.message : t('problemDetail.run.failed'))
  }
}

async function handleFormat() {
  if (!currentLang.value) return
  formatting.value = true
  try {
    const formatted = await invokeDesktop<string>('wb_format_code', {
      workspaceId: workspaceId.value,
      langCode: currentLang.value.code,
      source: codeContent.value,
    })
    codeContent.value = formatted
    dirty.value = true
    await saveCurrentFile()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  } finally {
    formatting.value = false
  }
}

async function handleOpenExternalEditor() {
  await saveCurrentFile()
  try {
    await invokeDesktop('wb_open_in_external_editor', { workspaceId: workspaceId.value })
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : String(e))
  }
}

async function handleStartDebug() {
  await saveCurrentFile()
  activeBottomTab.value = 'debug'
  await debugPanelRef.value?.startDebug()
}

function handleDebugCompileError(diags: CompileDiagnostic[], stderr: string) {
  compileDiagnostics.value = diags
  lastCompile.value = {
    ok: false,
    command: '',
    stdout: '',
    stderr,
    elapsed_ms: 0,
    diagnostics: diags,
    binary_path: null,
    temp_dir: null,
    fallback_to_cloud: false,
    error: stderr || t('workbench.test.compileFailed'),
  }
  activeBottomTab.value = 'problems'
}

async function handleSubmit() {
  if (!problem.value) return
  if (!auth.isLoggedIn) {
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  await saveCurrentFile()
  const source = await readMainSubmissionSource()
  if (!source.trim()) {
    ElMessage.warning(t('problemDetail.submit.noCode'))
    return
  }
  const langCode = currentLang.value?.code ?? 'cpp'
  const localIncludes = detectLocalIncludesClient(langCode, source)
  if (localIncludes.length > 0) {
    try {
      await ElMessageBox.confirm(
        t('workbench.files.localIncludeWarning', { headers: localIncludes.join(', ') }),
        t('workbench.toolbar.submit'),
        {
          type: 'warning',
          confirmButtonText: t('workbench.files.submitAnyway'),
          cancelButtonText: t('workbench.files.cancel'),
        },
      )
    } catch {
      return
    }
  }

  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/submissions', {
      body: {
        problem_id: problem.value.id,
        contest_id: contestId.value ?? undefined,
        language_id: selectedLangId.value,
        source,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'problemDetail.submit.failed'))
    }
    activeBottomTab.value = 'submission'
    subscribe(data.id)
    ElMessage.success(t('workbench.submission.submitted', { id: data.id }))
    broadcastDesktopMessage({
      type: 'submission_created',
      problemId: problem.value.id,
      submissionId: data.id,
    })
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('problemDetail.submit.failed'))
  } finally {
    submitting.value = false
  }
}

async function loadToolchainsSilent() {
  try {
    toolchains.value = await invokeDesktop<ToolchainOverview>('wb_get_toolchains')
  } catch {
    // ignore in browser / unit tests without toolchain backend
  }
}

async function openToolchainsDialog() {
  toolchainsVisible.value = true
  loadingToolchains.value = true
  try {
    toolchains.value = await invokeDesktop<ToolchainOverview>('wb_get_toolchains')
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  } finally {
    loadingToolchains.value = false
  }
}

async function handleInstallOnDemandPack(pack: string) {
  installingPack.value = pack
  try {
    const msg = await invokeDesktop<string>('wb_install_toolchain_pack', {
      pack,
      manifestUrl: wbPrefs.value.toolchains_manifest_url ?? null,
    })
    ElMessage.success(msg)
    toolchains.value = await invokeDesktop<ToolchainOverview>('wb_get_toolchains')
    if (lastCompile.value?.missing_pack === pack) {
      lastCompile.value = null
    }
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  } finally {
    installingPack.value = null
  }
}

async function handleUninstallPack(pack: string) {
  try {
    await ElMessageBox.confirm(
      t('workbench.toolchains.uninstallConfirm', { pack }),
      t('workbench.toolchains.uninstall'),
      { type: 'warning' },
    )
  } catch {
    return
  }
  uninstallingPack.value = pack
  try {
    const msg = await invokeDesktop<string>('wb_uninstall_toolchain_pack', { pack })
    ElMessage.success(msg)
    toolchains.value = await invokeDesktop<ToolchainOverview>('wb_get_toolchains')
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  } finally {
    uninstallingPack.value = null
  }
}

async function handleCheckToolchainUpdates() {
  checkingToolchainUpdates.value = true
  try {
    const res = await invokeDesktop<ToolchainUpdateCheckResult>('wb_check_toolchain_updates', {
      manifestUrl: wbPrefs.value.toolchains_manifest_url ?? null,
    })
    const map: Record<string, ToolchainUpdateItem> = {}
    for (const item of res.items) {
      map[item.pack] = item
    }
    toolchainUpdates.value = map
    if (res.ok) ElMessage.success(res.message)
    else ElMessage.warning(res.message)
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  } finally {
    checkingToolchainUpdates.value = false
  }
}

async function handleUpdatePack(item: ToolchainUpdateItem) {
  updatingPack.value = item.pack
  try {
    const msg = await invokeDesktop<string>('wb_update_toolchain_pack', {
      pack: item.pack,
      archiveUrl: item.url,
      sha256: item.sha256,
    })
    ElMessage.success(msg)
    const nextMap = { ...toolchainUpdates.value }
    delete nextMap[item.pack]
    toolchainUpdates.value = nextMap
    toolchains.value = await invokeDesktop<ToolchainOverview>('wb_get_toolchains')
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  } finally {
    updatingPack.value = null
  }
}

async function handleRepairPack(pack: string) {
  repairingPack.value = pack
  try {
    const msg = await invokeDesktop<string>('wb_repair_toolchain', { pack })
    ElMessage.success(msg)
    toolchains.value = await invokeDesktop<ToolchainOverview>('wb_get_toolchains')
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  } finally {
    repairingPack.value = null
  }
}

async function handleInstallClt() {
  try {
    const msg = await invokeDesktop<string>('wb_install_macos_clt')
    ElMessage.info(msg)
  } catch (e: unknown) {
    ElMessage.error(formatDesktopError(e))
  }
}

async function loadDesktopWorkbenchPrefs() {
  try {
    const snap = await invokeDesktop<{ settings?: { workbench?: DesktopWorkbenchSettings } }>(
      'get_settings',
    )
    if (snap?.settings?.workbench) {
      wbPrefs.value = snap.settings.workbench
    }
  } catch {
    // non-Tauri or test environment uses defaults
  }
}

async function openSourceUrl(url: string) {
  try {
    const opened = await openExternalInDesktop(url)
    if (!opened) window.open(url, '_blank', 'noopener,noreferrer')
  } catch {
    window.open(url, '_blank', 'noopener,noreferrer')
  }
}

async function loadWorkbenchData() {
  loading.value = true
  loadError.value = ''
  try {
    if (isContestMode.value && contestId.value && contestLabel.value) {
      const [probRes, contestRes, langRes] = await Promise.all([
        api.GET('/api/v1/contests/{id}/problems/{label}', {
          params: { path: { id: contestId.value, label: contestLabel.value } },
        }),
        api.GET('/api/v1/contests/{id}', {
          params: { path: { id: contestId.value } },
        }),
        api.GET('/api/v1/languages'),
      ])
      if (!probRes.data?.problem) {
        loadError.value = extractApiError(
          (probRes as { error?: unknown }).error,
          'workbench.loadFailed',
        )
        return
      }
      problem.value = probRes.data.problem
      contest.value = contestRes.data?.contest ?? null
      allLanguages.value = langRes.data ?? []
    } else {
      const [probRes, langRes] = await Promise.all([
        api.GET('/api/v1/problems/{id}', {
          params: { path: { id: routeProblemId.value } },
        }),
        api.GET('/api/v1/languages'),
      ])
      if (!probRes.data) {
        loadError.value = extractApiError(
          (probRes as { error?: unknown }).error,
          'workbench.loadFailed',
        )
        return
      }
      problem.value = probRes.data
      contest.value = null
      allLanguages.value = langRes.data ?? []
    }

    if (problem.value) {
      const firstSample =
        Array.isArray(problem.value.samples) && problem.value.samples.length > 0
          ? problem.value.samples[0]
          : null
      stdinText.value = firstSample?.input ?? problem.value.sample_input ?? ''
      expectedText.value = firstSample?.output ?? problem.value.sample_output ?? ''
      batchResults.value = []
    }
    if (!localStorage.getItem('hgoj_last_lang') && wbPrefs.value.default_language) {
      const preferred = languages.value.find((l) => l.code === wbPrefs.value.default_language)
      if (preferred) {
        selectedLangId.value = preferred.id
      }
    }
    if (languages.value.length > 0 && !languages.value.some((l) => l.id === selectedLangId.value)) {
      selectedLangId.value = languages.value[0].id
    }
    await initWorkspaceForCurrentLang()
  } finally {
    loading.value = false
  }
}

function onKeyDown(e: KeyboardEvent) {
  const mod = e.metaKey || e.ctrlKey
  if (mod && e.key.toLowerCase() === 'b') {
    e.preventDefault()
    void handleCompile()
    return
  }
  if (e.key === 'F5') {
    e.preventDefault()
    if (debugStatus.value === 'stopped') {
      debugPanelRef.value?.continueRun()
    } else {
      void handleRunLocal()
    }
    return
  }
  if (e.key === 'F10' && debugStatus.value === 'stopped') {
    e.preventDefault()
    debugPanelRef.value?.stepOver()
    return
  }
  if (e.key === 'F11' && debugStatus.value === 'stopped') {
    e.preventDefault()
    if (e.shiftKey) debugPanelRef.value?.stepOut()
    else debugPanelRef.value?.stepInto()
    return
  }
  if (e.ctrlKey && e.key === '`') {
    e.preventDefault()
    activeBottomTab.value = 'terminal'
    return
  }
  if (mod && e.shiftKey && e.key.toLowerCase() === 'm') {
    e.preventDefault()
    activeBottomTab.value = 'problems'
    return
  }
  if (mod && e.shiftKey && e.key.toLowerCase() === 'd') {
    e.preventDefault()
    activeBottomTab.value = 'debug'
  }
}

function onBeforeUnload(e: BeforeUnloadEvent) {
  if (isBusyProcess.value) {
    e.preventDefault()
    e.returnValue = t('workbench.debug.closeConfirm')
  }
}

function setupBroadcastSync() {
  if (typeof BroadcastChannel === 'undefined') return
  try {
    syncChannel = new BroadcastChannel(DESKTOP_CHANNEL_NAME)
    syncChannel.onmessage = (ev: MessageEvent<DesktopSyncMessage>) => {
      const msg = ev.data
      if (!msg || typeof msg !== 'object') return
      if (msg.type === 'theme_changed') {
        const nextMode = msg.mode as ThemeMode
        const nextTheme = msg.theme
        if (nextTheme) {
          themeStore.syncRemote(nextMode, nextTheme as ThemeId)
        } else if (nextMode !== themeStore.mode) {
          themeStore.setMode(nextMode, false)
        }
      } else if (msg.type === 'locale_changed') {
        if (msg.locale !== localeStore.locale) {
          localeStore.setLocale(msg.locale, false)
        }
      }
    }
  } catch {
    syncChannel = null
  }
}

watch(
  () => [route.params.problemId, route.params.contestId, route.params.label],
  () => {
    void loadWorkbenchData()
  },
)

onMounted(async () => {
  loadSavedLayout()
  setupBroadcastSync()
  window.addEventListener('keydown', onKeyDown)
  window.addEventListener('beforeunload', onBeforeUnload)
  await loadDesktopWorkbenchPrefs()
  await loadWorkbenchData()
  void loadToolchainsSilent()
})

onBeforeUnmount(() => {
  if (autosaveTimer) clearTimeout(autosaveTimer)
  stopDrag()
  stopCloudPoll()
  stopSubmissionStream()
  window.removeEventListener('keydown', onKeyDown)
  window.removeEventListener('beforeunload', onBeforeUnload)
  syncChannel?.close()
  syncChannel = null
})
</script>

<template>
  <div class="wb-shell">
    <!-- Top workbench bar -->
    <header class="wb-header">
      <div class="wb-title-area">
        <span class="wb-badge mono">
          {{ isContestMode ? `C#${contestId} · ${contestLabel}` : `#${problem?.id ?? routeProblemId}` }}
        </span>
        <strong class="wb-problem-title">{{ problem?.title || t('workbench.title') }}</strong>
        <span class="wb-save-pill" :class="{ unsaved: dirty }">
          {{ dirty ? t('workbench.toolbar.unsaved') : t('workbench.toolbar.saved') }}
        </span>
        <span class="wb-lsp-pill" :class="lspStatus">
          {{
            lspStatus === 'ready'
              ? t('workbench.toolbar.lspReady')
              : lspStatus === 'indexing'
                ? t('workbench.toolbar.lspIndexing')
                : t('workbench.toolbar.lspOff')
          }}
        </span>
      </div>

      <div class="wb-actions">
        <el-select
          :model-value="selectedLangId"
          size="small"
          class="wb-lang-select"
          @update:model-value="onLangChange"
        >
          <el-option v-for="lang in languages" :key="lang.id" :label="lang.name" :value="lang.id" />
        </el-select>

        <el-button-group size="small">
          <el-button :loading="compiling" @click="handleCompile">
            {{ t('workbench.toolbar.compile') }}
          </el-button>
          <el-button type="success" plain :loading="runningLocal" :disabled="runningAllSamples" @click="handleRunLocal">
            <el-icon class="btn-icon"><VideoPlay /></el-icon>
            {{ t('workbench.toolbar.run') }}
          </el-button>
          <el-button @click="handleStartDebug">
            {{ t('workbench.toolbar.debug') }}
          </el-button>
        </el-button-group>

        <el-button size="small" :loading="formatting" @click="handleFormat">
          <el-icon class="btn-icon"><MagicStick /></el-icon>
          {{ t('workbench.toolbar.format') }}
        </el-button>

        <el-button size="small" @click="handleOpenExternalEditor">
          <el-icon class="btn-icon"><FolderOpened /></el-icon>
          {{ t('workbench.toolbar.openExternal') }}
        </el-button>

        <el-button size="small" @click="openToolchainsDialog">
          <el-icon class="btn-icon"><Setting /></el-icon>
          {{ t('workbench.toolbar.toolchains') }}
        </el-button>

        <el-button-group size="small" class="wb-layout-group">
          <el-button :type="layoutPreset === 'default' ? 'primary' : undefined" @click="applyLayoutPreset('default')">
            {{ t('workbench.layout.default') }}
          </el-button>
          <el-button :type="layoutPreset === 'wideEditor' ? 'primary' : undefined" @click="applyLayoutPreset('wideEditor')">
            {{ t('workbench.layout.wideEditor') }}
          </el-button>
          <el-button :type="layoutPreset === 'wideProblem' ? 'primary' : undefined" @click="applyLayoutPreset('wideProblem')">
            {{ t('workbench.layout.wideProblem') }}
          </el-button>
        </el-button-group>

        <el-button size="small" text :title="t('workbench.layout.fullscreen')" @click="toggleFullscreen">
          <el-icon><FullScreen /></el-icon>
        </el-button>

        <el-button type="primary" size="small" :loading="submitting" @click="handleSubmit">
          <el-icon class="btn-icon"><Promotion /></el-icon>
          {{ t('workbench.toolbar.submit') }}
        </el-button>
      </div>
    </header>

    <div v-if="isContestMode" class="wb-contest-banner">
      {{ t('workbench.contestBanner') }}
    </div>

    <div v-if="loading" class="wb-loading">
      <SkeletonBlock preset="article" :rows="8" :loading="true" />
      <p class="wb-loading-hint">{{ t('workbench.loadingProblem') }}</p>
    </div>

    <div v-else-if="loadError || !problem" class="wb-error">
      <el-alert type="error" :closable="false" :title="loadError || t('workbench.loadFailed')" show-icon />
    </div>

    <div v-else class="wb-body">
      <!-- Left: Problem Statement -->
      <aside class="wb-statement-pane" :style="{ width: `${leftRatio}%` }">
        <div class="wb-meta-row tabular-nums">
          <span class="wb-meta-pill">{{ t('problemDetail.meta.timeLimit', { value: problem.time_limit_ms }) }}</span>
          <span class="wb-meta-pill">
            {{ t('problemDetail.meta.memoryLimit', { value: Math.round(problem.memory_limit_kb / 1024) }) }}
          </span>
          <span v-if="problem.is_special_judge" class="wb-meta-pill spj">
            {{ t('problemDetail.meta.specialJudge') }}
          </span>
        </div>

        <div class="wb-statement-scroll">
          <section v-if="problem.statement_md" class="wb-section">
            <h2>{{ t('problemDetail.statement.description') }}</h2>
            <MarkdownView :content="problem.statement_md" />
          </section>
          <section v-if="problem.input_md" class="wb-section">
            <h2>{{ t('problemDetail.statement.inputFormat') }}</h2>
            <MarkdownView :content="problem.input_md" />
          </section>
          <section v-if="problem.output_md" class="wb-section">
            <h2>{{ t('problemDetail.statement.outputFormat') }}</h2>
            <MarkdownView :content="problem.output_md" />
          </section>
          <section v-if="sampleList.length" class="wb-section">
            <h2>{{ t('problemDetail.statement.samples') }}</h2>
            <div v-for="s in sampleList" :key="s.index" class="wb-sample-card">
              <div class="wb-sample-head">
                <span>{{ t('workbench.test.sampleBtn', { index: s.index }) }}</span>
                <div class="wb-sample-actions">
                  <el-button size="small" text @click="fillSample(s)">
                    {{ t('problemDetail.customRun.fillSample') }}
                  </el-button>
                  <el-button size="small" text @click="copyText(s.input)">
                    <el-icon><CopyDocument /></el-icon>
                  </el-button>
                </div>
              </div>
              <div class="wb-sample-cols">
                <div>
                  <div class="wb-sample-label">{{ t('problemDetail.statement.sampleInput') }}</div>
                  <pre class="wb-sample-pre mono">{{ s.input }}</pre>
                </div>
                <div>
                  <div class="wb-sample-label">{{ t('problemDetail.statement.sampleOutput') }}</div>
                  <pre class="wb-sample-pre mono">{{ s.output }}</pre>
                </div>
              </div>
            </div>
          </section>
          <section v-if="problem.hint_md" class="wb-section">
            <h2>{{ t('problemDetail.statement.hint') }}</h2>
            <MarkdownView :content="problem.hint_md" />
          </section>
        </div>
      </aside>

      <div class="wb-splitter-v" @mousedown="startDrag('horizontal')" />

      <!-- Right: Editor + Bottom Panel -->
      <section class="wb-right-pane">
        <!-- File tabs -->
        <div class="wb-file-tabs">
          <div class="wb-file-list">
            <div
              v-for="f in files"
              :key="f.path"
              class="wb-file-tab"
              :class="{ active: f.path === activeFile }"
              @click="switchFile(f.path)"
            >
              <span class="mono">{{ f.name }}</span>
              <span v-if="f.is_main || f.path === mainFile" class="wb-main-tag">
                {{ t('workbench.toolbar.mainBadge') }}
              </span>
              <button
                type="button"
                class="wb-file-op"
                :title="t('workbench.files.rename')"
                @click.stop="renameFile(f)"
              >
                ✎
              </button>
              <button
                v-if="!f.is_main && f.path !== mainFile"
                type="button"
                class="wb-file-op"
                :title="t('workbench.files.delete')"
                @click.stop="deleteFile(f)"
              >
                ×
              </button>
            </div>
          </div>
          <el-button size="small" text @click="createNewFile">
            <el-icon class="btn-icon"><Plus /></el-icon>
            {{ t('workbench.files.newFile') }}
          </el-button>
        </div>

        <!-- On-demand toolchain banner for non-C/C++ languages -->
        <div v-if="missingOnDemandPack" class="wb-ondemand-banner">
          <span>
            {{
              t('workbench.toolchains.onDemandBanner', {
                pack: missingOnDemandPack.pack,
                mb: missingOnDemandPack.estimated_size_mb,
              })
            }}
          </span>
          <div class="wb-ondemand-actions">
            <el-button
              size="small"
              type="primary"
              :loading="installingPack === missingOnDemandPack.pack"
              @click="handleInstallOnDemandPack(missingOnDemandPack.pack)"
            >
              {{
                t('workbench.toolchains.downloadWithSize', {
                  mb: missingOnDemandPack.estimated_size_mb,
                })
              }}
            </el-button>
            <el-button size="small" plain :loading="runningCloud" @click="handleCloudRun">
              {{ t('workbench.test.useCloudRun') }}
            </el-button>
          </div>
        </div>

        <!-- Editor -->
        <div class="wb-editor-wrap">
          <WorkbenchEditor
            ref="editorRef"
            :model-value="codeContent"
            :language-code="currentLang?.code ?? 'cpp'"
            :workspace-id="workspaceId"
            :file-name="activeFile"
            :font-size="fontSize"
            :breakpoints="breakpoints"
            :active-debug-line="activeDebugLine"
            :lsp-enabled="wbPrefs.lsp_enabled"
            @update:model-value="onCodeChange"
            @toggle-breakpoint="toggleBreakpoint"
            @lsp-status="(s) => (lspStatus = s)"
            @lsp-diagnostics="(items) => (lspDiagnostics = items)"
            @save="saveCurrentFile"
          />
        </div>

        <div class="wb-splitter-h" @mousedown="startDrag('vertical')" />

        <!-- Bottom 5-tab panel -->
        <div class="wb-bottom-pane" :style="{ height: `${bottomRatio}%` }">
          <div class="wb-bottom-tabs">
            <button
              type="button"
              class="wb-btab"
              :class="{ active: activeBottomTab === 'test' }"
              @click="activeBottomTab = 'test'"
            >
              {{ t('workbench.tabs.test') }}
            </button>
            <button
              type="button"
              class="wb-btab"
              :class="{ active: activeBottomTab === 'terminal' }"
              @click="activeBottomTab = 'terminal'"
            >
              {{ t('workbench.tabs.terminal') }}
            </button>
            <button
              type="button"
              class="wb-btab"
              :class="{ active: activeBottomTab === 'debug' }"
              @click="activeBottomTab = 'debug'"
            >
              {{ t('workbench.tabs.debug') }}
            </button>
            <button
              type="button"
              class="wb-btab"
              :class="{ active: activeBottomTab === 'problems' }"
              @click="activeBottomTab = 'problems'"
            >
              {{ t('workbench.tabs.problems') }}
              <span v-if="allDiagnostics.length" class="wb-count-pill">{{ allDiagnostics.length }}</span>
            </button>
            <button
              type="button"
              class="wb-btab"
              :class="{ active: activeBottomTab === 'submission' }"
              @click="activeBottomTab = 'submission'"
            >
              {{ t('workbench.tabs.submission') }}
            </button>
          </div>

          <div class="wb-bottom-body">
            <!-- Tab 1: Test & Diff -->
            <div v-show="activeBottomTab === 'test'" class="wb-test-panel">
              <div class="wb-test-bar">
                <div class="wb-test-samples">
                  <el-button
                    v-for="s in sampleList"
                    :key="s.index"
                    size="small"
                    plain
                    @click="fillSample(s)"
                  >
                    {{ t('workbench.test.sampleBtn', { index: s.index }) }}
                  </el-button>
                </div>
                <div class="wb-test-actions">
                  <el-button size="small" type="success" :loading="runningLocal" :disabled="runningAllSamples" @click="handleRunLocal">
                    {{ t('workbench.toolbar.run') }}
                  </el-button>
                  <el-button size="small" plain :loading="runningCloud" @click="handleCloudRun">
                    {{ t('workbench.toolbar.cloudRun') }}
                  </el-button>
                  <el-button
                    size="small"
                    type="primary"
                    plain
                    :loading="runningAllSamples"
                    :disabled="sampleList.length === 0 || runningLocal"
                    @click="handleRunAllSamples"
                  >
                    {{ t('workbench.test.runAllSamples') }}
                  </el-button>
                </div>
              </div>

              <div v-if="lastCompile?.fallback_to_cloud" class="wb-fallback-banner">
                <span>{{ lastCompile.error || t('workbench.test.fallbackCloudHint') }}</span>
                <div class="wb-ondemand-actions">
                  <el-button
                    v-if="lastCompile.missing_pack && lastCompile.missing_pack !== 'gcc'"
                    size="small"
                    type="primary"
                    :loading="installingPack === lastCompile.missing_pack"
                    @click="handleInstallOnDemandPack(lastCompile.missing_pack)"
                  >
                    {{ t('workbench.toolchains.downloadNow') }}
                  </el-button>
                  <el-button size="small" type="primary" plain @click="handleCloudRun">
                    {{ t('workbench.test.useCloudRun') }}
                  </el-button>
                </div>
              </div>

              <div class="wb-io-grid">
                <div class="wb-io-box">
                  <label class="wb-io-label">{{ t('workbench.test.stdinLabel') }}</label>
                  <el-input v-model="stdinText" type="textarea" :rows="4" class="mono" />
                </div>
                <div class="wb-io-box">
                  <label class="wb-io-label">{{ t('workbench.test.expectedLabel') }}</label>
                  <el-input v-model="expectedText" type="textarea" :rows="4" class="mono" />
                </div>
              </div>

              <div v-if="batchResults.length" class="wb-batch-results">
                <div class="wb-metrics-row tabular-nums">
                  <el-tag size="small" type="info">
                    {{
                      t('workbench.test.batchSummary', {
                        passed: batchResults.filter((r) => r.passed).length,
                        total: batchResults.length,
                      })
                    }}
                  </el-tag>
                </div>
                <div
                  v-for="result in batchResults"
                  :key="result.index"
                  class="wb-batch-row"
                  :class="{ failed: !result.passed }"
                >
                  <span class="wb-batch-index">#{{ result.index }}</span>
                  <el-tag size="small" :type="result.passed ? 'success' : 'danger'">
                    {{ result.passed ? t('workbench.test.batchPassed') : t('workbench.test.batchFailed') }}
                  </el-tag>
                  <span v-if="result.whitespace" class="wb-batch-note">
                    {{ t('workbench.test.batchWhitespace') }}
                  </span>
                  <span v-if="result.error" class="wb-batch-error">{{ result.error }}</span>
                  <details class="wb-batch-details">
                    <summary>{{ t('workbench.test.batchDetails') }}</summary>
                    <div class="wb-io-grid">
                      <div class="wb-io-box">
                        <label class="wb-io-label">{{ t('workbench.test.stdinLabel') }}</label>
                        <pre class="wb-out-pre mono">{{ result.input }}</pre>
                      </div>
                      <div class="wb-io-box">
                        <label class="wb-io-label">{{ t('workbench.test.expectedLabel') }}</label>
                        <pre class="wb-out-pre mono">{{ result.expected }}</pre>
                      </div>
                      <div class="wb-io-box">
                        <label class="wb-io-label">{{ t('workbench.test.stdoutLabel') }}</label>
                        <pre class="wb-out-pre mono">{{ result.actual || t('workbench.test.noOutput') }}</pre>
                      </div>
                      <div v-if="result.stderr" class="wb-io-box">
                        <label class="wb-io-label">{{ t('workbench.test.stderrLabel') }}</label>
                        <pre class="wb-out-pre mono">{{ result.stderr }}</pre>
                      </div>
                    </div>
                  </details>
                </div>
              </div>

              <!-- Compile status -->
              <div v-if="lastCompile" class="wb-compile-bar">
                <el-tag :type="lastCompile.ok ? 'success' : 'danger'" size="small">
                  {{
                    lastCompile.ok
                      ? t('workbench.test.compileOk', { ms: lastCompile.elapsed_ms })
                      : t('workbench.test.compileFailed')
                  }}
                </el-tag>
                <el-button
                  v-if="lastCompile.stderr || lastCompile.stdout"
                  size="small"
                  text
                  @click="showRawCompiler = !showRawCompiler"
                >
                  {{ t('workbench.test.rawCompilerOutput') }}
                </el-button>
                <span v-if="lastCompile.error" class="wb-compile-err">{{ lastCompile.error }}</span>
              </div>
              <pre v-if="showRawCompiler && lastCompile" class="wb-out-pre mono">{{
                lastCompile.stderr || lastCompile.stdout
              }}</pre>

              <!-- Local run output -->
              <div v-if="lastRun?.run" class="wb-run-result">
                <div class="wb-metrics-row tabular-nums">
                  <span>
                    {{
                      lastRun.run.peak_memory_kb != null
                        ? t('workbench.test.metricsWithMem', {
                            code: lastRun.run.exit_code ?? -1,
                            ms: lastRun.run.elapsed_ms,
                            mem: lastRun.run.peak_memory_kb,
                          })
                        : t('workbench.test.metrics', {
                            code: lastRun.run.exit_code ?? -1,
                            ms: lastRun.run.elapsed_ms,
                          })
                    }}
                  </span>
                  <el-tag v-if="lastRun.run.timed_out" type="danger" size="small">
                    {{ t('workbench.test.timedOut') }}
                  </el-tag>
                  <el-tag v-if="lastRun.run.memory_exceeded" type="danger" size="small">
                    {{ t('workbench.test.memoryExceeded') }}
                  </el-tag>
                  <el-tag
                    v-if="lastRun.run.stdout_truncated || lastRun.run.stderr_truncated"
                    type="warning"
                    size="small"
                  >
                    {{ t('workbench.test.truncated') }}
                  </el-tag>
                  <el-tag
                    v-if="diffSummary"
                    :type="
                      diffSummary.kind === 'exact'
                        ? 'success'
                        : diffSummary.kind === 'whitespace'
                          ? 'warning'
                          : 'danger'
                    "
                    size="small"
                  >
                    {{
                      diffSummary.kind === 'exact'
                        ? t('workbench.test.diffMatch')
                        : diffSummary.kind === 'whitespace'
                          ? t('workbench.test.diffWhitespace')
                          : t('workbench.test.diffMismatch', { count: diffSummary.diffCount })
                    }}
                  </el-tag>
                </div>

                <div class="wb-io-grid">
                  <div class="wb-io-box">
                    <label class="wb-io-label">{{ t('workbench.test.stdoutLabel') }}</label>
                    <pre class="wb-out-pre mono">{{ lastRun.run.stdout || t('workbench.test.noOutput') }}</pre>
                  </div>
                  <div class="wb-io-box">
                    <label class="wb-io-label">{{ t('workbench.test.stderrLabel') }}</label>
                    <pre class="wb-out-pre mono">{{ lastRun.run.stderr || t('workbench.test.noOutput') }}</pre>
                  </div>
                </div>

                <div v-if="diffSummary && diffSummary.kind !== 'exact'" class="wb-diff-table mono">
                  <div
                    v-for="row in diffSummary.rows"
                    :key="row.line"
                    class="wb-diff-row"
                    :class="{ diff: !row.same }"
                  >
                    <span class="wb-diff-ln">{{ row.line }}</span>
                    <span class="wb-diff-col">{{ row.actual }}</span>
                    <span class="wb-diff-col">{{ row.expected }}</span>
                  </div>
                </div>
              </div>

              <!-- Cloud run fallback result -->
              <div v-if="cloudRun" class="wb-cloud-result">
                <div class="wb-metrics-row">
                  <el-tag size="small">{{ t('workbench.toolbar.cloudRun') }}</el-tag>
                  <ResultBadge :status="cloudRun.status" :result="cloudRun.result" />
                </div>
                <pre v-if="cloudRun.compile_output" class="wb-out-pre mono">{{ cloudRun.compile_output }}</pre>
                <pre v-if="cloudRun.stdout_text != null" class="wb-out-pre mono">{{
                  cloudRun.stdout_text || t('workbench.test.noOutput')
                }}</pre>
                <pre v-if="cloudRun.stderr_text" class="wb-out-pre mono">{{ cloudRun.stderr_text }}</pre>
              </div>
            </div>

            <!-- Tab 2: Built-in Terminal -->
            <WorkbenchTerminal v-if="activeBottomTab === 'terminal'" :workspace-id="workspaceId" />

            <!-- Tab 3: Breakpoint Debugger -->
            <WorkbenchDebugPanel
              v-show="activeBottomTab === 'debug'"
              ref="debugPanelRef"
              :workspace-id="workspaceId"
              :language-code="currentLang?.code ?? 'cpp'"
              :main-file="mainFile"
              :breakpoints="breakpoints"
              @active-line="(l) => (activeDebugLine = l)"
              @jump-line="(l) => editorRef?.jumpToLine(l)"
              @compile-error="handleDebugCompileError"
              @status-change="(s) => (debugStatus = s)"
            />

            <!-- Tab 4: Problems / Diagnostics -->
            <div v-show="activeBottomTab === 'problems'" class="wb-problems-panel">
              <div v-if="allDiagnostics.length === 0" class="wb-empty-state">
                {{ t('workbench.problems.empty') }}
              </div>
              <ul v-else class="wb-diag-list">
                <li
                  v-for="(d, idx) in allDiagnostics"
                  :key="`${d.file}-${d.line}-${d.column}-${idx}`"
                  class="wb-diag-item"
                  @click="editorRef?.jumpToLine(d.line)"
                >
                  <el-tag :type="d.severity === 'warning' ? 'warning' : 'danger'" size="small">
                    {{ d.severity }}
                  </el-tag>
                  <span class="wb-diag-loc mono">
                    {{ d.file }} · {{ t('workbench.problems.jumpLine', { line: d.line, col: d.column }) }}
                  </span>
                  <span class="wb-diag-msg">{{ d.message }}</span>
                </li>
              </ul>
            </div>

            <!-- Tab 5: Submission Results -->
            <div v-show="activeBottomTab === 'submission'" class="wb-submission-panel">
              <div v-if="!liveEvent" class="wb-empty-state">
                {{ t('workbench.submission.empty') }}
              </div>
              <template v-else>
                <div class="wb-metrics-row">
                  <span class="mono">#{{ liveEvent.id }}</span>
                  <ResultBadge :status="liveEvent.status" :result="liveEvent.result" />
                  <span v-if="liveEvent.time_ms != null" class="tabular-nums">
                    {{ liveEvent.time_ms }} ms · {{ Math.round((liveEvent.memory_kb ?? 0) / 1024) }} MB
                  </span>
                  <span v-if="streaming" class="wb-streaming-dot">…</span>
                  <router-link :to="`/submissions/${liveEvent.id}`" class="wb-detail-link">
                    {{ t('workbench.submission.viewDetail') }}
                  </router-link>
                </div>
                <el-alert
                  v-if="isSubmissionMasked"
                  type="info"
                  :closable="false"
                  :title="t('workbench.submission.maskedNotice')"
                  show-icon
                />
                <pre v-if="liveEvent.compile_output" class="wb-out-pre mono">{{ liveEvent.compile_output }}</pre>
                <TestcaseGrid v-if="liveEvent.judge_detail.length" :cases="liveEvent.judge_detail" />
              </template>
            </div>
          </div>
        </div>
      </section>
    </div>

    <!-- Toolchains & Open Source Licenses Dialog -->
    <el-dialog
      v-model="toolchainsVisible"
      :title="t('workbench.toolchains.dialogTitle')"
      width="780px"
    >
      <div v-loading="loadingToolchains" class="wb-tc-body">
        <div class="wb-tc-toolbar">
          <el-button
            size="small"
            plain
            :loading="checkingToolchainUpdates"
            @click="handleCheckToolchainUpdates"
          >
            {{ t('workbench.toolchains.checkUpdates') }}
          </el-button>
        </div>

        <el-alert
          v-if="toolchains?.env_override"
          type="info"
          :closable="false"
          :title="t('workbench.toolchains.envOverrideNotice', { dir: toolchains.env_override })"
          show-icon
        />

        <el-alert
          v-if="toolchains?.clt.required && !toolchains.clt.installed"
          type="warning"
          :closable="false"
          :title="t('workbench.toolchains.cltMissingTitle')"
          :description="t('workbench.toolchains.cltMissingDesc')"
          show-icon
          class="wb-clt-alert"
        >
          <template #default>
            <el-button size="small" type="warning" @click="handleInstallClt">
              {{ t('workbench.toolchains.installClt') }}
            </el-button>
          </template>
        </el-alert>

        <el-table v-if="toolchains" :data="toolchains.packs" size="small" stripe>
          <el-table-column prop="pack" :label="t('workbench.toolchains.packCol')" width="90" />
          <el-table-column :label="t('workbench.toolchains.langsCol')" width="90">
            <template #default="{ row }">{{ row.languages.join(', ') }}</template>
          </el-table-column>
          <el-table-column :label="t('workbench.toolchains.modeCol')" width="115">
            <template #default="{ row }">
              <el-tag size="small" :type="row.install_mode === 'bundled' ? 'primary' : 'info'">
                {{
                  row.install_mode === 'bundled'
                    ? t('workbench.toolchains.modeBundled')
                    : `${t('workbench.toolchains.modeOnDemand')} (~${row.estimated_size_mb}M)`
                }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('workbench.toolchains.localVerCol')" min-width="120">
            <template #default="{ row }">
              <span class="mono">{{ row.local_version || '-' }}</span>
            </template>
          </el-table-column>
          <el-table-column prop="judge_version" :label="t('workbench.toolchains.judgeVerCol')" width="95" />
          <el-table-column :label="t('workbench.toolchains.statusCol')" width="95">
            <template #default="{ row }">
              <el-tag
                size="small"
                :type="
                  !row.integrity_ok
                    ? 'danger'
                    : !row.available
                      ? 'info'
                      : row.version_mismatch
                        ? 'warning'
                        : 'success'
                "
              >
                {{
                  !row.integrity_ok
                    ? t('workbench.toolchains.statusBroken')
                    : !row.available
                      ? t('workbench.toolchains.statusMissing')
                      : row.version_mismatch
                        ? t('workbench.toolchains.statusMismatch')
                        : t('workbench.toolchains.statusOk')
                }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('workbench.toolchains.actionsCol')" width="230">
            <template #default="{ row }">
              <el-button
                v-if="row.install_mode === 'on_demand' && !row.available"
                size="small"
                type="primary"
                text
                :loading="installingPack === row.pack"
                @click="handleInstallOnDemandPack(row.pack)"
              >
                {{ t('workbench.toolchains.downloadNow') }}
              </el-button>
              <el-button
                v-if="toolchainUpdates[row.pack]?.needs_update"
                size="small"
                type="primary"
                text
                :loading="updatingPack === row.pack"
                @click="handleUpdatePack(toolchainUpdates[row.pack])"
              >
                {{
                  t('workbench.toolchains.updatePack', {
                    ver: toolchainUpdates[row.pack].available_version,
                  })
                }}
              </el-button>
              <el-button
                v-if="row.install_mode === 'bundled' || !row.integrity_ok"
                size="small"
                text
                :loading="repairingPack === row.pack"
                @click="handleRepairPack(row.pack)"
              >
                {{ t('workbench.toolchains.repair') }}
              </el-button>
              <el-button
                v-if="row.can_uninstall"
                size="small"
                type="danger"
                text
                :loading="uninstallingPack === row.pack"
                @click="handleUninstallPack(row.pack)"
              >
                {{ t('workbench.toolchains.uninstall') }}
              </el-button>
              <el-button size="small" text @click="openSourceUrl(row.source_url)">
                {{ t('workbench.toolchains.sourceLink') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>

        <p class="wb-license-note">{{ t('workbench.toolchains.licenseNotice') }}</p>
      </div>
    </el-dialog>
  </div>
</template>

<style scoped>
.wb-shell {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: var(--bg-canvas);
  color: var(--text-primary);
  overflow: hidden;
}

.wb-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-4);
  background: var(--bg-surface);
  border-bottom: 1px solid var(--border-default);
  flex-wrap: wrap;
}

.wb-title-area {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.wb-badge {
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}

.wb-problem-title {
  font-size: var(--fs-sm);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 280px;
}

.wb-save-pill,
.wb-lsp-pill {
  font-size: var(--fs-xs);
  padding: 2px var(--space-2);
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  color: var(--text-secondary);
}

.wb-save-pill.unsaved {
  color: var(--verdict-ce);
}

.wb-lsp-pill.ready {
  color: var(--verdict-ac);
}

.wb-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.wb-lang-select {
  width: 132px;
}

.btn-icon {
  margin-right: var(--space-1);
}

.wb-contest-banner {
  padding: var(--space-2) var(--space-4);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
  border-bottom: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  font-weight: var(--fw-medium);
}

.wb-loading,
.wb-error {
  padding: var(--space-6);
  max-width: 820px;
  margin: 0 auto;
  width: 100%;
}

.wb-loading-hint {
  margin-top: var(--space-3);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.wb-body {
  flex: 1;
  min-height: 0;
  display: flex;
  overflow: hidden;
}

.wb-statement-pane {
  display: flex;
  flex-direction: column;
  background: var(--bg-surface);
  border-right: 1px solid var(--border-default);
  min-width: 260px;
  overflow: hidden;
}

.wb-meta-row {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-4);
  border-bottom: 1px solid var(--border-default);
}

.wb-meta-pill {
  font-size: var(--fs-xs);
  padding: 2px var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  color: var(--text-secondary);
}

.wb-meta-pill.spj {
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
}

.wb-statement-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: var(--space-4);
}

.wb-section {
  margin-bottom: var(--space-5);
}

.wb-section h2 {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-md);
  font-weight: var(--fw-semibold);
}

.wb-sample-card {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  overflow: hidden;
}

.wb-sample-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-1) var(--space-3);
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}

.wb-sample-actions {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.wb-sample-cols {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
}

.wb-sample-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  margin-bottom: var(--space-1);
}

.wb-sample-pre {
  margin: 0;
  padding: var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  font-size: var(--fs-xs);
  white-space: pre-wrap;
  overflow-x: auto;
}

.wb-splitter-v {
  width: 5px;
  cursor: col-resize;
  background: transparent;
  flex-shrink: 0;
}

.wb-splitter-v:hover {
  background: var(--brand-primary);
}

.wb-right-pane {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg-surface);
}

.wb-file-tabs {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-3);
  border-bottom: 1px solid var(--border-default);
  background: var(--bg-subtle);
}

.wb-file-list {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  overflow-x: auto;
}

.wb-file-tab {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  cursor: pointer;
}

.wb-file-tab.active {
  background: var(--bg-surface);
  border-color: var(--border-default);
  color: var(--text-primary);
  font-weight: var(--fw-semibold);
}

.wb-main-tag {
  font-size: var(--fs-xs);
  padding: 0 var(--space-1);
  border-radius: var(--radius-sm);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
}

.wb-file-op {
  border: none;
  background: transparent;
  color: var(--text-tertiary);
  cursor: pointer;
  padding: 0 2px;
}

.wb-file-op:hover {
  color: var(--text-primary);
}

.wb-editor-wrap {
  flex: 1;
  min-height: 160px;
  overflow: hidden;
}

.wb-splitter-h {
  height: 5px;
  cursor: row-resize;
  background: var(--border-default);
  flex-shrink: 0;
}

.wb-splitter-h:hover {
  background: var(--brand-primary);
}

.wb-bottom-pane {
  display: flex;
  flex-direction: column;
  min-height: 160px;
  background: var(--bg-surface);
}

.wb-bottom-tabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-3);
  border-bottom: 1px solid var(--border-default);
  background: var(--bg-subtle);
}

.wb-btab {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-3);
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  cursor: pointer;
}

.wb-btab.active {
  background: var(--bg-surface);
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
}

.wb-count-pill {
  padding: 0 var(--space-1);
  border-radius: var(--radius-pill);
  background: var(--verdict-wa);
  color: var(--text-on-brand);
  font-size: var(--fs-xs);
}

.wb-bottom-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: var(--space-3);
}

.wb-test-panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.wb-test-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.wb-test-samples,
.wb-test-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.wb-fallback-banner,
.wb-ondemand-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-size: var(--fs-xs);
}

.wb-ondemand-banner {
  border-radius: 0;
  border-left: none;
  border-right: none;
  border-top: none;
  background: var(--accent-blue-bg);
}

.wb-ondemand-actions {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
}

.wb-io-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-3);
}

.wb-io-box {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.wb-io-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  font-weight: var(--fw-medium);
}

.wb-compile-bar,
.wb-metrics-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.wb-compile-err {
  color: var(--verdict-wa);
}

.wb-out-pre {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  font-size: var(--fs-xs);
  white-space: pre-wrap;
  max-height: 180px;
  overflow: auto;
}

.wb-diff-table {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  overflow: hidden;
  font-size: var(--fs-xs);
}

.wb-diff-row {
  display: grid;
  grid-template-columns: 36px 1fr 1fr;
  gap: var(--space-2);
  padding: 2px var(--space-2);
  border-bottom: 1px solid var(--border-default);
}

.wb-diff-row.diff {
  background: var(--accent-blue-bg);
}

.wb-diff-ln {
  color: var(--text-tertiary);
}

.wb-diff-col {
  white-space: pre-wrap;
  word-break: break-all;
}

.wb-problems-panel,
.wb-submission-panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.wb-empty-state {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
  padding: var(--space-4) 0;
}

.wb-diag-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.wb-diag-item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  cursor: pointer;
}

.wb-diag-item:hover {
  background: var(--bg-subtle);
}

.wb-diag-loc {
  color: var(--text-secondary);
}

.wb-detail-link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-medium);
}

.wb-detail-link:hover {
  text-decoration: underline;
}

.wb-tc-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.wb-tc-toolbar {
  display: flex;
  justify-content: flex-end;
}

.wb-clt-alert {
  margin-bottom: var(--space-2);
}

.wb-license-note {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-relaxed);
}
.wb-batch-results {
  margin-top: var(--space-3);
  padding-top: var(--space-3);
  border-top: 1px solid var(--border-default);
}
.wb-batch-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--border-default);
}
.wb-batch-row.failed {
  background: var(--verdict-wa-bg);
}
.wb-batch-index {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.wb-batch-note {
  font-size: var(--fs-xs);
  color: var(--verdict-tle);
}
.wb-batch-error {
  font-size: var(--fs-xs);
  color: var(--verdict-wa);
}
.wb-batch-details {
  width: 100%;
}
</style>
