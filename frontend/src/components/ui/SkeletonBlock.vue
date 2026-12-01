<script setup lang="ts">
withDefaults(
  defineProps<{
    preset?: 'list' | 'table' | 'card' | 'article'
    rows?: number
    loading: boolean
  }>(),
  {
    preset: 'list',
    rows: 5,
  },
)
</script>

<template>
  <el-skeleton :loading="loading" animated>
    <template #template>
      <div v-if="preset === 'table'" class="sk-table">
        <div class="sk-table-head">
          <el-skeleton-item variant="text" class="sk-w-12" />
          <el-skeleton-item variant="text" class="sk-w-35" />
          <el-skeleton-item variant="text" class="sk-w-18" />
          <el-skeleton-item variant="text" class="sk-w-18" />
        </div>
        <div v-for="idx in rows" :key="idx" class="sk-table-row">
          <el-skeleton-item variant="text" class="sk-w-12" />
          <el-skeleton-item variant="text" class="sk-w-45" />
          <el-skeleton-item variant="text" class="sk-w-16" />
          <el-skeleton-item variant="text" class="sk-w-14" />
        </div>
      </div>

      <div v-else-if="preset === 'card'" class="sk-cards">
        <div v-for="idx in rows" :key="idx" class="surface-card sk-card">
          <el-skeleton-item variant="h3" class="sk-w-60" />
          <el-skeleton-item variant="text" class="sk-w-90" />
          <el-skeleton-item variant="text" class="sk-w-45" />
        </div>
      </div>

      <div v-else-if="preset === 'article'" class="sk-article">
        <el-skeleton-item variant="h1" class="sk-w-50" />
        <el-skeleton-item variant="text" class="sk-w-35" />
        <div class="sk-article-lines">
          <el-skeleton-item v-for="idx in rows" :key="idx" variant="p" class="sk-w-full" />
        </div>
      </div>

      <div v-else class="sk-list">
        <div v-for="idx in rows" :key="idx" class="sk-list-row">
          <el-skeleton-item variant="text" class="sk-w-70" />
          <el-skeleton-item variant="text" class="sk-w-45" />
        </div>
      </div>
    </template>
    <template #default>
      <slot />
    </template>
  </el-skeleton>
</template>

<style scoped>
.sk-table {
  display: flex;
  flex-direction: column;
  padding: var(--space-3) var(--space-4);
  gap: var(--space-3);
}

.sk-table-head,
.sk-table-row {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--border-default);
}

.sk-table-row:last-child {
  border-bottom: none;
}

.sk-cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: var(--space-4);
}

.sk-card {
  padding: var(--space-5);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.sk-article {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4) 0;
}

.sk-article-lines {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin-top: var(--space-2);
}

.sk-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-2) 0;
}

.sk-list-row {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
}

.sk-w-12 { width: 12%; }
.sk-w-14 { width: 14%; }
.sk-w-16 { width: 16%; }
.sk-w-18 { width: 18%; }
.sk-w-35 { width: 35%; }
.sk-w-45 { width: 45%; }
.sk-w-50 { width: 50%; }
.sk-w-60 { width: 60%; }
.sk-w-70 { width: 70%; }
.sk-w-90 { width: 90%; }
.sk-w-full { width: 100%; }
</style>
