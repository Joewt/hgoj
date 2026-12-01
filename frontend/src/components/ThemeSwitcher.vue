<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Monitor, Moon, Sunny } from '@element-plus/icons-vue'
import { useThemeStore, type ThemeMode } from '@/stores/theme'

const { t } = useI18n()
const theme = useThemeStore()

function handleSelect(cmd: ThemeMode) {
  theme.setMode(cmd)
}
</script>

<template>
  <el-dropdown trigger="click" @command="handleSelect">
    <el-button
      circle
      text
      :aria-label="t('nav.theme.label')"
      :title="t('nav.theme.label')"
    >
      <el-icon>
        <Monitor v-if="theme.mode === 'system'" />
        <Sunny v-else-if="theme.isDark" />
        <Moon v-else />
      </el-icon>
    </el-button>
    <template #dropdown>
      <el-dropdown-menu>
        <el-dropdown-item command="light" :class="{ 'is-active-mode': theme.mode === 'light' }">
          <el-icon><Sunny /></el-icon>
          <span>{{ t('nav.theme.light') }}</span>
        </el-dropdown-item>
        <el-dropdown-item command="dark" :class="{ 'is-active-mode': theme.mode === 'dark' }">
          <el-icon><Moon /></el-icon>
          <span>{{ t('nav.theme.dark') }}</span>
        </el-dropdown-item>
        <el-dropdown-item command="system" :class="{ 'is-active-mode': theme.mode === 'system' }">
          <el-icon><Monitor /></el-icon>
          <span>{{ t('nav.theme.system') }}</span>
        </el-dropdown-item>
      </el-dropdown-menu>
    </template>
  </el-dropdown>
</template>

<style scoped>
:deep(.is-active-mode) {
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
}
</style>
