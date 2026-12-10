<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import AppHeader from './components/AppHeader.vue'
import DoctorDrawer from './components/DoctorDrawer.vue'
import ModalHost from './components/ModalHost.vue'
import Sidebar from './components/Sidebar.vue'
import StatusBar from './components/StatusBar.vue'
import TaskModal from './components/TaskModal.vue'
import ToastHost from './components/ToastHost.vue'
import FirstRunWizard from './views/FirstRunWizard.vue'
import OverviewView from './views/OverviewView.vue'
import ServicesView from './views/ServicesView.vue'
import JudgesView from './views/JudgesView.vue'
import LogsView from './views/LogsView.vue'
import BackupsView from './views/BackupsView.vue'
import SettingsView from './views/SettingsView.vue'
import { onDeployEvent } from './api'
import {
  addEvent,
  appendCreationLog,
  bootstrap,
  navItems,
  refreshStatus,
  setView,
  state,
  toast,
  type ViewId,
} from './store'

const views = {
  overview: OverviewView,
  services: ServicesView,
  judges: JudgesView,
  logs: LogsView,
  backups: BackupsView,
  settings: SettingsView,
}

const currentView = computed(() => views[state.view])

let unlisteners: Array<() => void> = []
let clockTimer: number | undefined
let statusTimer: number | undefined

function onKeydown(event: KeyboardEvent): void {
  if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return
  const index = Number(event.key) - 1
  if (!Number.isInteger(index) || index < 0) return
  const item = navItems.value[index]
  if (!item) return
  event.preventDefault()
  setView(item.id as ViewId)
}

function onResize(): void {
  state.compact = window.innerWidth < 1120
}

onMounted(async () => {
  onResize()
  window.addEventListener('resize', onResize)
  document.addEventListener('keydown', onKeydown)
  clockTimer = window.setInterval(() => {
    state.clock = Date.now()
  }, 1000)
  statusTimer = window.setInterval(() => {
    if (state.config?.role === 'server' && state.booted) void refreshStatus(true)
  }, 15000)
  unlisteners.push(await onDeployEvent<string>('deploy://task-log', (line) => {
    appendCreationLog(line)
  }))
  unlisteners.push(await onDeployEvent<null>('deploy://minimized', () => {
    toast('窗口已最小化到托盘，服务仍在运行', 'info')
  }))
  unlisteners.push(await onDeployEvent<null>('deploy://stopped', async () => {
    addEvent('服务已通过托盘停止', 'warn')
    toast('服务已通过托盘停止', 'info')
    await refreshStatus(true)
  }))
})

onUnmounted(() => {
  window.removeEventListener('resize', onResize)
  document.removeEventListener('keydown', onKeydown)
  if (clockTimer !== undefined) window.clearInterval(clockTimer)
  if (statusTimer !== undefined) window.clearInterval(statusTimer)
  for (const unlisten of unlisteners) unlisten()
  unlisteners = []
})
</script>

<template>
  <div v-if="!state.inTauri" class="boot-screen">
    <div class="boot-card">
      <div class="brand">
        <div class="brand-mark">H</div>
        <div class="brand-text">
          <div class="brand-name">HGOJ Deploy</div>
          <div class="brand-sub">内网比赛部署与运维</div>
        </div>
      </div>
      <h1>需要 HGOJ Deploy 桌面客户端</h1>
      <p>
        当前页面运行在浏览器预览中，无法访问本机 Docker、配置文件与系统密钥链，因此不能启动或管理比赛服务。
      </p>
      <p>
        请从 HGOJ Deploy 桌面应用（Tauri 2）打开本界面。开发调试时，请使用 Tauri 的 devUrl
        <code>http://localhost:1420</code> 启动，而不是直接在浏览器中打开构建产物。
      </p>
      <div class="tiny muted">桌面端窗口关闭时会最小化到托盘；退出请使用托盘菜单。</div>
    </div>
  </div>

  <div v-else-if="!state.booted" class="boot-screen">
    <div class="boot-card">
      <div class="row"><span class="boot-spinner" /><strong>正在读取 HGOJ Deploy 配置…</strong></div>
    </div>
  </div>

  <div v-else-if="!state.config" class="boot-screen">
    <div class="boot-card">
      <div class="brand">
        <div class="brand-mark">H</div>
        <div class="brand-text">
          <div class="brand-name">HGOJ Deploy</div>
          <div class="brand-sub">无法加载配置</div>
        </div>
      </div>
      <h1>桌面后端没有响应</h1>
      <p>请在 HGOJ Deploy 桌面客户端中重试；如果问题持续，请检查应用日志。</p>
      <div class="boot-error">{{ state.bootError }}</div>
      <div class="boot-actions">
        <button type="button" class="btn primary" @click="bootstrap">重试</button>
      </div>
    </div>
  </div>

  <div v-else class="app-shell" :class="{ compact: state.compact }">
    <div class="app">
      <Sidebar />
      <main class="main">
        <AppHeader />
        <div class="content">
          <component :is="currentView" />
        </div>
      </main>
    </div>
    <StatusBar />
    <ModalHost />
    <TaskModal />
    <DoctorDrawer />
    <FirstRunWizard v-if="state.wizardOpen" />
    <ToastHost />
  </div>
</template>
