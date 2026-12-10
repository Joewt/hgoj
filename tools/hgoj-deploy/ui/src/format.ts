export function pad2(value: number): string {
  return String(value).padStart(2, '0')
}

export function formatClock(date: Date = new Date()): string {
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}:${pad2(date.getSeconds())}`
}

export function formatUptime(totalSeconds: number): string {
  const total = Math.max(0, Math.floor(totalSeconds))
  const hours = Math.floor(total / 3600)
  return `${pad2(hours)}:${pad2(Math.floor((total % 3600) / 60))}:${pad2(total % 60)}`
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const power = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)))
  const value = bytes / 1024 ** power
  return `${value >= 100 || power === 0 ? Math.round(value) : value.toFixed(1)} ${units[power]}`
}

/** admin API timestamps are RFC3339 strings; show a compact local form when parseable. */
export function normalizeVersion(value?: string | null): string {
  return (value ?? '').trim().replace(/^v/i, '')
}

export function versionsEqual(left?: string | null, right?: string | null): boolean {
  const a = normalizeVersion(left)
  const b = normalizeVersion(right)
  return Boolean(a && b && a === b)
}

export function formatTimestamp(value: string | null | undefined): string {
  if (!value) return '—'
  if (!value.includes('T')) return value
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return value
  return `${parsed.getFullYear()}-${pad2(parsed.getMonth() + 1)}-${pad2(parsed.getDate())} ${formatClock(parsed)}`
}

export function formatRelativeHeartbeat(value: string | null | undefined): string {
  if (!value) return '—'
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return value
  const seconds = Math.max(0, Math.floor((Date.now() - parsed.getTime()) / 1000))
  if (seconds < 5) return '刚刚'
  if (seconds < 60) return `${seconds} 秒前`
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes} 分钟前`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours} 小时前`
  return `${Math.floor(hours / 24)} 天前`
}

export function shortPath(path: string, max = 46): string {
  if (!path) return '—'
  if (path.length <= max) return path
  const head = path.slice(0, Math.ceil(max / 2) - 2)
  const tail = path.slice(-Math.floor(max / 2))
  return `${head}…${tail}`
}

export interface ServiceMeta {
  label: string
  icon: string
  desc: string
}

const SERVICE_META: Record<string, ServiceMeta> = {
  web: { label: '比赛网站', icon: 'web', desc: 'nginx + 前端' },
  api: { label: '业务接口', icon: 'api', desc: 'REST / SSE / 判题控制面' },
  postgres: { label: '数据库', icon: 'database', desc: 'PostgreSQL 18' },
  redis: { label: '缓存', icon: 'cache', desc: 'Redis 7' },
}

export function serviceMeta(id: string): ServiceMeta {
  const known = SERVICE_META[id]
  if (known) return known
  if (id.startsWith('judge')) return { label: `判题服务 ${id.replace('judge-', '')}`, icon: 'judge', desc: 'HGOJ judge worker' }
  return { label: id, icon: 'server', desc: '' }
}

export function serviceStateLabel(value: string): string {
  if (!value) return '未知'
  if (['running', 'up', 'healthy'].includes(value)) return '运行中'
  if (value === 'restarting') return '重启中'
  if (value === 'created') return '已创建'
  if (['exited', 'stopped', 'dead', 'removing'].includes(value)) return '已停止'
  return value
}

export function serviceStateDot(value: string): string {
  if (['running', 'up', 'healthy'].includes(value)) return 'ok'
  if (['restarting', 'created'].includes(value)) return 'warn'
  if (['exited', 'stopped', 'dead'].includes(value)) return 'danger'
  return ''
}

export function healthLabel(value: string): string {
  if (!value) return '—'
  if (value === 'healthy') return '通过'
  if (value === 'unhealthy') return '失败'
  if (value === 'starting') return '检查中'
  return value
}

export function truncateMiddle(value: string, max = 28): string {
  if (!value || value.length <= max) return value
  const head = Math.ceil((max - 1) / 2)
  const tail = Math.floor((max - 1) / 2)
  return `${value.slice(0, head)}…${value.slice(-tail)}`
}
