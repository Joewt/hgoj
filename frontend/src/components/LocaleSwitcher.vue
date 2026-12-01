<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useLocaleStore } from '@/stores/locale'

const { t } = useI18n()
const localeStore = useLocaleStore()
</script>

<template>
  <el-dropdown trigger="click" @command="localeStore.setLocale">
    <button
      type="button"
      class="locale-trigger"
      :aria-label="t('common.language.switch')"
      :title="t('common.language.switch')"
    >
      {{ localeStore.current.short }}
    </button>
    <template #dropdown>
      <el-dropdown-menu>
        <el-dropdown-item
          v-for="item in localeStore.supportedLocales"
          :key="item.code"
          :command="item.code"
          :disabled="item.code === localeStore.locale"
        >
          {{ item.label }}
        </el-dropdown-item>
      </el-dropdown-menu>
    </template>
  </el-dropdown>
</template>

<style scoped>
.locale-trigger {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 30px;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: 700;
  cursor: pointer;
  transition: color 0.15s, background 0.15s;
}

.locale-trigger:hover {
  color: var(--text-primary);
  background: var(--bg-subtle);
}
</style>