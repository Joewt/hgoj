<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessageBox } from 'element-plus'
import { resolveDesktopWsUrl } from '@/utils/desktop'

interface TermTab {
  id: number
  title: string
  status: 'connecting' | 'connected' | 'exited'
  output: string
  ws: WebSocket | null
}

const props = defineProps<{
  workspaceId: string
}>()

const { t } = useI18n()
const tabs = ref<TermTab[]>([])
const activeTabId = ref<number>(0)
const commandInput = ref('')
const outputEl = ref<HTMLElement | null>(null)
let nextTabSeq = 1
let unmounted = false
const decoder = new TextDecoder('utf-8')

function stripAnsi(raw: string): string {
  // Strip ANSI CSI/OSC/charset sequences and normalize CRLF for clean text rendering.
  // eslint-disable-next-line no-control-regex
  return raw
    .replace(/\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][0-9A-Za-z]|\x1b[=>]/g, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '')
}

function findTab(id: number): TermTab | undefined {
  return tabs.value.find((tab) => tab.id === id)
}

function currentTab(): TermTab | undefined {
  return findTab(activeTabId.value)
}

const currentTabOutput = computed(() => {
  const tab = currentTab()
  if (!tab) return ''
  if (tab.output) return tab.output
  if (tab.status === 'connecting') return t('workbench.terminal.connecting')
  if (tab.status === 'connected') return t('workbench.terminal.connected')
  return `[${t('workbench.terminal.exited')}]`
})

function appendOutput(tabId: number, chunk: string) {
  const tab = findTab(tabId)
  if (!tab) return
  const merged = tab.output + stripAnsi(chunk)
  tab.output = merged.length > 120000 ? merged.slice(-100000) : merged
  void nextTick(() => {
    if (outputEl.value) {
      outputEl.value.scrollTop = outputEl.value.scrollHeight
    }
  })
}

async function createTab() {
  const id = nextTabSeq++
  tabs.value.push({
    id,
    title: `Shell #${id}`,
    status: 'connecting',
    output: '',
    ws: null,
  })
  activeTabId.value = id

  if (typeof WebSocket === 'undefined') return
  const wsUrl = await resolveDesktopWsUrl('pty')
  const reactiveTab = findTab(id)
  if (unmounted || !reactiveTab) return

  const ws = new WebSocket(wsUrl)
  ws.binaryType = 'arraybuffer'
  reactiveTab.ws = ws

  ws.onopen = () => {
    ws.send(
      JSON.stringify({
        type: 'init',
        workspace: props.workspaceId,
        cols: 100,
        rows: 24,
      }),
    )
  }
  ws.onmessage = (ev) => {
    const target = findTab(id)
    if (!target) return
    if (
      ev.data instanceof ArrayBuffer ||
      ArrayBuffer.isView(ev.data) ||
      Object.prototype.toString.call(ev.data) === '[object ArrayBuffer]'
    ) {
      const bytes = ArrayBuffer.isView(ev.data)
        ? new Uint8Array(ev.data.buffer, ev.data.byteOffset, ev.data.byteLength)
        : new Uint8Array(ev.data as ArrayBuffer)
      if (target.status === 'connecting') {
        target.status = 'connected'
      }
      appendOutput(id, decoder.decode(bytes, { stream: true }))
      return
    }
    if (typeof Blob !== 'undefined' && ev.data instanceof Blob) {
      void ev.data.arrayBuffer().then((buf) => {
        const cur = findTab(id)
        if (!cur) return
        if (cur.status === 'connecting') {
          cur.status = 'connected'
        }
        appendOutput(id, decoder.decode(new Uint8Array(buf), { stream: true }))
      })
      return
    }
    if (typeof ev.data === 'string') {
      try {
        const msg = JSON.parse(ev.data) as { type?: string; message?: string }
        if (msg.type === 'ready') {
          target.status = 'connected'
        } else if (msg.type === 'exit') {
          target.status = 'exited'
          appendOutput(id, `\n[${t('workbench.terminal.exited')}]\n`)
        } else if (msg.type === 'error') {
          target.status = 'exited'
          appendOutput(id, `\n${msg.message ?? 'PTY error'}\n`)
        }
      } catch {
        appendOutput(id, ev.data)
      }
    }
  }
  ws.onerror = () => {
    const target = findTab(id)
    if (target && target.status === 'connecting') {
      target.status = 'exited'
      appendOutput(id, `${t('workbench.terminal.connectFailed')}\n`)
    }
  }
  ws.onclose = () => {
    const target = findTab(id)
    if (!target) return
    if (target.status === 'connecting') {
      target.status = 'exited'
      if (!target.output) {
        appendOutput(id, `${t('workbench.terminal.connectFailed')}\n`)
      }
    } else {
      target.status = 'exited'
    }
  }
}

function closeTab(id: number) {
  const idx = tabs.value.findIndex((item) => item.id === id)
  if (idx === -1) return
  const [removed] = tabs.value.splice(idx, 1)
  try {
    removed.ws?.send(JSON.stringify({ type: 'close' }))
    removed.ws?.close()
  } catch {
    // ignore
  }
  if (activeTabId.value === id) {
    activeTabId.value = tabs.value[0]?.id ?? 0
  }
}

function sendRawBytes(text: string) {
  const tab = currentTab()
  if (!tab?.ws || tab.ws.readyState !== WebSocket.OPEN) return
  tab.ws.send(new TextEncoder().encode(text))
}

function sendCommandLine() {
  const line = commandInput.value
  commandInput.value = ''
  sendRawBytes(`${line}\r`)
}

function sendCtrlC() {
  sendRawBytes('\x03')
}

function clearOutput() {
  const tab = currentTab()
  if (tab) tab.output = ''
}

async function handlePaste(ev: ClipboardEvent) {
  const text = ev.clipboardData?.getData('text') ?? ''
  if (!/[\r\n\x00-\x1f]/.test(text)) return
  ev.preventDefault()
  try {
    await ElMessageBox.confirm(
      t('workbench.terminal.pasteConfirmBody'),
      t('workbench.terminal.pasteConfirmTitle'),
      { type: 'warning' },
    )
    sendRawBytes(text)
  } catch {
    // cancelled by user
  }
}

onMounted(() => {
  void createTab()
})

onBeforeUnmount(() => {
  unmounted = true
  for (const tab of tabs.value) {
    try {
      tab.ws?.send(JSON.stringify({ type: 'close' }))
      tab.ws?.close()
    } catch {
      // ignore
    }
  }
})
</script>

<template>
  <div class="term-wrap">
    <div class="term-notice">{{ t('workbench.terminal.securityNotice') }}</div>
    <div class="term-bar">
      <div class="term-tabs">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          type="button"
          class="term-tab"
          :class="{ active: tab.id === activeTabId }"
          @click="activeTabId = tab.id"
        >
          <span>{{ tab.title }}</span>
          <span v-if="tabs.length > 1" class="term-tab-close" @click.stop="closeTab(tab.id)">×</span>
        </button>
        <el-button size="small" text @click="createTab">+ {{ t('workbench.terminal.newTab') }}</el-button>
      </div>
      <div class="term-actions">
        <el-button size="small" text @click="sendCtrlC">{{ t('workbench.terminal.sendCtrlC') }}</el-button>
        <el-button size="small" text @click="clearOutput">{{ t('workbench.terminal.clear') }}</el-button>
      </div>
    </div>

    <pre ref="outputEl" class="term-output mono">{{ currentTabOutput }}</pre>

    <form class="term-input-row" @submit.prevent="sendCommandLine">
      <span class="term-prompt mono">$</span>
      <input
        v-model="commandInput"
        class="term-input mono"
        :placeholder="t('workbench.terminal.inputPlaceholder')"
        @paste="handlePaste"
      />
    </form>
  </div>
</template>

<style scoped>
.term-wrap {
  display: flex;
  flex-direction: column;
  height: 100%;
  gap: var(--space-2);
}

.term-notice {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}

.term-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.term-tabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

.term-tab {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  cursor: pointer;
}

.term-tab.active {
  border-color: var(--brand-primary);
  color: var(--brand-primary);
  background: var(--accent-blue-bg);
}

.term-tab-close {
  margin-left: var(--space-1);
  font-weight: var(--fw-bold);
}

.term-actions {
  display: inline-flex;
  gap: var(--space-1);
}

.term-output {
  flex: 1;
  min-height: 0;
  margin: 0;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: var(--fs-xs);
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-word;
}

.term-input-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
}

.term-prompt {
  color: var(--brand-primary);
  font-weight: var(--fw-bold);
}

.term-input {
  flex: 1;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text-primary);
  font-size: var(--fs-xs);
}
</style>
