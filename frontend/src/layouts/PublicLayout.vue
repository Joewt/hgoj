<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  Setting,
  User,
  SwitchButton,
  Lock,
  Menu,
  House,
  Collection,
  ChatDotRound,
  Tools,
} from '@element-plus/icons-vue'
import { useAuthStore } from '@/stores/auth'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
import ThemeSwitcher from '@/components/ThemeSwitcher.vue'
import BrandLogo from '@/components/BrandLogo.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'
import UserAvatar from '@/components/UserAvatar.vue'
import NotificationBell from '@/components/notifications/NotificationBell.vue'

const { t } = useI18n()
const router = useRouter()
const route = useRoute()
const auth = useAuthStore()

const drawerOpen = ref(false)

watch(
  () => route.fullPath,
  () => {
    drawerOpen.value = false
  },
)

async function handleCommand(cmd: string) {
  drawerOpen.value = false
  if (cmd === 'logout') {
    await auth.logout()
    router.push('/')
  } else if (cmd === 'home' && auth.user) {
    router.push(`/users/${auth.user.id}`)
  } else if (cmd === 'profile') {
    router.push('/profile/overview')
  } else if (cmd === 'lists') {
    router.push('/profile/lists')
  } else if (cmd === 'comments') {
    router.push('/profile/comments')
  } else if (cmd === 'settings') {
    router.push('/profile/settings')
  } else if (cmd === 'password') {
    router.push('/profile/security')
  } else if (cmd === 'admin') {
    router.push(auth.isAdmin ? '/admin/problems' : '/admin/contests')
  }
}
</script>

<template>
  <div class="public-layout">
    <header class="top-nav">
      <div class="nav-inner">
        <div class="nav-left">
          <router-link to="/" class="brand">
            <BrandLogo :size="28" />
            <span class="brand-text truncate">{{ auth.site.name }}</span>
          </router-link>
          <nav class="nav-links" aria-label="Primary">
            <router-link to="/" :class="{ active: route.path === '/' }">{{ t('nav.home') }}</router-link>
            <router-link to="/problems" :class="{ active: route.path.startsWith('/problems') }">
              {{ t('nav.problems') }}
            </router-link>
            <router-link to="/lists" :class="{ active: route.path.startsWith('/lists') }">
              {{ t('nav.lists') }}
            </router-link>
            <router-link to="/contests" :class="{ active: route.path.startsWith('/contests') }">
              {{ t('nav.contests') }}
            </router-link>
            <router-link to="/discussions" :class="{ active: route.path.startsWith('/discussions') }">
              {{ t('nav.discussions') }}
            </router-link>
            <router-link to="/ranklist" :class="{ active: route.path.startsWith('/ranklist') }">
              {{ t('nav.ranklist') }}
            </router-link>
            <router-link
              to="/status"
              :class="{ active: route.path.startsWith('/status') || route.path.startsWith('/submissions') }"
            >
              {{ t('nav.status') }}
            </router-link>
          </nav>
        </div>

        <div class="nav-right">
          <div class="desktop-controls">
            <LocaleSwitcher />
            <ThemeSwitcher />
            <router-link
              v-if="auth.isTeacherOrAdmin"
              :to="auth.isAdmin ? '/admin/problems' : '/admin/contests'"
              class="admin-link"
            >
              <el-button size="small" plain>
                <el-icon class="btn-icon"><Setting /></el-icon>
                {{ auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin') }}
              </el-button>
            </router-link>
          </div>

          <template v-if="auth.isLoggedIn && auth.user">
            <NotificationBell />
            <el-dropdown @command="handleCommand">
              <span class="user-trigger" tabindex="0">
                <UserAvatar
                  :url="auth.user.avatar_url"
                  :username="auth.user.username"
                  :name="auth.user.nickname"
                  size="xs"
                />
                <span class="user-name truncate">{{ auth.user.nickname }}</span>
              </span>
              <template #dropdown>
                <el-dropdown-menu>
                  <el-dropdown-item disabled>
                    <div class="dropdown-user-meta">
                      <span>{{ auth.user.username }} ({{ t(`common.role.${auth.user.role}`) }})</span>
                      <div class="dropdown-points-row">
                        <GrowthLevelBadge :lifetime-points="auth.user.lifetime_points" compact />
                        <span class="dropdown-coin tabular-nums">
                          {{ auth.user.points_balance }} {{ t('points.balance') }}
                        </span>
                      </div>
                    </div>
                  </el-dropdown-item>
                  <el-dropdown-item command="home" :icon="House" divided>
                    {{ t('nav.myHome') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="profile" :icon="User">
                    {{ t('nav.profile') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="lists" :icon="Collection">
                    {{ t('nav.myLists') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="comments" :icon="ChatDotRound">
                    {{ t('nav.myComments') }}
                  </el-dropdown-item>
                  <el-dropdown-item v-if="auth.isTeacherOrAdmin" command="admin" :icon="Setting">
                    {{ auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="settings" :icon="Tools" divided>
                    {{ t('nav.settings') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="password" :icon="Lock">
                    {{ t('nav.changePassword') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="logout" :icon="SwitchButton">
                    {{ t('nav.logout') }}
                  </el-dropdown-item>
                </el-dropdown-menu>
              </template>
            </el-dropdown>
          </template>
          <div v-else class="desktop-auth">
            <router-link to="/login">
              <el-button size="small" text>{{ t('nav.login') }}</el-button>
            </router-link>
            <router-link v-if="auth.site.registration_enabled" to="/register">
              <el-button size="small" type="primary">{{ t('nav.register') }}</el-button>
            </router-link>
          </div>

          <el-button
            class="mobile-menu-btn"
            circle
            text
            :aria-label="t('ui.nav.openMenu')"
            @click="drawerOpen = true"
          >
            <el-icon :size="18"><Menu /></el-icon>
          </el-button>
        </div>
      </div>
    </header>

    <el-drawer
      v-model="drawerOpen"
      direction="rtl"
      size="min(80vw, 320px)"
      :title="auth.site.name"
    >
      <div class="mobile-drawer-body">
        <nav class="drawer-nav">
          <router-link to="/" :class="{ active: route.path === '/' }">{{ t('nav.home') }}</router-link>
          <router-link to="/problems" :class="{ active: route.path.startsWith('/problems') }">
            {{ t('nav.problems') }}
          </router-link>
          <router-link to="/lists" :class="{ active: route.path.startsWith('/lists') }">
            {{ t('nav.lists') }}
          </router-link>
          <router-link to="/contests" :class="{ active: route.path.startsWith('/contests') }">
            {{ t('nav.contests') }}
          </router-link>
          <router-link to="/discussions" :class="{ active: route.path.startsWith('/discussions') }">
            {{ t('nav.discussions') }}
          </router-link>
          <router-link to="/ranklist" :class="{ active: route.path.startsWith('/ranklist') }">
            {{ t('nav.ranklist') }}
          </router-link>
          <router-link
            to="/status"
            :class="{ active: route.path.startsWith('/status') || route.path.startsWith('/submissions') }"
          >
            {{ t('nav.status') }}
          </router-link>
        </nav>

        <div class="drawer-section">
          <div class="drawer-prefs">
            <LocaleSwitcher />
            <ThemeSwitcher />
          </div>
        </div>

        <div v-if="auth.isLoggedIn && auth.user" class="drawer-section stack-2">
          <div class="drawer-user-info">
            <UserAvatar
              :url="auth.user.avatar_url"
              :username="auth.user.username"
              :name="auth.user.nickname"
              size="md"
            />
            <strong>{{ auth.user.nickname }}</strong>
            <span class="text-xs text-secondary">@{{ auth.user.username }}</span>
            <div class="dropdown-points-row">
              <GrowthLevelBadge :lifetime-points="auth.user.lifetime_points" compact />
              <span class="dropdown-coin tabular-nums">
                {{ auth.user.points_balance }} {{ t('points.balance') }}
              </span>
            </div>
          </div>
          <el-button class="w-full" plain @click="handleCommand('home')">
            {{ t('nav.myHome') }}
          </el-button>
          <el-button class="w-full" plain @click="handleCommand('profile')">
            {{ t('nav.profile') }}
          </el-button>
          <el-button v-if="auth.isTeacherOrAdmin" class="w-full" plain @click="handleCommand('admin')">
            {{ auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin') }}
          </el-button>
          <el-button class="w-full" plain @click="handleCommand('password')">
            {{ t('nav.changePassword') }}
          </el-button>
          <el-button class="w-full" type="danger" plain @click="handleCommand('logout')">
            {{ t('nav.logout') }}
          </el-button>
        </div>
        <div v-else class="drawer-section cluster">
          <router-link to="/login" class="flex-1">
            <el-button class="w-full" plain>{{ t('nav.login') }}</el-button>
          </router-link>
          <router-link v-if="auth.site.registration_enabled" to="/register" class="flex-1">
            <el-button class="w-full" type="primary">{{ t('nav.register') }}</el-button>
          </router-link>
        </div>
      </div>
    </el-drawer>

    <main class="main-body">
      <router-view v-slot="{ Component }">
        <transition name="route-fade" mode="out-in">
          <component :is="Component" />
        </transition>
      </router-view>
    </main>
  </div>
</template>

<style scoped>
.public-layout {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
}

.top-nav {
  position: sticky;
  top: 0;
  z-index: var(--z-nav);
  height: var(--nav-height);
  background: var(--bg-nav);
  backdrop-filter: blur(8px);
  border-bottom: 1px solid var(--border-default);
}

.nav-inner {
  max-width: 1440px;
  height: 100%;
  margin: 0 auto;
  padding: 0 var(--space-5);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.nav-left {
  display: flex;
  align-items: center;
  gap: var(--space-6);
  min-width: 0;
}

.brand {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  text-decoration: none;
  color: var(--text-primary);
  font-weight: var(--fw-bold);
  font-size: var(--fs-lg);
  min-width: 0;
}

.nav-links {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.nav-links a {
  text-decoration: none;
  color: var(--text-secondary);
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-sm);
  transition: color var(--duration-fast) var(--ease-standard), background var(--duration-fast) var(--ease-standard);
  white-space: nowrap;
}

.nav-links a:hover,
.nav-links a.active {
  color: var(--text-primary);
  background: var(--bg-subtle);
}

.nav-right {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
}

.desktop-controls,
.desktop-auth {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.admin-link {
  text-decoration: none;
}

.btn-icon {
  margin-right: var(--space-1);
}

.user-trigger {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  cursor: pointer;
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  color: var(--text-primary);
  max-width: 150px;
}

.user-trigger:hover {
  background: var(--bg-subtle);
}

.user-name {
  min-width: 0;
}

.dropdown-user-meta {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  line-height: var(--lh-tight);
}

.dropdown-points-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.dropdown-coin {
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--points-coin);
}

.mobile-menu-btn {
  display: none;
}

.mobile-drawer-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.drawer-nav {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.drawer-nav a {
  text-decoration: none;
  color: var(--text-secondary);
  font-size: var(--fs-md);
  font-weight: var(--fw-medium);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
}

.drawer-nav a.active,
.drawer-nav a:hover {
  background: var(--bg-subtle);
  color: var(--text-primary);
}

.drawer-section {
  padding-top: var(--space-3);
  border-top: 1px solid var(--border-default);
}

.drawer-section :deep(.el-button + .el-button) {
  margin-left: 0;
}

.drawer-prefs {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.drawer-user-info {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  margin-bottom: var(--space-2);
}

.main-body {
  flex: 1;
}

@media (max-width: 767.98px) {
  .nav-inner {
    padding: 0 var(--space-3);
  }
  .nav-links,
  .desktop-controls,
  .desktop-auth {
    display: none;
  }
  .mobile-menu-btn {
    display: inline-flex;
  }
}
</style>
