<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Picture, Paperclip, View, Hide, Link, EditPen, Document } from '@element-plus/icons-vue'
import MarkdownView from '@/components/MarkdownView.vue'
import { useAuthStore } from '@/stores/auth'
import { uploadAsset, type AssetPurpose } from '@/api/assets'

const props = withDefaults(
  defineProps<{
    modelValue: string
    rows?: number
    placeholder?: string
    purpose?: AssetPurpose
    scopeId?: number | null
  }>(),
  { rows: 8, placeholder: '', purpose: 'global', scopeId: null },
)
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const { t } = useI18n()
const auth = useAuthStore()
const textarea = ref<HTMLTextAreaElement | null>(null)
const fileInput = ref<HTMLInputElement | null>(null)
const accept = ref('image/png,image/jpeg,image/webp,image/gif,application/pdf,application/zip')
const uploading = ref(false)
const progress = ref(0)
const preview = ref(false)
const dragOver = ref(false)

const IMAGE_TYPES = new Set(['image/png', 'image/jpeg', 'image/webp', 'image/gif'])
const ATTACHMENT_TYPES = new Set([
  'application/pdf',
  'application/zip',
  'application/x-zip-compressed',
])
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif'])
const ATTACHMENT_EXTS = new Set(['pdf', 'zip'])
const IMAGE_LIMIT = 5 * 1024 * 1024
const ATTACHMENT_LIMIT = 20 * 1024 * 1024

const value = computed({
  get: () => props.modelValue,
  set: (v: string) => emit('update:modelValue', v),
})

function insertAtCursor(text: string) {
  const el = textarea.value
  if (!el) {
    value.value = `${value.value}${text}`
    return
  }
  const start = el.selectionStart ?? value.value.length
  const end = el.selectionEnd ?? start
  const next = `${value.value.slice(0, start)}${text}${value.value.slice(end)}`
  value.value = next
  requestAnimationFrame(() => {
    el.focus()
    const pos = start + text.length
    el.setSelectionRange(pos, pos)
  })
}

function wrapSelection(prefix: string, suffix = prefix, fallback = '') {
  const el = textarea.value
  if (!el) return
  const start = el.selectionStart ?? 0
  const end = el.selectionEnd ?? 0
  const selected = value.value.slice(start, end) || fallback
  const next = `${value.value.slice(0, start)}${prefix}${selected}${suffix}${value.value.slice(end)}`
  value.value = next
  requestAnimationFrame(() => {
    el.focus()
    el.setSelectionRange(start + prefix.length, start + prefix.length + selected.length)
  })
}

function insertLink() {
  const el = textarea.value
  const selected = el ? value.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0) : ''
  const label = selected || 'link'
  insertAtCursor(`[${label}](https://)`)
}

function insertHeading() {
  const el = textarea.value
  if (!el) return
  const start = el.selectionStart ?? 0
  const lineStart = value.value.lastIndexOf('\n', Math.max(0, start - 1)) + 1
  value.value = `${value.value.slice(0, lineStart)}## ${value.value.slice(lineStart)}`
}

function pickFiles(kind: 'image' | 'attachment') {
  const nextAccept =
    kind === 'image'
      ? 'image/png,image/jpeg,image/webp,image/gif,.png,.jpg,.jpeg,.webp,.gif'
      : 'application/pdf,application/zip,.pdf,.zip'
  accept.value = nextAccept
  if (fileInput.value) {
    fileInput.value.accept = nextAccept
  }
  void nextTick(() => {
    fileInput.value?.click()
  })
}

function fileExtension(name: string): string {
  const dot = name.lastIndexOf('.')
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : ''
}

function validate(file: File): boolean {
  const ext = fileExtension(file.name)
  const isImage = IMAGE_TYPES.has(file.type) || (!file.type && IMAGE_EXTS.has(ext))
  if (isImage) {
    if (file.size > IMAGE_LIMIT) {
      ElMessage.error(t('markdownEditor.errors.imageTooLarge'))
      return false
    }
    return true
  }
  const isAttachment =
    ATTACHMENT_TYPES.has(file.type) ||
    ((!file.type || file.type === 'application/octet-stream') && ATTACHMENT_EXTS.has(ext))
  if (isAttachment) {
    if (file.size > ATTACHMENT_LIMIT) {
      ElMessage.error(t('markdownEditor.errors.attachmentTooLarge'))
      return false
    }
    return true
  }
  ElMessage.error(t('markdownEditor.errors.unsupported'))
  return false
}

async function uploadFiles(files: File[]) {
  if (uploading.value) return
  const el = textarea.value
  let cursor = el ? (el.selectionStart ?? value.value.length) : value.value.length
  let selectionEnd = el ? (el.selectionEnd ?? cursor) : cursor
  let insertedAny = false

  for (const file of files) {
    if (!validate(file)) continue
    uploading.value = true
    progress.value = 0
    try {
      const result = await uploadAsset(
        file,
        {
          purpose: props.purpose,
          scopeId: props.scopeId,
          csrfToken: auth.csrfToken,
          onProgress: (p) => (progress.value = p),
        },
        t('markdownEditor.errors.uploadFailed'),
      )
      const snippet = insertedAny ? `\n${result.markdown}` : result.markdown
      const current = value.value
      const safeStart = Math.min(cursor, current.length)
      const safeEnd = Math.min(Math.max(safeStart, selectionEnd), current.length)
      value.value = `${current.slice(0, safeStart)}${snippet}${current.slice(safeEnd)}`
      cursor = safeStart + snippet.length
      selectionEnd = cursor
      insertedAny = true
      ElMessage.success(t('markdownEditor.messages.uploaded'))
    } catch (e: unknown) {
      ElMessage.error(e instanceof Error ? e.message : t('markdownEditor.errors.uploadFailed'))
    } finally {
      uploading.value = false
      progress.value = 0
      if (fileInput.value) fileInput.value.value = ''
    }
  }
  if (insertedAny && el) {
    requestAnimationFrame(() => {
      el.focus()
      el.setSelectionRange(cursor, cursor)
    })
  }
}

function onFileChange(event: Event) {
  const target = event.target as HTMLInputElement
  if (target.files?.length) void uploadFiles(Array.from(target.files))
}

function onPaste(event: ClipboardEvent) {
  const files = Array.from(event.clipboardData?.files ?? [])
  if (files.length) {
    event.preventDefault()
    void uploadFiles(files)
  }
}

function onDrop(event: DragEvent) {
  dragOver.value = false
  const files = Array.from(event.dataTransfer?.files ?? [])
  if (files.length) {
    event.preventDefault()
    void uploadFiles(files)
  }
}
</script>

<template>
  <div class="markdown-editor" :class="{ 'drag-over': dragOver }" @dragover.prevent="dragOver = true" @dragleave="dragOver = false" @drop="onDrop">
    <div class="toolbar" role="toolbar" :aria-label="t('markdownEditor.toolbar')">
      <el-button-group>
        <el-button size="small" :icon="EditPen" :title="t('markdownEditor.bold')" @click="wrapSelection('**', '**', t('markdownEditor.sampleText'))">B</el-button>
        <el-button size="small" :title="t('markdownEditor.italic')" @click="wrapSelection('*', '*', t('markdownEditor.sampleText'))">I</el-button>
        <el-button size="small" :title="t('markdownEditor.code')" @click="wrapSelection('`', '`', t('markdownEditor.sampleCode'))">&lt;/&gt;</el-button>
        <el-button size="small" :icon="Document" :title="t('markdownEditor.heading')" @click="insertHeading" />
        <el-button size="small" :icon="Link" :title="t('markdownEditor.link')" @click="insertLink" />
        <el-button size="small" :icon="Picture" :title="t('markdownEditor.image')" @click="pickFiles('image')" />
        <el-button size="small" :icon="Paperclip" :title="t('markdownEditor.attachment')" @click="pickFiles('attachment')" />
      </el-button-group>
      <div class="toolbar-right">
        <span v-if="uploading" class="upload-progress">{{ t('markdownEditor.uploading', { percent: progress }) }}</span>
        <el-button size="small" :icon="preview ? Hide : View" @click="preview = !preview">
          {{ preview ? t('markdownEditor.edit') : t('markdownEditor.preview') }}
        </el-button>
      </div>
    </div>

    <input ref="fileInput" type="file" class="file-input" :accept="accept" multiple @change="onFileChange" />

    <div v-if="uploading" class="progress-row">
      <el-progress :percentage="progress" :stroke-width="6" />
    </div>

    <MarkdownView v-if="preview" :content="modelValue" class="preview" />
    <textarea
      v-else
      ref="textarea"
      v-model="value"
      class="editor"
      :rows="rows"
      :placeholder="placeholder"
      :disabled="uploading"
      @paste="onPaste"
    />

    <p class="hint">{{ t('markdownEditor.hint') }}</p>
  </div>
</template>

<style scoped>
.markdown-editor {
  width: 100%;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  overflow: hidden;
  transition: border-color var(--duration-fast) var(--ease-standard);
}
.markdown-editor.drag-over {
  border-color: var(--brand-primary);
}
.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2);
  border-bottom: 1px solid var(--border-default);
  background: var(--bg-subtle);
}
.toolbar-right {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.upload-progress {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.file-input {
  display: none;
}
.progress-row {
  padding: var(--space-2) var(--space-3) 0;
}
.editor {
  display: block;
  width: 100%;
  border: 0;
  padding: var(--space-3);
  resize: vertical;
  background: transparent;
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  line-height: var(--lh-relaxed);
  outline: none;
}
.preview {
  padding: var(--space-3);
  min-height: 160px;
}
.hint {
  margin: 0;
  padding: 0 var(--space-3) var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
</style>
