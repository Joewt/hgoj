import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  AddJudgeInput,
  AddJudgeResult,
  AdminLoginResult,
  BackupInfo,
  ConfigView,
  CreatedToken,
  DeployConfig,
  DeployStatus,
  EnvironmentCheck,
  FirstRunInput,
  JudgeOverview,
  BrowserLoginPoll,
  DeviceLoginStart,
  JudgeTokenInfo,
  PortCheck,
  VersionCatalog,
  VersionSelection,
} from './types'

export const TAURI_ONLY_MESSAGE =
  '当前界面需要在 HGOJ Deploy 桌面客户端（Tauri 2）中运行。浏览器预览无法访问本机 Docker、配置文件与系统密钥链。'

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export class NotTauriError extends Error {
  constructor() {
    super(TAURI_ONLY_MESSAGE)
    this.name = 'NotTauriError'
  }
}

export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new NotTauriError()
  return invoke<T>(command, args)
}

export function errorMessage(error: unknown): string {
  if (error instanceof NotTauriError) return error.message
  if (typeof error === 'string') return error
  if (error instanceof Error) return error.message
  return String(error ?? '未知错误')
}

/* ---- config / environment ---- */
export const getConfig = () => call<ConfigView>('get_config')
export const saveConfig = (
  config: DeployConfig,
  adminPassword?: string | null,
  judgeToken?: string | null,
) =>
  call<ConfigView>('save_config', {
    config,
    adminPassword: adminPassword ?? null,
    judgeToken: judgeToken ?? null,
  })
export const detectEnvironment = () => call<EnvironmentCheck[]>('detect_environment')
export const checkPort = (port: number) => call<PortCheck>('check_port', { port })
export const startBrowserLogin = () => call<DeviceLoginStart>('start_browser_login')
export const pollBrowserLogin = (deviceCode: string) =>
  call<BrowserLoginPoll>('poll_browser_login', { deviceCode })
export const adminLogout = () => call<void>('admin_logout')
export const doctorChecks = () => call<EnvironmentCheck[]>('doctor_checks')
export const listHgojVersions = () => call<VersionCatalog>('list_hgoj_versions')
export const prepareVersion = (version: string) =>
  call<VersionSelection>('prepare_version', { version })
export const firstRun = (input: FirstRunInput) => call<DeployStatus>('first_run', { input })

/* ---- server / judge lifecycle ---- */
export const startServer = () => call<DeployStatus>('start_server')
export const stopServer = () => call<DeployStatus>('stop_server')
export const serverStatus = () => call<DeployStatus>('server_status')
export const restartService = (service: string) =>
  call<DeployStatus>('restart_service', { service })
export const startJudge = () => call<DeployStatus>('start_judge')
export const stopJudge = () => call<DeployStatus>('stop_judge')

/* ---- judges ---- */
export const addJudge = (input: AddJudgeInput) => call<AddJudgeResult>('add_judge', { input })
export const removeLocalJudge = (id: string) => call<DeployStatus>('remove_local_judge', { id })

/* ---- HGOJ admin API ---- */
export const adminLogin = (username: string, password: string) =>
  call<AdminLoginResult>('admin_login', { username, password })
export const adminOverview = () => call<JudgeOverview>('admin_overview')
export const adminTokens = () => call<JudgeTokenInfo[]>('admin_tokens')
export const adminCreateToken = (name: string) => call<CreatedToken>('admin_create_token', { name })
export const adminRevokeToken = (id: number) => call<void>('admin_revoke_token', { id })

/* ---- backups ---- */
export const backupNow = () => call<BackupInfo>('backup_now')
export const listBackups = () => call<BackupInfo[]>('list_backups')
export const restoreBackup = (path: string) => call<void>('restore_backup', { path })

/* ---- logs ---- */
export const startLogs = () => call<void>('start_logs')
export const stopLogs = () => call<void>('stop_logs')

/* ---- app ---- */
export const openExternal = (url: string) => call<void>('open_external', { url })
export const minimizeToTray = () => call<void>('minimize_to_tray')
export const quitApp = () => call<void>('quit_app')

export type DeployEventName =
  | 'deploy://log'
  | 'deploy://log-error'
  | 'deploy://task-log'
  | 'deploy://minimized'
  | 'deploy://stopped'

export async function onDeployEvent<T>(
  event: DeployEventName,
  handler: (payload: T) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {}
  return listen<T>(event, (message) => handler(message.payload))
}
