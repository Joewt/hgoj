<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import PageHeader from '@/components/ui/PageHeader.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import StatTile from '@/components/ui/StatTile.vue'
import ThemeSwitcher from '@/components/ThemeSwitcher.vue'

const { t } = useI18n()
const switchVal = ref(true)
const inputVal = ref('')
const showSkeleton = ref(true)
const dialogVisible = ref(false)

const accents = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan'] as const
</script>

<template>
  <div class="page-container stack-5">
    <PageHeader :title="t('common.brandInitials')" subtitle="DEV UI Design System Gallery (/__ui)">
      <template #actions>
        <ThemeSwitcher />
        <el-button type="primary" @click="dialogVisible = true">Dialog</el-button>
      </template>
    </PageHeader>

    <SectionCard title="Element Plus Semantic Buttons & Tags">
      <div class="stack-3">
        <div class="cluster">
          <el-button type="primary">Primary</el-button>
          <el-button type="success">Success</el-button>
          <el-button type="warning">Warning</el-button>
          <el-button type="danger">Danger</el-button>
          <el-button type="info">Info</el-button>
          <el-button>Default</el-button>
        </div>
        <div class="cluster">
          <el-button type="primary" plain>Primary</el-button>
          <el-button type="success" plain>Success</el-button>
          <el-button type="warning" plain>Warning</el-button>
          <el-button type="danger" plain>Danger</el-button>
          <el-button type="info" plain>Info</el-button>
        </div>
        <div class="cluster">
          <el-tag type="primary">Primary</el-tag>
          <el-tag type="success">Success</el-tag>
          <el-tag type="warning">Warning</el-tag>
          <el-tag type="danger">Danger</el-tag>
          <el-tag type="info">Info</el-tag>
          <el-switch v-model="switchVal" />
          <el-input v-model="inputVal" placeholder="Focus ring check" class="demo-input" />
        </div>
      </div>
    </SectionCard>

    <SectionCard title="Cover Accents & StatTiles">
      <div class="stack-4">
        <div class="cluster">
          <div v-for="a in accents" :key="a" class="accent-chip" :class="`accent-${a}`">
            {{ a }}
          </div>
        </div>
        <div class="cluster-lg">
          <StatTile label="Default" :value="128" />
          <StatTile label="Success" :value="96" tone="success" />
          <StatTile label="Brand" :value="1842" tone="brand" />
          <StatTile label="Warning" :value="12" tone="warning" />
          <StatTile label="Danger" :value="3" tone="danger" />
        </div>
      </div>
    </SectionCard>

    <SectionCard title="EmptyState & SkeletonBlock">
      <template #header-extra>
        <el-switch v-model="showSkeleton" />
      </template>
      <SkeletonBlock preset="table" :rows="3" :loading="showSkeleton">
        <EmptyState variant="no-result" compact />
      </SkeletonBlock>
    </SectionCard>

    <el-dialog v-model="dialogVisible" title="Responsive Dialog Check" width="760px">
      <p class="text-secondary text-sm">Check max-width clamping on 360px viewport.</p>
    </el-dialog>
  </div>
</template>

<style scoped>
.demo-input {
  width: 220px;
}

.accent-chip {
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  border-top: 3px solid var(--accent);
  background: var(--accent-bg);
  color: var(--accent);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}
</style>
