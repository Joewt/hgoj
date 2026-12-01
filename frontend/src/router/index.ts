import { createRouter, createWebHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { refreshDocumentTitle, setTitleKey } from '@/i18n/title'
import PublicLayout from '@/layouts/PublicLayout.vue'
import AdminLayout from '@/layouts/AdminLayout.vue'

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
          name: 'profile',
          meta: { requiresAuth: true, titleKey: 'nav.profile' },
          component: () => import('@/views/UserProfileView.vue'),
        },
        {
          path: 'users/:id',
          name: 'user-profile',
          meta: { titleKey: 'nav.userProfile' },
          component: () => import('@/views/UserProfileView.vue'),
        },
        {
          path: 'login',
          name: 'login',
          meta: { titleKey: 'nav.login' },
          component: () => import('@/views/LoginView.vue'),
        },
        {
          path: 'register',
          name: 'register',
          meta: { titleKey: 'nav.register' },
          component: () => import('@/views/RegisterView.vue'),
        },
        {
          path: 'change-password',
          name: 'change-password',
          meta: { requiresAuth: true, titleKey: 'nav.changePassword' },
          component: () => import('@/views/ChangePasswordView.vue'),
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
        { path: '', redirect: '/admin/contests' },
        {
          path: 'problems',
          name: 'admin-problems',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.problems' },
          component: () => import('@/views/admin/AdminProblemsView.vue'),
        },
        {
          path: 'problems/:id/data',
          name: 'admin-problem-data',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.problems' },
          component: () => import('@/views/admin/AdminProblemDataView.vue'),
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
          path: 'settings',
          name: 'admin-settings',
          meta: { requiresAdmin: true, titleKey: 'admin.menu.settings' },
          component: () => import('@/views/admin/AdminSettingsView.vue'),
        },
      ],
    },
  ],
})

router.beforeEach(async (to) => {
  const auth = useAuthStore()
  if (!auth.initialized) {
    await auth.fetchMe()
  }

  if (
    auth.user?.must_change_password &&
    to.path !== '/change-password' &&
    to.path !== '/login'
  ) {
    return '/change-password'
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
  setTitleKey(typeof to.meta.titleKey === 'string' ? to.meta.titleKey : undefined)
  refreshDocumentTitle()
})

export default router