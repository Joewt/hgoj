<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { THEME_META, type ThemeId } from '@/constants/themes'

const props = withDefaults(
  defineProps<{
    themeId: ThemeId
    selected?: boolean
    current?: boolean
  }>(),
  { selected: false, current: false },
)

const emit = defineEmits<{ select: [themeId: ThemeId] }>()

const { t } = useI18n()
const meta = computed(() => THEME_META[props.themeId])
</script>

<template>
  <button
    type="button"
    class="theme-card"
    :class="{ 'is-selected': selected }"
    :aria-pressed="selected"
    :aria-label="t('appearance.useTheme', { name: t(meta.nameKey) })"
    @click="emit('select', themeId)"
  >
    <span class="previews" aria-hidden="true">
      <span class="mini" :data-theme-preview="themeId">
        <span class="mini-nav">
          <span class="mini-logo" />
          <span class="mini-nav-line" />
        </span>
        <span class="mini-body">
          <span class="mini-title">{{ t(meta.nameKey) }}</span>
          <span class="mini-line" />
          <span class="mini-line short" />
        </span>
        <span class="mini-code">
          <span class="code-keyword">for</span> (<span class="code-type">int</span>{{ ' ' }}
          <span class="code-variable">i</span> = <span class="code-number">0</span>; i &lt;
          <span class="code-number">n</span>; ++i)
          <br />
          <span class="code-comment">// solve</span>
        </span>
        <span class="mini-actions"><span class="mini-btn">OK</span></span>
      </span>

      <span class="mini dark" :data-theme-preview="themeId">
        <span class="mini-nav">
          <span class="mini-logo" />
          <span class="mini-nav-line" />
        </span>
        <span class="mini-body">
          <span class="mini-title">{{ t(meta.nameKey) }}</span>
          <span class="mini-line" />
          <span class="mini-line short" />
        </span>
        <span class="mini-code">
          <span class="code-keyword">for</span> (<span class="code-type">int</span>{{ ' ' }}
          <span class="code-variable">i</span> = <span class="code-number">0</span>; i &lt;
          <span class="code-number">n</span>; ++i)
          <br />
          <span class="code-comment">// solve</span>
        </span>
        <span class="mini-actions"><span class="mini-btn">OK</span></span>
      </span>
    </span>

    <span class="meta">
      <span class="name-row">
        <span class="name">{{ t(meta.nameKey) }}</span>
        <span v-if="current" class="badge">{{ t('appearance.current') }}</span>
        <span v-else-if="selected" class="badge">{{ t('appearance.selected') }}</span>
      </span>
      <span class="desc">{{ t(meta.descriptionKey) }}</span>
    </span>
  </button>
</template>

<style scoped>
.theme-card {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 100%;
  padding: var(--space-2);
  text-align: start;
  background: var(--bg-surface);
  color: var(--text-primary);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  cursor: pointer;
  transition:
    border-color var(--duration-fast) var(--ease-standard),
    box-shadow var(--duration-fast) var(--ease-standard);
}

.theme-card:hover {
  border-color: var(--border-strong);
}

.theme-card:focus-visible {
  border-color: var(--brand-primary);
}

.theme-card.is-selected {
  border-color: var(--brand-primary);
  box-shadow: var(--focus-ring);
}

.previews {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-1);
}

.mini {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  min-width: 0;
  padding: var(--space-1);
  background: var(--bg-canvas);
  color: var(--text-primary);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  font-family: var(--font-sans);
  font-size: var(--fs-2xs);
  line-height: var(--lh-tight);
  overflow: hidden;
}

.mini-nav {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1);
  background: var(--bg-nav-solid);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-xs);
}

.mini-logo {
  width: 8px;
  height: 8px;
  background: var(--brand-primary);
  border-radius: var(--radius-xs);
}

.mini-nav-line {
  width: 34%;
  height: 3px;
  background: var(--text-tertiary);
  border-radius: var(--radius-pill);
}

.mini-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-1);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-xs);
}

.mini-title {
  font-family: var(--font-heading);
  font-weight: var(--fw-semibold);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.mini-line {
  height: 3px;
  background: var(--border-default);
  border-radius: var(--radius-pill);
}

.mini-line.short {
  width: 62%;
}

.mini-code {
  padding: var(--space-1);
  background: var(--code-bg);
  color: var(--code-text);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-xs);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  white-space: nowrap;
  overflow: hidden;
}

.code-keyword {
  color: var(--code-keyword);
}
.code-type {
  color: var(--code-type);
}
.code-variable {
  color: var(--code-variable);
}
.code-number {
  color: var(--code-number);
}
.code-comment {
  color: var(--code-comment);
}

.mini-actions {
  display: flex;
  justify-content: flex-end;
}

.mini-btn {
  padding: 0 var(--space-2);
  background: var(--brand-primary);
  color: var(--text-on-brand);
  border-radius: var(--radius-xs);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-medium);
}

.meta {
  display: flex;
  flex-direction: column;
  gap: var(--space-0);
}

.name-row {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.name {
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}

.badge {
  padding: 0 var(--space-1);
  font-size: var(--fs-2xs);
  color: var(--brand-primary);
  border: 1px solid var(--brand-primary);
  border-radius: var(--radius-pill);
}

.desc {
  font-size: var(--fs-xs);
  line-height: var(--lh-normal);
  color: var(--text-secondary);
}

@media (max-width: 639.98px) {
  .previews {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
