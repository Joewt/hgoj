<script setup lang="ts">
import { useRoute, useRouter } from 'vue-router'
import {
  Document,
  Refresh,
  Cpu,
  Monitor,
  Back,
  Moon,
  Sunny,
  Trophy,
  User,
  Bell,
  Setting,
  WarnTriangleFilled,
  PriceTag,
  Collection,
} from '@element-plus/icons-vue'
import { useThemeStore } from '@/stores/theme'
import { useAuthStore } from '@/stores/auth'

const route = useRoute()
const router = useRouter()
const theme = useThemeStore()
const auth = useAuthStore()
</script>

<template>
  <div class="admin-layout">
    <aside class="admin-sidebar">
      <div class="sidebar-header">
        <span class="brand-badge">HG</span>
        <span class="sidebar-title">{{ auth.isAdmin ? 'HGOJ Admin' : 'HGOJ Teacher' }}</span>
      </div>

      <nav class="sidebar-nav">
        <router-link v-if="auth.isAdmin" to="/admin/problems" :class="{ active: route.path.startsWith('/admin/problems') }">
          <el-icon><Document /></el-icon>
          <span>题目与数据</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/taxonomy" :class="{ active: route.path.startsWith('/admin/taxonomy') }">
          <el-icon><PriceTag /></el-icon>
          <span>分类与标签</span>
        </router-link>
        <router-link to="/admin/problem-lists" :class="{ active: route.path.startsWith('/admin/problem-lists') }">
          <el-icon><Collection /></el-icon>
          <span>专题与题单</span>
        </router-link>
        <router-link to="/admin/contests" :class="{ active: route.path.startsWith('/admin/contests') }">
          <el-icon><Trophy /></el-icon>
          <span>比赛管理</span>
        </router-link>
        <router-link to="/admin/plagiarism" :class="{ active: route.path.startsWith('/admin/plagiarism') }">
          <el-icon><WarnTriangleFilled /></el-icon>
          <span>代码查重</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/users" :class="{ active: route.path.startsWith('/admin/users') }">
          <el-icon><User /></el-icon>
          <span>用户管理</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/announcements" :class="{ active: route.path.startsWith('/admin/announcements') }">
          <el-icon><Bell /></el-icon>
          <span>公告管理</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/rejudge" :class="{ active: route.path.startsWith('/admin/rejudge') }">
          <el-icon><Refresh /></el-icon>
          <span>批量重判</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/judges" :class="{ active: route.path.startsWith('/admin/judges') }">
          <el-icon><Monitor /></el-icon>
          <span>判题集群</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/languages" :class="{ active: route.path.startsWith('/admin/languages') }">
          <el-icon><Cpu /></el-icon>
          <span>语言配置</span>
        </router-link>
        <router-link v-if="auth.isAdmin" to="/admin/settings" :class="{ active: route.path.startsWith('/admin/settings') }">
          <el-icon><Setting /></el-icon>
          <span>站点设置</span>
        </router-link>
      </nav>

      <div class="sidebar-footer">
        <el-button text @click="router.push('/')">
          <el-icon style="margin-right: 6px"><Back /></el-icon>
          返回前台
        </el-button>
        <el-button circle text @click="theme.toggleTheme()">
          <el-icon><Sunny v-if="theme.isDark" /><Moon v-else /></el-icon>
        </el-button>
      </div>
    </aside>

    <main class="admin-content">
      <router-view />
    </main>
  </div>
</template>

<style scoped>
.admin-layout {
  min-height: 100vh;
  display: flex;
  background: var(--bg-canvas);
}

.admin-sidebar {
  width: 224px;
  flex-shrink: 0;
  background: var(--bg-surface);
  border-right: 1px solid var(--border-default);
  display: flex;
  flex-direction: column;
  padding: 16px 12px;
}

.sidebar-header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px 18px;
  border-bottom: 1px solid var(--border-default);
  margin-bottom: 12px;
}

.brand-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border-radius: 6px;
  background: var(--brand-primary);
  color: #fff;
  font-size: 11px;
  font-weight: 800;
}

.sidebar-title {
  font-weight: 700;
  font-size: 15px;
}

.sidebar-nav {
  display: flex;
  flex-direction: column;
  gap: 4px;
  flex: 1;
}

.sidebar-nav a {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 12px;
  border-radius: 8px;
  text-decoration: none;
  font-size: 14px;
  font-weight: 500;
  color: var(--text-secondary);
}

.sidebar-nav a:hover,
.sidebar-nav a.active {
  background: var(--bg-subtle);
  color: var(--text-primary);
}

.sidebar-footer {
  padding-top: 12px;
  border-top: 1px solid var(--border-default);
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.admin-content {
  flex: 1;
  padding: 24px 28px;
  overflow-x: auto;
}
</style>
