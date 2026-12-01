<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search } from '@element-plus/icons-vue'
import type { PublicUserProfile } from '@/api/client'
import EmptyState from '@/components/ui/EmptyState.vue'

const props = defineProps<{
  profile: PublicUserProfile
}>()

const { t } = useI18n()
const PAGE_CHUNK = 200
const query = ref('')
const order = ref<'asc' | 'desc'>('asc')
const showAll = ref(false)

const filtered = computed(() => {
  const q = query.value.trim().replace(/^#/, '')
  const list = props.profile.solved_problem_ids.filter((id) => !q || String(id).includes(q))
  return order.value === 'asc' ? [...list].sort((a, b) => a - b) : [...list].sort((a, b) => b - a)
})
const visible = computed(() => (showAll.value ? filtered.value : filtered.value.slice(0, PAGE_CHUNK)))
</script>

<template>
  <div class="surface-card card">
    <EmptyState v-if="profile.solved_problem_ids.length === 0" compact :title="t('profile.solved.empty')" description="" />
    <template v-else>
      <div class="toolbar">
        <el-input
          v-model="query"
          :placeholder="t('profile.solved.searchPlaceholder')"
          :prefix-icon="Search"
          clearable
          class="search"
        />
        <el-segmented
          v-model="order"
          :options="[
            { label: t('profile.solved.orderAsc'), value: 'asc' },
            { label: t('profile.solved.orderDesc'), value: 'desc' },
          ]"
        />
        <span class="count tabular-nums">{{ t('profile.solved.count', { count: filtered.length }) }}</span>
      </div>
      <EmptyState v-if="filtered.length === 0" compact variant="no-result" description="" />
      <div v-else class="chips">
        <router-link v-for="pid in visible" :key="pid" :to="`/problems/${pid}`" class="chip mono">
          {{ pid }}
        </router-link>
      </div>
      <div v-if="!showAll && filtered.length > PAGE_CHUNK" class="more">
        <el-button text type="primary" @click="showAll = true">
          {{ t('profile.solved.showAll', { count: filtered.length }) }}
        </el-button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.card {
  padding: var(--space-5);
}
.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-4);
}
.search {
  width: 200px;
}
.count {
  margin-left: auto;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.chip {
  padding: var(--space-1) 10px;
  border-radius: var(--radius-sm);
  background: var(--verdict-ac-bg);
  color: var(--verdict-ac);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  text-decoration: none;
  transition: transform var(--duration-fast) var(--ease-standard);
}
.chip:hover {
  transform: translateY(-1px);
}
.more {
  margin-top: var(--space-3);
  text-align: center;
}
@media (max-width: 639.98px) {
  .search {
    width: 100%;
  }
  .count {
    margin-left: 0;
  }
}
</style>
