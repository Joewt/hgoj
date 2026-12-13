<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Check, Close, Refresh } from '@element-plus/icons-vue'
import { api, extractApiError, type Schemas } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const status = ref<'pending' | 'approved' | 'rejected' | 'canceled' | 'all'>('pending')
const q = ref('')
const loading = ref(false)
const items = ref<Schemas['AdminAvatarRow'][]>([])
const total = ref(0)
const page = ref(1)
const pageSize = ref(20)
const pendingCount = ref(0)
const rejectVisible = ref(false)
const rejectTarget = ref<string | null>(null)
const rejectReason = ref('')
const rejecting = ref(false)

async function fetchPendingCount() {
  const { data } = await api.GET('/api/v1/admin/avatars/pending-count')
  pendingCount.value = data?.pending_count ?? 0
}

async function fetchList() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/avatars', {
      params: {
        query: {
          status: status.value,
          q: q.value.trim() || undefined,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

async function refresh() {
  page.value = 1
  await Promise.all([fetchList(), fetchPendingCount()])
}

async function approve(publicId: string) {
  const { error } = await api.POST('/api/v1/admin/avatars/{public_id}/approve', {
    params: { path: { public_id: publicId } },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'adminAvatars.messages.approveFailed'))
    return
  }
  ElMessage.success(t('adminAvatars.messages.approved'))
  await refresh()
}

function openReject(publicId: string) {
  rejectTarget.value = publicId
  rejectReason.value = ''
  rejectVisible.value = true
}

async function submitReject() {
  if (!rejectTarget.value) return
  rejecting.value = true
  try {
    const { error } = await api.POST('/api/v1/admin/avatars/{public_id}/reject', {
      params: { path: { public_id: rejectTarget.value } },
      body: { reason: rejectReason.value.trim() || null },
    })
    if (error) throw new Error(extractApiError(error, 'adminAvatars.messages.rejectFailed'))
    ElMessage.success(t('adminAvatars.messages.rejected'))
    rejectVisible.value = false
    await refresh()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminAvatars.messages.rejectFailed'))
  } finally {
    rejecting.value = false
  }
}

onMounted(refresh)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminAvatars.title') }}</h1>
        <p class="sub">{{ t('adminAvatars.subtitle') }}</p>
      </div>
      <div class="top-actions">
        <el-badge :value="pendingCount" :hidden="!pendingCount" type="warning">
          <el-button :icon="Refresh" @click="refresh">{{ t('common.actions.refresh') }}</el-button>
        </el-badge>
      </div>
    </div>

    <div class="surface-card table-card">
      <div class="filters">
        <el-radio-group v-model="status" @change="refresh">
          <el-radio-button value="pending">{{ t('adminAvatars.status.pending') }}</el-radio-button>
          <el-radio-button value="approved">{{ t('adminAvatars.status.approved') }}</el-radio-button>
          <el-radio-button value="rejected">{{ t('adminAvatars.status.rejected') }}</el-radio-button>
          <el-radio-button value="canceled">{{ t('adminAvatars.status.canceled') }}</el-radio-button>
          <el-radio-button value="all">{{ t('adminAvatars.status.all') }}</el-radio-button>
        </el-radio-group>
        <el-input v-model="q" :placeholder="t('adminAvatars.filters.search')" clearable class="search" @keyup.enter="refresh" />
      </div>

      <div class="scroll-x">
        <el-table v-loading="loading" :data="items" class="w-full">
          <el-table-column :label="t('adminAvatars.columns.preview')" width="110">
            <template #default="{ row }">
              <el-image :src="`/api/v1/assets/${row.public_id}/thumb`" fit="cover" class="avatar-thumb" :preview-src-list="[`/api/v1/assets/${row.public_id}`]" preview-teleported />
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAvatars.columns.user')" min-width="180">
            <template #default="{ row }">
              <div class="name">{{ row.nickname }}</div>
              <div class="mono muted">@{{ row.username }}</div>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAvatars.columns.status')" width="120">
            <template #default="{ row }">
              <el-tag size="small" :type="row.status === 'pending' ? 'warning' : row.status === 'approved' ? 'success' : 'info'">
                {{ t(`adminAvatars.status.${row.status}`) }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminAvatars.columns.submittedAt')" width="180">
            <template #default="{ row }">{{ formatDateTime(row.submitted_at) }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAvatars.columns.reviewedAt')" width="180">
            <template #default="{ row }">{{ row.reviewed_at ? formatDateTime(row.reviewed_at) : '—' }}</template>
          </el-table-column>
          <el-table-column :label="t('adminAvatars.columns.note')" min-width="160">
            <template #default="{ row }">{{ row.review_note || '—' }}</template>
          </el-table-column>
          <el-table-column :label="t('common.fields.actions')" width="190" align="right">
            <template #default="{ row }">
              <template v-if="row.status === 'pending'">
                <el-button size="small" type="success" :icon="Check" @click="approve(row.public_id)">{{ t('adminAvatars.actions.approve') }}</el-button>
                <el-button size="small" type="danger" plain :icon="Close" @click="openReject(row.public_id)">{{ t('adminAvatars.actions.reject') }}</el-button>
              </template>
            </template>
          </el-table-column>
        </el-table>
      </div>

      <div class="pager">
        <el-pagination
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :total="total"
          :page-sizes="[20, 50, 100]"
          layout="total, sizes, prev, pager, next"
          @current-change="fetchList"
          @size-change="refresh"
        />
      </div>
    </div>

    <el-dialog v-model="rejectVisible" :title="t('adminAvatars.reject.title')" width="440px">
      <el-form label-position="top">
        <el-form-item :label="t('adminAvatars.reject.reason')">
          <el-input v-model="rejectReason" type="textarea" :rows="3" maxlength="200" show-word-limit />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="rejectVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="danger" :loading="rejecting" @click="submitReject">{{ t('adminAvatars.actions.reject') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-5);
}
.title {
  margin: 0;
  font-size: var(--fs-2xl);
}
.sub {
  margin: var(--space-1) 0 0;
  color: var(--text-secondary);
}
.table-card {
  padding: var(--space-4);
}
.filters {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
}
.search {
  width: 240px;
}
.avatar-thumb {
  width: 64px;
  height: 64px;
  border-radius: 50%;
  border: 1px solid var(--border-default);
}
.name {
  font-weight: var(--fw-medium);
}
.muted {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.pager {
  display: flex;
  justify-content: flex-end;
  margin-top: var(--space-3);
}
</style>
