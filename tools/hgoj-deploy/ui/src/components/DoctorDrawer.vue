<script setup lang="ts">
import { computed } from 'vue'
import Icon from './Icon.vue'
import { closeDoctor, copyText, refreshDoctor, state } from '../store'

const checks = computed(() => state.doctorChecks)

const counts = computed(() => ({
  ok: checks.value.filter((check) => check.level === 'ok').length,
  warn: checks.value.filter((check) => check.level === 'warn').length,
  error: checks.value.filter((check) => check.level === 'error').length,
}))

function levelClass(level: string): string {
  if (level === 'ok') return 'ok'
  if (level === 'warn') return 'warn'
  return 'bad'
}

function levelIcon(level: string): string {
  if (level === 'ok') return 'check'
  if (level === 'warn') return 'alert'
  return 'x'
}

async function copyDiagnostics(): Promise<void> {
  const text = checks.value
    .map((check) => `[${check.level.toUpperCase()}] ${check.label}: ${check.detail}`)
    .join('\n')
  await copyText(text, '诊断信息已复制')
}
</script>

<template>
  <div v-if="state.doctorOpen" class="drawer-overlay" @click.self="closeDoctor">
    <aside class="drawer">
      <div class="drawer-head">
        <h2>诊断</h2>
        <span class="grow" />
        <button type="button" class="icon-btn" aria-label="关闭" @click="closeDoctor">
          <Icon name="x" :size="16" />
        </button>
      </div>
      <div class="drawer-body">
        <div class="row mb-10">
          <span class="tiny muted">来自 detect_environment / doctor_checks</span>
          <span class="grow" />
          <span class="pill ok">{{ counts.ok }} 正常</span>
          <span v-if="counts.warn" class="pill warn">{{ counts.warn }} 警告</span>
          <span v-if="counts.error" class="pill danger">{{ counts.error }} 异常</span>
        </div>
        <div v-if="state.doctorLoading" class="empty-state"><span class="boot-spinner" />正在检测本机环境…</div>
        <div v-else-if="state.doctorError" class="banner danger mb-10">
          <Icon name="alert" :size="14" />
          <span class="grow">{{ state.doctorError }}</span>
        </div>
        <div v-else class="check-list">
          <div v-for="check in checks" :key="check.id" class="check" :class="levelClass(check.level)">
            <span class="c-icon"><Icon :name="levelIcon(check.level)" :size="16" /></span>
            <div class="grow">
              <strong>{{ check.label }}</strong>
              <span>{{ check.detail }}</span>
            </div>
          </div>
        </div>
        <div v-if="!state.doctorLoading && !checks.length && !state.doctorError" class="empty-state">没有诊断结果</div>
        <div class="tiny muted mt-12">诊断信息不包含题目内容；日志中的令牌会脱敏。</div>
      </div>
      <div class="drawer-foot">
        <button type="button" class="btn" :disabled="!checks.length" @click="copyDiagnostics">复制诊断信息</button>
        <span class="grow" />
        <button type="button" class="btn primary" :disabled="state.doctorLoading" @click="refreshDoctor">
          {{ state.doctorLoading ? '检测中…' : '重新检测' }}
        </button>
      </div>
    </aside>
  </div>
</template>
