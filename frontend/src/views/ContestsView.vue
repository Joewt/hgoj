<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { api, extractApiError, type ContestRow, type VirtualRoundRow } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { ElMessage } from 'element-plus'
import { formatDateTime } from '@/i18n/datetime'
import PageHeader from '@/components/ui/PageHeader.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'
import { useResponsiveColumns } from '@/composables/useResponsiveColumns'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const loading = ref(false)
const loadedOnce = ref(false)
const loadError = ref(false)
const items = ref<ContestRow[]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const virtualOpen = ref(false)
const virtualContest = ref<ContestRow | null>(null)
const virtualRounds = ref<VirtualRoundRow[]>([])
const virtualLoading = ref(false)

const { isColumnVisible } = useResponsiveColumns([
  { key: 'id', priority: 'primary' },
  { key: 'title', priority: 'primary' },
  { key: 'status', priority: 'primary' },
  { key: 'startAt', priority: 'secondary' },
  { key: 'duration', priority: 'secondary' },
  { key: 'problemCount', priority: 'secondary' },
])

async function fetchContests() {
  loading.value = true
  loadError.value = false
  try {
    const { data, error } = await api.GET('/api/v1/contests', {
      params: { query: { page: page.value, page_size: pageSize.value } },
    })
    if (error || !data) {
      loadError.value = true
      return
    }
    items.value = data.items
    total.value = data.total
    loadedOnce.value = true
  } catch {
    loadError.value = true
  } finally {
    loading.value = false
  }
}

function contestStatus(c: ContestRow): { labelKey: string; type: 'info' | 'success' | 'warning' } {
  const now = Date.now()
  const s = new Date(c.start_at).getTime()
  const e = new Date(c.end_at).getTime()
  if (now < s) return { labelKey: 'contests.status.notStarted', type: 'warning' }
  if (now <= e) return { labelKey: 'contests.status.running', type: 'success' }
  return { labelKey: 'contests.status.ended', type: 'info' }
}

function durationText(c: ContestRow): string {
  const mins = Math.max(0, Math.round((new Date(c.end_at).getTime() - new Date(c.start_at).getTime()) / 60000))
  const h = Math.floor(mins / 60)
  const m = mins % 60
  return h > 0 ? `${h}h ${m}m` : `${m}m`
}

function isEnded(c: ContestRow): boolean {
  return Date.now() > new Date(c.end_at).getTime()
}

function canJoinVirtual(round: VirtualRoundRow): boolean {
  if (!auth.isLoggedIn || round.is_member) return false
  const now = Date.now()
  return now <= new Date(round.join_deadline).getTime() && now <= new Date(round.end_at).getTime()
}

async function openVirtualDialog(c: ContestRow) {
  virtualContest.value = c
  virtualOpen.value = true
  virtualLoading.value = true
  try {
    const { data } = await api.GET('/api/v1/contests/{id}/virtual', {
      params: { path: { id: c.id } },
    })
    virtualRounds.value = data?.rounds ?? []
  } finally {
    virtualLoading.value = false
  }
}

async function createVirtual() {
  if (!virtualContest.value) return
  virtualLoading.value = true
  try {
    const { data, error } = await api.POST('/api/v1/contests/{id}/virtual', {
      params: { path: { id: virtualContest.value.id } },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'contests.virtual.createFailed'))
      return
    }
    enterVirtual(virtualContest.value.id, data.id)
  } finally {
    virtualLoading.value = false
  }
}

async function joinVirtual(round: VirtualRoundRow) {
  if (!virtualContest.value) return
  virtualLoading.value = true
  try {
    const { error } = await api.POST('/api/v1/contests/{id}/virtual/{round_id}/join', {
      params: { path: { id: virtualContest.value.id, round_id: round.id } },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'contests.virtual.joinFailed'))
      return
    }
    enterVirtual(virtualContest.value.id, round.id)
  } finally {
    virtualLoading.value = false
  }
}

function enterVirtual(contestId: number, roundId: number) {
  virtualOpen.value = false
  void router.push(`/contests/${contestId}?tab=problems&virtual=${roundId}`)
}

watch(page, fetchContests)
onMounted(fetchContests)
</script>

<template>
  <div class="page-container">
    <PageHeader :title="t('contests.title')" :subtitle="t('contests.subtitle')" />

    <div class="surface-card table-wrap">
      <SkeletonBlock v-if="loading && !loadedOnce" preset="table" :rows="6" :loading="true" />
      <EmptyState v-else-if="loadError && !loadedOnce" variant="error" @retry="fetchContests" />
      <div v-else class="scroll-x">
        <el-table
          v-loading="loading"
          :data="items"
          class="w-full"
          row-class-name="clickable-row"
          @row-click="(row: ContestRow) => router.push(`/contests/${row.id}`)"
        >
          <el-table-column prop="id" label="#" width="74">
            <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
          </el-table-column>
          <el-table-column prop="title" :label="t('contests.table.name')" min-width="260">
            <template #default="{ row }">
              <div class="cluster">
                <span class="contest-title">{{ row.title }}</span>
                <el-tag size="small" effect="plain">
                  {{ row.scoring_rule === 'leetcode' ? 'LeetCode' : row.scoring_rule.toUpperCase() }}
                </el-tag>
                <el-tag v-if="row.is_rated" type="success" size="small" effect="plain">Rated</el-tag>
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.status')" width="100">
            <template #default="{ row }">
              <el-tag :type="contestStatus(row).type" size="small">
                {{ t(contestStatus(row).labelKey) }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column v-if="isColumnVisible('startAt')" :label="t('common.fields.startAt')" width="180">
            <template #default="{ row }">
              <span class="tabular-nums meta">{{ formatDateTime(row.start_at) }}</span>
            </template>
          </el-table-column>
          <el-table-column v-if="isColumnVisible('duration')" :label="t('contests.table.duration')" width="100" align="right">
            <template #default="{ row }">
              <span class="tabular-nums meta">{{ durationText(row) }}</span>
            </template>
          </el-table-column>
          <el-table-column v-if="isColumnVisible('problemCount')" :label="t('contests.table.problemCount')" width="80" align="right">
            <template #default="{ row }">
              <span class="tabular-nums meta">{{ row.problem_count }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('contests.virtual.column')" width="130">
            <template #default="{ row }">
              <el-button
                v-if="isEnded(row)"
                size="small"
                text
                type="primary"
                @click.stop="openVirtualDialog(row)"
              >
                {{ t('contests.virtual.open') }}
              </el-button>
            </template>
          </el-table-column>
          <template #empty>
            <EmptyState
              compact
              :variant="loadError ? 'error' : 'empty'"
              @retry="fetchContests"
            />
          </template>
        </el-table>
      </div>

      <div class="pager">
        <el-pagination v-model:current-page="page" :page-size="pageSize" :total="total" layout="total, prev, pager, next" background />
      </div>
    </div>

    <el-dialog v-model="virtualOpen" :title="t('contests.virtual.title')" width="640px">
      <div v-loading="virtualLoading">
        <p class="meta">{{ t('contests.virtual.hint') }}</p>
        <div v-if="!virtualRounds.length" class="virtual-empty">{{ t('contests.virtual.empty') }}</div>
        <div v-for="round in virtualRounds" :key="round.id" class="virtual-row">
          <div class="virtual-info">
            <span class="mono">#{{ round.id }}</span>
            <span class="meta">
              {{ formatDateTime(round.start_at) }} → {{ formatDateTime(round.end_at) }}
            </span>
            <el-tag size="small" effect="plain">
              {{ t('contests.virtual.members', { count: round.member_count }) }}
            </el-tag>
            <el-tag v-if="round.is_member" size="small" type="success">
              {{ t('contests.virtual.joined') }}
            </el-tag>
          </div>
          <el-button
            v-if="round.is_member || !canJoinVirtual(round)"
            size="small"
            :type="round.is_member ? 'primary' : 'default'"
            @click="enterVirtual(round.contest_id, round.id)"
          >
            {{ t('contests.virtual.enter') }}
          </el-button>
          <el-button v-else size="small" @click="joinVirtual(round)">
            {{ t('contests.virtual.join') }}
          </el-button>
        </div>
      </div>
      <template #footer>
        <el-button @click="virtualOpen = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button v-if="auth.isLoggedIn" type="primary" :loading="virtualLoading" @click="createVirtual">
          {{ t('contests.virtual.create') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.table-wrap { overflow: hidden; }
.contest-title { font-weight: var(--fw-semibold); }
.meta { font-size: var(--fs-sm); color: var(--text-secondary); }
.virtual-row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); padding: var(--space-2) 0; border-bottom: 1px solid var(--border-default); }
.virtual-info { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.virtual-empty { padding: var(--space-6) 0; text-align: center; color: var(--text-secondary); }
.pager { padding: var(--space-3) var(--space-4); display: flex; justify-content: flex-end; border-top: 1px solid var(--border-default); }
:deep(.clickable-row) { cursor: pointer; }
</style>
