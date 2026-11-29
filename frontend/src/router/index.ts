import { createRouter, createWebHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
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
          component: () => import('@/views/HomeView.vue'),
        },
        {
          path: 'problems',
          name: 'problems',
          component: () => import('@/views/ProblemListView.vue'),
        },
        {
          path: 'problems/:id',
          name: 'problem-detail',
          component: () => import('@/views/ProblemDetailView.vue'),
        },
        {
          path: 'lists',
          name: 'problem-lists',
          component: () => import('@/views/ProblemListsView.vue'),
        },
        {
          path: 'lists/:id',
          name: 'problem-list-detail',
          component: () => import('@/views/ProblemListDetailView.vue'),
        },
        {
          path: 'contests',
          name: 'contests',
          component: () => import('@/views/ContestsView.vue'),
        },
        {
          path: 'contests/:id',
          name: 'contest-detail',
          component: () => import('@/views/ContestDetailView.vue'),
        },
        {
          path: 'contests/:contestId/problems/:label',
          name: 'contest-problem-detail',
          component: () => import('@/views/ProblemDetailView.vue'),
        },
        {
          path: 'status',
          name: 'status',
          component: () => import('@/views/StatusView.vue'),
        },
        {
          path: 'submissions/:id',
          name: 'submission-detail',
          component: () => import('@/views/SubmissionDetailView.vue'),
        },
        {
          path: 'profile',
          name: 'profile',
          meta: { requiresAuth: true },
          component: () => import('@/views/UserProfileView.vue'),
        },
        {
          path: 'users/:id',
          name: 'user-profile',
          component: () => import('@/views/UserProfileView.vue'),
        },
        {
          path: 'login',
          name: 'login',
          component: () => import('@/views/LoginView.vue'),
        },
        {
          path: 'register',
          name: 'register',
          component: () => import('@/views/RegisterView.vue'),
        },
        {
          path: 'change-password',
          name: 'change-password',
          meta: { requiresAuth: true },
          component: () => import('@/views/ChangePasswordView.vue'),
        },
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
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminProblemsView.vue'),
        },
        {
          path: 'problems/:id/data',
          name: 'admin-problem-data',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminProblemDataView.vue'),
        },
        {
          path: 'taxonomy',
          name: 'admin-taxonomy',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminTaxonomyView.vue'),
        },
        {
          path: 'problem-lists',
          name: 'admin-problem-lists',
          component: () => import('@/views/admin/AdminProblemListsView.vue'),
        },
        {
          path: 'contests',
          name: 'admin-contests',
          component: () => import('@/views/admin/AdminContestsView.vue'),
        },
        {
          path: 'plagiarism',
          name: 'admin-plagiarism',
          component: () => import('@/views/admin/AdminPlagiarismView.vue'),
        },
        {
          path: 'users',
          name: 'admin-users',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminUsersView.vue'),
        },
        {
          path: 'announcements',
          name: 'admin-announcements',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminAnnouncementsView.vue'),
        },
        {
          path: 'rejudge',
          name: 'admin-rejudge',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminRejudgeView.vue'),
        },
        {
          path: 'judges',
          name: 'admin-judges',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminJudgesView.vue'),
        },
        {
          path: 'languages',
          name: 'admin-languages',
          meta: { requiresAdmin: true },
          component: () => import('@/views/admin/AdminLanguagesView.vue'),
        },
        {
          path: 'settings',
          name: 'admin-settings',
          meta: { requiresAdmin: true },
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

export default router
