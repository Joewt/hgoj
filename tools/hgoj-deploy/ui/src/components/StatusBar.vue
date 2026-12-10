<script setup lang="ts">
import { computed } from 'vue'
import {
  APP_VERSION,
  copyText,
  dockerOnline,
  isServer,
  judgeSlots,
  navItems,
  serverUrl,
  state,
  statusMeta,
  totalMachines,
  totalSlots,
} from '../store'

const dataDir = computed(() => state.config?.dataDir ?? '')

const judgePart = computed(() =>
  isServer.value ? `判题 ${totalMachines.value} 台 / ${totalSlots.value} 位` : `判题位 ${judgeSlots.value} · ${statusMeta.value.label}`,
)

async function copyDataDir(): Promise<void> {
  if (dataDir.value) await copyText(dataDir.value, '数据目录已复制')
}

async function copyServer(): Promise<void> {
  if (serverUrl.value) await copyText(serverUrl.value, '地址已复制')
}
</script>

<template>
  <footer class="statusbar">
    <span class="dot" :class="dockerOnline ? 'ok' : 'danger'" />
    <span>Docker {{ dockerOnline ? '正常' : '未运行' }}</span>
    <span class="sep">·</span>
    <span>{{ judgePart }}</span>
    <span class="sep">·</span>
    <button
      v-if="isServer"
      type="button"
      class="link path"
      :title="dataDir"
      @click="copyDataDir"
    >
      数据目录 {{ dataDir }}
    </button>
    <button v-else type="button" class="link path" :title="serverUrl" @click="copyServer">
      主控端 {{ serverUrl.replace(/^https?:\/\//, '') }}
    </button>
    <span class="grow" />
    <span>Ctrl+1…{{ navItems.length }} 切换</span>
    <span class="sep">·</span>
    <span>v{{ APP_VERSION }}</span>
  </footer>
</template>
