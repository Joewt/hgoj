import createClient, { type Middleware } from 'openapi-fetch'
import type { paths, components } from './schema'

export type Schemas = components['schemas']
export type JudgeResult = Schemas['JudgeResult']
export type SubmissionStatus = Schemas['SubmissionStatus']
export type UserInfo = Schemas['UserInfo']
export type ProblemSummary = Schemas['ProblemSummaryRow']
export type ProblemDetail = Schemas['ProblemRow']
export type ProblemBankBrief = Schemas['ProblemBankBrief']
export type ProblemBankRow = Schemas['ProblemBankRow']
export type TagBrief = Schemas['TagBrief']
export type TagRow = Schemas['TagRow']
export type DifficultyProgressItem = Schemas['DifficultyProgressItem']
export type ProblemStatsResponse = Schemas['ProblemStatsResponse']
export type ProblemListKind = Schemas['ProblemListKind']
export type ProblemListVisibility = Schemas['ProblemListVisibility']
export type ProblemListSummary = Schemas['ProblemListSummaryRow']
export type ProblemListItem = Schemas['ProblemListItemRow']
export type ProblemListDetail = Schemas['ProblemListDetail']
export type SubmissionSummary = Schemas['SubmissionSummary']
export type SubmissionDetail = Schemas['SubmissionDetail']
export type SubmissionEvent = Schemas['SubmissionEvent']
export type LanguageRow = Schemas['LanguageRow']
export type JudgeCaseDetail = Schemas['JudgeCaseDetail']
export type TestDataInfo = Schemas['TestDataInfoResponse']
export type SpjUploadResponse = Schemas['SpjUploadResponse']
export type ContestRow = Schemas['ContestRow']
export type ContestProblemRow = Schemas['ContestProblemRow']
export type ScoreboardResponse = Schemas['ScoreboardResponse']
export type AnnouncementRow = Schemas['AnnouncementRow']
export type AdminUserItem = Schemas['AdminUserItem']
export type StatsOverview = Schemas['StatsOverview']
export type DailySubmissionStat = Schemas['DailySubmissionStat']
export type PublicUserProfile = Schemas['PublicUserProfile']
export type CustomRunRow = Schemas['CustomRunRow']
export type CustomRunEvent = Schemas['CustomRunEvent']
export type PlagiarismMatchRow = Schemas['PlagiarismMatchRow']
export type FpsImportResponse = Schemas['FpsImportResponse']
export type BatchGenerateUsersResponse = Schemas['BatchGenerateUsersResponse']
export type GeneratedUserCredential = Schemas['GeneratedUserCredential']
export type JudgeStage = Schemas['JudgeStage']
export type JudgeNodeStatus = Schemas['JudgeNodeStatus']
export type JudgeNodeView = Schemas['JudgeNodeView']
export type JudgeClusterOverview = Schemas['JudgeClusterOverview']
export type JudgeTokenRow = Schemas['JudgeTokenRow']
export type CreatedJudgeTokenResponse = Schemas['CreatedJudgeTokenResponse']

let csrfTokenGetter: () => string = () => ''
let onUnauthorizedHandler: () => void = () => {}

export function configureApiClient(opts: {
  getCsrfToken: () => string
  onUnauthorized?: () => void
}) {
  csrfTokenGetter = opts.getCsrfToken
  if (opts.onUnauthorized) {
    onUnauthorizedHandler = opts.onUnauthorized
  }
}

const csrfAndErrorMiddleware: Middleware = {
  async onRequest({ request }) {
    const method = request.method.toUpperCase()
    if (!['GET', 'HEAD', 'OPTIONS'].includes(method)) {
      const token = csrfTokenGetter()
      if (token) {
        request.headers.set('X-CSRF-Token', token)
      }
    }
    return request
  },
  async onResponse({ response }) {
    if (response.status === 401) {
      onUnauthorizedHandler()
    }
    return response
  },
}

export const api = createClient<paths>({
  baseUrl: '/',
  credentials: 'include',
})

api.use(csrfAndErrorMiddleware)

export function extractApiError(err: unknown, fallback = '请求失败，请稍后重试'): string {
  if (err && typeof err === 'object') {
    const e = err as { error?: { message?: string }; message?: string }
    if (e.error?.message) return e.error.message
    if (e.message) return e.message
  }
  return fallback
}

export async function uploadMultipart<T>(url: string, file: File, fieldName = 'file'): Promise<T> {
  const form = new FormData()
  form.append(fieldName, file)
  const headers: Record<string, string> = {}
  const csrf = csrfTokenGetter()
  if (csrf) {
    headers['X-CSRF-Token'] = csrf
  }
  const resp = await fetch(url, {
    method: 'POST',
    credentials: 'include',
    headers,
    body: form,
  })
  const data = await resp.json().catch(() => ({}))
  if (!resp.ok) {
    throw new Error(extractApiError(data, `上传失败 (${resp.status})`))
  }
  return data as T
}
