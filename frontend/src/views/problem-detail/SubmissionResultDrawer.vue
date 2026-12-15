<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Close } from '@element-plus/icons-vue'
import type { CustomRunRow, SubmissionEvent } from '@/api/client'
import {
  RESULT_DEFAULT,
  RESULT_MAX,
  RESULT_MIN,
  clampResultHeight,
  readResultHeight,
  writeResultHeight,
} from '@/utils/problemLayout'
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

const drawerRef = ref<HTMLElement | null>(null)
const resultHeight = ref(readResultHeight())
const drawerStyle = computed<Record<string, string>>(() => ({
  '--result-height': `${resultHeight.value}%`,
}))

let resizing = false
let resizeStartY = 0
let resizeStartHeight = RESULT_DEFAULT
let paneHeight = 0

function setResultHeight(value: number) {
  resultHeight.value = clampResultHeight(value)
}

function startResize(e: PointerEvent) {
  if (e.pointerType === 'mouse' && e.button !== 0) return
  if (typeof window !== 'undefined' && window.innerWidth < 1024) return
  const pane = drawerRef.value?.parentElement
  if (!pane || pane.clientHeight <= 0) return
  resizing = true
  resizeStartY = e.clientY
  resizeStartHeight = resultHeight.value
  paneHeight = pane.clientHeight
  e.preventDefault()
  window.addEventListener('pointermove', onResize)
  window.addEventListener('pointerup', stopResize)
  window.addEventListener('pointercancel', stopResize)
}

function onResize(e: PointerEvent) {
  if (!resizing || paneHeight <= 0) return
  const deltaPct = ((e.clientY - resizeStartY) / paneHeight) * 100
  setResultHeight(resizeStartHeight - deltaPct)
}

function stopResize() {
  if (resizing) {
    resizing = false
    writeResultHeight(resultHeight.value)
  }
  window.removeEventListener('pointermove', onResize)
  window.removeEventListener('pointerup', stopResize)
  window.removeEventListener('pointercancel', stopResize)
}

function onHandleKeydown(e: KeyboardEvent) {
  if (e.key === 'ArrowUp') {
    e.preventDefault()
    setResultHeight(resultHeight.value + 2)
    writeResultHeight(resultHeight.value)
    return
  }
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    setResultHeight(resultHeight.value - 2)
    writeResultHeight(resultHeight.value)
    return
  }
  if (e.key === 'Enter' || e.key === ' ') {
    e.preventDefault()
    setResultHeight(RESULT_DEFAULT)
    writeResultHeight(RESULT_DEFAULT)
  }
}

onBeforeUnmount(stopResize)
</script>

<template>
  <div ref="drawerRef" class="result-drawer" :style="drawerStyle">
    <div
      class="result-resize-handle"
      role="separator"
      aria-orientation="horizontal"
      :aria-valuemin="RESULT_MIN"
      :aria-valuemax="RESULT_MAX"
      :aria-valuenow="Math.round(resultHeight)"
      :aria-label="t('problemDetail.layout.resultDivider')"
      tabindex="0"
      @pointerdown="startResize"
      @keydown="onHandleKeydown"
    >
      <span class="resize-grip" />
    </div>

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
          <span
            v-if="liveEvent.score != null && liveEvent.score_max"
            class="drawer-metric tabular-nums"
          >
            {{ liveEvent.score }} / {{ liveEvent.score_max }}
          </span>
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
          <TestcaseGrid
            v-if="liveEvent.judge_detail.length || liveEvent.subtask_scores?.length"
            :cases="liveEvent.judge_detail"
            :subtasks="liveEvent.subtask_scores"
          />
        </template>
      </template>
    </div>
  </div>
</template>

<style scoped>
.result-drawer {
  --result-height: 32%;
  border-top: 1px solid var(--border-default);
  background: var(--bg-surface);
  height: clamp(20%, var(--result-height), 44%);
  min-height: 20%;
  max-height: 44%;
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
}

.result-resize-handle {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 10px;
  flex: 0 0 auto;
  cursor: row-resize;
  touch-action: none;
  background: transparent;
}

.result-resize-handle:hover {
  background: var(--bg-subtle);
}

.result-resize-handle:focus-visible {
  outline: 2px solid var(--brand-primary);
  outline-offset: -2px;
  background: var(--bg-subtle);
}

.resize-grip {
  width: 40px;
  height: 3px;
  border-radius: var(--radius-pill);
  background: var(--border-strong);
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
  flex: 1;
  min-height: 0;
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

@media (max-width: 1023.98px) {
  .result-drawer {
    height: auto;
    min-height: 0;
    max-height: 50vh;
  }
  .result-resize-handle {
    display: none;
  }
}

@media (max-width: 767.98px) {
  .custom-run-grid {
    grid-template-columns: 1fr;
  }
}
</style>
