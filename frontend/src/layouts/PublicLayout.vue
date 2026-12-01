<script setup lang="ts">
import { useRouter, useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Moon, Sunny, Setting, User, SwitchButton, Lock } from '@element-plus/icons-vue'
import { useAuthStore } from '@/stores/auth'
import { useThemeStore } from '@/stores/theme'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
import GrowthLevelBadge from '@/components/GrowthLevelBadge.vue'

const { t } = useI18n()
const router = useRouter()
const route = useRoute()
const auth = useAuthStore()
const theme = useThemeStore()

async function handleCommand(cmd: string) {
  if (cmd === 'logout') {
    await auth.logout()
    router.push('/')
  } else if (cmd === 'profile') {
    router.push('/profile')
  } else if (cmd === 'password') {
    router.push('/change-password')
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
            <span class="brand-badge">HG</span>
            <span class="brand-text">{{ auth.site.name }}</span>
          </router-link>
          <nav class="nav-links">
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
            <router-link to="/ranklist" :class="{ active: route.path.startsWith('/ranklist') }">
              {{ t('nav.ranklist') }}
            </router-link>
            <router-link to="/status" :class="{ active: route.path.startsWith('/status') || route.path.startsWith('/submissions') }">
              {{ t('nav.status') }}
            </router-link>
          </nav>
        </div>

        <div class="nav-right">
          <LocaleSwitcher />
          <el-button circle text @click="theme.toggleTheme()" :title="theme.isDark ? t('nav.theme.toLight') : t('nav.theme.toDark')">
            <el-icon><Sunny v-if="theme.isDark" /><Moon v-else /></el-icon>
          </el-button>

          <router-link v-if="auth.isTeacherOrAdmin" :to="auth.isAdmin ? '/admin/problems' : '/admin/contests'" class="admin-link">
            <el-button size="small" plain>
              <el-icon style="margin-right: 4px"><Setting /></el-icon>
              {{ auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin') }}
            </el-button>
          </router-link>

          <template v-if="auth.isLoggedIn && auth.user">
            <el-dropdown @command="handleCommand">
              <span class="user-trigger">
                <el-icon><User /></el-icon>
                <span>{{ auth.user.nickname }}</span>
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
                  <el-dropdown-item command="profile" :icon="User" divided>
                    {{ t('nav.profile') }}
                  </el-dropdown-item>
                  <el-dropdown-item v-if="auth.isTeacherOrAdmin" command="admin" :icon="Setting">
                    {{ auth.isAdmin ? t('nav.admin') : t('nav.contestAdmin') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="password" :icon="Lock" divided>
                    {{ t('nav.changePassword') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="logout" :icon="SwitchButton">
                    {{ t('nav.logout') }}
                  </el-dropdown-item>
                </el-dropdown-menu>
              </template>
            </el-dropdown>
          </template>
          <template v-else>
            <router-link to="/login">
              <el-button size="small" text>{{ t('nav.login') }}</el-button>
            </router-link>
            <router-link v-if="auth.site.registration_enabled" to="/register">
              <el-button size="small" type="primary">{{ t('nav.register') }}</el-button>
            </router-link>
          </template>
        </div>
      </div>
    </header>

    <main class="main-body">
      <router-view />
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
  z-index: 50;
  height: 56px;
  background: var(--bg-nav);
  backdrop-filter: blur(8px);
  border-bottom: 1px solid var(--border-default);
}

.nav-inner {
  max-width: 1440px;
  height: 100%;
  margin: 0 auto;
  padding: 0 20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.nav-left {
  display: flex;
  align-items: center;
  gap: 28px;
}

.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  text-decoration: none;
  color: var(--text-primary);
  font-weight: 700;
  font-size: 16px;
}

.brand-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 7px;
  background: var(--brand-primary);
  color: #fff;
  font-size: 12px;
  font-weight: 800;
  letter-spacing: 0.5px;
}

.nav-links {
  display: flex;
  align-items: center;
  gap: 6px;
}

.nav-links a {
  text-decoration: none;
  color: var(--text-secondary);
  font-size: 14px;
  font-weight: 500;
  padding: 6px 12px;
  border-radius: 7px;
  transition: color 0.15s, background 0.15s;
}

.nav-links a:hover,
.nav-links a.active {
  color: var(--text-primary);
  background: var(--bg-subtle);
}

.nav-right {
  display: flex;
  align-items: center;
  gap: 10px;
}

.admin-link {
  text-decoration: none;
}

.user-trigger {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
  padding: 5px 10px;
  border-radius: 7px;
  font-size: 13.5px;
  font-weight: 500;
  color: var(--text-primary);
}

.user-trigger:hover {
  background: var(--bg-subtle);
}

.dropdown-user-meta {
  display: flex;
  flex-direction: column;
  gap: 4px;
  line-height: 1.3;
}

.dropdown-points-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.dropdown-coin {
  font-size: 12px;
  font-weight: 600;
  color: var(--points-coin);
}

.main-body {
  flex: 1;
}
</style>
