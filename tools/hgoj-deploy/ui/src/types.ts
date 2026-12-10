/** Mirrors hgoj_deploy_core::models (serde camelCase). */

export type Role = 'server' | 'judge'
export type ImageMode = 'build' | 'release'
export type CheckLevel = 'ok' | 'warn' | 'error'

export interface EnvironmentCheck {
  id: string
  label: string
  level: CheckLevel
  detail: string
}

export interface AdminConfig {
  username: string
  email: string
  remember: boolean
}

export interface ServerConfig {
  bindAddr: string
  autoLocalJudge: boolean
  localJudgeConcurrency: number
}

export interface JudgeConfig {
  name: string
  serverUrl: string
  instances: number
  concurrency: number
  autoReconnect: boolean
}

export interface LocalJudge {
  id: string
  name: string
  concurrency: number
  instances: number
  tokenRef: string
  containerName: string
}

export interface RemoteJudge {
  id: string
  name: string
  host: string
  concurrency: number
  status: string
  version: string
  nodeId: string
  tokenId: number | null
}

export interface CustomImages {
  api?: string | null
  judge?: string | null
  web?: string | null
}

export interface DeployConfig {
  version: number
  role: Role
  port: number
  dataDir: string
  hgojDir: string | null
  imageMode: ImageMode
  imageTag: string
  imagePlatform: string | null
  customImages: CustomImages
  serverUrl: string
  admin: AdminConfig
  server: ServerConfig
  judge: JudgeConfig
  localJudges: LocalJudge[]
  remoteJudges: RemoteJudge[]
  wizardCompleted: boolean
}

export interface ConfigView {
  config: DeployConfig
  adminPasswordSet: boolean
  localTokenIds: string[]
}

export interface DockerStatus {
  available: boolean
  daemonRunning: boolean
  version: string
  composeVersion: string
}

export interface ServiceStatus {
  service: string
  state: string
  health: string
  image: string
  ports: string
}

export interface StackStatus {
  running: boolean
  services: ServiceStatus[]
  uptimeSecs: number
}

export interface LocalJudgeView {
  id: string
  name: string
  status: string
  concurrency: number
  instances: number
  containerName: string
  version: string
}

export interface DeployStatus {
  docker: DockerStatus
  stack: StackStatus
  localJudges: LocalJudgeView[]
  adminLoggedIn: boolean
  serverUrl: string
  lanUrl: string
  role: Role
}

export interface HgojVersion {
  tag: string
  name: string
  publishedAt: string | null
  prerelease: boolean
  source: string
  notesUrl: string | null
  apiImage: string
  judgeImage: string
  webImage: string
}

export interface VersionCatalog {
  versions: HgojVersion[]
  source: string
  fetchedAt: string
  warning: string | null
}

export interface DeviceLoginStart {
  deviceCode: string
  userCode: string
  verificationPath: string
  expiresIn: number
  interval: number
}

export interface BrowserLoginPoll {
  status: 'pending' | 'approved'
  username?: string | null
}

export interface PortCheck {
  port: number
  available: boolean
  currentStack: boolean
  reason: string
}

export interface VersionSelection {
  tag: string
  sourceDir: string | null
  imageMode: ImageMode
}

export interface FirstRunInput {
  role: Role
  port: number
  dataDir: string
  adminUsername: string
  adminEmail: string
  adminPassword: string
  autoLocalJudge: boolean
  localConcurrency: number
  judgeServerUrl: string
  judgeToken: string
  judgeName: string
  judgeConcurrency: number
  version?: string
  customImages?: CustomImages
  imagePlatform?: string | null
}

export interface AddJudgeInput {
  location: 'local' | 'remote'
  name: string
  address: string
  token: string
  concurrency: number
}

export interface AccessInfo {
  name: string
  address: string
  token: string
}

export interface AddJudgeResult {
  location: 'local' | 'remote'
  id: string
  access?: AccessInfo | null
}

export interface AdminLoginResult {
  username: string
}

export interface BackupInfo {
  name: string
  path: string
  size: number
  createdAt: string
}

export interface JudgeTokenInfo {
  id: number
  name: string
  tokenPrefix: string
  isActive: boolean
  lastUsedAt: string | null
  createdAt: string
}

export interface CreatedToken {
  token: JudgeTokenInfo
  rawToken: string
}

export interface JudgeNodeInfo {
  nodeId: string
  displayName: string
  hostname: string
  ip: string
  version: string
  status: string
  adminDraining: boolean
  maxConcurrency: number
  activeJobs: number
  lastHeartbeatAt: string | null
}

export interface JudgeOverview {
  nodesOnline: number
  nodesDraining: number
  nodesOffline: number
  totalConcurrency: number
  activeSlots: number
  nodes: JudgeNodeInfo[]
  generatedAt: string
}
