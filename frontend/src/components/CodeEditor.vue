<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { EditorView, basicSetup } from 'codemirror'
import { Compartment, EditorState } from '@codemirror/state'
import { keymap } from '@codemirror/view'
import { cpp } from '@codemirror/lang-cpp'
import { java } from '@codemirror/lang-java'
import { python } from '@codemirror/lang-python'
import { go } from '@codemirror/lang-go'
import { rust } from '@codemirror/lang-rust'
import { oneDark } from '@codemirror/theme-one-dark'
import { useThemeStore } from '@/stores/theme'

const props = withDefaults(
  defineProps<{
    modelValue: string
    languageCode: string
    readOnly?: boolean
    fontSize?: number
  }>(),
  {
    readOnly: false,
    fontSize: 14,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
  submit: []
}>()

const hostRef = ref<HTMLElement | null>(null)
const themeStore = useThemeStore()

let view: EditorView | null = null
const langCompartment = new Compartment()
const themeCompartment = new Compartment()
const readOnlyCompartment = new Compartment()
const fontCompartment = new Compartment()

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
  const surfaceAlign = EditorView.theme({
    '&': { backgroundColor: 'var(--bg-surface)', color: 'var(--text-primary)' },
    '.cm-gutters': {
      backgroundColor: 'var(--bg-subtle)',
      color: 'var(--text-secondary)',
      borderRight: '1px solid var(--border-default)',
    },
  })
  return dark ? [oneDark, surfaceAlign] : surfaceAlign
}

function fontExtension(size: number) {
  return EditorView.theme({
    '&': { fontSize: `${size}px`, height: '100%' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', overflow: 'auto' },
  })
}

onMounted(() => {
  if (!hostRef.value) return
  const state = EditorState.create({
    doc: props.modelValue,
    extensions: [
      basicSetup,
      langCompartment.of(langExtension(props.languageCode)),
      themeCompartment.of(themeExtension(themeStore.isDark)),
      readOnlyCompartment.of(EditorState.readOnly.of(props.readOnly)),
      fontCompartment.of(fontExtension(props.fontSize)),
      keymap.of([
        {
          key: 'Mod-Enter',
          run: () => {
            if (!props.readOnly) emit('submit')
            return true
          },
        },
      ]),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          emit('update:modelValue', update.state.doc.toString())
        }
      }),
    ],
  })
  view = new EditorView({ state, parent: hostRef.value })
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
  () => props.languageCode,
  (code) => {
    view?.dispatch({ effects: langCompartment.reconfigure(langExtension(code)) })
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
  view?.destroy()
  view = null
})
</script>

<template>
  <div ref="hostRef" class="code-editor-host" />
</template>

<style scoped>
.code-editor-host {
  height: 100%;
  width: 100%;
  overflow: hidden;
}
</style>
