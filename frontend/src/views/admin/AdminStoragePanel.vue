<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Connection, Key, VideoPlay, Close, Refresh } from '@element-plus/icons-vue'
import { api, extractApiError, type Schemas } from '@/api/client'
import { formatBytes } from '@/api/assets'

const { t } = useI18n()
const props = withDefaults(defineProps<{ embedded?: boolean }>(), { embedded: false })
const emit = defineEmits<{ 'dirty-change': [value: boolean] }>()
const loading = ref(false)
const saving = ref(false)
const testing = ref(false)
const rotating = ref(false)
const migrations = ref<Schemas['MigrationJobRow'][]>([])
const settings = ref<Schemas['StorageSettingsView'] | null>(null)
const testResult = ref<string>('')
let pollTimer: number | null = null

const cfg = ref({
  backend: 'local' as Schemas['StorageBackend'],
  s3_provider: 'generic' as Schemas['S3Provider'],
  s3_endpoint: '',
  s3_bucket: '',
  s3_region: '',
  s3_prefix: 'assets',
  s3_addressing_style: 'path' as Schemas['S3AddressingStyle'],
  s3_disable_bulk_delete: true,
  s3_access_key: '',
  s3_secret_key: '',
  max_total_bytes: 0,
  warn_percent: 80,
  min_free_bytes: 0,
  trash_retention_days: 30,
  unbound_ttl_hours: 24,
  upload_rate_per_min: 30,
  package_max_bytes: 268435456,
  avatar_upload_enabled: true,
  avatar_review_required: true,
  avatar_pending_ttl_days: 7,
  avatar_upload_rate_per_day: 5,
})

const keyWritable = computed(() => settings.value?.key_writable ?? false)
type StorageCfg = typeof cfg.value
/** 最后一次加载/保存后的快照，用于判断存储页签是否有未保存改动。 */
const baseline = ref<StorageCfg | null>(null)
const maxGb = computed({
  get: () => (cfg.value.max_total_bytes > 0 ? Number((cfg.value.max_total_bytes / 1024 ** 3).toFixed(2)) : 0),
  set: (value: number) => {
    cfg.value.max_total_bytes = Math.round(Number(value || 0) * 1024 ** 3)
  },
})

function apply(data: Schemas['StorageSettingsView']) {
  settings.value = data
  Object.assign(cfg.value, {
    backend: data.backend,
    s3_provider: data.s3_provider,
    s3_endpoint: data.s3_endpoint,
    s3_bucket: data.s3_bucket,
    s3_region: data.s3_region,
    s3_prefix: data.s3_prefix,
    s3_addressing_style: data.s3_addressing_style,
    s3_disable_bulk_delete: data.s3_disable_bulk_delete,
    s3_access_key: '',
    s3_secret_key: '',
    max_total_bytes: data.max_total_bytes,
    warn_percent: data.warn_percent,
    min_free_bytes: data.min_free_bytes,
    trash_retention_days: data.trash_retention_days,
    unbound_ttl_hours: data.unbound_ttl_hours,
    upload_rate_per_min: data.upload_rate_per_min,
    package_max_bytes: data.package_max_bytes,
    avatar_upload_enabled: data.avatar.upload_enabled,
    avatar_review_required: data.avatar.review_required,
    avatar_pending_ttl_days: data.avatar.pending_ttl_days,
    avatar_upload_rate_per_day: data.avatar.upload_rate_per_day,
  })
  baseline.value = { ...cfg.value }
}

/**
 * 存储页签的未保存状态：新填写的凭证无法回读比对，只要非空即视为改动；
 * 其余字段与基线逐项比较（含 GB 换算后的 max_total_bytes）。
 */
const dirty = computed(() => {
  if (!baseline.value) return false
  if (cfg.value.s3_access_key !== '' || cfg.value.s3_secret_key !== '') return true
  const keys = Object.keys(baseline.value) as (keyof StorageCfg)[]
  return keys.some((key) => cfg.value[key] !== baseline.value?.[key])
})

watch(dirty, (value) => emit('dirty-change', value), { immediate: true })

async function loadMigrations() {
  const jobs = await api.GET('/api/v1/admin/storage/migrations')
  migrations.value = jobs.data ?? []
  syncPolling()
}

function syncPolling() {
  const active = migrations.value.some((j) => j.status === 'pending' || j.status === 'running')
  if (active && pollTimer === null) {
    pollTimer = window.setInterval(() => {
      void loadMigrations()
    }, 3000)
  } else if (!active && pollTimer !== null) {
    window.clearInterval(pollTimer)
    pollTimer = null
  }
}

async function load() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/storage')
    if (data) apply(data)
    await loadMigrations()
  } finally {
    loading.value = false
  }
}

async function save() {
  saving.value = true
  try {
    const storagePayload = keyWritable.value
      ? {
          backend: cfg.value.backend,
          s3_provider: cfg.value.s3_provider,
          s3_endpoint: cfg.value.s3_endpoint,
          s3_bucket: cfg.value.s3_bucket,
          s3_region: cfg.value.s3_region,
          s3_prefix: cfg.value.s3_prefix,
          s3_addressing_style: cfg.value.s3_addressing_style,
          s3_disable_bulk_delete: cfg.value.s3_disable_bulk_delete,
          s3_access_key: cfg.value.s3_access_key || undefined,
          s3_secret_key: cfg.value.s3_secret_key || undefined,
          max_total_bytes: cfg.value.max_total_bytes,
          warn_percent: cfg.value.warn_percent,
          min_free_bytes: cfg.value.min_free_bytes,
          trash_retention_days: cfg.value.trash_retention_days,
          unbound_ttl_hours: cfg.value.unbound_ttl_hours,
          upload_rate_per_min: cfg.value.upload_rate_per_min,
          package_max_bytes: cfg.value.package_max_bytes,
        }
      : {}
    const { data, error } = await api.PUT('/api/v1/admin/storage', {
      body: {
        storage: storagePayload,
        avatar: {
          upload_enabled: cfg.value.avatar_upload_enabled,
          review_required: cfg.value.avatar_review_required,
          pending_ttl_days: cfg.value.avatar_pending_ttl_days,
          upload_rate_per_day: cfg.value.avatar_upload_rate_per_day,
        },
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    apply(data)
    ElMessage.success(t('adminSettings.storage.saved'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

async function testConnection() {
  testing.value = true
  testResult.value = ''
  try {
    const { data } = await api.POST('/api/v1/admin/storage/test', {
      body: {
        backend: cfg.value.backend,
        s3_provider: cfg.value.s3_provider,
        s3_endpoint: cfg.value.s3_endpoint,
        s3_bucket: cfg.value.s3_bucket,
        s3_region: cfg.value.s3_region,
        s3_prefix: cfg.value.s3_prefix,
        s3_addressing_style: cfg.value.s3_addressing_style,
        s3_disable_bulk_delete: cfg.value.s3_disable_bulk_delete,
        s3_access_key: cfg.value.s3_access_key || undefined,
        s3_secret_key: cfg.value.s3_secret_key || undefined,
      },
    })
    if (!data) throw new Error(t('adminSettings.storage.testFailed'))
    testResult.value = data.ok
      ? t('adminSettings.storage.testOk', { ms: data.latency_ms ?? 0 })
      : data.message
    if (data.ok) ElMessage.success(t('adminSettings.storage.testOk', { ms: data.latency_ms ?? 0 }))
    else ElMessage.error(data.message)
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminSettings.storage.testFailed'))
  } finally {
    testing.value = false
  }
}

async function rotateKeys() {
  try {
    await ElMessageBox.confirm(t('adminSettings.storage.rotateConfirm'), t('adminSettings.storage.rotateTitle'), { type: 'warning' })
    rotating.value = true
    const { data, error } = await api.POST('/api/v1/admin/storage/rotate-keys')
    if (error || !data) throw new Error(extractApiError(error, 'adminSettings.storage.rotateFailed'))
    ElMessage.success(t('adminSettings.storage.rotateDone', { count: data.rotated_credentials }))
    await load()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('adminSettings.storage.rotateFailed'))
  } finally {
    rotating.value = false
  }
}

async function startMigration(target: 'local' | 's3') {
  try {
    await ElMessageBox.confirm(
      t('adminSettings.storage.migrationConfirm', { target }),
      t('adminSettings.storage.migrationTitle'),
      { type: 'warning' },
    )
    const { error } = await api.POST('/api/v1/admin/storage/migrations', { body: { target_backend: target } })
    if (error) throw new Error(extractApiError(error, 'adminSettings.storage.migrationFailed'))
    ElMessage.success(t('adminSettings.storage.migrationStarted'))
    await load()
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('adminSettings.storage.migrationFailed'))
  }
}

async function cancelMigration(id: number) {
  const { error } = await api.POST('/api/v1/admin/storage/migrations/{id}/cancel', { params: { path: { id } } })
  if (error) {
    ElMessage.error(extractApiError(error, 'adminSettings.storage.migrationCancelFailed'))
    return
  }
  await load()
}

onMounted(load)
onBeforeUnmount(() => {
  if (pollTimer !== null) {
    window.clearInterval(pollTimer)
    pollTimer = null
  }
})
</script>

<template>
  <div
    v-loading="loading"
    class="panel storage-panel"
    :class="{ embedded: props.embedded, 'surface-card': !props.embedded }"
  >
    <div v-if="props.embedded" class="embedded-status">
      <el-tag :type="keyWritable ? 'success' : 'warning'" effect="plain">
        {{ keyWritable ? t('adminSettings.storage.keyReady') : t('adminSettings.storage.keyMissing') }}
      </el-tag>
    </div>
    <div v-else class="panel-head">
      <div>
        <h2 class="panel-title">{{ t('adminSettings.storage.title') }}</h2>
        <p class="panel-sub">{{ t('adminSettings.storage.subtitle') }}</p>
      </div>
      <el-tag :type="keyWritable ? 'success' : 'warning'" effect="plain">
        {{ keyWritable ? t('adminSettings.storage.keyReady') : t('adminSettings.storage.keyMissing') }}
      </el-tag>
    </div>

    <el-alert v-if="!keyWritable" :title="t('adminSettings.storage.keyMissingHint')" type="warning" :closable="false" show-icon class="setting-alert" />

    <el-form label-position="top" @submit.prevent="save">
      <div class="grid-2">
        <el-form-item :label="t('adminSettings.storage.backend')">
          <el-radio-group v-model="cfg.backend" :disabled="!keyWritable">
            <el-radio-button value="local">{{ t('adminSettings.storage.local') }}</el-radio-button>
            <el-radio-button value="s3">S3</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.provider')">
          <el-select v-model="cfg.s3_provider" :disabled="!keyWritable">
            <el-option value="generic" label="Generic S3" />
            <el-option value="minio" label="MinIO" />
            <el-option value="aliyun_oss" label="Alibaba OSS" />
            <el-option value="rustfs" label="RustFS" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.endpoint')">
          <el-input v-model="cfg.s3_endpoint" :disabled="!keyWritable" placeholder="https://s3.oss-cn-hongkong.aliyuncs.com" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.bucket')">
          <el-input v-model="cfg.s3_bucket" :disabled="!keyWritable" placeholder="hgoj" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.region')">
          <el-input v-model="cfg.s3_region" :disabled="!keyWritable" placeholder="cn-hongkong" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.prefix')">
          <el-input v-model="cfg.s3_prefix" :disabled="!keyWritable" placeholder="assets" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.addressing')">
          <el-radio-group v-model="cfg.s3_addressing_style" :disabled="!keyWritable">
            <el-radio-button value="path">path-style</el-radio-button>
            <el-radio-button value="virtual">virtual-host</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.bulkDelete')">
          <el-switch v-model="cfg.s3_disable_bulk_delete" :disabled="!keyWritable" />
          <div class="field-hint">{{ t('adminSettings.storage.bulkDeleteHint') }}</div>
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.accessKey')">
          <el-input v-model="cfg.s3_access_key" :disabled="!keyWritable" type="password" show-password :placeholder="settings?.access_key_configured ? t('adminSettings.storage.keepPlaceholder') : ''" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.secretKey')">
          <el-input v-model="cfg.s3_secret_key" :disabled="!keyWritable" type="password" show-password :placeholder="settings?.secret_key_configured ? t('adminSettings.storage.keepPlaceholder') : ''" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.maxTotal')">
          <el-input-number v-model="maxGb" :disabled="!keyWritable" :min="0" :step="1" :precision="2" />
          <span class="unit">GB (0 = {{ t('adminSettings.storage.unlimited') }})</span>
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.warnPercent')">
          <el-input-number v-model="cfg.warn_percent" :disabled="!keyWritable" :min="1" :max="100" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.trashDays')">
          <el-input-number v-model="cfg.trash_retention_days" :disabled="!keyWritable" :min="1" :max="365" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.unboundHours')">
          <el-input-number v-model="cfg.unbound_ttl_hours" :disabled="!keyWritable" :min="1" :max="720" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.uploadRate')">
          <el-input-number v-model="cfg.upload_rate_per_min" :disabled="!keyWritable" :min="0" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.packageMax')">
          <el-input-number v-model="cfg.package_max_bytes" :disabled="!keyWritable" :min="0" :step="1048576" />
          <span class="unit">{{ formatBytes(cfg.package_max_bytes) }}</span>
        </el-form-item>
      </div>

      <h3 class="section-title">{{ t('adminSettings.storage.avatarSection') }}</h3>
      <div class="grid-2">
        <el-form-item :label="t('adminSettings.storage.avatarUpload')">
          <el-switch v-model="cfg.avatar_upload_enabled" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.avatarReview')">
          <el-switch v-model="cfg.avatar_review_required" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.avatarTtl')">
          <el-input-number v-model="cfg.avatar_pending_ttl_days" :min="1" :max="90" />
        </el-form-item>
        <el-form-item :label="t('adminSettings.storage.avatarRate')">
          <el-input-number v-model="cfg.avatar_upload_rate_per_day" :min="0" />
        </el-form-item>
      </div>

      <div class="actions">
        <el-button type="primary" native-type="submit" :loading="saving" :disabled="!keyWritable && Boolean(cfg.s3_access_key || cfg.s3_secret_key)">
          {{ t('common.actions.saveChanges') }}
        </el-button>
        <el-button :icon="Connection" :loading="testing" @click="testConnection">{{ t('adminSettings.storage.test') }}</el-button>
        <el-button :icon="Key" :loading="rotating" :disabled="!keyWritable" @click="rotateKeys">{{ t('adminSettings.storage.rotate') }}</el-button>
        <el-button :icon="VideoPlay" @click="startMigration('s3')" :disabled="!settings?.s3_configured">{{ t('adminSettings.storage.migrateToS3') }}</el-button>
        <el-button :icon="VideoPlay" @click="startMigration('local')">{{ t('adminSettings.storage.migrateToLocal') }}</el-button>
      </div>
      <p v-if="testResult" class="test-result">{{ testResult }}</p>
    </el-form>

    <div v-if="settings" class="usage-line">
      {{ t('adminSettings.storage.usage', { used: formatBytes(settings.usage.total_bytes), max: settings.usage.max_total_bytes ? formatBytes(settings.usage.max_total_bytes) : t('adminSettings.storage.unlimited') }) }}
    </div>

    <div class="migrations-head">
      <h3 class="section-title">{{ t('adminSettings.storage.migrations') }}</h3>
      <el-button size="small" :icon="Refresh" @click="loadMigrations">{{ t('common.actions.refresh') }}</el-button>
    </div>
    <el-empty v-if="!migrations.length" :description="t('adminSettings.storage.noMigrations')" />
    <el-table v-else :data="migrations" size="small">
      <el-table-column prop="id" label="#" width="64" />
      <el-table-column :label="t('adminSettings.storage.target')" width="100" prop="target_backend" />
      <el-table-column :label="t('adminSettings.storage.status')" width="120" prop="status" />
      <el-table-column :label="t('adminSettings.storage.progress')" min-width="200">
        <template #default="{ row }">
          <el-progress :percentage="row.total_assets ? Math.min(100, Math.round((row.done_assets / row.total_assets) * 100)) : 0" />
          <span class="mono small">{{ row.done_assets }}/{{ row.total_assets }} · {{ t('adminSettings.storage.failedCount', { count: row.failed_assets }) }}</span>
        </template>
      </el-table-column>
      <el-table-column :label="t('adminSettings.storage.copied')" width="120">
        <template #default="{ row }">{{ formatBytes(row.copied_bytes) }}</template>
      </el-table-column>
      <el-table-column :label="t('adminSettings.storage.error')" min-width="160">
        <template #default="{ row }">{{ row.last_error || '—' }}</template>
      </el-table-column>
      <el-table-column :label="t('common.fields.actions')" width="100" align="right">
        <template #default="{ row }">
          <el-button v-if="row.status === 'pending' || row.status === 'running'" size="small" :icon="Close" @click="cancelMigration(row.id)">{{ t('common.actions.cancel') }}</el-button>
        </template>
      </el-table-column>
    </el-table>
  </div>
</template>

<style scoped>
.storage-panel {
  margin-top: var(--space-6);
  padding: var(--space-5);
}
.storage-panel.embedded {
  margin-top: 0;
  padding: 0;
  border: none;
  background: transparent;
}
.embedded-status {
  display: flex;
  justify-content: flex-end;
  margin-bottom: var(--space-3);
}
.panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-4);
}
.panel-title {
  margin: 0;
  font-size: var(--fs-lg);
}
.panel-sub {
  margin: var(--space-1) 0 0;
  color: var(--text-secondary);
  font-size: var(--fs-sm);
}
.grid-2 {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
  gap: 0 var(--space-5);
}
.section-title {
  margin: var(--space-5) 0 var(--space-3);
  font-size: var(--fs-md);
  font-weight: var(--fw-semibold);
}
.unit {
  margin-left: var(--space-2);
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-top: var(--space-3);
}
.test-result {
  margin-top: var(--space-2);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.usage-line {
  margin-top: var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.migrations-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: var(--space-5);
}
.migrations-head .section-title {
  margin: 0;
}
.small {
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
}
</style>
