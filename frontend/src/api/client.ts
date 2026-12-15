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
export type ProblemSample = Schemas['ProblemSample']
export type ActiveSessionItem = Schemas['ActiveSessionItem']
export type NotificationRow = Schemas['NotificationRow']
export type SolutionConfig = Schemas['SolutionConfig']
export type PublicSolutionConfig = Schemas['PublicSolutionConfig']
export type SolutionSort = Schemas['SolutionSort']
export type SolutionEligibility = Schemas['SolutionEligibility']
export type SolutionEligibilityReason = Schemas['SolutionEligibilityReason']
export type SolutionModerationAction = Schemas['SolutionModerationAction']
export type SolutionAuthorView = Schemas['SolutionAuthorView']
export type SolutionSummaryView = Schemas['SolutionSummaryView']
export type SolutionTipItem = Schemas['SolutionTipItem']
export type SolutionDetailView = Schemas['SolutionDetailView']
export type MySolutionItem = Schemas['MySolutionItem']
export type AdminSolutionItem = Schemas['AdminSolutionItem']
export type AdminSolutionDetail = Schemas['AdminSolutionDetail']
export type AdminSolutionSummary = Schemas['AdminSolutionSummary']
export type TipSolutionResult = Schemas['TipSolutionResult']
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
export type SubtaskResult = Schemas['SubtaskResult']
export type ClarificationRow = Schemas['ClarificationRow']
export type VirtualRoundRow = Schemas['VirtualRoundRow']
export type ClassRow = Schemas['ClassRow']
export type ClassMemberRow = Schemas['ClassMemberRow']
export type ClassCoTeacherRow = Schemas['ClassCoTeacherRow']
export type ClassInviteLinkRow = Schemas['ClassInviteLinkRow']
export type HomeworkRow = Schemas['HomeworkRow']
export type HomeworkProblemRow = Schemas['HomeworkProblemRow']
export type HomeworkMatrixResponse = Schemas['HomeworkMatrixResponse']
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
export type CommentFeedItem = Schemas['CommentFeedItem']
export type CommentFeedScope = Schemas['CommentFeedScope']
export type CommentFeedSort = Schemas['CommentFeedSort']
export type CommentEligibility = Schemas['CommentEligibility']
export type CommentEligibilityReason = Schemas['CommentEligibilityReason']
export type DiscussionChannelItem = Schemas['DiscussionChannelItem']
export type DiscussionChannelListResponse = Schemas['DiscussionChannelListResponse']
export type MyCommentItem = Schemas['MyCommentItem']
export type MyCommentsResponse = Schemas['MyCommentsResponse']
export type MyCommentSummary = Schemas['MyCommentSummary']
export type MyCommentStatusFilter = Schemas['MyCommentStatusFilter']
export type ReceivedReplyItem = Schemas['ReceivedReplyItem']
export type AdminCommentDetail = Schemas['AdminCommentDetail']
export type AdminCommentSummary = Schemas['AdminCommentSummary']
export type AdminCommentSort = Schemas['AdminCommentSort']
export type BatchModerateRequest = Schemas['BatchModerateCommentsRequest']
export type BatchModerateResponse = Schemas['BatchModerateResponse']
export type CreateDiscussionChannelInput = Schemas['CreateDiscussionChannelInput']
export type UpdateDiscussionChannelInput = Schemas['UpdateDiscussionChannelInput']
export type AnnouncementRow = Schemas['AnnouncementRow']
export type AdminUserItem = Schemas['AdminUserItem']
export type AdminUserDetail = Schemas['AdminUserDetail']
export type AdminOverviewResponse = Schemas['AdminOverviewResponse']
export type AdminUserMetrics = Schemas['AdminUserMetrics']
export type AdminPointsMetrics = Schemas['AdminPointsMetrics']
export type AdminContentMetrics = Schemas['AdminContentMetrics']
export type AdminJudgingMetrics = Schemas['AdminJudgingMetrics']
export type AdminLevelBucket = Schemas['AdminLevelBucket']
export type AdminTrendPoint = Schemas['AdminTrendPoint']
export type AdminRecentUser = Schemas['AdminRecentUser']
export type AdminSiteSettings = Schemas['AdminSiteSettings']
export type PasskeyItem = Schemas['PasskeyItem']
export type StatsOverview = Schemas['StatsOverview']
export type DailySubmissionStat = Schemas['DailySubmissionStat']
export type HomeStatsResponse = Schemas['HomeStatsResponse']
export type HomeContestSpotlight = Schemas['HomeContestSpotlight']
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
export type AuditFacetItem = Schemas['AuditFacetItem']
export type AuditLogFacets = Schemas['AuditLogFacets']
export type AuditRetentionView = Schemas['AuditRetentionView']
export type AuditLogFacetsResponse = Schemas['AuditLogFacetsResponse']
export type AuditLogItem = Omit<Schemas['AuditLogItem'], 'details'> & {
  details: Record<string, unknown>
}

let csrfTokenGetter: () => string = () => ''
let onUnauthorizedHandler: () => void = () => {}
let onSessionStaleHandler: () => void = () => {}

export function configureApiClient(opts: {
  getCsrfToken: () => string
  onUnauthorized?: () => void
  /** 会话/CSRF 失效时触发：用于静默重建匿名会话，避免用户被迫手动刷新页面。 */
  onSessionStale?: () => void
}) {
  csrfTokenGetter = opts.getCsrfToken
  if (opts.onUnauthorized) {
    onUnauthorizedHandler = opts.onUnauthorized
  }
  if (opts.onSessionStale) {
    onSessionStaleHandler = opts.onSessionStale
  }
}

/** 需要重建会话的错误码（会话被删除、CSRF 令牌与服务器不一致）。 */
const SESSION_STALE_CODES = new Set(['csrf_invalid', 'unauthorized'])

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
      return response
    }
    if (response.status === 400 || response.status === 403) {
      // 仅当错误码表明会话/CSRF 失效时才重建会话（重置密码、多端退出等场景）
      let code = ''
      try {
        const body = (await response.clone().json()) as { error?: { code?: string } }
        code = body?.error?.code ?? ''
      } catch {
        code = ''
      }
      if (SESSION_STALE_CODES.has(code)) {
        onSessionStaleHandler()
      }
    }
    return response
  },
}

/**
 * 生成带超时的 AbortSignal。
 *
 * 弱网或后端不可达时 `fetch` 可能长时间挂起，若阻塞路由守卫会导致整页白屏，
 * 因此认证引导请求必须设置上限。
 */
export function createTimeoutSignal(timeoutMs: number): AbortSignal | undefined {
  if (typeof AbortSignal === 'undefined') return undefined
  if (typeof AbortSignal.timeout === 'function') return AbortSignal.timeout(timeoutMs)
  const controller = new AbortController()
  setTimeout(() => controller.abort(), timeoutMs)
  return controller.signal
}

/** 是否为 CSRF / 会话失效错误（可安全重试一次）。 */
export function isCsrfError(err: unknown): boolean {
  if (!err || typeof err !== 'object') return false
  const e = err as { error?: { code?: string } }
  return e.error?.code === 'csrf_invalid'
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
