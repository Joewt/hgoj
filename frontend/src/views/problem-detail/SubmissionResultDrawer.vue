<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Close } from '@element-plus/icons-vue'
import type { CustomRunRow, SubmissionEvent } from '@/api/client'
import ResultBadge from '@/components/ResultBadge.vue'
import TestcaseGrid from '@/components/TestcaseGrid.vue'

defineProps<{
  drawerTab: 'run' | 'submit'
  customInput: string
  customRun: CustomRunRow | null
  runningCustom: boolean
  liveEvent: SubmissionEvent | null
  streaming: boolean
  liveStageHint: string
}>()

const emit = defineEmits<{
  (e: 'update:drawerTab', v: 'run' | 'submit'): void
  (e: 'update:customInput', v: string): void
  (e: 'close'): void
  (e: 'fill-sample'): void
  (e: 'run-custom'): void
}>()

const { t } = useI18n()
</script>

<template>
  <div class="result-drawer">
    <div class="drawer-head">
      <div class="drawer-title">
        <el-radio-group
          :model-value="drawerTab"
          size="small"
          @update:model-value="(v: string | number | boolean | undefined) => emit('update:drawerTab', v === 'run' ? 'run' : 'submit')"
        >
          <el-radio-button value="run">{{ t('problemDetail.toolbar.customRun') }}</el-radio-button>
          <el-radio-button value="submit">{{ t('problemDetail.drawer.submitResult') }}</el-radio-button>
        </el-radio-group>
        <template v-if="drawerTab === 'submit' && liveEvent">
          <span class="mono sub-id">#{{ liveEvent.id }}</span>
          <ResultBadge :status="liveEvent.status" :result="liveEvent.result" />
          <span v-if="liveEvent.time_ms != null" class="drawer-metric tabular-nums">
            {{ liveEvent.time_ms }} ms · {{ Math.round((liveEvent.memory_kb ?? 0) / 1024) }} MB
          </span>
        </template>
        <template v-else-if="drawerTab === 'run' && customRun">
          <ResultBadge :status="customRun.status" :result="customRun.result" />
          <span v-if="customRun.time_ms != null" class="drawer-metric tabular-nums">
            {{ customRun.time_ms }} ms · {{ Math.round((customRun.memory_kb ?? 0) / 1024) }} MB
          </span>
        </template>
      </div>
      <div class="drawer-actions">
        <router-link
          v-if="drawerTab === 'submit' && liveEvent"
          :to="`/submissions/${liveEvent.id}`"
          class="detail-link"
        >
          {{ t('problemDetail.drawer.viewDetail') }}
        </router-link>
        <el-button
          size="small"
          text
          circle
          :aria-label="t('common.actions.close')"
          @click="emit('close')"
        >
          <el-icon><Close /></el-icon>
        </el-button>
      </div>
    </div>

    <div class="drawer-body">
      <template v-if="drawerTab === 'run'">
        <div class="custom-run-grid">
          <div class="custom-box">
            <div class="custom-box-head">
              <span>{{ t('problemDetail.customRun.inputLabel') }}</span>
              <div class="cluster-sm">
                <el-button size="small" text @click="emit('fill-sample')">
                  {{ t('problemDetail.customRun.fillSample') }}
                </el-button>
                <el-button
                  size="small"
                  type="success"
                  :loading="runningCustom"
                  @click="emit('run-custom')"
                >
                  {{ t('problemDetail.customRun.run') }}
                </el-button>
              </div>
            </div>
            <el-input
              :model-value="customInput"
              type="textarea"
              :rows="4"
              :placeholder="t('problemDetail.customRun.inputPlaceholder')"
              class="mono"
              @update:model-value="(v: string) => emit('update:customInput', v)"
            />
          </div>
          <div class="custom-box">
            <div class="custom-box-head">
              <span>{{ t('problemDetail.customRun.outputLabel') }}</span>
            </div>
            <div v-if="!customRun" class="judging-hint empty-out">
              {{ t('problemDetail.customRun.emptyHint') }}
            </div>
            <template v-else>
              <p
                v-if="customRun.status === 'queued' || customRun.status === 'judging'"
                class="judging-hint"
              >
                {{ t('problemDetail.customRun.running') }}
              </p>
              <pre v-if="customRun.compile_output" class="diag-pre mono">{{ customRun.compile_output }}</pre>
              <pre v-if="customRun.stdout_text != null" class="diag-pre mono">{{
                customRun.stdout_text || t('problemDetail.customRun.emptyOutput')
              }}</pre>
              <pre v-if="customRun.stderr_text" class="diag-pre mono err-pre">{{ customRun.stderr_text }}</pre>
              <p v-if="customRun.error_message" class="err-line">{{ customRun.error_message }}</p>
            </template>
          </div>
        </div>
      </template>

      <template v-else>
        <div v-if="!liveEvent" class="judging-hint">{{ t('problemDetail.drawer.notSubmitted') }}</div>
        <template v-else>
          <p v-if="streaming" class="judging-hint">{{ liveStageHint }}</p>
          <pre v-if="liveEvent.compile_output" class="diag-pre mono">{{ liveEvent.compile_output }}</pre>
          <pre v-if="liveEvent.runtime_output" class="diag-pre mono">{{ liveEvent.runtime_output }}</pre>
          <p v-if="liveEvent.error_message" class="err-line">{{ liveEvent.error_message }}</p>
          <TestcaseGrid v-if="liveEvent.judge_detail.length" :cases="liveEvent.judge_detail" />
        </template>
      </template>
    </div>
  </div>
</template>

<style scoped>
.result-drawer {
  border-top: 1px solid var(--border-default);
  background: var(--bg-surface);
  max-height: 44%;
  display: flex;
  flex-direction: column;
}

.drawer-head {
  padding: var(--space-2) var(--space-4);
  border-bottom: 1px solid var(--border-default);
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.drawer-title {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.sub-id {
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.drawer-metric {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.drawer-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.detail-link {
  font-size: var(--fs-xs);
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: var(--fw-semibold);
}

.drawer-body {
  padding: var(--space-3) var(--space-4);
  overflow-y: auto;
}

.custom-run-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-3);
}

.custom-box {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.custom-box-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--text-secondary);
}

.judging-hint {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.empty-out {
  padding: var(--space-3) 0;
}

.diag-pre {
  margin: 0 0 var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
  font-size: var(--fs-xs);
  white-space: pre-wrap;
  word-break: break-all;
}

.err-pre {
  border-color: var(--verdict-re);
  color: var(--verdict-re);
}

.err-line {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-sm);
  color: var(--verdict-wa);
}

@media (max-width: 767.98px) {
  .custom-run-grid {
    grid-template-columns: 1fr;
  }
}
</style>
