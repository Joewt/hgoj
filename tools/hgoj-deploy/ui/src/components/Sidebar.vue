<script setup lang="ts">
import Icon from './Icon.vue'
import {
  isServer,
  localJudges,
  navItems,
  serverUrl,
  setView,
  state,
  statusMeta,
  toggleTheme,
  totalMachines,
} from '../store'
import type { ViewId } from '../store'

function badge(id: ViewId): string {
  if (id === 'judges' && isServer.value) return String(totalMachines.value)
  if (id === 'services') return String(4 + localJudges.value.length)
  return ''
}

function footSubtitle(): string {
  if (isServer.value) {
    const docker = state.status?.docker
    return docker?.daemonRunning ? `Docker ${docker.version || '已连接'}` : 'Docker 未运行'
  }
  return serverUrl.value.replace(/^https?:\/\//, '') || '未配置主控端'
}
</script>

<template>
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-mark">H</div>
      <div class="brand-text">
        <div class="brand-name">HGOJ Deploy</div>
        <div class="brand-sub">内网比赛部署与运维</div>
      </div>
    </div>
    <div class="role-line">
      <span class="role-chip">{{ isServer ? '主控端' : '判题机' }}</span>
    </div>
    <nav class="nav">
      <button
        v-for="item in navItems"
        :key="item.id"
        type="button"
        class="nav-item"
        :class="{ active: state.view === item.id }"
        @click="setView(item.id)"
      >
        <Icon :name="item.icon" :size="18" />
        <span>{{ item.label }}</span>
        <span v-if="badge(item.id)" class="nav-badge">{{ badge(item.id) }}</span>
      </button>
    </nav>
    <div class="sidebar-foot">
      <div class="mini-status">
        <span class="dot" :class="statusMeta.dot" />
        <div class="grow">
          <strong>{{ statusMeta.label }}</strong>
          <span>{{ footSubtitle() }}</span>
        </div>
      </div>
      <button type="button" class="theme-btn" @click="toggleTheme">
        <Icon :name="state.theme === 'dark' ? 'sun' : 'moon'" :size="15" />
        <span>{{ state.theme === 'dark' ? '浅色主题' : '深色主题' }}</span>
      </button>
    </div>
  </aside>
</template>
