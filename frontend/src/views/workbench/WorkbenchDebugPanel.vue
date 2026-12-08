<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { resolveDesktopWsUrl, type CompileDiagnostic } from '@/utils/desktop'

export interface DebugVariable {
  name: string
  value: string
  type?: string
  variablesReference: number
  children?: DebugVariable[]
}

export interface DebugFrame {
  id: number
  name: string
  source?: string
  line?: number
}

const props = defineProps<{
  workspaceId: string
  languageCode: string
  mainFile: string
  breakpoints: number[]
}>()

const emit = defineEmits<{
  'active-line': [line: number | null]
  'jump-line': [line: number]
  'compile-error': [diagnostics: CompileDiagnostic[], stderr: string]
  'status-change': [status: 'idle' | 'starting' | 'running' | 'stopped' | 'terminated']
}>()

const { t } = useI18n()

const status = ref<'idle' | 'starting' | 'running' | 'stopped' | 'terminated'>('idle')
const currentThreadId = ref(1)
const currentFrameId = ref<number | null>(null)
const stoppedLine = ref<number | null>(null)
const frames = ref<DebugFrame[]>([])
const variables = ref<DebugVariable[]>([])
const consoleLines = ref<string[]>([])
const watchExpr = ref('')

let ws: WebSocket | null = null
let seq = 1
let launchMeta: { program: string; source: string; cwd: string } | null = null
const pendingReq = new Map<number, (resp: Record<string, unknown>) => void>()

const isRunningOrStopped = computed(
  () => status.value === 'starting' || status.value === 'running' || status.value === 'stopped',
)

function setStatus(next: typeof status.value) {
  status.value = next
  emit('status-change', next)
}

function sendDap(command: string, args: Record<string, unknown> = {}): Promise<Record<string, unknown>> {
  return new Promise((resolve, reject) => {
    if (!ws || ws.readyState !== WebSocket.OPEN) {
      reject(new Error('DAP socket closed'))
      return
    }
    const id = seq++
    pendingReq.set(id, resolve)
    ws.send(JSON.stringify({ seq: id, type: 'request', command, arguments: args }))
  })
}

function sendDapNoWait(command: string, args: Record<string, unknown> = {}) {
  if (!ws || ws.readyState !== WebSocket.OPEN) return
  const id = seq++
  ws.send(JSON.stringify({ seq: id, type: 'request', command, arguments: args }))
}

async function refreshStackAndVars(threadId: number) {
  try {
    const st = await sendDap('stackTrace', { threadId, startFrame: 0, levels: 12 })
    const body = st.body as { stackFrames?: Array<{ id: number; name: string; source?: { path?: string }; line?: number }> } | undefined
    frames.value = (body?.stackFrames ?? []).map((f) => ({
      id: f.id,
      name: f.name,
      source: f.source?.path,
      line: f.line,
    }))
    const top = frames.value[0]
    if (top) {
      await selectFrame(top)
    }
  } catch {
    // ignore transient dap error
  }
}

async function selectFrame(frame: DebugFrame) {
  currentFrameId.value = frame.id
  stoppedLine.value = frame.line ?? null
  emit('active-line', stoppedLine.value)
  try {
    const sc = await sendDap('scopes', { frameId: frame.id })
    const scopes = ((sc.body as { scopes?: Array<{ name?: string; variablesReference?: number }> })?.scopes ?? []).filter(
      (s) => !String(s.name ?? '').toLowerCase().includes('register'),
    )
    const collected: DebugVariable[] = []
    for (const scope of scopes) {
      if (!scope.variablesReference || scope.variablesReference <= 0) continue
      const vr = await sendDap('variables', { variablesReference: scope.variablesReference })
      const list = (vr.body as { variables?: Array<{ name: string; value: string; type?: string; variablesReference?: number }> })?.variables ?? []
      for (const v of list) {
        collected.push({
          name: v.name,
          value: v.value,
          type: v.type,
          variablesReference: v.variablesReference ?? 0,
        })
      }
    }
    variables.value = collected
  } catch {
    // ignore
  }
}

async function expandVariable(item: DebugVariable) {
  if (item.variablesReference <= 0 || item.children) return
  try {
    const vr = await sendDap('variables', { variablesReference: item.variablesReference })
    const list = (vr.body as { variables?: Array<{ name: string; value: string; type?: string; variablesReference?: number }> })?.variables ?? []
    item.children = list.map((v) => ({
      name: v.name,
      value: v.value,
      type: v.type,
      variablesReference: v.variablesReference ?? 0,
    }))
  } catch {
    // ignore
  }
}

async function startDebug() {
  stopDebug()
  if (typeof WebSocket === 'undefined') return
  frames.value = []
  variables.value = []
  consoleLines.value = []
  stoppedLine.value = null
  emit('active-line', null)
  setStatus('starting')

  const wsUrl = await resolveDesktopWsUrl('dap')
  const sock = new WebSocket(wsUrl)
  ws = sock

  sock.onopen = () => {
    sock.send(
      JSON.stringify({
        type: 'init',
        language: props.languageCode,
        workspace: props.workspaceId,
        main_file: props.mainFile,
      }),
    )
  }

  sock.onmessage = async (ev) => {
    if (typeof ev.data !== 'string') return
    let msg: Record<string, unknown>
    try {
      msg = JSON.parse(ev.data) as Record<string, unknown>
    } catch {
      return
    }

    if (msg.type === 'compile_error') {
      const comp = msg.compile as { diagnostics?: CompileDiagnostic[]; stderr?: string } | undefined
      emit('compile-error', comp?.diagnostics ?? [], comp?.stderr ?? '')
      stopDebug()
      return
    }
    if (msg.type === 'error') {
      ElMessage.error(String(msg.message ?? 'DAP error'))
      stopDebug()
      return
    }
    if (msg.type === 'ready') {
      launchMeta = {
        program: String(msg.program ?? ''),
        source: String(msg.source ?? ''),
        cwd: String(msg.cwd ?? ''),
      }
      try {
        await sendDap('initialize', {
          clientID: 'hgoj-desktop',
          clientName: 'HGOJ Desktop Workbench',
          adapterID: 'hgoj',
          linesStartAt1: true,
          columnsStartAt1: true,
          pathFormat: 'path',
          supportsVariableType: true,
        })
        await sendDap('setBreakpoints', {
          source: { path: launchMeta.source },
          breakpoints: props.breakpoints.map((line) => ({ line })),
        })
        // Non-blocking launch + configurationDone (compatible with both lldb-dap & gdb --interpreter=dap)
        setStatus('running')
        sendDapNoWait('launch', {
          program: launchMeta.program,
          args: [],
          cwd: launchMeta.cwd,
          stopOnEntry: props.breakpoints.length === 0,
          console: 'internalConsole',
        })
        sendDapNoWait('configurationDone', {})
      } catch (e: unknown) {
        ElMessage.error(e instanceof Error ? e.message : 'DAP initialize failed')
        stopDebug()
      }
      return
    }

    if (msg.type === 'response') {
      const reqSeq = Number(msg.request_seq ?? -1)
      const resolver = pendingReq.get(reqSeq)
      if (resolver) {
        pendingReq.delete(reqSeq)
        resolver(msg)
      }
      return
    }

    if (msg.type === 'event') {
      const eventName = String(msg.event ?? '')
      const body = (msg.body ?? {}) as Record<string, unknown>
      if (eventName === 'stopped') {
        currentThreadId.value = Number(body.threadId ?? 1)
        setStatus('stopped')
        await refreshStackAndVars(currentThreadId.value)
      } else if (eventName === 'output') {
        const text = String(body.output ?? '')
        if (text) consoleLines.value.push(text)
      } else if (eventName === 'exited' || eventName === 'terminated') {
        setStatus('terminated')
        stoppedLine.value = null
        emit('active-line', null)
      }
    }
  }

  sock.onclose = () => {
    if (status.value !== 'idle') {
      setStatus('terminated')
    }
    stoppedLine.value = null
    emit('active-line', null)
    pendingReq.clear()
  }
}

function continueRun() {
  if (status.value !== 'stopped') return
  setStatus('running')
  emit('active-line', null)
  sendDapNoWait('continue', { threadId: currentThreadId.value })
}

function stepOver() {
  if (status.value !== 'stopped') return
  setStatus('running')
  sendDapNoWait('next', { threadId: currentThreadId.value })
}

function stepInto() {
  if (status.value !== 'stopped') return
  setStatus('running')
  sendDapNoWait('stepIn', { threadId: currentThreadId.value })
}

function stepOut() {
  if (status.value !== 'stopped') return
  setStatus('running')
  sendDapNoWait('stepOut', { threadId: currentThreadId.value })
}

function stopDebug() {
  if (ws) {
    try {
      sendDapNoWait('disconnect', { terminateDebuggee: true })
      ws.close()
    } catch {
      // ignore
    }
    ws = null
  }
  pendingReq.clear()
  stoppedLine.value = null
  emit('active-line', null)
  setStatus('idle')
}

async function evaluateWatch() {
  const expr = watchExpr.value.trim()
  if (!expr || status.value !== 'stopped') return
  watchExpr.value = ''
  try {
    const res = await sendDap('evaluate', {
      expression: expr,
      frameId: currentFrameId.value ?? undefined,
      context: 'watch',
    })
    const body = res.body as { result?: string } | undefined
    consoleLines.value.push(`> ${expr}\n${body?.result ?? '(empty)'}`)
  } catch (e: unknown) {
    consoleLines.value.push(`> ${expr}\nError: ${e instanceof Error ? e.message : String(e)}`)
  }
}

defineExpose({
  startDebug,
  continueRun,
  stepOver,
  stepInto,
  stepOut,
  stopDebug,
  isRunningOrStopped,
})

onBeforeUnmount(() => {
  stopDebug()
})
</script>

<template>
  <div class="dbg-wrap">
    <div class="dbg-bar">
      <div class="dbg-controls">
        <el-button size="small" type="primary" :disabled="isRunningOrStopped" @click="startDebug">
          {{ t('workbench.debug.start') }}
        </el-button>
        <el-button size="small" :disabled="status !== 'stopped'" @click="continueRun">
          {{ t('workbench.debug.continue') }}
        </el-button>
        <el-button size="small" :disabled="status !== 'stopped'" @click="stepOver">
          {{ t('workbench.debug.stepOver') }}
        </el-button>
        <el-button size="small" :disabled="status !== 'stopped'" @click="stepInto">
          {{ t('workbench.debug.stepInto') }}
        </el-button>
        <el-button size="small" :disabled="status !== 'stopped'" @click="stepOut">
          {{ t('workbench.debug.stepOut') }}
        </el-button>
        <el-button size="small" type="danger" plain :disabled="!isRunningOrStopped" @click="stopDebug">
          {{ t('workbench.debug.stop') }}
        </el-button>
      </div>
      <span class="dbg-status">
        {{
          status === 'stopped' && stoppedLine
            ? t('workbench.debug.statusStopped', { line: stoppedLine })
            : status === 'starting'
              ? t('workbench.debug.statusStarting')
              : status === 'running'
                ? t('workbench.debug.statusRunning')
                : status === 'terminated'
                  ? t('workbench.debug.statusTerminated')
                  : t('workbench.debug.statusIdle')
        }}
      </span>
    </div>

    <div class="dbg-grid">
      <div class="dbg-col">
        <h4>{{ t('workbench.debug.variables') }}</h4>
        <div v-if="variables.length === 0" class="dbg-empty">{{ t('workbench.debug.noVariables') }}</div>
        <ul v-else class="dbg-list mono">
          <li v-for="v in variables" :key="`${v.name}-${v.variablesReference}`" class="dbg-var-item">
            <button
              v-if="v.variablesReference > 0"
              type="button"
              class="dbg-expand"
              @click="expandVariable(v)"
            >
              +
            </button>
            <span class="var-name">{{ v.name }}</span>
            <span class="var-eq">=</span>
            <span class="var-val">{{ v.value }}</span>
            <span v-if="v.type" class="var-type">({{ v.type }})</span>
            <ul v-if="v.children?.length" class="dbg-children">
              <li v-for="child in v.children" :key="child.name">
                <span class="var-name">{{ child.name }}</span> = <span class="var-val">{{ child.value }}</span>
              </li>
            </ul>
          </li>
        </ul>
      </div>

      <div class="dbg-col">
        <h4>{{ t('workbench.debug.callStack') }}</h4>
        <ul class="dbg-list mono">
          <li
            v-for="frame in frames"
            :key="frame.id"
            class="dbg-frame"
            :class="{ active: frame.id === currentFrameId }"
            @click="selectFrame(frame)"
          >
            {{ frame.name }}<span v-if="frame.line">:{{ frame.line }}</span>
          </li>
        </ul>
        <h4 class="sub-head">{{ t('workbench.debug.breakpoints', { count: breakpoints.length }) }}</h4>
        <div v-if="breakpoints.length === 0" class="dbg-empty">{{ t('workbench.debug.noBreakpoints') }}</div>
        <div v-else class="bp-chips">
          <el-tag
            v-for="bp in breakpoints"
            :key="bp"
            size="small"
            class="bp-chip"
            @click="emit('jump-line', bp)"
          >
            {{ t('workbench.debug.lineLabel', { line: bp }) }}
          </el-tag>
        </div>
      </div>

      <div class="dbg-col">
        <h4>{{ t('workbench.debug.watch') }}</h4>
        <pre class="dbg-console mono">{{ consoleLines.join('\n') }}</pre>
        <form class="watch-form" @submit.prevent="evaluateWatch">
          <el-input
            v-model="watchExpr"
            size="small"
            :disabled="status !== 'stopped'"
            :placeholder="t('workbench.debug.watchPlaceholder')"
          />
        </form>
      </div>
    </div>
  </div>
</template>

<style scoped>
.dbg-wrap {
  display: flex;
  flex-direction: column;
  height: 100%;
  gap: var(--space-2);
}

.dbg-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.dbg-controls {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
}

.dbg-status {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.dbg-grid {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 1.2fr 0.9fr 1.1fr;
  gap: var(--space-3);
}

.dbg-col {
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  overflow: auto;
}

.dbg-col h4 {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--text-secondary);
}

.sub-head {
  margin-top: var(--space-3);
}

.dbg-empty {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}

.dbg-list {
  list-style: none;
  margin: 0;
  padding: 0;
  font-size: var(--fs-xs);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.dbg-var-item {
  line-height: var(--lh-normal);
}

.dbg-expand {
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-primary);
  border-radius: var(--radius-sm);
  margin-right: var(--space-1);
  cursor: pointer;
}

.var-name {
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
}

.var-eq {
  margin: 0 var(--space-1);
  color: var(--text-tertiary);
}

.var-type {
  margin-left: var(--space-1);
  color: var(--text-tertiary);
}

.dbg-children {
  list-style: none;
  margin: var(--space-1) 0 0 var(--space-4);
  padding: 0;
}

.dbg-frame {
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.dbg-frame.active {
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
}

.bp-chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}

.bp-chip {
  cursor: pointer;
}

.dbg-console {
  flex: 1;
  min-height: 0;
  margin: 0 0 var(--space-2);
  font-size: var(--fs-xs);
  overflow: auto;
  white-space: pre-wrap;
}

.watch-form {
  margin-top: auto;
}
</style>
