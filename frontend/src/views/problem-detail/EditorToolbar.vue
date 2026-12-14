<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Monitor, Promotion, VideoPlay } from '@element-plus/icons-vue'
import type { LanguageRow } from '@/api/client'

defineProps<{
  languages: LanguageRow[]
  selectedLangId: number
  fontSize: number
  isLoggedIn: boolean
  runningCustom: boolean
  submitting: boolean
  showWorkbench?: boolean
}>()

const emit = defineEmits<{
  (e: 'change-lang', id: number): void
  (e: 'update:fontSize', v: number): void
  (e: 'reset-template'): void
  (e: 'open-custom-run'): void
  (e: 'open-workbench'): void
  (e: 'submit'): void
}>()

const { t } = useI18n()
</script>

<template>
  <div class="editor-toolbar">
    <div class="toolbar-left cluster">
      <el-select
        :model-value="selectedLangId"
        size="small"
        class="lang-select"
        @update:model-value="(v: number) => emit('change-lang', v)"
      >
        <el-option
          v-for="lang in languages"
          :key="lang.id"
          :label="lang.name"
          :value="lang.id"
        />
      </el-select>
      <el-select
        :model-value="fontSize"
        size="small"
        class="size-select"
        @update:model-value="(v: number) => emit('update:fontSize', v)"
      >
        <el-option :value="13" label="13px" />
        <el-option :value="14" label="14px" />
        <el-option :value="16" label="16px" />
      </el-select>
      <el-button size="small" text class="reset-btn" @click="emit('reset-template')">
        {{ t('problemDetail.toolbar.resetTemplate') }}
      </el-button>
    </div>

    <div class="toolbar-right cluster">
      <el-button
        v-if="showWorkbench"
        size="small"
        plain
        @click="emit('open-workbench')"
      >
        <el-icon class="btn-icon"><Monitor /></el-icon>
        {{ t('workbench.openButton') }}
      </el-button>
      <el-button
        size="small"
        plain
        :loading="runningCustom"
        @click="emit('open-custom-run')"
      >
        <el-icon class="btn-icon"><VideoPlay /></el-icon>
        {{ t('problemDetail.toolbar.customRun') }}
      </el-button>
      <el-button
        type="primary"
        size="small"
        :loading="submitting"
        @click="emit('submit')"
      >
        <el-icon class="btn-icon"><Promotion /></el-icon>
        {{ isLoggedIn ? t('problemDetail.toolbar.submit') : t('problemDetail.toolbar.submitLogin') }}
      </el-button>
    </div>
  </div>
</template>

<style scoped>
.editor-toolbar {
  padding: var(--space-2) var(--space-4);
  border-bottom: 1px solid var(--border-default);
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-1) var(--space-2);
  flex-wrap: wrap;
}

.toolbar-left,
.toolbar-right {
  min-width: 0;
}

.lang-select { width: 140px; }
.size-select { width: 82px; }
.btn-icon { margin-right: var(--space-1); }

@media (max-width: 1023.98px) {
  .editor-toolbar {
    padding: var(--space-2) var(--space-3);
  }
  .lang-select { width: 120px; }
  .size-select { width: 72px; }
}

@media (min-width: 1024px) and (max-width: 1279.98px) {
  .reset-btn {
    display: none;
  }
}

@media (max-width: 767.98px) {
  .toolbar-right {
    width: 100%;
    justify-content: flex-end;
  }
}
</style>
