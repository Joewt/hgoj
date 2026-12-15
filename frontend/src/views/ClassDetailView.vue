<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { Back } from '@element-plus/icons-vue'
import { api, type ClassRow, type HomeworkProblemRow, type HomeworkRow } from '@/api/client'
import PageHeader from '@/components/ui/PageHeader.vue'
import MarkdownView from '@/components/MarkdownView.vue'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const classId = computed(() => Number(route.params.id))
const loading = ref(false)
const classRow = ref<ClassRow | null>(null)
const homeworks = ref<HomeworkRow[]>([])
const selected = ref<HomeworkRow | null>(null)
const problems = ref<HomeworkProblemRow[]>([])

function statusOf(hw: HomeworkRow): 'notStarted' | 'open' | 'closed' {
  const now = Date.now()
  if (now < new Date(hw.start_at).getTime()) return 'notStarted'
  if (now > new Date(hw.due_at).getTime()) return 'closed'
  return 'open'
}

async function load() {
  loading.value = true
  try {
    const [cls, hw] = await Promise.all([
      api.GET('/api/v1/classes/{id}', { params: { path: { id: classId.value } } }),
      api.GET('/api/v1/classes/{id}/homeworks', { params: { path: { id: classId.value } } }),
    ])
    classRow.value = cls.data ?? null
    homeworks.value = hw.data ?? []
    if (homeworks.value.length) await selectHomework(homeworks.value[0])
  } finally {
    loading.value = false
  }
}

async function selectHomework(hw: HomeworkRow) {
  selected.value = hw
  const { data } = await api.GET('/api/v1/classes/{id}/homeworks/{hid}/problems', {
    params: { path: { id: classId.value, hid: hw.id } },
  })
  problems.value = data ?? []
}

function openProblem(row: HomeworkProblemRow) {
  if (!selected.value) return
  void router.push({ path: `/problems/${row.problem_id}`, query: { homework: String(selected.value.id) } })
}

onMounted(load)
</script>

<template>
  <div v-loading="loading" class="page-container">
    <PageHeader :title="classRow?.name ?? t('classes.classDetail')" :subtitle="classRow?.description ?? ''">
      <template #actions>
        <el-button :icon="Back" text @click="router.push('/classes')">{{ t('classes.backToList') }}</el-button>
      </template>
    </PageHeader>

    <div class="layout">
      <aside class="surface-card hw-list">
        <h3>{{ t('classes.homeworks') }}</h3>
        <button
          v-for="hw in homeworks"
          :key="hw.id"
          type="button"
          class="hw-item"
          :class="{ active: selected?.id === hw.id }"
          @click="selectHomework(hw)"
        >
          <span class="hw-title">{{ hw.title }}</span>
          <span class="hw-meta">{{ formatDateTime(hw.start_at) }} → {{ formatDateTime(hw.due_at) }}</span>
          <div class="hw-tags">
            <el-tag size="small" :type="statusOf(hw) === 'open' ? 'success' : 'info'">
              {{ t(`homework.status.${statusOf(hw)}`) }}
            </el-tag>
            <el-tag v-if="hw.allow_late" size="small" type="warning">{{ t('classes.allowLate') }}</el-tag>
          </div>
        </button>
        <div v-if="!homeworks.length" class="empty">{{ t('classes.noHomeworks') }}</div>
      </aside>

      <section v-if="selected" class="surface-card hw-detail">
        <h2 class="hw-heading">{{ selected.title }}</h2>
        <div v-if="selected.description_md" class="hw-desc">
          <MarkdownView :content="selected.description_md" />
        </div>
        <div class="hw-facts">
          <span>{{ t('homework.due') }}: {{ formatDateTime(selected.due_at) }}</span>
          <span>{{ t('homework.points') }}: {{ selected.total_points }}</span>
          <el-tag v-if="statusOf(selected) === 'closed' && selected.allow_late" size="small" type="warning">
            {{ t('homework.status.late') }}
          </el-tag>
        </div>
        <el-table :data="problems" size="small">
          <el-table-column prop="title" :label="t('homework.problems')" />
          <el-table-column prop="points" :label="t('homework.points')" width="90" align="right" />
          <el-table-column :label="t('classes.actions')" width="130">
            <template #default="{ row }">
              <el-button size="small" text type="primary" @click="openProblem(row)">
                {{ t('homework.open') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
        <div v-if="!problems.length" class="empty">{{ t('homework.noProblems') }}</div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.layout { display: grid; grid-template-columns: 280px minmax(0, 1fr); gap: var(--space-4); }
.hw-list { padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
.hw-list h3 { margin: 0 0 var(--space-2); font-size: var(--fs-md); }
.hw-item {
  display: flex;
  flex-direction: column;
  gap: 4px;
  text-align: left;
  padding: var(--space-2);
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  background: transparent;
  cursor: pointer;
}
.hw-item:hover { background: var(--bg-subtle); }
.hw-item.active { border-color: var(--brand-primary); background: var(--bg-subtle); }
.hw-title { font-weight: var(--fw-semibold); }
.hw-meta { font-size: var(--fs-xs); color: var(--text-secondary); }
.hw-tags { display: flex; gap: var(--space-1); }
.hw-detail { padding: var(--space-4); }
.hw-heading { margin: 0 0 var(--space-2); font-size: var(--fs-xl); }
.hw-desc { color: var(--text-secondary); white-space: pre-wrap; margin-bottom: var(--space-3); }
.hw-facts { display: flex; gap: var(--space-4); font-size: var(--fs-sm); color: var(--text-secondary); margin-bottom: var(--space-3); }
.empty { padding: var(--space-6) 0; text-align: center; color: var(--text-secondary); }
@media (max-width: 1024px) {
  .layout { grid-template-columns: 1fr; }
}
</style>
