<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import type { ComponentPublicInstance } from 'vue'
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
  ArrowDown,
} from '@element-plus/icons-vue'
import { useAuthStore } from '@/stores/auth'
import {
  PUBLIC_NAV,
  PUBLIC_NAV_FLAT,
  isNavGroupActive,
  isNavLinkActive,
  isNavPathActive,
} from '@/constants/publicNav'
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
const openNavKey = ref<string | null>(null)

type DropdownHandle = { handleClose?: () => void }
const navDropdownRefs = new Map<string, DropdownHandle>()
const navTriggerRefs = new Map<string, HTMLButtonElement>()

function setNavDropdownRef(key: string, el: Element | ComponentPublicInstance | null) {
  if (el) navDropdownRefs.set(key, el as unknown as DropdownHandle)
  else navDropdownRefs.delete(key)
}

function setNavTriggerRef(key: string, el: Element | ComponentPublicInstance | null) {
  if (el instanceof HTMLButtonElement) navTriggerRefs.set(key, el)
  else navTriggerRefs.delete(key)
}

watch(
  () => route.fullPath,
  () => {
    drawerOpen.value = false
    openNavKey.value = null
  },
)

watch(drawerOpen, (open) => {
  if (open) return
  void nextTick(() => {
    document.querySelector<HTMLButtonElement>('.mobile-menu-btn')?.focus()
  })
})

function onNavVisible(key: string, visible: boolean) {
  if (visible) openNavKey.value = key
  else if (openNavKey.value === key) openNavKey.value = null
}

function closeNav(key: string) {
  navDropdownRefs.get(key)?.handleClose?.()
  openNavKey.value = null
  navTriggerRefs.get(key)?.focus()
}

function onNavCommand(to: string) {
  openNavKey.value = null
  if (route.path !== to) void router.push(to)
}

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
          <nav class="nav-links nav-links-flat" aria-label="Primary">
            <router-link
              v-for="item in PUBLIC_NAV_FLAT"
              :key="item.key"
              :to="item.to"
              :class="{ active: isNavLinkActive(item, route.path) }"
              :aria-current="isNavLinkActive(item, route.path) ? 'page' : undefined"
            >
              {{ t(item.labelKey) }}
            </router-link>
          </nav>
          <nav class="nav-links nav-links-grouped" aria-label="Primary">
            <template v-for="group in PUBLIC_NAV" :key="group.key">
              <el-dropdown
                v-if="group.children.length > 0"
                :ref="(el: Element | ComponentPublicInstance | null) => setNavDropdownRef(group.key, el)"
                trigger="click"
                @command="onNavCommand"
                @visible-change="(visible: boolean) => onNavVisible(group.key, visible)"
              >
                <button
                  type="button"
                  class="nav-group-trigger"
                  :ref="(el: Element | ComponentPublicInstance | null) => setNavTriggerRef(group.key, el)"
                  :class="{ active: isNavGroupActive(group, route.path) }"
                  aria-haspopup="menu"
                  :aria-expanded="openNavKey === group.key ? 'true' : 'false'"
                  @keydown.esc.stop.prevent="closeNav(group.key)"
                >
                  <span>{{ t(group.labelKey) }}</span>
                  <el-icon :size="12" class="nav-group-arrow"><ArrowDown /></el-icon>
                </button>
                <template #dropdown>
                  <el-dropdown-menu @keydown.esc.stop.prevent="closeNav(group.key)">
                    <el-dropdown-item
                      v-for="child in group.children"
                      :key="child.key"
                      :command="child.to"
                      :aria-current="isNavPathActive(child.to, route.path) ? 'page' : undefined"
                    >
                      {{ t(child.labelKey) }}
                    </el-dropdown-item>
                  </el-dropdown-menu>
                </template>
              </el-dropdown>
              <router-link
                v-else
                :to="group.to"
                :class="{ active: isNavGroupActive(group, route.path) }"
                :aria-current="isNavPathActive(group.to, route.path) ? 'page' : undefined"
              >
                {{ t(group.labelKey) }}
              </router-link>
            </template>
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
              <el-button
                size="small"
                plain
                :title="auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin')"
                :aria-label="auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin')"
              >
                <el-icon class="btn-icon"><Setting /></el-icon>
                <span class="admin-label">{{ auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin') }}</span>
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
        <nav class="drawer-nav" aria-label="Primary">
          <div v-for="group in PUBLIC_NAV" :key="group.key" class="drawer-nav-group">
            <router-link
              :to="group.to"
              class="drawer-nav-main"
              :class="{ active: isNavGroupActive(group, route.path) }"
              :aria-current="isNavPathActive(group.to, route.path) ? 'page' : undefined"
            >
              {{ t(group.labelKey) }}
            </router-link>
            <div v-if="group.children.length > 1" class="drawer-subnav">
              <router-link
                v-for="child in group.children.filter((child) => child.to !== group.to)"
                :key="child.key"
                :to="child.to"
                :class="{ active: isNavPathActive(child.to, route.path) }"
                :aria-current="isNavPathActive(child.to, route.path) ? 'page' : undefined"
              >
                {{ t(child.labelKey) }}
              </router-link>
            </div>
          </div>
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
  max-width: var(--content-max-width);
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

.nav-links-flat {
  display: none;
}

@media (min-width: 1280px) {
  .nav-links-flat {
    display: flex;
  }
  .nav-links-grouped {
    display: none;
  }
}

.nav-links a,
.nav-group-trigger {
  text-decoration: none;
  color: var(--text-secondary);
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-sm);
  transition: color var(--duration-fast) var(--ease-standard), background var(--duration-fast) var(--ease-standard);
  white-space: nowrap;
}

.nav-group-trigger {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  border: none;
  background: transparent;
  font-family: inherit;
  line-height: inherit;
  cursor: pointer;
}

.nav-links a:hover,
.nav-links a.active,
.nav-group-trigger:hover,
.nav-group-trigger.active {
  color: var(--text-primary);
  background: var(--bg-subtle);
}

.nav-links a:focus-visible,
.nav-group-trigger:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: 2px;
}

.nav-group-arrow {
  transition: transform var(--duration-fast) var(--ease-standard);
}

.nav-group-trigger[aria-expanded='true'] .nav-group-arrow {
  transform: rotate(180deg);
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
  gap: var(--space-3);
}

.drawer-nav-group {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.drawer-subnav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-left: var(--space-3);
}

.drawer-nav a {
  text-decoration: none;
  color: var(--text-secondary);
  font-size: var(--fs-md);
  font-weight: var(--fw-medium);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
}

.drawer-subnav a {
  font-size: var(--fs-sm);
  padding: var(--space-1) var(--space-3);
}

.drawer-nav a.active,
.drawer-nav a:hover {
  background: var(--bg-subtle);
  color: var(--text-primary);
}

.drawer-nav a:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: 2px;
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

@media (max-width: 1023.98px) {
  .nav-left {
    gap: var(--space-3);
  }
  .brand-text {
    max-width: 120px;
  }
  .nav-links a,
  .nav-group-trigger {
    padding: var(--space-1) var(--space-2);
  }
  .admin-label {
    display: none;
  }
  .admin-link .btn-icon {
    margin-right: 0;
  }
  .user-name {
    display: none;
  }
  .user-trigger {
    max-width: none;
  }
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
