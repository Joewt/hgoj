import { computed, reactive } from 'vue'
import * as api from './api'
import { formatClock } from './format'
import type {
  AccessInfo,
  AddJudgeResult,
  BackupInfo,
  ConfigView,
  CreatedToken,
  DeployConfig,
  DeployStatus,
  EnvironmentCheck,
  HgojVersion,
  JudgeNodeInfo,
  JudgeOverview,
  JudgeTokenInfo,
  RemoteJudge,
  Role,
} from './types'

export type ViewId = 'overview' | 'services' | 'judges' | 'logs' | 'backups' | 'settings'
export type Theme = 'light' | 'dark'
export type ToastKind = 'ok' | 'err' | 'info'
export type EventKind = '' | 'ok' | 'warn' | 'danger'
export type AddJudgeLocation = 'local' | 'remote'

export const APP_VERSION = '0.2.6'
export const TAURI_ONLY_MESSAGE = api.TAURI_ONLY_MESSAGE

export interface NavItem {
  id: ViewId
  label: string
  icon: string
  roles: Role[]
}

export const NAV: NavItem[] = [
  { id: 'overview', label: '概览', icon: 'grid', roles: ['server', 'judge'] },
  { id: 'services', label: '服务', icon: 'server', roles: ['server'] },
  { id: 'judges', label: '判题机', icon: 'judge', roles: ['server', 'judge'] },
  { id: 'logs', label: '日志', icon: 'terminal', roles: ['server', 'judge'] },
  { id: 'backups', label: '备份', icon: 'archive', roles: ['server'] },
  { id: 'settings', label: '设置', icon: 'sliders', roles: ['server', 'judge'] },
]

export const VIEW_META: Record<ViewId, { title: string; subtitle: string }> = {
  overview: { title: '概览', subtitle: '本机比赛服务与运行状态' },
  services: { title: '服务', subtitle: '查看与重启每个服务，调整本机判题规模' },
  judges: { title: '判题机', subtitle: '本机判题与远程电脑上的判题 worker' },
  logs: { title: '日志', subtitle: '实时日志、筛选与导出' },
  backups: { title: '备份与恢复', subtitle: '保护比赛数据，赛前建议创建一次' },
  settings: { title: '设置', subtitle: '网络、判题规模、数据与版本' },
}

export interface AppEvent {
  time: string
  text: string
  type: EventKind
}

export interface ToastItem {
  id: number
  message: string
  kind: ToastKind
}

export interface TaskStepState {
  label: string
  state: 'pending' | 'active' | 'done' | 'error'
}

export interface TaskState {
  title: string
  steps: TaskStepState[]
  running: boolean
  done: boolean
  error: string
  startedAt: number
}

export interface ConfirmOptions {
  title: string
  message: string
  confirmLabel?: string
  danger?: boolean
}

export type ModalState =
  | { kind: 'add-judge'; location: AddJudgeLocation }
  | { kind: 'access'; access: AccessInfo }
  | { kind: 'remote-detail'; remote: RemoteJudge }
  | ({ kind: 'confirm' } & Required<ConfirmOptions> & { resolve: (confirmed: boolean) => void })
  | null

export interface StatusMeta {
  key: string
  label: string
  desc: string
  dot: string
  card: string
  pill: string
}

interface AppState {
  inTauri: boolean
  booted: boolean
  bootError: string
  config: DeployConfig | null
  adminPasswordSet: boolean
  localTokenIds: string[]
  status: DeployStatus | null
  statusFetchedAt: number
  statusError: string
  refreshing: boolean
  clock: number
  adminOverview: JudgeOverview | null
  adminOverviewError: string
  adminOverviewLoading: boolean
  versions: HgojVersion[]
  versionsLoading: boolean
  versionsError: string
  versionSource: string
  versionsFetchedAt: number
  backups: BackupInfo[]
  backupsLoading: boolean
  backupsError: string
  tokens: JudgeTokenInfo[]
  tokensLoading: boolean
  tokensError: string
  doctorOpen: boolean
  doctorLoading: boolean
  doctorChecks: EnvironmentCheck[]
  doctorError: string
  wizardOpen: boolean
  modal: ModalState
  toasts: ToastItem[]
  events: AppEvent[]
  creationLogs: string[]
  view: ViewId
  theme: Theme
  judgeRunning: boolean | null
  judgeStartedAt: number | null
  task: TaskState | null
  tipDismissed: boolean
  logsPresetService: string | null
  compact: boolean
  eventsHydrated: boolean
}

const THEME_KEY = 'hgoj-deploy-theme'
const TIP_KEY = 'hgoj-deploy-tip-dismissed'

function readTheme(): Theme {
  try {
    const stored = localStorage.getItem(THEME_KEY)
    if (stored === 'light' || stored === 'dark') return stored
  } catch {
    /* localStorage unavailable */
  }
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

function readTipDismissed(): boolean {
  try {
    return localStorage.getItem(TIP_KEY) === '1'
  } catch {
    return false
  }
}

export const state = reactive<AppState>({
  inTauri: api.isTauri(),
  booted: false,
  bootError: '',
  config: null,
  adminPasswordSet: false,
  localTokenIds: [],
  status: null,
  statusFetchedAt: 0,
  statusError: '',
  refreshing: false,
  clock: Date.now(),
  adminOverview: null,
  adminOverviewError: '',
  adminOverviewLoading: false,
  versions: [],
  versionsLoading: false,
  versionsError: '',
  versionSource: '',
  versionsFetchedAt: 0,
  backups: [],
  backupsLoading: false,
  backupsError: '',
  tokens: [],
  tokensLoading: false,
  tokensError: '',
  doctorOpen: false,
  doctorLoading: false,
  doctorChecks: [],
  doctorError: '',
  wizardOpen: false,
  modal: null,
  toasts: [],
  events: [],
  creationLogs: [],
  view: 'overview',
  theme: readTheme(),
  judgeRunning: null,
  judgeStartedAt: null,
  task: null,
  tipDismissed: readTipDismissed(),
  logsPresetService: null,
  compact: false,
  eventsHydrated: false,
})

/* ---------- computed role / status ---------- */

export const role = computed<Role>(() => state.config?.role ?? 'server')
export const isServer = computed(() => role.value === 'server')
export const navItems = computed(() => NAV.filter((item) => item.roles.includes(role.value)))
export const dockerOnline = computed(() => state.status?.docker.daemonRunning ?? false)
export const serverRunning = computed(() => state.status?.stack.running ?? false)

export const localJudges = computed(() => {
  if (state.status) return state.status.localJudges
  return (state.config?.localJudges ?? []).map((judge) => ({
    id: judge.id,
    name: judge.name,
    status: 'stopped',
    concurrency: judge.concurrency,
    instances: judge.instances,
    containerName: judge.containerName,
    version: state.config?.imageTag ?? '',
  }))
})

export const remoteJudges = computed(() => state.config?.remoteJudges ?? [])

const localJudgeIds = computed(() => new Set(localJudges.value.map((judge) => judge.id)))

export const onlineNodes = computed<JudgeNodeInfo[]>(() =>
  (state.adminOverview?.nodes ?? []).filter((node) => !localJudgeIds.value.has(node.nodeId)),
)

export const remoteOnline = computed(() => {
  if (state.adminOverview) return onlineNodes.value.filter((node) => node.status === 'online').length
  return remoteJudges.value.filter((judge) => judge.status === 'online').length
})

export const localSlots = computed(() =>
  localJudges.value.reduce((total, judge) => total + judge.instances * judge.concurrency, 0),
)

export const remoteSlots = computed(() => {
  if (state.adminOverview) {
    return onlineNodes.value
      .filter((node) => node.status === 'online')
      .reduce((total, node) => total + node.maxConcurrency, 0)
  }
  return remoteJudges.value.filter((judge) => judge.status === 'online').reduce((total, judge) => total + judge.concurrency, 0)
})

export const judgeSlots = computed(() => {
  const judge = state.config?.judge
  if (!judge) return 0
  return (judge.instances || 0) * (judge.concurrency || 0)
})

export const totalMachines = computed(() =>
  isServer.value ? localJudges.value.length + remoteOnline.value : state.config?.judge.instances ?? 0
)

export const totalSlots = computed(() =>
  isServer.value ? localSlots.value + remoteSlots.value : judgeSlots.value,
)

export const serverUrl = computed(() => {
  if (!state.config) return ''
  if (state.config.role === 'judge') return state.config.judge.serverUrl || state.config.serverUrl
  return state.config.serverUrl || `http://127.0.0.1:${state.config.port}`
})

export const lanUrl = computed(() => state.status?.lanUrl || serverUrl.value)

export const adminLoggedIn = computed(() => state.status?.adminLoggedIn ?? false)
export const lastBackup = computed<BackupInfo | null>(() => state.backups[0] ?? null)

export const uptimeSeconds = computed(() => {
  if (role.value === 'judge') return 0
  const base = state.status?.stack.uptimeSecs ?? 0
  if (!state.status?.stack.running) return base
  return base + Math.max(0, Math.floor((state.clock - state.statusFetchedAt) / 1000))
})

export const judgeElapsedSeconds = computed(() => {
  if (!state.judgeStartedAt) return 0
  return Math.max(0, Math.floor((state.clock - state.judgeStartedAt) / 1000))
})

function serverMeta(): StatusMeta {
  if (state.statusError && !state.status) {
    return { key: 'unknown', label: '状态未知', desc: '无法读取运行状态', dot: 'warn', card: 'degraded', pill: 'warn' }
  }
  if (!serverRunning.value) {
    return { key: 'stopped', label: '已停止', desc: '比赛系统未运行', dot: '', card: 'stopped', pill: '' }
  }
  if (totalMachines.value === 0) {
    return { key: 'degraded', label: '无判题机', desc: '提交会排队，请添加判题机', dot: 'warn', card: 'degraded', pill: 'warn' }
  }
  return { key: 'running', label: '运行中', desc: '比赛系统已就绪', dot: 'ok', card: '', pill: 'ok' }
}

function judgeMeta(): StatusMeta {
  if (state.judgeRunning === true) {
    return { key: 'running', label: '已启动', desc: '本机判题容器已启动', dot: 'ok', card: '', pill: 'ok' }
  }
  if (state.judgeRunning === false) {
    return { key: 'stopped', label: '已停止', desc: '本机判题容器未启动', dot: '', card: 'stopped', pill: '' }
  }
  return { key: 'unknown', label: '待检测', desc: '执行启动或停止后显示本次会话状态', dot: 'warn', card: 'degraded', pill: 'warn' }
}

export const statusMeta = computed<StatusMeta>(() => (isServer.value ? serverMeta() : judgeMeta()))

export function viewSubtitle(): string {
  if (role.value === 'judge') {
    if (state.view === 'overview') return '本机判题机与主控端的连接状态'
    if (state.view === 'judges') return '加入主控端、设置本机判题实例'
    if (state.view === 'settings') return '主控端、判题实例与版本'
  }
  return VIEW_META[state.view].subtitle
}

/* ---------- theme / navigation ---------- */

export function applyTheme(): void {
  document.documentElement.setAttribute('data-theme', state.theme)
  try {
    localStorage.setItem(THEME_KEY, state.theme)
  } catch {
    /* ignore */
  }
}

export function toggleTheme(): void {
  state.theme = state.theme === 'dark' ? 'light' : 'dark'
  applyTheme()
}

export function setView(view: ViewId): void {
  const allowed = navItems.value.some((item) => item.id === view)
  state.view = allowed ? view : 'overview'
  state.logsPresetService = null
}

export function openLogs(service?: string): void {
  state.logsPresetService = service ?? null
  state.view = 'logs'
}

export function dismissTip(): void {
  state.tipDismissed = true
  try {
    localStorage.setItem(TIP_KEY, '1')
  } catch {
    /* ignore */
  }
}

/* ---------- toasts / events ---------- */

let toastSeq = 0

export function toast(message: string, kind: ToastKind = 'info'): void {
  const id = ++toastSeq
  state.toasts.push({ id, message, kind })
  window.setTimeout(() => dismissToast(id), kind === 'err' ? 6000 : 3600)
}

export function dismissToast(id: number): void {
  state.toasts = state.toasts.filter((item) => item.id !== id)
}

export function clearCreationLogs(): void {
  state.creationLogs = []
}

export function appendCreationLog(line: string): void {
  const text = String(line ?? '').replace(/\u001b\[[0-9;]*m/g, '').trimEnd()
  if (!text) return
  state.creationLogs.push(text)
  if (state.creationLogs.length > 800) state.creationLogs.splice(0, state.creationLogs.length - 800)
}

export function addEvent(text: string, type: EventKind = 'ok'): void {
  state.events.unshift({ time: formatClock().slice(0, 5), text, type })
  if (state.events.length > 8) state.events.length = 8
}

/* ---------- modal helpers ---------- */

export function closeModal(): void {
  const modal = state.modal
  if (!modal) return
  state.modal = null
  if (modal.kind === 'confirm') modal.resolve(false)
}

export function askConfirm(options: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    state.modal = {
      kind: 'confirm',
      title: options.title,
      message: options.message,
      confirmLabel: options.confirmLabel ?? '确认',
      danger: options.danger ?? false,
      resolve,
    }
  })
}

export function resolveConfirm(confirmed: boolean): void {
  const modal = state.modal
  if (!modal || modal.kind !== 'confirm') return
  state.modal = null
  modal.resolve(confirmed)
}

export function openAddJudge(location: AddJudgeLocation = 'remote'): void {
  state.modal = { kind: 'add-judge', location: role.value === 'judge' ? 'local' : location }
}

export function showAccessInfo(access: AccessInfo): void {
  state.modal = { kind: 'access', access }
}

export function showRemoteDetail(remote: RemoteJudge): void {
  state.modal = { kind: 'remote-detail', remote }
}

/* ---------- copy / open ---------- */

export async function copyText(text: string, okMessage = '已复制'): Promise<boolean> {
  if (!text) {
    toast('没有可复制的内容', 'err')
    return false
  }
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
      toast(okMessage, 'ok')
      return true
    }
  } catch {
    /* fall through to execCommand */
  }
  try {
    const area = document.createElement('textarea')
    area.value = text
    area.style.position = 'fixed'
    area.style.opacity = '0'
    document.body.appendChild(area)
    area.select()
    const copied = document.execCommand('copy')
    area.remove()
    if (copied) {
      toast(okMessage, 'ok')
      return true
    }
  } catch {
    /* ignore */
  }
  toast('复制失败，请手动选择文本复制', 'err')
  return false
}

export async function openUrl(url: string): Promise<void> {
  if (!url) return
  try {
    await api.openExternal(url)
    toast(`已在系统浏览器打开 ${url}`, 'info')
  } catch (error) {
    toast(api.errorMessage(error), 'err')
  }
}

export async function quitApp(): Promise<void> {
  await api.quitApp()
}

export async function minimizeToTray(): Promise<void> {
  try {
    await api.minimizeToTray()
    toast('已最小化到托盘，服务继续运行', 'info')
  } catch (error) {
    toast(api.errorMessage(error), 'err')
  }
}

/* ---------- bootstrap / refresh ---------- */

export function applyConfigView(view: ConfigView): void {
  state.config = view.config
  state.adminPasswordSet = view.adminPasswordSet
  state.localTokenIds = view.localTokenIds
}

export async function bootstrap(): Promise<void> {
  state.inTauri = api.isTauri()
  if (!state.inTauri) {
    state.booted = true
    return
  }
  state.booted = false
  state.bootError = ''
  try {
    const view = await api.getConfig()
    applyConfigView(view)
    state.booted = true
    if (!view.config.wizardCompleted) {
      state.wizardOpen = true
      state.view = 'overview'
      return
    }
    state.wizardOpen = false
    await refreshStatus(true)
    void loadAdminOverview(true)
    void refreshBackups()
    if (!state.eventsHydrated) {
      state.eventsHydrated = true
      if (state.status) {
        const docker = state.status.docker
        addEvent(
          docker.daemonRunning
            ? `Docker ${docker.version || ''} 已连接`.trim()
            : 'Docker 守护进程未运行',
          docker.daemonRunning ? 'ok' : 'warn',
        )
        addEvent(state.status.stack.running ? '比赛服务运行中' : '比赛服务未启动', state.status.stack.running ? 'ok' : '')
      }
    }
  } catch (error) {
    state.bootError = api.errorMessage(error)
    state.booted = true
  }
}

export async function refreshStatus(silent = true): Promise<DeployStatus | null> {
  if (!api.isTauri() || !state.config) return null
  if (state.refreshing) return state.status
  state.refreshing = true
  try {
    const status = await api.serverStatus()
    state.status = status
    state.statusFetchedAt = Date.now()
    state.statusError = ''
    if (status.role === 'judge') {
      state.judgeRunning = status.stack.running
      if (status.stack.running && !state.judgeStartedAt) {
        state.judgeStartedAt = Date.now() - status.stack.uptimeSecs * 1000
      }
    }
    return status
  } catch (error) {
    state.statusError = api.errorMessage(error)
    if (!silent) toast(state.statusError, 'err')
    return null
  } finally {
    state.refreshing = false
  }
}

export async function refreshConfig(): Promise<ConfigView | null> {
  if (!api.isTauri()) return null
  try {
    const view = await api.getConfig()
    applyConfigView(view)
    return view
  } catch (error) {
    toast(api.errorMessage(error), 'err')
    return null
  }
}

export async function loadVersions(force = false): Promise<void> {
  if (!api.isTauri() || !state.config) return
  if (state.versionsLoading) return
  if (!force && state.versions.length && Date.now() - state.versionsFetchedAt < 5 * 60 * 1000) return
  state.versionsLoading = true
  try {
    const catalog = await api.listHgojVersions()
    state.versions = catalog.versions
    state.versionSource = catalog.source
    state.versionsFetchedAt = Date.now()
    state.versionsError = catalog.warning || ''
  } catch (error) {
    state.versionsError = api.errorMessage(error)
  } finally {
    state.versionsLoading = false
  }
}

export async function loadAdminOverview(silent = true): Promise<void> {
  if (!api.isTauri() || !state.config || state.config.role !== 'server') return
  if (!state.status?.adminLoggedIn) {
    state.adminOverview = null
    state.adminOverviewError = '需要管理员登录后才能读取远程节点。请在设置中使用浏览器登录。'
    return
  }
  state.adminOverviewLoading = true
  try {
    state.adminOverview = await api.adminOverview()
    state.adminOverviewError = ''
  } catch (error) {
    state.adminOverview = null
    state.adminOverviewError = api.errorMessage(error)
    if (!silent) toast(state.adminOverviewError, 'err')
  } finally {
    state.adminOverviewLoading = false
  }
}

export async function refreshBackups(): Promise<void> {
  if (!api.isTauri() || !state.config) return
  state.backupsLoading = true
  try {
    state.backups = await api.listBackups()
    state.backupsError = ''
  } catch (error) {
    state.backupsError = api.errorMessage(error)
  } finally {
    state.backupsLoading = false
  }
}

export async function refreshTokens(silent = true): Promise<void> {
  if (!api.isTauri() || !state.config || !state.status?.adminLoggedIn) return
  state.tokensLoading = true
  try {
    state.tokens = await api.adminTokens()
    state.tokensError = ''
  } catch (error) {
    state.tokensError = api.errorMessage(error)
    if (!silent) toast(state.tokensError, 'err')
  } finally {
    state.tokensLoading = false
  }
}

export async function refreshAll(): Promise<void> {
  await Promise.all([refreshStatus(true), loadAdminOverview(true), refreshBackups()])
  toast('状态已刷新', 'ok')
}

/* ---------- doctor ---------- */

export async function refreshDoctor(): Promise<void> {
  state.doctorLoading = true
  state.doctorError = ''
  try {
    state.doctorChecks = await api.doctorChecks()
  } catch (error) {
    state.doctorChecks = []
    state.doctorError = api.errorMessage(error)
  } finally {
    state.doctorLoading = false
  }
}

export async function openDoctor(): Promise<void> {
  state.doctorOpen = true
  await refreshDoctor()
}

export function closeDoctor(): void {
  state.doctorOpen = false
}

/* ---------- long-running task overlay ---------- */

export async function runTask<T>(title: string, steps: string[], work: () => Promise<T>): Promise<T | null> {
  if (state.task?.running) {
    toast('请等待当前操作完成', 'info')
    return null
  }
  clearCreationLogs()
  state.task = {
    title,
    steps: steps.map((label, index) => ({ label, state: index === 0 ? 'active' : 'pending' })),
    running: true,
    done: false,
    error: '',
    startedAt: Date.now(),
  }
  // Mutate through the reactive proxy so the task overlay updates.
  const live = state.task
  if (!live) return null
  const timer = window.setInterval(() => {
    if (!live.running) return
    const activeIndex = live.steps.findIndex((step) => step.state === 'active')
    if (activeIndex < 0 || activeIndex >= live.steps.length - 1) return
    live.steps[activeIndex].state = 'done'
    live.steps[activeIndex + 1].state = 'active'
  }, 1200)
  try {
    const result = await work()
    window.clearInterval(timer)
    live.steps.forEach((step) => {
      step.state = 'done'
    })
    live.running = false
    live.done = true
    window.setTimeout(() => {
      if (state.task === live && state.task.done) state.task = null
    }, 750)
    return result
  } catch (error) {
    window.clearInterval(timer)
    const message = api.errorMessage(error)
    live.running = false
    live.error = message
    const active = live.steps.find((step) => step.state === 'active')
    if (active) active.state = 'error'
    toast(message, 'err')
    return null
  }
}

export function closeTask(): void {
  if (state.task?.running) return
  state.task = null
}

/* ---------- server lifecycle ---------- */

export async function startServerFlow(): Promise<void> {
  if (role.value === 'judge') {
    await startJudgeFlow()
    return
  }
  const status = await runTask('正在启动比赛系统', ['准备 Docker 编排', '启动数据库与缓存', '启动业务接口与网站', '等待健康检查'], () =>
    api.startServer(),
  )
  if (!status) return
  state.status = status
  state.statusFetchedAt = Date.now()
  addEvent('比赛服务已启动', 'ok')
  toast('比赛系统已启动', 'ok')
  await refreshConfig()
  void loadAdminOverview(true)
  void refreshBackups()
}

export async function stopServerFlow(): Promise<void> {
  if (role.value === 'judge') {
    await stopJudgeFlow()
    return
  }
  const confirmed = await askConfirm({
    title: '停止比赛系统',
    message: '停止后学生将无法访问，正在判题的提交会重新排队。确定停止全部服务吗？',
    confirmLabel: '停止服务',
    danger: true,
  })
  if (!confirmed) return
  const status = await runTask('正在停止比赛系统', ['停止判题机', '停止业务接口', '停止数据库与缓存', '清理容器'], () => api.stopServer())
  if (!status) return
  state.status = status
  state.statusFetchedAt = Date.now()
  addEvent('比赛服务已停止', 'warn')
  toast('比赛服务已停止', 'ok')
}

export async function restartServerFlow(): Promise<void> {
  if (role.value === 'judge') {
    await startJudgeFlow()
    return
  }
  const confirmed = await askConfirm({
    title: '重启全部服务',
    message: '当前后端只提供整体启停接口，重启会先停止再启动全部服务，期间学生无法访问。确定继续吗？',
    confirmLabel: '确认重启',
  })
  if (!confirmed) return
  const status = await runTask('正在重启服务', ['停止全部服务', '重新生成编排', '启动全部服务', '健康检查'], async () => {
    if (state.status?.stack.running) await api.stopServer()
    return api.startServer()
  })
  if (!status) return
  state.status = status
  state.statusFetchedAt = Date.now()
  addEvent('全部服务已重启', 'ok')
  toast('服务已重启', 'ok')
}

export async function restartServiceFlow(service: string, label: string): Promise<void> {
  const confirmed = await askConfirm({
    title: `重启 ${label}`,
    message: '重启该容器会中断正在使用该服务的请求；正在判题的提交会重新排队。确定继续吗？',
    confirmLabel: '重启',
  })
  if (!confirmed) return
  const status = await runTask(`正在重启 ${label}`, ['发送重启指令', '等待容器就绪', '刷新状态'], () =>
    api.restartService(service),
  )
  if (!status) return
  state.status = status
  state.statusFetchedAt = Date.now()
  addEvent(`${label} 已重启`, 'ok')
  toast(`${label} 已重启`, 'ok')
}

export async function switchVersionFlow(tag: string): Promise<boolean> {
  const config = state.config
  if (!config || !tag.trim() || tag === config.imageTag) return false
  const server = config.role === 'server'
  const confirmed = await askConfirm({
    title: `切换 HGOJ 版本到 ${tag}`,
    message: server
      ? '将准备该版本的源码，重新生成编排并重启全部服务。数据库迁移只能向前，降级可能失败；建议先在备份页创建备份。'
      : '将切换本机判题版本并重启判题容器；版本需与主控端一致。',
    confirmLabel: '切换并重启',
    danger: true,
  })
  if (!confirmed) return false
  const status = await runTask(
    `正在切换到 HGOJ ${tag}`,
    server
      ? ['准备/下载该版本源码', '写入配置与编排', '停止旧服务', '启动新版本并等待健康检查']
      : ['写入版本配置', '重启判题容器'],
    async () => {
      await api.prepareVersion(tag)
      await refreshConfig()
      if (!server) return api.startJudge()
      if (state.status?.stack.running) await api.stopServer()
      return api.startServer()
    },
  )
  if (!status) return false
  state.status = status
  state.statusFetchedAt = Date.now()
  toast(`已切换到 HGOJ ${tag}`, 'ok')
  addEvent(`HGOJ 版本已切换为 ${tag}`, 'ok')
  void refreshConfig()
  void loadAdminOverview(true)
  return true
}

export async function startJudgeFlow(): Promise<void> {
  const status = await runTask('正在启动本机判题', ['生成判题编排', '启动判题容器', '连接主控端'], () => api.startJudge())
  if (!status) return
  state.status = status
  state.statusFetchedAt = Date.now()
  state.judgeRunning = true
  state.judgeStartedAt = Date.now()
  addEvent('本机判题已启动', 'ok')
  toast('本机判题已启动', 'ok')
}

export async function stopJudgeFlow(): Promise<void> {
  const confirmed = await askConfirm({
    title: '停止本机判题',
    message: '本机判题容器将停止，正在判题的提交会重新排队；主控端不受影响。',
    confirmLabel: '停止判题',
    danger: true,
  })
  if (!confirmed) return
  const status = await runTask('正在停止本机判题', ['停止判题容器', '清理容器', '刷新状态'], () => api.stopJudge())
  if (!status) return
  state.status = status
  state.statusFetchedAt = Date.now()
  state.judgeRunning = false
  addEvent('本机判题已停止', 'warn')
  toast('本机判题已停止', 'ok')
}

/* ---------- judges ---------- */

export async function removeLocalJudgeFlow(id: string, name: string): Promise<void> {
  const confirmed = await askConfirm({
    title: '移除本机判题机',
    message: `将停止并删除「${name}」的判题容器，并清除本机保存的令牌。正在判题的提交会重新排队。`,
    confirmLabel: '移除',
    danger: true,
  })
  if (!confirmed) return
  const status = await runTask('正在移除本机判题机', ['停止容器', '删除容器', '更新配置'], () => api.removeLocalJudge(id))
  if (!status) return
  state.status = status
  await refreshConfig()
  addEvent(`已移除本机判题机 ${name}`, 'warn')
  toast(`已移除 ${name}`, 'ok')
}

export async function removeRemoteJudgeFlow(remote: RemoteJudge): Promise<void> {
  if (!state.config) return
  const confirmed = await askConfirm({
    title: '移除远程判题机登记',
    message: `将从本机移除「${remote.name}」的登记。该操作不会撤销令牌；如需彻底禁止接入，请到 HGOJ 后台撤销对应令牌。`,
    confirmLabel: '移除登记',
    danger: true,
  })
  if (!confirmed) return
  try {
    const next: DeployConfig = {
      ...state.config,
      remoteJudges: state.config.remoteJudges.filter((judge) => judge.id !== remote.id),
    }
    applyConfigView(await api.saveConfig(next))
    toast(`已移除 ${remote.name} 的登记`, 'ok')
  } catch (error) {
    toast(api.errorMessage(error), 'err')
  }
}

export interface AddJudgeOutcome {
  result: AddJudgeResult
  token: string
}

export async function submitAddJudge(input: {
  location: 'local' | 'remote'
  name: string
  address: string
  token: string
  concurrency: number
}): Promise<AddJudgeOutcome | null> {
  if (role.value === 'judge') return submitJudgeSelf(input)
  try {
    const result = await api.addJudge({
      location: input.location,
      name: input.name,
      address: input.address,
      token: input.token,
      concurrency: input.concurrency,
    })
    await refreshConfig()
    await refreshStatus(true)
    addEvent(input.location === 'local' ? `本机判题机「${input.name}」已添加` : `已登记远程判题机「${input.name}」`, 'ok')
    toast(input.location === 'local' ? '本机判题机已启动' : '远程判题机已登记', 'ok')
    return { result, token: input.token }
  } catch (error) {
    toast(api.errorMessage(error), 'err')
    return null
  }
}

async function submitJudgeSelf(input: {
  location: 'local' | 'remote'
  name: string
  address: string
  token: string
  concurrency: number
}): Promise<AddJudgeOutcome | null> {
  if (!state.config) return null
  const next: DeployConfig = {
    ...state.config,
    judge: {
      ...state.config.judge,
      name: input.name,
      serverUrl: input.address,
      concurrency: input.concurrency,
      autoReconnect: true,
    },
    serverUrl: input.address,
  }
  try {
    applyConfigView(await api.saveConfig(next, undefined, input.token))
  } catch (error) {
    toast(api.errorMessage(error), 'err')
    return null
  }
  await startJudgeFlow()
  const result: AddJudgeResult = { location: 'local', id: 'self', access: null }
  return { result, token: input.token }
}

/* ---------- admin / tokens ---------- */

export async function loginAdmin(username: string, password: string): Promise<JudgeOverview | null> {
  if (!username.trim() || !password) {
    toast('请输入管理员账号与密码', 'err')
    return null
  }
  try {
    await api.adminLogin(username.trim(), password)
    state.adminPasswordSet = true
    await refreshStatus(true)
    if (state.config) state.config.admin.username = username.trim()
    const overview = await api.adminOverview()
    state.adminOverview = overview
    state.adminOverviewError = ''
    addEvent(`已登录 HGOJ 管理员 ${username.trim()}`)
    toast(`admin API 正常：${overview.nodesOnline} 台节点在线`, 'ok')
    return overview
  } catch (error) {
    state.adminOverviewError = api.errorMessage(error)
    toast(state.adminOverviewError, 'err')
    return null
  }
}

export async function createJudgeToken(name: string): Promise<CreatedToken | null> {
  if (!name.trim()) {
    toast('请先填写判题机名称', 'err')
    return null
  }
  try {
    const created = await api.adminCreateToken(name.trim())
    state.tokens = [created.token, ...state.tokens.filter((token) => token.id !== created.token.id)]
    addEvent(`已创建判题令牌「${created.token.name}」`)
    return created
  } catch (error) {
    toast(api.errorMessage(error), 'err')
    return null
  }
}

export async function revokeJudgeToken(token: JudgeTokenInfo): Promise<void> {
  const confirmed = await askConfirm({
    title: '撤销判题令牌',
    message: `撤销「${token.name}」后，使用该令牌的判题机将无法重连。此操作不可恢复。`,
    confirmLabel: '撤销令牌',
    danger: true,
  })
  if (!confirmed) return
  try {
    await api.adminRevokeToken(token.id)
    state.tokens = state.tokens.map((item) =>
      item.id === token.id ? { ...item, isActive: false } : item,
    )
    addEvent(`已撤销判题令牌「${token.name}」`, 'warn')
    toast('令牌已撤销', 'ok')
  } catch (error) {
    toast(api.errorMessage(error), 'err')
  }
}

/* ---------- backups ---------- */

export async function backupNowFlow(): Promise<void> {
  const info = await runTask('正在创建备份', ['创建数据库转储', '写入备份文件', '刷新备份列表'], () => api.backupNow())
  if (!info) return
  await refreshBackups()
  addEvent(`备份已创建：${info.name}`)
  toast(`备份已创建（${info.name}）`, 'ok')
}

export async function restoreBackupFlow(backup: BackupInfo): Promise<void> {
  const confirmed = await askConfirm({
    title: '恢复备份',
    message: `将使用「${backup.name}」（${backup.createdAt}）覆盖当前数据库。恢复期间请勿关闭应用或停止 Docker。确定继续吗？`,
    confirmLabel: '恢复备份',
    danger: true,
  })
  if (!confirmed) return
  const result = await runTask('正在恢复备份', ['停止写入', '恢复数据库', '刷新服务状态'], () => api.restoreBackup(backup.path))
  if (result === null) return
  await refreshStatus(true)
  addEvent(`已从备份恢复：${backup.name}`)
  toast('备份已恢复', 'ok')
}

/* ---------- wizard ---------- */

export async function completeFirstRun(status: DeployStatus): Promise<void> {
  state.status = status
  state.statusFetchedAt = Date.now()
  if (status.role === 'judge') {
    state.judgeRunning = true
    state.judgeStartedAt = Date.now()
  }
  try {
    applyConfigView(await api.getConfig())
  } catch {
    if (state.config) state.config.wizardCompleted = true
  }
  state.wizardOpen = false
  state.view = 'overview'
  addEvent('首次初始化完成', 'ok')
  toast(status.role === 'judge' ? '判题机已加入主控端' : '比赛系统已就绪，可以开始比赛了', 'ok')
  void loadAdminOverview(true)
  void refreshBackups()
}
