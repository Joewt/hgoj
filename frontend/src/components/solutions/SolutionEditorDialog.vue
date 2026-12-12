<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import {
  api,
  extractApiError,
  type LanguageRow,
  type SolutionDetailView,
} from '@/api/client'
import MarkdownView from '@/components/MarkdownView.vue'

const props = defineProps<{
  modelValue: boolean
  problemId: number
  languages: LanguageRow[]
  minContentLen: number
  editingSolution?: SolutionDetailView | null
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
  (e: 'saved', solution: SolutionDetailView): void
}>()

const { t } = useI18n()

const visible = computed({
  get: () => props.modelValue,
  set: (v: boolean) => emit('update:modelValue', v),
})

const isEdit = computed(() => Boolean(props.editingSolution))
const previewMode = ref(false)
const saving = ref(false)

const form = reactive({
  title: '',
  language_id: null as number | null,
  summary: '',
  content_md: '',
})

watch(visible, (open) => {
  if (!open) return
  previewMode.value = false
  if (props.editingSolution) {
    form.title = props.editingSolution.title
    form.language_id = props.editingSolution.language_id ?? null
    form.summary = props.editingSolution.summary
    form.content_md = props.editingSolution.content_md
  } else {
    form.title = ''
    form.language_id = null
    form.summary = ''
    form.content_md = ''
  }
})

async function handleSubmit() {
  const title = form.title.trim()
  if (title.length < 4 || title.length > 120) {
    ElMessage.warning(t('solutions.editor.titleRequired'))
    return
  }
  const content = form.content_md.trim()
  if (content.length < props.minContentLen) {
    ElMessage.warning(t('solutions.editor.contentRequired', { min: props.minContentLen }))
    return
  }

  saving.value = true
  try {
    if (props.editingSolution) {
      const { data, error } = await api.PATCH('/api/v1/solutions/{id}', {
        params: { path: { id: props.editingSolution.id } },
        body: {
          title,
          summary: form.summary.trim(),
          language_id: form.language_id ?? null,
          content_md: content,
        },
      })
      if (error || !data) {
        ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
        return
      }
      ElMessage.success(t('solutions.editor.updateSuccess'))
      visible.value = false
      emit('saved', data)
    } else {
      const { data, error } = await api.POST('/api/v1/problems/{id}/solutions', {
        params: { path: { id: props.problemId } },
        body: {
          title,
          summary: form.summary.trim(),
          language_id: form.language_id ?? null,
          content_md: content,
        },
      })
      if (error || !data) {
        ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
        return
      }
      ElMessage.success(
        data.status === 'pending_review'
          ? t('solutions.editor.createPending')
          : t('solutions.editor.createSuccess'),
      )
      visible.value = false
      emit('saved', data)
    }
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <el-dialog
    v-model="visible"
    :title="isEdit ? t('solutions.editor.editTitle') : t('solutions.editor.createTitle')"
    width="760px"
    destroy-on-close
  >
    <el-form label-position="top">
      <div class="editor-grid-2">
        <el-form-item :label="t('solutions.editor.titleLabel')" required>
          <el-input
            v-model="form.title"
            maxlength="120"
            show-word-limit
            :placeholder="t('solutions.editor.titlePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('solutions.editor.languageLabel')">
          <el-select
            v-model="form.language_id"
            clearable
            :value-on-clear="null"
            :placeholder="t('solutions.genericLanguage')"
            class="w-full"
          >
            <el-option
              v-for="lang in languages"
              :key="lang.id"
              :label="lang.name"
              :value="lang.id"
            />
          </el-select>
        </el-form-item>
      </div>

      <el-form-item :label="t('solutions.editor.summaryLabel')">
        <el-input
          v-model="form.summary"
          maxlength="200"
          :placeholder="t('solutions.editor.summaryPlaceholder')"
        />
      </el-form-item>

      <el-form-item required>
        <template #label>
          <div class="content-label-row">
            <span>{{ t('solutions.editor.contentLabel') }}</span>
            <el-button size="small" text type="primary" @click="previewMode = !previewMode">
              {{ previewMode ? t('solutions.editor.write') : t('solutions.editor.preview') }}
            </el-button>
          </div>
        </template>
        <div v-if="previewMode" class="preview-box">
          <MarkdownView :content="form.content_md" />
        </div>
        <el-input
          v-else
          v-model="form.content_md"
          type="textarea"
          :rows="12"
          class="mono"
          :placeholder="t('solutions.editor.contentPlaceholder')"
        />
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="visible = false">{{ t('common.actions.cancel') }}</el-button>
      <el-button type="primary" :loading="saving" @click="handleSubmit">
        {{ isEdit ? t('solutions.editor.save') : t('solutions.editor.submit') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.editor-grid-2 {
  display: grid;
  grid-template-columns: 2fr 1fr;
  gap: var(--space-3);
}

.w-full {
  width: 100%;
}

.content-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
}

.preview-box {
  width: 100%;
  min-height: 240px;
  max-height: 400px;
  overflow-y: auto;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
}

@media (max-width: 640px) {
  .editor-grid-2 {
    grid-template-columns: 1fr;
  }
}
</style>
