import type { AuditLogItem } from '@/api/client'

export interface AuditLogFilters {
  source: string
  category: string
  action: string
  operation: string
  severity: string
  outcome: string
  actorKind: string
  actor: string
  targetType: string
  targetId: string
  q: string
}

export interface AuditLogQueryInput extends AuditLogFilters {
  range: [Date, Date] | null
  page: number
  pageSize: number
}

export interface AuditLogQuery {
  source?: string
  category?: string
  action?: string
  operation?: string
  severity?: string
  outcome?: string
  actor_kind?: string
  actor?: string
  target_type?: string
  target_id?: string
  target_label?: string
  from?: string
  to?: string
  q?: string
  page?: number
  page_size?: number
}

export const EMPTY_AUDIT_FILTERS: AuditLogFilters = {
  source: '',
  category: '',
  action: '',
  operation: '',
  severity: '',
  outcome: '',
  actorKind: '',
  actor: '',
  targetType: '',
  targetId: '',
  q: '',
}

function trimmed(value: string): string | undefined {
  const next = value.trim()
  return next ? next : undefined
}

/** Build an openapi-fetch query object, dropping blank filters and serializing the local date range. */
export function buildAuditQuery(input: AuditLogQueryInput): AuditLogQuery {
  const query: Record<string, string | number | undefined> = {
    source: trimmed(input.source),
    category: trimmed(input.category),
    action: trimmed(input.action),
    operation: trimmed(input.operation),
    severity: trimmed(input.severity),
    outcome: trimmed(input.outcome),
    actor_kind: trimmed(input.actorKind),
    actor: trimmed(input.actor),
    target_type: trimmed(input.targetType),
    target_id: trimmed(input.targetId),
    from: input.range?.[0]?.toISOString(),
    to: input.range?.[1]?.toISOString(),
    q: trimmed(input.q),
    page: input.page,
    page_size: input.pageSize,
  }
  const result: Record<string, string | number> = {}
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== '') result[key] = value
  }
  return result as AuditLogQuery
}

export type TagType = '' | 'success' | 'info' | 'warning' | 'danger'

export const CATEGORY_LABEL_KEYS: Record<string, string> = {
  admin: 'adminAudit.categories.admin',
  auth: 'adminAudit.categories.auth',
  security: 'adminAudit.categories.security',
  system: 'adminAudit.categories.system',
  judge: 'adminAudit.categories.judge',
  desktop: 'adminAudit.categories.desktop',
  other: 'adminAudit.categories.other',
}

export const SOURCE_LABEL_KEYS: Record<string, string> = {
  web: 'adminAudit.sources.web',
  api: 'adminAudit.sources.api',
  judge: 'adminAudit.sources.judge',
  desktop: 'adminAudit.sources.desktop',
  system: 'adminAudit.sources.system',
}

export const SEVERITY_LABEL_KEYS: Record<string, string> = {
  info: 'adminAudit.severities.info',
  warning: 'adminAudit.severities.warning',
  critical: 'adminAudit.severities.critical',
}

export const OUTCOME_LABEL_KEYS: Record<string, string> = {
  success: 'adminAudit.outcomes.success',
  failure: 'adminAudit.outcomes.failure',
  denied: 'adminAudit.outcomes.denied',
}

export const ACTOR_KIND_LABEL_KEYS: Record<string, string> = {
  user: 'adminAudit.actorKinds.user',
  system: 'adminAudit.actorKinds.system',
  judge: 'adminAudit.actorKinds.judge',
  api_token: 'adminAudit.actorKinds.api_token',
  anonymous: 'adminAudit.actorKinds.anonymous',
}

export const ROLE_LABEL_KEYS: Record<string, string> = {
  user: 'adminAudit.roles.user',
  teacher: 'adminAudit.roles.teacher',
  admin: 'adminAudit.roles.admin',
  system: 'adminAudit.roles.system',
  judge: 'adminAudit.roles.judge',
}

export const TARGET_LABEL_KEYS: Record<string, string> = {
  problem: 'adminAudit.targets.problem',
  problem_bank: 'adminAudit.targets.problem_bank',
  tag: 'adminAudit.targets.tag',
  submission: 'adminAudit.targets.submission',
  judge_node: 'adminAudit.targets.judge_node',
  judge_token: 'adminAudit.targets.judge_token',
  language: 'adminAudit.targets.language',
  contest: 'adminAudit.targets.contest',
  user: 'adminAudit.targets.user',
  announcement: 'adminAudit.targets.announcement',
  settings: 'adminAudit.targets.settings',
  points: 'adminAudit.targets.points',
  comment: 'adminAudit.targets.comment',
  sensitive_word: 'adminAudit.targets.sensitive_word',
  discussion_channel: 'adminAudit.targets.discussion_channel',
  audit: 'adminAudit.targets.audit',
  admin: 'adminAudit.targets.admin',
  marker: 'adminAudit.targets.marker',
  email_log: 'adminAudit.targets.email_log',
  plagiarism: 'adminAudit.targets.plagiarism',
  overview: 'adminAudit.targets.overview',
}

export const OPERATION_LABEL_KEYS: Record<string, string> = {
  create: 'adminAudit.operations.create',
  update: 'adminAudit.operations.update',
  delete: 'adminAudit.operations.delete',
  batch_update: 'adminAudit.operations.batch_update',
  import_fps: 'adminAudit.operations.import_fps',
  testdata_upload: 'adminAudit.operations.testdata_upload',
  spj_upload: 'adminAudit.operations.spj_upload',
  rejudge: 'adminAudit.operations.rejudge',
  drain: 'adminAudit.operations.drain',
  disconnect: 'adminAudit.operations.disconnect',
  revoke: 'adminAudit.operations.revoke',
  set_problems: 'adminAudit.operations.set_problems',
  unfreeze: 'adminAudit.operations.unfreeze',
  refreeze: 'adminAudit.operations.refreeze',
  calculate_rating: 'adminAudit.operations.calculate_rating',
  grant_points: 'adminAudit.operations.grant_points',
  participant_upsert: 'adminAudit.operations.participant_upsert',
  participant_delete: 'adminAudit.operations.participant_delete',
  batch_generate: 'adminAudit.operations.batch_generate',
  reset_password: 'adminAudit.operations.reset_password',
  passkeys_clear: 'adminAudit.operations.passkeys_clear',
  passkey_delete: 'adminAudit.operations.passkey_delete',
  config_update: 'adminAudit.operations.config_update',
  adjust: 'adminAudit.operations.adjust',
  clawback_problem: 'adminAudit.operations.clawback_problem',
  clawback_contest: 'adminAudit.operations.clawback_contest',
  backfill: 'adminAudit.operations.backfill',
  moderate: 'adminAudit.operations.moderate',
  batch_moderate: 'adminAudit.operations.batch_moderate',
  batch_delete: 'adminAudit.operations.batch_delete',
  mute_user: 'adminAudit.operations.mute_user',
  unmute_user: 'adminAudit.operations.unmute_user',
  add: 'adminAudit.operations.add',
  export: 'adminAudit.operations.export',
  prune: 'adminAudit.operations.prune',
  login: 'adminAudit.operations.login',
  logout: 'adminAudit.operations.logout',
  register: 'adminAudit.operations.register',
  password_change: 'adminAudit.operations.password_change',
  password_reset: 'adminAudit.operations.password_reset',
  email_verify: 'adminAudit.operations.email_verify',
  passkey_login: 'adminAudit.operations.passkey_login',
  passkey_register: 'adminAudit.operations.passkey_register',
  device_approve: 'adminAudit.operations.device_approve',
  read: 'adminAudit.operations.read',
  mutate: 'adminAudit.operations.mutate',
  upsert: 'adminAudit.operations.upsert',
  system_event: 'adminAudit.operations.system_event',
  job_failed: 'adminAudit.operations.job_failed',
}

export const ACTION_LABEL_OVERRIDES: Record<string, string> = {
  admin_mutation: 'adminAudit.actions.adminMutation',
}

type Translate = (key: string) => string

export function labelFromMap(map: Record<string, string>, value: string, t: Translate): string {
  const key = map[value]
  return key ? t(key) : value
}

export function actionLabel(
  row: Pick<AuditLogItem, 'action' | 'operation' | 'target_type'>,
  t: Translate,
): string {
  const override = ACTION_LABEL_OVERRIDES[row.action]
  if (override) return t(override)
  const targetKey = TARGET_LABEL_KEYS[row.target_type]
  const operationKey = OPERATION_LABEL_KEYS[row.operation]
  if (targetKey && operationKey) return `${t(targetKey)} · ${t(operationKey)}`
  if (targetKey) return t(targetKey)
  if (operationKey) return t(operationKey)
  return row.action || row.operation
}

export function targetTypeLabel(value: string, t: Translate): string {
  return labelFromMap(TARGET_LABEL_KEYS, value, t)
}

export function operationLabel(value: string, t: Translate): string {
  return labelFromMap(OPERATION_LABEL_KEYS, value, t)
}

export function targetLabel(
  row: Pick<AuditLogItem, 'target_type' | 'target_id' | 'target_label'>,
  t: Translate,
): string {
  const type = targetTypeLabel(row.target_type, t)
  const parts = [type]
  if (row.target_id) parts.push(`#${row.target_id}`)
  if (row.target_label) parts.push(row.target_label)
  return parts.filter(Boolean).join(' · ')
}

export function categoryLabel(value: string, t: Translate): string {
  return labelFromMap(CATEGORY_LABEL_KEYS, value, t)
}

export function sourceLabel(value: string, t: Translate): string {
  return labelFromMap(SOURCE_LABEL_KEYS, value, t)
}

export function severityLabel(value: string, t: Translate): string {
  return labelFromMap(SEVERITY_LABEL_KEYS, value, t)
}

export function outcomeLabel(value: string, t: Translate): string {
  return labelFromMap(OUTCOME_LABEL_KEYS, value, t)
}

export function actorKindLabel(value: string, t: Translate): string {
  return labelFromMap(ACTOR_KIND_LABEL_KEYS, value, t)
}

export function roleLabel(value: string, t: Translate): string {
  return labelFromMap(ROLE_LABEL_KEYS, value, t)
}

export function severityTagType(value: string): TagType {
  if (value === 'critical') return 'danger'
  if (value === 'warning') return 'warning'
  return 'info'
}

export function outcomeTagType(value: string): TagType {
  if (value === 'success') return 'success'
  if (value === 'denied') return 'warning'
  if (value === 'failure') return 'danger'
  return 'info'
}
