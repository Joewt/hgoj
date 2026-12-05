import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import {
  api,
  type AnnouncementRow,
  type CommentFeedItem,
  type DailySubmissionStat,
  type HomeContestSpotlight,
  type PracticeRanklistItem,
  type ProblemListSummary,
  type RatingRanklistItem,
  type StatsOverview,
  type SubmissionSummary,
} from '@/api/client'

export type RankTab = 'practice' | 'rating'
export type ContestPhase = 'running' | 'upcoming' | 'ended'

const RANK_PREVIEW_SIZE = 5
const CLOCK_TICK_MS = 30_000

/** 通过率保留 1 位小数；今日无提交时返回 null。 */
export function todayPassRate(overview: StatsOverview | null): number | null {
  if (!overview || overview.today_submissions <= 0) return null
  return Math.round((overview.today_accepted / overview.today_submissions) * 1000) / 10
}

export function contestPhase(
  contest: HomeContestSpotlight | null,
  now: number,
): ContestPhase | null {
  if (!contest) return null
  const start = new Date(contest.start_at).getTime()
  const end = new Date(contest.end_at).getTime()
  if (now < start) return 'upcoming'
  if (now <= end) return 'running'
  return 'ended'
}

export function contestRemainingMs(contest: HomeContestSpotlight | null, now: number): number {
  if (!contest) return 0
  const target =
    now < new Date(contest.start_at).getTime()
      ? new Date(contest.start_at).getTime()
      : new Date(contest.end_at).getTime()
  return Math.max(0, target - now)
}

export function useHomeDashboard() {
  const homeLoading = ref(true)
  const homeError = ref(false)
  const overview = ref<StatsOverview | null>(null)
  const trend = ref<DailySubmissionStat[]>([])
  const announcements = ref<AnnouncementRow[]>([])
  const spotlight = ref<HomeContestSpotlight | null>(null)
  const recentSubmissions = ref<SubmissionSummary[]>([])
  const featuredLists = ref<ProblemListSummary[]>([])
  /** 全站评论区总开关：false 时首页隐藏「社区热议」卡片。 */
  const commentsEnabled = ref(true)
  /** 首页「社区热议」聚合动态（随 stats/home 一次返回，不额外发请求）。 */
  const recentDiscussions = ref<CommentFeedItem[]>([])

  const rankTab = ref<RankTab>('practice')
  const rankLoading = ref(true)
  const rankError = ref(false)
  const practiceItems = ref<PracticeRanklistItem[]>([])
  const practiceMe = ref<PracticeRanklistItem | null>(null)
  const ratingItems = ref<RatingRanklistItem[]>([])
  const ratingMe = ref<RatingRanklistItem | null>(null)
  const ratingLoading = ref(false)
  const ratingError = ref(false)
  const ratingLoaded = ref(false)

  const now = ref(Date.now())
  let clock: number | null = null

  async function loadHome() {
    homeLoading.value = true
    homeError.value = false
    try {
      const { data, error } = await api.GET('/api/v1/stats/home')
      if (error || !data) {
        homeError.value = true
        return
      }
      overview.value = data.overview
      trend.value = data.trend
      announcements.value = data.announcements
      spotlight.value = data.spotlight ?? null
      recentSubmissions.value = data.recent_submissions
      featuredLists.value = data.featured_lists
      // 旧版后端未返回这两个字段时保持向后兼容：默认开启评论、动态为空。
      commentsEnabled.value = data.comments_enabled ?? true
      recentDiscussions.value = data.recent_discussions ?? []
    } catch {
      homeError.value = true
    } finally {
      homeLoading.value = false
    }
  }

  async function loadPractice() {
    rankLoading.value = true
    rankError.value = false
    try {
      const { data, error } = await api.GET('/api/v1/ranklist/practice', {
        params: {
          query: {
            scope: 'all',
            sort: 'solved',
            page: 1,
            page_size: RANK_PREVIEW_SIZE,
          },
        },
      })
      if (error || !data) {
        rankError.value = true
        return
      }
      practiceItems.value = data.items
      practiceMe.value = data.my_row ?? null
    } catch {
      rankError.value = true
    } finally {
      rankLoading.value = false
    }
  }

  async function loadRating() {
    ratingLoading.value = true
    ratingError.value = false
    try {
      const { data, error } = await api.GET('/api/v1/ranklist/rating', {
        params: { query: { page: 1, page_size: RANK_PREVIEW_SIZE } },
      })
      if (error || !data) {
        ratingError.value = true
        return
      }
      ratingItems.value = data.items
      ratingMe.value = data.my_row ?? null
      ratingLoaded.value = true
    } catch {
      ratingError.value = true
    } finally {
      ratingLoading.value = false
    }
  }

  function setRankTab(tab: RankTab) {
    rankTab.value = tab
    if (tab === 'rating' && !ratingLoaded.value && !ratingLoading.value) {
      void loadRating()
    }
  }

  function reloadRank() {
    if (rankTab.value === 'rating') {
      void loadRating()
    } else {
      void loadPractice()
    }
  }

  const phase = computed(() => contestPhase(spotlight.value, now.value))
  const remainingMs = computed(() => contestRemainingMs(spotlight.value, now.value))
  const passRate = computed(() => todayPassRate(overview.value))

  onMounted(() => {
    void loadHome()
    void loadPractice()
    clock = window.setInterval(() => {
      now.value = Date.now()
    }, CLOCK_TICK_MS)
  })

  onBeforeUnmount(() => {
    if (clock !== null) {
      window.clearInterval(clock)
      clock = null
    }
  })

  return {
    homeLoading,
    homeError,
    overview,
    trend,
    announcements,
    spotlight,
    recentSubmissions,
    featuredLists,
    commentsEnabled,
    recentDiscussions,
    rankTab,
    rankLoading,
    rankError,
    practiceItems,
    practiceMe,
    ratingItems,
    ratingMe,
    ratingLoading,
    ratingError,
    phase,
    remainingMs,
    passRate,
    loadHome,
    loadPractice,
    loadRating,
    setRankTab,
    reloadRank,
  }
}
