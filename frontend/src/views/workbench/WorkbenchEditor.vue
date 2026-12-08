<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { EditorView, basicSetup } from 'codemirror'
import { Compartment, EditorState, RangeSet, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, GutterMarker, gutter, keymap } from '@codemirror/view'
import { cpp } from '@codemirror/lang-cpp'
import { java } from '@codemirror/lang-java'
import { python } from '@codemirror/lang-python'
import { go } from '@codemirror/lang-go'
import { rust } from '@codemirror/lang-rust'
import { oneDark } from '@codemirror/theme-one-dark'
import { useThemeStore } from '@/stores/theme'
import { resolveDesktopWsUrl, type CompileDiagnostic } from '@/utils/desktop'

const props = withDefaults(
  defineProps<{
    modelValue: string
    languageCode: string
    workspaceId: string
    fileName: string
    fontSize?: number
    breakpoints: number[]
    activeDebugLine?: number | null
    lspEnabled?: boolean
  }>(),
  {
    fontSize: 14,
    activeDebugLine: null,
    lspEnabled: true,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
  'toggle-breakpoint': [line: number]
  'lsp-status': [status: 'off' | 'indexing' | 'ready']
  'lsp-diagnostics': [items: CompileDiagnostic[]]
  save: []
}>()

const hostRef = ref<HTMLElement | null>(null)
const themeStore = useThemeStore()

let view: EditorView | null = null
let lspSocket: WebSocket | null = null
let lspConnectSeq = 0
let lspSeq = 1
let lspDocVersion = 1
let lspMainUri = ''
let lspChangeTimer: ReturnType<typeof setTimeout> | null = null

const langCompartment = new Compartment()
const themeCompartment = new Compartment()
const fontCompartment = new Compartment()

const setBreakpointsEffect = StateEffect.define<number[]>()
const setActiveLineEffect = StateEffect.define<number | null>()

class BreakpointMarker extends GutterMarker {
  toDOM() {
    const el = document.createElement('span')
    el.className = 'wb-bp-dot'
    el.title = 'Breakpoint'
    return el
  }
}

const bpMarker = new BreakpointMarker()

const breakpointField = StateField.define<RangeSet<GutterMarker>>({
  create: () => RangeSet.empty,
  update(set, tr) {
    let next = set.map(tr.changes)
    for (const e of tr.effects) {
      if (e.is(setBreakpointsEffect)) {
        const sorted = [...new Set(e.value)].filter((l) => l >= 1 && l <= tr.state.doc.lines).sort((a, b) => a - b)
        const ranges = sorted.map((lineNo) => bpMarker.range(tr.state.doc.line(lineNo).from))
        next = RangeSet.of(ranges, true)
      }
    }
    return next
  },
})

const activeLineDeco = Decoration.line({ class: 'wb-debug-active-line' })

const activeLineField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    let next = deco.map(tr.changes)
    for (const e of tr.effects) {
      if (e.is(setActiveLineEffect)) {
        if (e.value && e.value >= 1 && e.value <= tr.state.doc.lines) {
          const line = tr.state.doc.line(e.value)
          next = Decoration.set([activeLineDeco.range(line.from)])
        } else {
          next = Decoration.none
        }
      }
    }
    return next
  },
  provide: (f) => EditorView.decorations.from(f),
})

function langExtension(code: string) {
  switch (code) {
    case 'c':
    case 'cpp':
      return cpp()
    case 'java':
      return java()
    case 'python':
      return python()
    case 'go':
      return go()
    case 'rust':
      return rust()
    default:
      return cpp()
  }
}

function themeExtension(dark: boolean) {
  const base = EditorView.theme({
    '&': { backgroundColor: 'var(--bg-surface)', color: 'var(--text-primary)', height: '100%' },
    '.cm-gutters': {
      backgroundColor: 'var(--bg-subtle)',
      color: 'var(--text-secondary)',
      borderRight: '1px solid var(--border-default)',
    },
    '.cm-wb-bp-gutter': { width: '16px', cursor: 'pointer' },
    '.wb-bp-dot': {
      display: 'inline-block',
      width: '9px',
      height: '9px',
      borderRadius: '50%',
      backgroundColor: 'var(--verdict-wa)',
      marginLeft: '3px',
      marginTop: '4px',
    },
    '.wb-debug-active-line': {
      backgroundColor: 'var(--accent-blue-bg)',
    },
  })
  return dark ? [oneDark, base] : base
}

function fontExtension(size: number) {
  return EditorView.theme({
    '&': { fontSize: `${size}px`, height: '100%' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', overflow: 'auto' },
  })
}

function disconnectLsp() {
  lspConnectSeq += 1
  if (lspChangeTimer) {
    clearTimeout(lspChangeTimer)
    lspChangeTimer = null
  }
  if (lspSocket) {
    try {
      lspSocket.close()
    } catch {
      // ignore
    }
    lspSocket = null
  }
  lspMainUri = ''
  emit('lsp-status', 'off')
}

function sendLspJson(payload: Record<string, unknown>) {
  if (lspSocket && lspSocket.readyState === WebSocket.OPEN) {
    lspSocket.send(JSON.stringify(payload))
  }
}

async function connectLsp() {
  disconnectLsp()
  if (!props.lspEnabled || !props.workspaceId || typeof WebSocket === 'undefined') {
    return
  }
  const gen = lspConnectSeq
  emit('lsp-status', 'indexing')
  try {
    const wsUrl = await resolveDesktopWsUrl('lsp')
    if (gen !== lspConnectSeq) return
    const ws = new WebSocket(wsUrl)
    lspSocket = ws
    ws.onopen = () => {
      ws.send(
        JSON.stringify({
          type: 'init',
          language: props.languageCode,
          workspace: props.workspaceId,
          main_file: props.fileName,
        }),
      )
    }
    ws.onmessage = (ev) => {
      if (typeof ev.data !== 'string') return
      try {
        const msg = JSON.parse(ev.data) as Record<string, unknown>
        if (msg.type === 'ready') {
          lspMainUri = String(msg.main_uri ?? '')
          lspDocVersion = 1
          sendLspJson({
            jsonrpc: '2.0',
            id: lspSeq++,
            method: 'initialize',
            params: {
              processId: null,
              rootUri: msg.root_uri ?? null,
              capabilities: {},
            },
          })
          return
        }
        if (msg.type === 'error') {
          emit('lsp-status', 'off')
          return
        }
        if (msg.result && typeof msg.id === 'number' && msg.id === 1) {
          sendLspJson({ jsonrpc: '2.0', method: 'initialized', params: {} })
          if (lspMainUri) {
            sendLspJson({
              jsonrpc: '2.0',
              method: 'textDocument/didOpen',
              params: {
                textDocument: {
                  uri: lspMainUri,
                  languageId: props.languageCode,
                  version: lspDocVersion,
                  text: props.modelValue,
                },
              },
            })
          }
          emit('lsp-status', 'ready')
          return
        }
        if (msg.method === 'textDocument/publishDiagnostics' && msg.params && typeof msg.params === 'object') {
          const params = msg.params as { diagnostics?: Array<{ range?: { start?: { line?: number; character?: number } }; severity?: number; message?: string }> }
          const items: CompileDiagnostic[] = (params.diagnostics ?? []).map((d) => ({
            file: props.fileName,
            line: (d.range?.start?.line ?? 0) + 1,
            column: (d.range?.start?.character ?? 0) + 1,
            severity: d.severity === 2 ? 'warning' : d.severity === 3 ? 'info' : 'error',
            message: d.message ?? '',
          }))
          emit('lsp-diagnostics', items)
        }
      } catch {
        // ignore non-json frames
      }
    }
    ws.onerror = () => emit('lsp-status', 'off')
    ws.onclose = () => {
      if (lspSocket === ws) {
        lspSocket = null
        emit('lsp-status', 'off')
      }
    }
  } catch {
    emit('lsp-status', 'off')
  }
}

function scheduleLspChange(text: string) {
  if (!lspMainUri || !lspSocket || lspSocket.readyState !== WebSocket.OPEN) return
  if (lspChangeTimer) clearTimeout(lspChangeTimer)
  lspChangeTimer = setTimeout(() => {
    lspDocVersion += 1
    sendLspJson({
      jsonrpc: '2.0',
      method: 'textDocument/didChange',
      params: {
        textDocument: { uri: lspMainUri, version: lspDocVersion },
        contentChanges: [{ text }],
      },
    })
  }, 300)
}

function jumpToLine(lineNo: number) {
  if (!view) return
  const clamped = Math.max(1, Math.min(lineNo, view.state.doc.lines))
  const line = view.state.doc.line(clamped)
  view.dispatch({
    selection: { anchor: line.from },
    effects: EditorView.scrollIntoView(line.from, { y: 'center' }),
  })
  view.focus()
}

function toggleBreakpointAtCursor() {
  if (!view) return
  const lineNo = view.state.doc.lineAt(view.state.selection.main.head).number
  emit('toggle-breakpoint', lineNo)
}

defineExpose({ jumpToLine, toggleBreakpointAtCursor })

onMounted(() => {
  if (!hostRef.value) return
  const bpGutter = gutter({
    class: 'cm-wb-bp-gutter',
    markers: (v) => v.state.field(breakpointField),
    domEventHandlers: {
      mousedown(v, line) {
        const lineNo = v.state.doc.lineAt(line.from).number
        emit('toggle-breakpoint', lineNo)
        return true
      },
    },
  })

  const state = EditorState.create({
    doc: props.modelValue,
    extensions: [
      breakpointField,
      activeLineField,
      bpGutter,
      basicSetup,
      langCompartment.of(langExtension(props.languageCode)),
      themeCompartment.of(themeExtension(themeStore.isDark)),
      fontCompartment.of(fontExtension(props.fontSize)),
      keymap.of([
        {
          key: 'Mod-s',
          run: () => {
            emit('save')
            return true
          },
        },
        {
          key: 'F9',
          run: () => {
            toggleBreakpointAtCursor()
            return true
          },
        },
      ]),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          const text = update.state.doc.toString()
          emit('update:modelValue', text)
          scheduleLspChange(text)
        }
      }),
    ],
  })
  view = new EditorView({ state, parent: hostRef.value })
  view.dispatch({
    effects: [
      setBreakpointsEffect.of(props.breakpoints),
      setActiveLineEffect.of(props.activeDebugLine),
    ],
  })
  connectLsp()
})

watch(
  () => props.modelValue,
  (val) => {
    if (!view) return
    const current = view.state.doc.toString()
    if (val !== current) {
      view.dispatch({ changes: { from: 0, to: current.length, insert: val } })
    }
  },
)

watch(
  () => props.breakpoints,
  (lines) => {
    view?.dispatch({ effects: setBreakpointsEffect.of(lines) })
  },
  { deep: true },
)

watch(
  () => props.activeDebugLine,
  (line) => {
    view?.dispatch({ effects: setActiveLineEffect.of(line ?? null) })
    if (line) jumpToLine(line)
  },
)

watch(
  () => props.languageCode,
  (code) => {
    view?.dispatch({ effects: langCompartment.reconfigure(langExtension(code)) })
    connectLsp()
  },
)

watch(
  () => [props.workspaceId, props.fileName, props.lspEnabled],
  () => {
    connectLsp()
  },
)

watch(
  () => themeStore.isDark,
  (dark) => {
    view?.dispatch({ effects: themeCompartment.reconfigure(themeExtension(dark)) })
  },
)

watch(
  () => props.fontSize,
  (size) => {
    view?.dispatch({ effects: fontCompartment.reconfigure(fontExtension(size)) })
  },
)

onBeforeUnmount(() => {
  disconnectLsp()
  view?.destroy()
  view = null
})
</script>

<template>
  <div ref="hostRef" class="wb-editor-host" />
</template>

<style scoped>
.wb-editor-host {
  height: 100%;
  width: 100%;
  overflow: hidden;
}
</style>
