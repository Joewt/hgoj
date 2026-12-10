<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import Icon from './Icon.vue'
import { closeTask, state } from '../store'

const task = computed(() => state.task)
const logEl = ref<HTMLElement | null>(null)

watch(() => state.creationLogs.length, async () => {
  await nextTick()
  if (logEl.value) logEl.value.scrollTop = logEl.value.scrollHeight
})

const progress = computed(() => {
  const current = state.task
  if (!current) return 0
  if (current.done) return 100
  const finished = current.steps.filter((step) => step.state === 'done').length
  return Math.round((finished / current.steps.length) * 100)
})

const elapsed = computed(() => {
  const current = state.task
  if (!current) return 0
  return Math.max(0, Math.round((state.clock - current.startedAt) / 1000))
})
</script>

<template>
  <div v-if="task" class="modal-overlay">
    <div class="modal">
      <h3>{{ task.title }}</h3>
      <div class="task-steps">
        <div v-for="(step, index) in task.steps" :key="index" class="task-step" :class="step.state">
          <span class="t-icon">
            <span v-if="step.state === 'active'" class="spin" />
            <Icon v-else-if="step.state === 'done'" name="check" :size="14" />
            <Icon v-else-if="step.state === 'error'" name="x" :size="14" />
            <span v-else>○</span>
          </span>
          <span>{{ step.label }}</span>
        </div>
      </div>
      <div class="progress-line"><i :style="{ width: `${progress}%` }" /></div>
      <pre v-if="state.creationLogs.length" ref="logEl" class="task-log">{{ state.creationLogs.join('\n') }}</pre>
      <div class="task-note">
        <template v-if="task.running">正在执行，请勿关闭应用…（{{ elapsed }} 秒）</template>
        <template v-else-if="task.error">操作失败，可关闭此窗口后重试。</template>
        <template v-else>操作已完成。</template>
      </div>
      <div v-if="task.error" class="danger-box">{{ task.error }}</div>
      <div class="modal-actions">
        <button v-if="!task.running" type="button" class="btn primary" @click="closeTask">关闭</button>
        <span v-else class="tiny muted">请稍候…</span>
      </div>
    </div>
  </div>
</template>
