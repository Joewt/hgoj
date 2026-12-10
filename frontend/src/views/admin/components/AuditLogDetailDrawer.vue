<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AuditLogItem } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import {
  actionLabel,
  actorKindLabel,
  categoryLabel,
  operationLabel,
  outcomeLabel,
  outcomeTagType,
  roleLabel,
  severityLabel,
  severityTagType,
  sourceLabel,
  targetTypeLabel,
} from '../auditLogUtils'

const props = defineProps<{
  modelValue: boolean
  item: AuditLogItem | null
}>()

const emit = defineEmits<{
  (event: 'update:modelValue', value: boolean): void
}>()

const { t } = useI18n()
const translate = (key: string) => t(key)

const detailsJson = computed(() => {
  if (!props.item) return '{}'
  try {
    return JSON.stringify(props.item.details, null, 2)
  } catch {
    return String(props.item.details)
  }
})

const actorText = computed(() => {
  const item = props.item
  if (!item) return ''
  return item.actor_username || t('adminAudit.table.anonymous')
})
</script>

<template>
  <el-drawer
    :model-value="modelValue"
    :title="t('adminAudit.detail.title')"
    size="min(92vw, 720px)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <template v-if="item">
      <div class="audit-detail-head">
        <div class="audit-detail-title-wrap">
          <div class="audit-detail-action">{{ actionLabel(item, translate) }}</div>
          <div class="audit-detail-key">{{ item.action }}</div>
        </div>
        <div class="audit-detail-tags">
          <el-tag :type="severityTagType(item.severity)" size="small">
            {{ severityLabel(item.severity, translate) }}
          </el-tag>
          <el-tag :type="outcomeTagType(item.outcome)" size="small">
            {{ outcomeLabel(item.outcome, translate) }}
          </el-tag>
        </div>
      </div>

      <el-descriptions :column="1" border size="small">
        <el-descriptions-item :label="t('adminAudit.detail.id')">{{ item.id }}</el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.createdAt')">
          {{ formatDateTime(item.created_at) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.eventVersion')">
          {{ item.event_version }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.source')">
          {{ sourceLabel(item.source, translate) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.category')">
          {{ categoryLabel(item.category, translate) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.operation')">
          {{ item.operation ? operationLabel(item.operation, translate) : '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.actor')">
          {{ actorText }}
          <span v-if="item.actor_role" class="audit-detail-muted">
            ({{ t('adminAudit.detail.role') }}: {{ roleLabel(item.actor_role, translate) }})
          </span>
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.actorId')">
          {{ item.actor_user_id ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.actorKind')">
          {{ actorKindLabel(item.actor_kind, translate) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.targetType')">
          {{ item.target_type ? targetTypeLabel(item.target_type, translate) : '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.filters.targetId')">
          {{ item.target_id || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.targetLabel')">
          {{ item.target_label || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.method')">
          {{ item.method || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.route')">
          {{ item.route || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.path')">
          {{ item.path || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.status')">
          {{ item.status_code }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.reason')">
          {{ item.reason || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.table.ip')">
          {{ item.client_ip || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.userAgent')">
          {{ item.user_agent || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.durationMs')">
          {{ item.duration_ms ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminAudit.detail.requestId')">
          {{ item.request_id || '-' }}
        </el-descriptions-item>
      </el-descriptions>

      <h4 class="audit-detail-json-title">{{ t('adminAudit.detail.details') }}</h4>
      <pre class="audit-detail-json">{{ detailsJson }}</pre>
    </template>
  </el-drawer>
</template>

<style scoped>
.audit-detail-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

.audit-detail-title-wrap {
  min-width: 0;
}

.audit-detail-action {
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.audit-detail-key {
  margin-top: var(--space-1);
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-tertiary);
  word-break: break-all;
}

.audit-detail-tags {
  display: flex;
  flex-shrink: 0;
  gap: var(--space-2);
}

.audit-detail-muted {
  margin-left: var(--space-1);
  color: var(--text-tertiary);
}

.audit-detail-json-title {
  margin: var(--space-4) 0 var(--space-2);
  font-size: var(--fs-base);
}

.audit-detail-json {
  margin: 0;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  white-space: pre-wrap;
  word-break: break-word;
  overflow-x: auto;
}
</style>
