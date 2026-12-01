<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { api, type ProblemListSummary } from '@/api/client'
import StudyListCard from '@/views/problems/StudyListCard.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import SectionHeader from '../SectionHeader.vue'

const { t } = useI18n()
const router = useRouter()
const lists = ref<ProblemListSummary[]>([])
const loading = ref(true)

async function load() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/problem-lists', {
      params: { query: { mine: true } },
    })
    lists.value = data ?? []
  } finally {
    loading.value = false
  }
}

onMounted(load)
</script>

<template>
  <section>
    <SectionHeader :title="t('profile.menu.lists')">
      <router-link :to="{ path: '/lists', query: { tab: 'personal' } }">
        <el-button>{{ t('profile.lists.manage') }}</el-button>
      </router-link>
    </SectionHeader>

    <SkeletonBlock v-if="loading && lists.length === 0" preset="card" :rows="2" :loading="true" />
    <EmptyState v-else-if="lists.length === 0" :title="t('profile.lists.empty')" description="" />
    <div v-else class="list-grid">
      <StudyListCard
        v-for="l in lists"
        :key="l.id"
        :list="l"
        show-progress
        @click="router.push(`/lists/${l.id}`)"
      />
    </div>
  </section>
</template>

<style scoped>
.list-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: var(--space-4);
}
</style>
