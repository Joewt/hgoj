<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()

defineEmits<{
  (e: 'random'): void
}>()
</script>

<template>
  <div class="home-hero">
    <span class="hero-eyebrow">{{ t('home.hero.eyebrow') }}</span>
    <h1 class="hero-title">{{ t('home.hero.title') }}</h1>
    <p class="hero-sub">{{ t('home.hero.subtitle') }}</p>
    <div class="hero-actions">
      <router-link to="/problems">
        <el-button type="primary">{{ t('home.hero.startProblems') }}</el-button>
      </router-link>
      <router-link to="/contests">
        <el-button>{{ t('home.hero.viewContests') }}</el-button>
      </router-link>
      <el-button text type="primary" @click="$emit('random')">
        {{ t('home.hero.randomProblem') }}
      </el-button>
    </div>
  </div>
</template>

<style scoped>
.home-hero {
  min-width: 0;
}

.hero-eyebrow {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  padding: 3px 10px;
  margin-bottom: var(--space-3);
  border-radius: var(--radius-pill);
  background: var(--accent-blue-bg);
  color: var(--brand-primary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
}

.hero-title {
  margin: 0;
  font-size: var(--fs-4xl);
  font-weight: var(--fw-bold);
  letter-spacing: 0.5px;
}

.hero-sub {
  max-width: 560px;
  margin: var(--space-2) 0 0;
  color: var(--text-secondary);
  font-size: var(--fs-md);
  line-height: var(--lh-normal);
}

.hero-actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-top: var(--space-5);
  flex-wrap: wrap;
}

.hero-actions a {
  text-decoration: none;
}

.hero-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

@media (max-width: 767.98px) {
  .hero-title {
    font-size: var(--fs-3xl);
  }

  .hero-actions {
    gap: var(--space-2);
  }
}
</style>
