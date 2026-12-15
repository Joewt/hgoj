<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { House, TopRight, School } from '@element-plus/icons-vue'
import { useAuthStore } from '@/stores/auth'
import { PROFILE_MENU, FORCE_PASSWORD_PATH } from './menu'

const { t } = useI18n()
const route = useRoute()
const auth = useAuthStore()
const listEl = ref<HTMLElement | null>(null)

function isLocked(path: string) {
  return !!auth.user?.must_change_password && path !== FORCE_PASSWORD_PATH
}

// Keep the active item visible in the horizontal (mobile) tab bar
watch(
  () => route.path,
  () =>
    nextTick(() => {
      const el = listEl.value?.querySelector<HTMLElement>('[aria-current="page"]')
      if (el && listEl.value && listEl.value.scrollWidth > listEl.value.clientWidth) {
        el.scrollIntoView({ inline: 'center', block: 'nearest' })
      }
    }),
  { immediate: true },
)
</script>

<template>
  <nav class="profile-nav" :aria-label="t('profile.menu.navLabel')">
    <div ref="listEl" class="nav-scroll">
      <template v-for="group in PROFILE_MENU" :key="group.labelKey">
        <div class="group-title">{{ t(group.labelKey) }}</div>
        <ul>
          <li v-for="item in group.items" :key="item.name">
            <span v-if="isLocked(item.path)" class="nav-item is-disabled" aria-disabled="true">
              <el-icon><component :is="item.icon" /></el-icon>
              <span>{{ t(item.labelKey) }}</span>
            </span>
            <router-link
              v-else
              :to="item.path"
              class="nav-item"
              :aria-current="route.path === item.path ? 'page' : undefined"
            >
              <el-icon><component :is="item.icon" /></el-icon>
              <span>{{ t(item.labelKey) }}</span>
            </router-link>
          </li>
        </ul>
      </template>
      <div class="group-title group-spacer" aria-hidden="true" />
      <ul>
        <li>
          <router-link v-if="auth.user && !auth.user.must_change_password" to="/classes" class="nav-item">
            <el-icon><School /></el-icon>
            <span>{{ t('profile.menu.classes') }}</span>
          </router-link>
        </li>
        <li>
          <router-link v-if="auth.user && !auth.user.must_change_password" :to="`/users/${auth.user.id}`" class="nav-item">
            <el-icon><House /></el-icon>
            <span>{{ t('profile.menu.publicHome') }}</span>
            <el-icon class="ext"><TopRight /></el-icon>
          </router-link>
        </li>
      </ul>
    </div>
  </nav>
</template>

<style scoped>
.profile-nav {
  position: sticky;
  top: calc(var(--nav-height) + var(--space-6));
}
.nav-scroll ul {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.group-title {
  padding: var(--space-4) var(--space-3) var(--space-2);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--text-tertiary);
  letter-spacing: 0.04em;
}
.group-title:first-child {
  padding-top: 0;
}
.group-spacer {
  padding-top: var(--space-2);
  border-bottom: 1px solid var(--border-default);
  margin: 0 var(--space-3) var(--space-2);
}
.nav-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: 6px var(--space-3);
  border-radius: var(--radius-md);
  color: var(--text-primary);
  font-size: var(--fs-sm);
  text-decoration: none;
  transition: background var(--duration-fast) var(--ease-standard);
}
.nav-item .el-icon {
  color: var(--text-secondary);
}
.nav-item:hover {
  background: var(--bg-hover);
}
.nav-item[aria-current='page'] {
  background: var(--bg-active);
  font-weight: var(--fw-semibold);
}
.nav-item[aria-current='page']::before {
  content: '';
  position: absolute;
  left: calc(-1 * var(--space-2));
  top: 6px;
  bottom: 6px;
  width: 4px;
  border-radius: var(--radius-pill);
  background: var(--brand-primary);
}
.nav-item.is-disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.nav-item.is-disabled:hover {
  background: transparent;
}
.ext {
  margin-left: auto;
  font-size: var(--fs-xs);
}
@media (max-width: 767.98px) {
  .profile-nav {
    top: var(--nav-height);
    z-index: var(--z-sticky);
    margin: 0 calc(-1 * var(--space-3));
    padding: 0 var(--space-3);
    background: var(--bg-canvas);
    border-bottom: 1px solid var(--border-default);
  }
  .nav-scroll {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .nav-scroll::-webkit-scrollbar {
    display: none;
  }
  .group-title {
    display: none;
  }
  .nav-scroll ul {
    flex: none;
    flex-direction: row;
    gap: 0;
  }
  .nav-item {
    white-space: nowrap;
    padding: var(--space-3);
    border-radius: 0;
    border-bottom: 2px solid transparent;
  }
  .nav-item .el-icon {
    display: none;
  }
  .nav-item[aria-current='page'] {
    background: transparent;
    border-bottom-color: var(--brand-primary);
  }
  .nav-item[aria-current='page']::before {
    display: none;
  }
}
</style>
