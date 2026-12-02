import createClient, { type Middleware } from 'openapi-fetch'
import type { paths, components } from './schema'
import { i18n } from '@/i18n'

export type Schemas = components['schemas']
export type CaptchaProvider = Schemas['CaptchaProvider']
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
export type ContestRuleConfig = Schemas['ContestRuleConfig']
export type ScoringRule = Schemas['ScoringRule']
export type MedalKind = Schemas['MedalKind']
export type MedalCutoffs = Schemas['MedalCutoffs']
export type ContestParticipantRow = Schemas['ContestParticipantRow']
export type ScoreboardProblemCell = Schemas['ScoreboardProblemCell']
export type ScoreboardRow = Schemas['ScoreboardRow']
export type ScoreboardProblemStat = Schemas['ScoreboardProblemStat']
export type ScoreboardResponse = Schemas['ScoreboardResponse']
export type PracticeRankScope = Schemas['PracticeRankScope']
export type PracticeRankSort = Schemas['PracticeRankSort']
export type PracticeRanklistItem = Schemas['PracticeRanklistItem']
export type PracticeRanklistResponse = Schemas['PracticeRanklistResponse']
export type RatingRanklistItem = Schemas['RatingRanklistItem']
export type RatingRanklistResponse = Schemas['RatingRanklistResponse']
export type UserRatingHistoryItem = Schemas['UserRatingHistoryItem']
export type UserActivityResponse = Schemas['UserActivityResponse']
export type UserLanguageStat = Schemas['UserLanguageStat']
export type AvatarProvider = Schemas['AvatarProvider']
export type CalculateRatingResponse = Schemas['CalculateRatingResponse']
export type PointReason = Schemas['PointReason']
export type PointsConfig = Schemas['PointsConfig']
export type GrowthLevelInfo = Schemas['GrowthLevelInfo']
export type PointsCapabilities = Schemas['PointsCapabilities']
export type AdminAdjustMode = Schemas['AdminAdjustMode']
export type PointLedgerItem = Schemas['PointLedgerItem']
export type AdminPointLedgerItem = Schemas['AdminPointLedgerItem']
export type MyPointsSummaryResponse = Schemas['MyPointsSummaryResponse']
export type GrantContestPointsResponse = Schemas['GrantContestPointsResponse']
export type ClawbackPointsResponse = Schemas['ClawbackPointsResponse']
export type BackfillPointsResponse = Schemas['BackfillPointsResponse']
export type CommentTargetType = Schemas['CommentTargetType']
export type CommentStatus = Schemas['CommentStatus']
export type CommentReportReason = Schemas['CommentReportReason']
export type CommentReportStatus = Schemas['CommentReportStatus']
export type SensitiveWordAction = Schemas['SensitiveWordAction']
export type CommentModerationMode = Schemas['CommentModerationMode']
export type CommentSort = Schemas['CommentSort']
export type CommentConfig = Schemas['CommentConfig']
export type CommentItem = Schemas['CommentItem']
export type CommentListResponse = Schemas['CommentListResponse']
export type CommentReportItem = Schemas['CommentReportItem']
export type AdminCommentItem = Schemas['AdminCommentItem']
export type SensitiveWordRow = Schemas['SensitiveWordRow']
export type MutedUserItem = Schemas['MutedUserItem']
export type ModerateCommentAction = Schemas['ModerateCommentAction']
export type AnnouncementRow = Schemas['AnnouncementRow']
export type AdminUserItem = Schemas['AdminUserItem']
export type AdminSiteSettings = Schemas['AdminSiteSettings']
export type PasskeyItem = Schemas['PasskeyItem']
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

/**
 * 提取后端错误并按当前语言本地化：
 * 先按 `error.code` 查 `errors.codes.<code>`，未命中回退后端原始 message，最后回退 fallbackKey。
 * @param fallbackKey i18n 键（如 `auth.failed`），不再接受中文原文。
 */
export function extractApiError(err: unknown, fallbackKey = 'errors.fallback'): string {
  if (err && typeof err === 'object') {
    const e = err as { error?: { code?: string; message?: string }; message?: string }
    const code = e.error?.code
    if (code) {
      const key = `errors.codes.${code}`
      if (i18n.global.te(key)) return i18n.global.t(key)
    }
    if (e.error?.message) return e.error.message
    if (e.message) return e.message
  }
  return i18n.global.t(fallbackKey)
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
    throw new Error(extractApiError(data, 'errors.uploadFailed'))
  }
  return data as T
}
