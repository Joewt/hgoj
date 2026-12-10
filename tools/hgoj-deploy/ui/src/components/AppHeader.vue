<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import Icon from './Icon.vue'
import {
  VIEW_META,
  copyText,
  isServer,
  minimizeToTray,
  openDoctor,
  openUrl,
  serverRunning,
  serverUrl,
  startJudgeFlow,
  state,
  statusMeta,
  viewSubtitle,
} from '../store'

const menuOpen = ref(false)
const menuRef = ref<HTMLElement | null>(null)

const title = computed(() => VIEW_META[state.view].title)

const primaryLabel = computed(() => (isServer.value ? '打开比赛系统' : '重新连接'))
const primaryDisabled = computed(() => isServer.value && !serverRunning.value)

async function runPrimary(): Promise<void> {
  if (isServer.value) {
    if (serverRunning.value) await openUrl(serverUrl.value)
    return
  }
  await startJudgeFlow()
}

async function copyAddress(): Promise<void> {
  menuOpen.value = false
  await copyText(serverUrl.value, isServer.value ? '内网地址已复制' : '主控端地址已复制')
}

async function minimize(): Promise<void> {
  menuOpen.value = false
  await minimizeToTray()
}

function onDocumentClick(event: MouseEvent): void {
  if (!menuRef.value) return
  if (menuRef.value.contains(event.target as Node)) return
  menuOpen.value = false
}

onMounted(() => document.addEventListener('click', onDocumentClick))
onUnmounted(() => document.removeEventListener('click', onDocumentClick))
</script>

<template>
  <header class="header">
    <div>
      <h1>{{ title }}</h1>
      <p>{{ viewSubtitle() }}</p>
    </div>
    <div class="header-actions">
      <span class="pill" :class="statusMeta.pill">
        <span class="dot" :class="statusMeta.dot" />
        {{ statusMeta.label }}
      </span>
      <button type="button" class="btn primary" :disabled="primaryDisabled" @click="runPrimary">
        <Icon :name="isServer ? 'external' : 'rotate'" :size="15" />
        {{ primaryLabel }}
      </button>
      <div ref="menuRef" class="menu-wrap">
        <button
          type="button"
          class="icon-btn"
          aria-label="更多"
          @click.stop="menuOpen = !menuOpen"
        >
          <Icon name="more" :size="18" />
        </button>
        <div v-if="menuOpen" class="menu-pop">
          <button type="button" class="menu-item" @click="menuOpen = false; openDoctor()">
            <Icon name="shield" :size="15" />诊断
          </button>
          <button type="button" class="menu-item" @click="copyAddress">
            <Icon name="copy" :size="15" />{{ isServer ? '复制内网地址' : '复制主控端地址' }}
          </button>
          <button type="button" class="menu-item" @click="minimize">
            <Icon name="tray" :size="15" />最小化到托盘
          </button>
        </div>
      </div>
    </div>
  </header>
</template>
