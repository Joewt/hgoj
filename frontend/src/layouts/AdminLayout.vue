<script setup lang="ts">
import { computed, onMounted, ref, watch, type Component } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { api } from '@/api/client'
import {
  Document,
  School,
  Refresh,
  Cpu,
  Monitor,
  Back,
  Trophy,
  User,
  Bell,
  Setting,
  WarnTriangleFilled,
  PriceTag,
  Collection,
  Coin,
  ChatDotRound,
  Notebook,
  Fold,
  Expand,
  Menu,
  DataLine,
  Tickets,
  FolderOpened,
  Avatar,
} from '@element-plus/icons-vue'
import { useAuthStore } from '@/stores/auth'
import BrandLogo from '@/components/BrandLogo.vue'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
import ThemeSwitcher from '@/components/ThemeSwitcher.vue'

const SIDEBAR_STORAGE_KEY = 'hgoj_admin_sidebar'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const collapsed = ref(localStorage.getItem(SIDEBAR_STORAGE_KEY) === 'collapsed')
const mobileDrawerOpen = ref(false)
const pendingAvatarCount = ref(0)

async function refreshPendingAvatarCount() {
  if (!auth.isAdmin) {
    pendingAvatarCount.value = 0
    return
  }
  try {
    const { data } = await api.GET('/api/v1/admin/avatars/pending-count')
    pendingAvatarCount.value = data?.pending_count ?? 0
  } catch {
    // ignore badge fetch errors
  }
}

onMounted(() => {
  void refreshPendingAvatarCount()
})

watch(
  () => route.path,
  () => {
    void refreshPendingAvatarCount()
  },
)

function toggleCollapsed() {
  collapsed.value = !collapsed.value
  try {
    localStorage.setItem(SIDEBAR_STORAGE_KEY, collapsed.value ? 'collapsed' : 'expanded')
  } catch {
    // ignore
  }
}

watch(
  () => route.fullPath,
  () => {
    mobileDrawerOpen.value = false
  },
)

interface AdminNavItem {
  to: string
  key: string
  icon: Component
  adminOnly: boolean
  group: string
  exact?: boolean
}

const navItems = computed<AdminNavItem[]>(() =>
  (
    [
      { to: '/admin', key: 'admin.menu.dashboard', icon: DataLine, adminOnly: true, group: 'admin.groups.overview', exact: true },
      { to: '/admin/problems', key: 'admin.menu.problems', icon: Document, adminOnly: false, group: 'admin.groups.content' },
      { to: '/admin/taxonomy', key: 'admin.menu.taxonomy', icon: PriceTag, adminOnly: true, group: 'admin.groups.content' },
      { to: '/admin/problem-lists', key: 'admin.menu.problemLists', icon: Collection, adminOnly: false, group: 'admin.groups.content' },
      { to: '/admin/assets', key: 'admin.menu.assets', icon: FolderOpened, adminOnly: true, group: 'admin.groups.content' },
      { to: '/admin/classes', key: 'admin.menu.classes', icon: School, adminOnly: false, group: 'admin.groups.contests' },
      { to: '/admin/contests', key: 'admin.menu.contests', icon: Trophy, adminOnly: false, group: 'admin.groups.contests' },
      { to: '/admin/plagiarism', key: 'admin.menu.plagiarism', icon: WarnTriangleFilled, adminOnly: false, group: 'admin.groups.contests' },
      { to: '/admin/rejudge', key: 'admin.menu.rejudge', icon: Refresh, adminOnly: true, group: 'admin.groups.contests' },
      { to: '/admin/judges', key: 'admin.menu.judges', icon: Monitor, adminOnly: true, group: 'admin.groups.contests' },
      { to: '/admin/languages', key: 'admin.menu.languages', icon: Cpu, adminOnly: true, group: 'admin.groups.contests' },
      { to: '/admin/users', key: 'admin.menu.users', icon: User, adminOnly: true, group: 'admin.groups.community' },
      { to: '/admin/points', key: 'admin.menu.points', icon: Coin, adminOnly: true, group: 'admin.groups.community' },
      { to: '/admin/comments', key: 'admin.menu.comments', icon: ChatDotRound, adminOnly: true, group: 'admin.groups.community' },
      { to: '/admin/solutions', key: 'admin.menu.solutions', icon: Notebook, adminOnly: true, group: 'admin.groups.community' },
      { to: '/admin/announcements', key: 'admin.menu.announcements', icon: Bell, adminOnly: true, group: 'admin.groups.community' },
      { to: '/admin/avatars', key: 'admin.menu.avatars', icon: Avatar, adminOnly: true, group: 'admin.groups.community' },
      { to: '/admin/audit-logs', key: 'admin.menu.auditLogs', icon: Tickets, adminOnly: true, group: 'admin.groups.system' },
      { to: '/admin/settings', key: 'admin.menu.settings', icon: Setting, adminOnly: true, group: 'admin.groups.system' },
    ] as AdminNavItem[]
  ).filter((item) => !item.adminOnly || auth.isAdmin),
)

const navGroups = computed(() => {
  const groups: { key: string; items: AdminNavItem[] }[] = []
  for (const item of navItems.value) {
    const last = groups[groups.length - 1]
    if (last && last.key === item.group) {
      last.items.push(item)
    } else {
      groups.push({ key: item.group, items: [item] })
    }
  }
  return groups
})

function isActive(item: AdminNavItem): boolean {
  return item.exact ? route.path === item.to : route.path.startsWith(item.to)
}
</script>

<template>
  <div class="admin-layout">
    <!-- Desktop Sidebar -->
    <aside class="admin-sidebar" :class="{ collapsed }">
      <div class="sidebar-header">
        <BrandLogo :size="26" />
        <span v-if="!collapsed" class="sidebar-title truncate">
          {{ auth.isAdmin ? t('admin.sidebar.title') : t('admin.sidebar.teacherTitle') }}
        </span>
        <el-button
          class="collapse-btn"
          circle
          text
          size="small"
          :aria-label="collapsed ? t('ui.nav.expandSidebar') : t('ui.nav.collapseSidebar')"
          :title="collapsed ? t('ui.nav.expandSidebar') : t('ui.nav.collapseSidebar')"
          @click="toggleCollapsed"
        >
          <el-icon><Expand v-if="collapsed" /><Fold v-else /></el-icon>
        </el-button>
      </div>

      <nav class="sidebar-nav">
        <div v-for="group in navGroups" :key="group.key" class="nav-group">
          <div v-if="!collapsed" class="nav-group-title">{{ t(group.key) }}</div>
          <el-tooltip
            v-for="item in group.items"
            :key="item.to"
            :content="t(item.key)"
            placement="right"
            :disabled="!collapsed"
          >
            <router-link :to="item.to" :class="{ active: isActive(item) }">
              <el-icon><component :is="item.icon" /></el-icon>
              <span v-if="!collapsed" class="truncate">{{ t(item.key) }}</span>
              <span
                v-if="!collapsed && item.to === '/admin/avatars' && pendingAvatarCount > 0"
                class="nav-badge tabular-nums"
              >
                {{ pendingAvatarCount }}
              </span>
            </router-link>
          </el-tooltip>
        </div>
      </nav>

      <div class="sidebar-footer" :class="{ 'is-collapsed': collapsed }">
        <el-button
          text
          :aria-label="t('nav.backToSite')"
          :title="t('nav.backToSite')"
          @click="router.push('/')"
        >
          <el-icon :class="{ 'back-icon': !collapsed }"><Back /></el-icon>
          <span v-if="!collapsed">{{ t('nav.backToSite') }}</span>
        </el-button>
        <div class="sidebar-actions">
          <LocaleSwitcher v-if="!collapsed" />
          <ThemeSwitcher />
        </div>
      </div>
    </aside>

    <!-- Mobile / Tablet Drawer -->
    <el-drawer
      v-model="mobileDrawerOpen"
      direction="ltr"
      size="min(80vw, 260px)"
      :title="auth.isAdmin ? t('admin.sidebar.title') : t('admin.sidebar.teacherTitle')"
    >
      <div class="drawer-wrap">
        <nav class="sidebar-nav">
          <div v-for="group in navGroups" :key="group.key" class="nav-group">
            <div class="nav-group-title">{{ t(group.key) }}</div>
            <router-link
              v-for="item in group.items"
              :key="item.to"
              :to="item.to"
              :class="{ active: isActive(item) }"
            >
              <el-icon><component :is="item.icon" /></el-icon>
              <span>{{ t(item.key) }}</span>
              <span
                v-if="item.to === '/admin/avatars' && pendingAvatarCount > 0"
                class="nav-badge tabular-nums"
              >
                {{ pendingAvatarCount }}
              </span>
            </router-link>
          </div>
        </nav>
        <div class="sidebar-footer">
          <el-button text @click="router.push('/')">
            <el-icon class="back-icon"><Back /></el-icon>
            {{ t('nav.backToSite') }}
          </el-button>
          <div class="sidebar-actions">
            <LocaleSwitcher />
            <ThemeSwitcher />
          </div>
        </div>
      </div>
    </el-drawer>

    <div class="admin-main-col">
      <!-- Mobile / Tablet Header Bar -->
      <header class="mobile-admin-bar">
        <div class="cluster">
          <el-button
            circle
            text
            :aria-label="t('ui.nav.openMenu')"
            @click="mobileDrawerOpen = true"
          >
            <el-icon :size="18"><Menu /></el-icon>
          </el-button>
          <BrandLogo :size="26" />
          <span class="sidebar-title">
            {{ auth.isAdmin ? t('admin.sidebar.title') : t('admin.sidebar.teacherTitle') }}
          </span>
        </div>
        <div class="cluster">
          <LocaleSwitcher />
          <ThemeSwitcher />
        </div>
      </header>

      <main class="admin-content">
        <router-view v-slot="{ Component }">
          <transition name="route-fade" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </main>
    </div>
  </div>
</template>

<style scoped>
.admin-layout {
  min-height: 100vh;
  display: flex;
  background: var(--bg-canvas);
}

.admin-sidebar {
  position: sticky;
  top: 0;
  height: 100vh;
  overflow-y: auto;
  width: var(--sidebar-width);
  flex-shrink: 0;
  background: var(--bg-surface);
  border-right: 1px solid var(--border-default);
  display: flex;
  flex-direction: column;
  padding: var(--space-4) var(--space-3);
  transition: width var(--duration-base) var(--ease-standard);
}

.admin-sidebar.collapsed {
  width: var(--sidebar-width-collapsed);
  padding: var(--space-4) var(--space-2);
}

.sidebar-header {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2) var(--space-4);
  border-bottom: 1px solid var(--border-default);
  margin-bottom: var(--space-3);
}

.admin-sidebar.collapsed .sidebar-header {
  flex-direction: column;
  padding: var(--space-1) 0 var(--space-3);
}

.collapse-btn {
  margin-left: auto;
}

.admin-sidebar.collapsed .collapse-btn {
  margin-left: 0;
}

.sidebar-title {
  font-weight: var(--fw-bold);
  font-size: var(--fs-md);
}

.sidebar-nav {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  flex: 1;
}

.sidebar-nav a {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  text-decoration: none;
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  color: var(--text-secondary);
}

.nav-badge {
  margin-left: auto;
  min-width: 18px;
  height: 18px;
  padding: 0 var(--space-1);
  border-radius: var(--radius-pill);
  background: var(--accent-amber);
  color: var(--text-on-brand);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.nav-group {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.nav-group + .nav-group {
  margin-top: var(--space-3);
  padding-top: var(--space-3);
  border-top: 1px solid var(--border-default);
}

.nav-group-title {
  padding: 0 var(--space-3);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--text-tertiary);
}

.admin-sidebar.collapsed .sidebar-nav a {
  justify-content: center;
  padding: var(--space-2);
}

.sidebar-nav a:hover,
.sidebar-nav a.active {
  background: var(--bg-subtle);
  color: var(--text-primary);
}

.sidebar-footer {
  padding-top: var(--space-3);
  border-top: 1px solid var(--border-default);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
}

.sidebar-footer.is-collapsed {
  flex-direction: column;
}

.back-icon {
  margin-right: var(--space-1);
}

.sidebar-actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.drawer-wrap {
  display: flex;
  flex-direction: column;
  height: 100%;
  gap: var(--space-4);
}

.admin-main-col {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.mobile-admin-bar {
  display: none;
  height: var(--nav-height);
  padding: 0 var(--space-3);
  background: var(--bg-surface);
  border-bottom: 1px solid var(--border-default);
  align-items: center;
  justify-content: space-between;
  position: sticky;
  top: 0;
  z-index: var(--z-nav);
}

.admin-content {
  flex: 1;
  padding: var(--space-6) var(--space-6);
  /* sticky 页头需要该层不是滚动容器；横向滚动交给表格自身的 .scroll-x */
  overflow-x: clip;
}

@media (max-width: 1023.98px) {
  .admin-sidebar {
    display: none;
  }
  .mobile-admin-bar {
    display: flex;
  }
  .admin-content {
    padding: var(--space-4) var(--space-3);
  }
}
</style>
