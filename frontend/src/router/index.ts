import { createRouter, createWebHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { refreshDocumentTitle, setTitleKey } from '@/i18n/title'
import PublicLayout from '@/layouts/PublicLayout.vue'
import AdminLayout from '@/layouts/AdminLayout.vue'
import { FORCE_PASSWORD_PATH } from '@/views/profile/menu'
import { autoReloadOnce, clearFatalError, isChunkLoadError, markFatalError } from '@/utils/appFatal'
import { finishNavigation, startNavigation } from '@/utils/navigationProgress'
import { isDesktop } from '@/utils/desktop'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: '/',
      component: PublicLayout,
      children: [
        {
          path: '',
          name: 'home',
          meta: { titleKey: 'nav.home' },
          component: () => import('@/views/HomeView.vue'),
        },
        {
          path: 'problems',
          name: 'problems',
          meta: { titleKey: 'nav.problems' },
          component: () => import('@/views/problems/ProblemListView.vue'),
        },
        {
          path: 'problems/:id',
          name: 'problem-detail',
          meta: { titleKey: 'nav.problemDetail' },
          component: () => import('@/views/problem-detail/ProblemDetailView.vue'),
        },
        {
          path: 'lists',
          name: 'problem-lists',
          meta: { titleKey: 'nav.lists' },
          component: () => import('@/views/ProblemListsView.vue'),
        },
        {
          path: 'lists/:id',
          name: 'problem-list-detail',
          meta: { titleKey: 'nav.listDetail' },
          component: () => import('@/views/ProblemListDetailView.vue'),
        },
        {
          path: 'classes',
          name: 'classes',
          meta: { requiresAuth: true, titleKey: 'nav.classes' },
          component: () => import('@/views/ClassesView.vue'),
        },
        {
          path: 'classes/join/:token',
          name: 'class-join-token',
          meta: { requiresAuth: true, titleKey: 'nav.classes' },
          component: () => import('@/views/ClassesView.vue'),
        },
        {
          path: 'classes/:id',
          name: 'class-detail',
          meta: { requiresAuth: true, titleKey: 'nav.classes' },
          component: () => import('@/views/ClassDetailView.vue'),
        },
        {
          path: 'contests',
          name: 'contests',
          meta: { titleKey: 'nav.contests' },
          component: () => import('@/views/ContestsView.vue'),
        },
        {
          path: 'contests/:id',
          name: 'contest-detail',
          meta: { titleKey: 'nav.contestDetail' },
          component: () => import('@/views/ContestDetailView.vue'),
        },
        {
          path: 'contests/:contestId/problems/:label',
          name: 'contest-problem-detail',
          meta: { titleKey: 'nav.problemDetail' },
          component: () => import('@/views/problem-detail/ProblemDetailView.vue'),
        },
        {
          path: 'discussions',
          name: 'discussions',
          meta: { titleKey: 'nav.discussions' },
          component: () => import('@/views/discussions/DiscussionsView.vue'),
        },
        {
          path: 'ranklist',
          name: 'ranklist',
          meta: { titleKey: 'nav.ranklist' },
          component: () => import('@/views/RanklistView.vue'),
        },
        {
          path: 'status',
          name: 'status',
          meta: { titleKey: 'nav.status' },
          component: () => import('@/views/StatusView.vue'),
        },
        {
          path: 'submissions/:id',
          name: 'submission-detail',
          meta: { titleKey: 'nav.submissionDetail' },
          component: () => import('@/views/SubmissionDetailView.vue'),
        },
        {
          path: 'profile',
          meta: { requiresAuth: true, titleKey: 'nav.profile' },
          component: () => import('@/views/profile/ProfileLayout.vue'),
          children: [
            { path: '', name: 'profile', redirect: { name: 'profile-overview' } },
            {
              path: 'overview',
              name: 'profile-overview',
              meta: { titleKey: 'profile.menu.overview' },
              component: () => import('@/views/profile/sections/OverviewSection.vue'),
            },
            {
              path: 'submissions',
              name: 'profile-submissions',
              meta: { titleKey: 'profile.menu.submissions' },
              component: () => import('@/views/profile/sections/SubmissionsSection.vue'),
            },
            {
              path: 'lists',
              name: 'profile-lists',
              meta: { titleKey: 'profile.menu.lists' },
              component: () => import('@/views/profile/sections/ListsSection.vue'),
            },
            {
              path: 'points',
              name: 'profile-points',
              meta: { titleKey: 'profile.menu.points' },
              component: () => import('@/views/profile/sections/PointsSection.vue'),
            },
            {
              path: 'notifications',
              name: 'profile-notifications',
              meta: { titleKey: 'profile.menu.notifications' },
              component: () => import('@/views/profile/sections/NotificationsSection.vue'),
            },
            {
              path: 'solutions',
              name: 'profile-solutions',
              meta: { titleKey: 'profile.menu.solutions' },
              component: () => import('@/views/profile/sections/SolutionsSection.vue'),
            },
            {
              path: 'comments',
              name: 'profile-comments',
              meta: { titleKey: 'profile.menu.comments' },
              component: () => import('@/views/profile/sections/CommentsSection.vue'),
            },
            {
              path: 'settings',
              name: 'profile-settings',
              meta: { titleKey: 'profile.menu.settings' },
              component: () => import('@/views/profile/sections/SettingsSection.vue'),
            },
            {
              path: 'appearance',
              name: 'profile-appearance',
              meta: { titleKey: 'profile.menu.appearance' },
              component: () => import('@/views/profile/sections/AppearanceSection.vue'),
            },
            {
              path: 'security',
              name: 'profile-security',
              meta: { titleKey: 'profile.menu.security' },
              component: () => import('@/views/profile/sections/SecuritySection.vue'),
            },
          ],
        },
        {
          path: 'users/:id',
          name: 'user-profile',
          meta: { titleKey: 'nav.userProfile' },
          component: () => import('@/views/user-home/UserHomeView.vue'),
        },
        {
          path: 'login',
          name: 'login',
          meta: { titleKey: 'nav.login' },
          component: () => import('@/views/LoginView.vue'),
        },
        {
          path: 'device-auth',
          name: 'device-auth',
          meta: { titleKey: 'nav.deviceAuth' },
          component: () => import('@/views/DeviceAuthView.vue'),
        },
        {
          path: 'register',
          name: 'register',
          meta: { titleKey: 'nav.register' },
          component: () => import('@/views/RegisterView.vue'),
        },
        {
          path: 'forgot-password',
          name: 'forgot-password',
          meta: { titleKey: 'nav.forgotPassword' },
          component: () => import('@/views/ForgotPasswordView.vue'),
        },
        {
          path: 'change-password',
          name: 'change-password',
          redirect: FORCE_PASSWORD_PATH,
        },
        ...(import.meta.env.DEV
          ? [
              {
                path: '__ui',
                name: 'dev-ui-gallery',
                component: () => import('@/views/UiGalleryView.vue'),
              },
            ]
          : []),
      ],
    },
    {
      path: '/admin',
      component: AdminLayout,
      meta: { requiresTeacherOrAdmin: true },
      children: [
        {
          path: '',
          name: 'admin-dashboard',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.dashboard' },
          component: () => import('@/views/admin/AdminDashboardView.vue'),
        },
        {
          path: 'problems',
          name: 'admin-problems',
          meta: { requiresTeacherOrAdmin: true, titleKey: 'admin.menu.problems' },
          component: () => import('@/views/admin/AdminProblemsView.vue'),
        },
        {
          path: 'problems/:id/data',
          name: 'admin-problem-data',
          meta: { requiresTeacherOrAdmin: true, titleKey: 'admin.menu.problems' },
          component: () => import('@/views/admin/AdminProblemDataView.vue'),
        },
        {
          path: 'classes',
          name: 'admin-classes',
          meta: { requiresTeacherOrAdmin: true, titleKey: 'admin.menu.classes' },
          component: () => import('@/views/admin/AdminClassesView.vue'),
        },
        {
          path: 'classes/:id',
          name: 'admin-class-detail',
          meta: { requiresTeacherOrAdmin: true, titleKey: 'admin.menu.classes' },
          component: () => import('@/views/admin/AdminClassDetailView.vue'),
        },
        {
          path: 'taxonomy',
          name: 'admin-taxonomy',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.taxonomy' },
          component: () => import('@/views/admin/AdminTaxonomyView.vue'),
        },
        {
          path: 'problem-lists',
          name: 'admin-problem-lists',
          meta: { titleKey: 'admin.menu.problemLists' },
          component: () => import('@/views/admin/AdminProblemListsView.vue'),
        },
        {
          path: 'contests',
          name: 'admin-contests',
          meta: { titleKey: 'admin.menu.contests' },
          component: () => import('@/views/admin/AdminContestsView.vue'),
        },
        {
          path: 'plagiarism',
          name: 'admin-plagiarism',
          meta: { titleKey: 'admin.menu.plagiarism' },
          component: () => import('@/views/admin/AdminPlagiarismView.vue'),
        },
        {
          path: 'users',
          name: 'admin-users',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.users' },
          component: () => import('@/views/admin/AdminUsersView.vue'),
        },
        {
          path: 'users/:id',
          name: 'admin-user-detail',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.userDetail' },
          component: () => import('@/views/admin/AdminUserDetailView.vue'),
        },
        {
          path: 'points',
          name: 'admin-points',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.points' },
          component: () => import('@/views/admin/AdminPointsView.vue'),
        },
        {
          path: 'comments',
          name: 'admin-comments',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.comments' },
          component: () => import('@/views/admin/AdminCommentsView.vue'),
        },
        {
          path: 'solutions',
          name: 'admin-solutions',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.solutions' },
          component: () => import('@/views/admin/AdminSolutionsView.vue'),
        },
        {
          path: 'announcements',
          name: 'admin-announcements',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.announcements' },
          component: () => import('@/views/admin/AdminAnnouncementsView.vue'),
        },
        {
          path: 'rejudge',
          name: 'admin-rejudge',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.rejudge' },
          component: () => import('@/views/admin/AdminRejudgeView.vue'),
        },
        {
          path: 'judges',
          name: 'admin-judges',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.judges' },
          component: () => import('@/views/admin/AdminJudgesView.vue'),
        },
        {
          path: 'languages',
          name: 'admin-languages',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.languages' },
          component: () => import('@/views/admin/AdminLanguagesView.vue'),
        },
        {
          path: 'audit-logs',
          name: 'admin-audit-logs',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.auditLogs' },
          component: () => import('@/views/admin/AdminAuditLogsView.vue'),
        },
        {
          path: 'assets',
          name: 'admin-assets',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.assets' },
          component: () => import('@/views/admin/AdminAssetsView.vue'),
        },
        {
          path: 'avatars',
          name: 'admin-avatars',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.avatars' },
          component: () => import('@/views/admin/AdminAvatarsView.vue'),
        },
        {
          path: 'settings',
          name: 'admin-settings',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.settings' },
          component: () => import('@/views/admin/AdminSettingsView.vue'),
        },
      ],
    },
    {
      path: '/workbench/problem/:problemId',
      name: 'workbench-problem',
      meta: { desktopOnly: true, titleKey: 'nav.workbench' },
      component: () => import('@/views/workbench/WorkbenchView.vue'),
    },
    {
      path: '/workbench/contest/:contestId/:label',
      name: 'workbench-contest-problem',
      meta: { desktopOnly: true, titleKey: 'nav.workbench' },
      component: () => import('@/views/workbench/WorkbenchView.vue'),
    },
  ],
})

router.beforeEach(async (to) => {
  startNavigation()
  if (to.meta.desktopOnly && !isDesktop()) {
    if (to.name === 'workbench-contest-problem' && to.params.contestId && to.params.label) {
      return `/contests/${to.params.contestId}/problems/${to.params.label}`
    }
    if (to.name === 'workbench-problem' && to.params.problemId) {
      return `/problems/${to.params.problemId}`
    }
    return '/problems'
  }
  const auth = useAuthStore()
  if (!auth.initialized) {
    // fetchMe 内部已做超时与异常兜底：认证引导失败也必须放行导航，
    // 否则整站会停在白屏（旧实现会因网络异常直接中断首次导航）。
    await auth.fetchMe()
  }

  if (auth.user?.must_change_password && to.path !== FORCE_PASSWORD_PATH && to.path !== '/login') {
    return FORCE_PASSWORD_PATH
  }

  if (to.meta.requiresAdmin) {
    if (!auth.isLoggedIn) {
      return { path: '/login', query: { redirect: to.fullPath } }
    }
    if (!auth.isAdmin) {
      return auth.isTeacherOrAdmin ? '/admin/contests' : '/'
    }
  } else if (to.meta.requiresTeacherOrAdmin) {
    if (!auth.isLoggedIn) {
      return { path: '/login', query: { redirect: to.fullPath } }
    }
    if (!auth.isTeacherOrAdmin) {
      return '/'
    }
  } else if (to.meta.requiresAuth && !auth.isLoggedIn) {
    return { path: '/login', query: { redirect: to.fullPath } }
  }
})

router.afterEach((to) => {
  finishNavigation()
  clearFatalError()
  // Nested routes (e.g. /profile/points) render "Child - Parent - Site"
  const keys = to.matched
    .map((r) => r.meta.titleKey)
    .filter((k): k is string => typeof k === 'string')
  const own = typeof to.meta.titleKey === 'string' ? to.meta.titleKey : undefined
  const parent = keys.length > 1 && keys[keys.length - 2] !== own ? keys[keys.length - 2] : undefined
  setTitleKey(own, parent)
  refreshDocumentTitle()
})

/**
 * 导航失败兜底。
 *
 * 页面组件均为懒加载，发布后旧 chunk 被删除（或弱网下 import 失败）时，
 * 导航会整体失败、router-view 为空 —— 表现为「白屏且没有任何提示」。
 * 这里先尝试整页重载拉取最新资源（60 秒内只自动重载一次），失败则展示错误兜底页。
 */
router.onError((error, to) => {
  finishNavigation()
  if (isChunkLoadError(error) && autoReloadOnce()) {
    return
  }
  console.error('[hgoj] route navigation failed', to?.fullPath, error)
  markFatalError()
})

export default router