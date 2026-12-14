<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Monitor, Moon, Sunny } from '@element-plus/icons-vue'
import { THEME_IDS, THEME_META, type ThemeId } from '@/constants/themes'
import { useThemeStore, type ThemeMode } from '@/stores/theme'
import ThemePreviewCard from '@/components/ThemePreviewCard.vue'

withDefaults(defineProps<{ hideHeading?: boolean }>(), {
  hideHeading: false,
})

const { t } = useI18n()
const theme = useThemeStore()

const modes: { value: ThemeMode; labelKey: string; icon: typeof Sunny }[] = [
  { value: 'light', labelKey: 'appearance.light', icon: Sunny },
  { value: 'dark', labelKey: 'appearance.dark', icon: Moon },
  { value: 'system', labelKey: 'appearance.system', icon: Monitor },
]

const siteThemeName = computed(() => t(THEME_META[theme.siteTheme].nameKey))

function selectTheme(id: ThemeId) {
  theme.setTheme(id)
}
</script>

<template>
  <div class="theme-panel">
    <div v-if="!hideHeading" class="panel-head">
      <p class="panel-title">{{ t('appearance.title') }}</p>
      <p class="panel-note">{{ t('appearance.localOnly') }}</p>
    </div>

    <div class="mode-row">
      <span class="row-label">{{ t('appearance.mode') }}</span>
      <div class="segmented" role="group" :aria-label="t('appearance.mode')">
        <button
          v-for="item in modes"
          :key="item.value"
          type="button"
          class="mode-btn"
          :class="{ active: theme.mode === item.value }"
          :aria-pressed="theme.mode === item.value"
          @click="theme.setMode(item.value)"
        >
          <el-icon><component :is="item.icon" /></el-icon>
          <span>{{ t(item.labelKey) }}</span>
        </button>
      </div>
    </div>

    <div class="follow-row">
      <button
        type="button"
        class="follow-btn"
        :class="{ following: !theme.explicitTheme }"
        :aria-pressed="!theme.explicitTheme"
        @click="theme.followSiteDefault()"
      >
        {{ theme.explicitTheme ? t('appearance.follow') : t('appearance.following', { theme: siteThemeName }) }}
      </button>
      <p class="follow-hint">{{ t('appearance.followHint') }}</p>
    </div>

    <div class="theme-grid">
      <ThemePreviewCard
        v-for="id in THEME_IDS"
        :key="id"
        :theme-id="id"
        :selected="theme.themeId === id"
        :current="theme.themeId === id"
        @select="selectTheme"
      />
    </div>
  </div>
</template>

<style scoped>
.theme-panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  width: 100%;
  color: var(--text-primary);
}

.panel-head {
  display: flex;
  flex-direction: column;
  gap: var(--space-0);
}

.panel-title {
  margin: 0;
  font-family: var(--font-heading);
  font-size: var(--fs-md);
  font-weight: var(--fw-semibold);
}

.panel-note {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.mode-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.row-label {
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  color: var(--text-secondary);
}

.segmented {
  display: inline-flex;
  padding: 2px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
}

.mode-btn {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-2);
  background: transparent;
  color: var(--text-secondary);
  border: none;
  border-radius: var(--radius-sm);
  font-family: inherit;
  font-size: var(--fs-xs);
  cursor: pointer;
}

.mode-btn:hover {
  color: var(--text-primary);
}

.mode-btn.active {
  background: var(--bg-surface);
  color: var(--brand-primary);
  box-shadow: var(--shadow-xs);
}

.mode-btn:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}

.follow-row {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.follow-btn {
  align-self: flex-start;
  padding: var(--space-1) var(--space-3);
  background: var(--bg-surface);
  color: var(--text-primary);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  font-family: inherit;
  font-size: var(--fs-xs);
  cursor: pointer;
}

.follow-btn:hover {
  border-color: var(--border-strong);
}

.follow-btn.following {
  color: var(--brand-primary);
  border-color: var(--brand-primary);
}

.follow-btn:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}

.follow-hint {
  margin: 0;
  font-size: var(--fs-2xs);
  line-height: var(--lh-normal);
  color: var(--text-tertiary);
}

.theme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: var(--space-2);
}

@media (max-width: 767.98px) {
  .theme-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
