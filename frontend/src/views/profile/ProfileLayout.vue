<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useAuthStore } from '@/stores/auth'
import UserAvatar from '@/components/UserAvatar.vue'
import ProfileNav from './ProfileNav.vue'

const { t } = useI18n()
const auth = useAuthStore()
</script>

<template>
  <div class="page-container profile-center">
    <header v-if="auth.user" class="center-head">
      <UserAvatar :url="auth.user.avatar_url" :username="auth.user.username" :name="auth.user.nickname" size="md" />
      <div class="head-text">
        <h1 class="head-title">
          {{ auth.user.nickname }}
          <span class="head-username">({{ '@' }}{{ auth.user.username }})</span>
        </h1>
        <div class="head-sub">{{ t('profile.menu.centerTitle') }}</div>
      </div>
      <router-link
        v-if="!auth.user.must_change_password"
        :to="`/users/${auth.user.id}`"
        class="head-action"
      >
        <el-button>{{ t('profile.menu.viewPublicHome') }}</el-button>
      </router-link>
    </header>

    <div class="center-grid">
      <ProfileNav />
      <main class="center-main">
        <router-view v-slot="{ Component, route: r }">
          <keep-alive :include="['SubmissionsSection', 'PointsSection']">
            <component :is="Component" :key="r.name" />
          </keep-alive>
        </router-view>
      </main>
    </div>
  </div>
</template>

<style scoped>
.center-head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-bottom: var(--space-6);
}
.head-text {
  min-width: 0;
}
.head-title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}
.head-username {
  font-size: var(--fs-lg);
  font-weight: var(--fw-regular);
  color: var(--text-secondary);
}
.head-sub {
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.head-action {
  margin-left: auto;
  flex: none;
}
.center-grid {
  display: grid;
  grid-template-columns: var(--center-aside-width) minmax(0, 1fr);
  gap: var(--space-6);
  align-items: start;
}
.center-main {
  min-width: 0;
}
@media (max-width: 1023.98px) {
  .center-grid {
    --center-aside-width: 200px;
    gap: var(--space-5);
  }
}
@media (max-width: 767.98px) {
  .center-head {
    margin-bottom: var(--space-3);
  }
  .head-action {
    display: none;
  }
  .head-username {
    display: block;
    font-size: var(--fs-sm);
  }
  .center-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
  }
}
</style>
