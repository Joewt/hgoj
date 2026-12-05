<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Plus, Refresh } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CreateDiscussionChannelInput,
  type DiscussionChannelItem,
  type UpdateDiscussionChannelInput,
} from '@/api/client'
import EmptyState from '@/components/ui/EmptyState.vue'
import SectionCard from '@/components/ui/SectionCard.vue'
import { formatNumber } from '@/i18n/datetime'

const emit = defineEmits<{ (e: 'changed'): void }>()
const { t } = useI18n()

const MAX_CHANNELS = 20
const ACCENTS = ['blue', 'emerald', 'purple', 'amber', 'rose', 'cyan'] as const
const RESERVED_SLUGS = ['feed', 'all']
const SLUG_RE = /^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/

const loading = ref(false)
const loadFailed = ref(false)
const channels = ref<DiscussionChannelItem[]>([])

const dialogVisible = ref(false)
const submitting = ref(false)
const editingId = ref<number | null>(null)
const form = reactive<{
  slug: string
  name: string
  name_en: string
  description: string
  description_en: string
  accent: string
  sort_order: number
  is_visible: boolean
  comments_locked: boolean
}>({
  slug: '',
  name: '',
  name_en: '',
  description: '',
  description_en: '',
  accent: 'blue',
  sort_order: 0,
  is_visible: true,
  comments_locked: false,
})

const limitReached = () => channels.value.length >= MAX_CHANNELS

const ACCENT_LABEL_PREFIX = 'adminComments.channels.accentNames.'

/** Tolerates Element Plus table measuring cells with a dummy row. */
function accentLabel(accent?: string | null): string {
  if (!accent) return ''
  return t(ACCENT_LABEL_PREFIX + accent)
}

function apiErrorCode(err: unknown): string {
  const e = err as { error?: { code?: string } } | null
  return e?.error?.code ?? ''
}

async function loadChannels() {
  loading.value = true
  loadFailed.value = false
  try {
    const { data, error } = await api.GET('/api/v1/admin/discussion-channels')
    if (error || !data) {
      loadFailed.value = true
      ElMessage.error(extractApiError(error, 'adminComments.channels.loadFailed'))
      return
    }
    channels.value = data.items
  } finally {
    loading.value = false
  }
}

onMounted(loadChannels)

/** Client-side validation shared by create/edit; returns an i18n key or empty string. */
function validateSlug(slug: string): string {
  const value = slug.trim()
  if (!value) return 'adminComments.channels.validation.slugRequired'
  if (value.length < 2 || value.length > 32) return 'adminComments.channels.validation.slugLength'
  if (!SLUG_RE.test(value)) return 'adminComments.channels.validation.slugFormat'
  if (RESERVED_SLUGS.includes(value)) return 'adminComments.channels.validation.slugReserved'
  return ''
}

function validateForm(): string {
  if (editingId.value == null) {
    const slugError = validateSlug(form.slug)
    if (slugError) return slugError
  }
  if (!form.name.trim()) return 'adminComments.channels.validation.nameRequired'
  if (!form.name_en.trim()) return 'adminComments.channels.validation.nameEnRequired'
  return ''
}

function openCreate() {
  if (limitReached()) {
    ElMessage.warning(t('adminComments.channels.limitReached'))
    return
  }
  editingId.value = null
  form.slug = ''
  form.name = ''
  form.name_en = ''
  form.description = ''
  form.description_en = ''
  form.accent = 'blue'
  form.sort_order = (channels.value.length + 1) * 10
  form.is_visible = true
  form.comments_locked = false
  dialogVisible.value = true
}

function openEdit(row: DiscussionChannelItem) {
  editingId.value = row.id
  form.slug = row.slug
  form.name = row.name
  form.name_en = row.name_en
  form.description = row.description
  form.description_en = row.description_en
  form.accent = row.accent
  form.sort_order = row.sort_order
  form.is_visible = row.is_visible
  form.comments_locked = row.comments_locked
  dialogVisible.value = true
}

async function submit() {
  const validationKey = validateForm()
  if (validationKey) {
    ElMessage.warning(t(validationKey))
    return
  }
  submitting.value = true
  try {
    if (editingId.value == null) {
      const body: CreateDiscussionChannelInput = {
        slug: form.slug.trim(),
        name: form.name.trim(),
        name_en: form.name_en.trim(),
        description: form.description.trim(),
        description_en: form.description_en.trim(),
        accent: form.accent,
        sort_order: Math.round(form.sort_order),
        is_visible: form.is_visible,
        comments_locked: form.comments_locked,
      }
      const { error } = await api.POST('/api/v1/admin/discussion-channels', { body })
      if (error) {
        ElMessage.error(
          apiErrorCode(error) === 'conflict'
            ? t('adminComments.channels.conflict')
            : extractApiError(error, 'adminComments.channels.saveFailed'),
        )
        return
      }
      ElMessage.success(t('adminComments.channels.created'))
    } else {
      const body: UpdateDiscussionChannelInput = {
        name: form.name.trim(),
        name_en: form.name_en.trim(),
        description: form.description.trim(),
        description_en: form.description_en.trim(),
        accent: form.accent,
        sort_order: Math.round(form.sort_order),
        is_visible: form.is_visible,
        comments_locked: form.comments_locked,
      }
      const { error } = await api.PATCH('/api/v1/admin/discussion-channels/{id}', {
        params: { path: { id: editingId.value } },
        body,
      })
      if (error) {
        ElMessage.error(
          apiErrorCode(error) === 'conflict'
            ? t('adminComments.channels.conflict')
            : extractApiError(error, 'adminComments.channels.saveFailed'),
        )
        return
      }
      ElMessage.success(t('adminComments.channels.updated'))
    }
    dialogVisible.value = false
    await loadChannels()
    emit('changed')
  } finally {
    submitting.value = false
  }
}

async function toggleVisible(row: DiscussionChannelItem, value: boolean) {
  const { error } = await api.PATCH('/api/v1/admin/discussion-channels/{id}', {
    params: { path: { id: row.id } },
    body: { is_visible: value },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'adminComments.channels.toggleFailed'))
    await loadChannels()
    return
  }
  row.is_visible = value
  ElMessage.success(t('adminComments.channels.visibleUpdated'))
  emit('changed')
}

async function toggleLocked(row: DiscussionChannelItem, value: boolean) {
  const { error } = await api.PATCH('/api/v1/admin/discussion-channels/{id}', {
    params: { path: { id: row.id } },
    body: { comments_locked: value },
  })
  if (error) {
    ElMessage.error(extractApiError(error, 'adminComments.channels.toggleFailed'))
    await loadChannels()
    return
  }
  row.comments_locked = value
  ElMessage.success(t('adminComments.channels.lockedUpdated'))
  emit('changed')
}
</script>

<template>
  <SectionCard :title="t('adminComments.channels.title')">
    <template #header-extra>
      <span class="muted">{{ t('adminComments.channels.limit', { count: formatNumber(channels.length) }) }}</span>
      <el-button size="small" :icon="Refresh" @click="loadChannels">
        {{ t('common.actions.refresh') }}
      </el-button>
      <el-button
        size="small"
        type="primary"
        :icon="Plus"
        :disabled="limitReached()"
        @click="openCreate"
      >
        {{ t('adminComments.channels.addButton') }}
      </el-button>
    </template>

    <p class="panel-desc">{{ t('adminComments.channels.desc') }}</p>

    <EmptyState
      v-if="loadFailed && !loading"
      variant="error"
      :title="t('adminComments.channels.loadFailed')"
      @retry="loadChannels"
    />

    <div v-else class="scroll-x">
      <el-table v-loading="loading" :data="channels" class="w-full" size="small">
        <el-table-column :label="t('adminComments.channels.columns.id')" width="70">
          <template #default="{ row }"><span class="mono">#{{ row.id }}</span></template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.slug')" width="130">
          <template #default="{ row }"><span class="mono">{{ row.slug }}</span></template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.name')" min-width="180">
          <template #default="{ row }">
            <div class="name-cell">
              <strong>{{ row.name }}</strong>
              <span class="muted">{{ row.name_en || t('adminComments.channels.noNameEn') }}</span>
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.accent')" width="110">
          <template #default="{ row }">
            <span class="accent-cell">
              <span class="accent-dot" :class="'accent-' + row.accent" />
              {{ accentLabel(row.accent) }}
            </span>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.sortOrder')" width="80" align="right">
          <template #default="{ row }"><span class="tabular-nums">{{ row.sort_order }}</span></template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.topics')" width="90" align="right">
          <template #default="{ row }">
            <span class="tabular-nums">{{ formatNumber(row.comment_count) }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.today')" width="90" align="right">
          <template #default="{ row }">
            <span class="tabular-nums">{{ formatNumber(row.today_count) }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.visible')" width="90" align="center">
          <template #default="{ row }">
            <el-switch
              :model-value="row.is_visible"
              size="small"
              :aria-label="row.is_visible ? t('adminComments.channels.visibleEnable') : t('adminComments.channels.visibleDisable')"
              @change="(v: string | number | boolean) => toggleVisible(row, Boolean(v))"
            />
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.locked')" width="90" align="center">
          <template #default="{ row }">
            <el-switch
              :model-value="row.comments_locked"
              size="small"
              @change="(v: string | number | boolean) => toggleLocked(row, Boolean(v))"
            />
          </template>
        </el-table-column>
        <el-table-column :label="t('adminComments.channels.columns.actions')" width="90" align="right">
          <template #default="{ row }">
            <el-button size="small" text type="primary" @click="openEdit(row)">
              {{ t('adminComments.channels.edit') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <el-dialog
      v-model="dialogVisible"
      :title="editingId == null ? t('adminComments.channels.createTitle') : t('adminComments.channels.editTitle')"
      width="560px"
    >
      <el-form label-position="top">
        <el-form-item :label="t('adminComments.channels.fields.slug')">
          <el-input
            v-model="form.slug"
            :disabled="editingId != null"
            maxlength="32"
            :placeholder="t('adminComments.channels.fields.slug')"
          />
          <div class="field-hint">{{ t('adminComments.channels.fields.slugHint') }}</div>
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminComments.channels.fields.name')">
            <el-input v-model="form.name" maxlength="40" />
          </el-form-item>
          <el-form-item :label="t('adminComments.channels.fields.nameEn')">
            <el-input v-model="form.name_en" maxlength="60" />
          </el-form-item>
        </div>
        <el-form-item :label="t('adminComments.channels.fields.description')">
          <el-input v-model="form.description" type="textarea" :rows="2" maxlength="200" />
        </el-form-item>
        <el-form-item :label="t('adminComments.channels.fields.descriptionEn')">
          <el-input v-model="form.description_en" type="textarea" :rows="2" maxlength="200" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('adminComments.channels.fields.accent')">
            <el-select v-model="form.accent" class="w-full">
              <el-option
                v-for="accent in ACCENTS"
                :key="accent"
                :value="accent"
                :label="accentLabel(accent)"
              >
                <span class="accent-cell">
                  <span class="accent-dot" :class="'accent-' + accent" />
                  {{ accentLabel(accent) }}
                </span>
              </el-option>
            </el-select>
          </el-form-item>
          <el-form-item :label="t('adminComments.channels.fields.sortOrder')">
            <el-input-number v-model="form.sort_order" :min="0" :max="9999" class="w-full" />
          </el-form-item>
        </div>
        <div class="switch-row">
          <el-checkbox v-model="form.is_visible">{{ t('adminComments.channels.fields.visible') }}</el-checkbox>
          <el-checkbox v-model="form.comments_locked">{{ t('adminComments.channels.fields.locked') }}</el-checkbox>
        </div>
        <p class="field-hint">{{ t('adminComments.channels.fields.nameEnHint') }}</p>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('adminComments.channels.cancel') }}</el-button>
        <el-button type="primary" :loading="submitting" @click="submit">
          {{ t('adminComments.channels.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </SectionCard>
</template>

<style scoped>
.panel-desc {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.muted {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}
.name-cell {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.accent-cell {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}
.accent-dot {
  width: 10px;
  height: 10px;
  border-radius: var(--radius-pill);
  background: var(--accent, var(--brand-primary));
  display: inline-block;
}
.grid-2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-3);
}
.switch-row {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  flex-wrap: wrap;
}
.field-hint {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
  margin-top: var(--space-1);
}
@media (max-width: 767.98px) {
  .grid-2 {
    grid-template-columns: 1fr;
  }
}
</style>
