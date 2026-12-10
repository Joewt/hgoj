<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import Icon from '../components/Icon.vue'
import { errorMessage, onDeployEvent, startLogs, stopLogs } from '../api'
import { formatClock, serviceMeta } from '../format'
import { state, toast } from '../store'
import { hintAttr } from '../attrs'

type LogLevel = 'INFO' | 'WARN' | 'ERROR' | 'DEBUG' | 'LOG'

interface LogLine {
  id: number
  time: string
  svc: string
  level: LogLevel
  msg: string
  raw: string
}

const lines = ref<LogLine[]>([])
const query = ref('')
const levelFilter = ref<'ALL' | LogLevel>('ALL')
const serviceFilter = ref<string>('all')
const follow = ref(true)
const newCount = ref(0)
const logError = ref('')
const body = ref<HTMLElement | null>(null)
let seq = 0
let unlisteners: Array<() => void> = []

const knownServices = computed(() => {
  const ids = new Set<string>()
  for (const service of state.status?.stack.services ?? []) ids.add(service.service)
  for (const judge of state.status?.localJudges ?? []) ids.add(judge.id)
  return Array.from(ids)
})

const hasJudges = computed(() => knownServices.value.some((id) => id.startsWith('judge')))

const chips = computed(() => {
  const items = [{ id: 'all', label: '全部' }]
  for (const id of knownServices.value) {
    if (id.startsWith('judge')) continue
    items.push({ id, label: serviceMeta(id).label })
  }
  if (hasJudges.value) items.push({ id: 'judge', label: '判题' })
  return items
})

const levelOptions: Array<'ALL' | LogLevel> = ['ALL', 'INFO', 'WARN', 'ERROR', 'DEBUG']

const filtered = computed(() => {
  const text = query.value.trim().toLowerCase()
  return lines.value.filter((line) => {
    if (levelFilter.value !== 'ALL' && line.level !== levelFilter.value) return false
    if (serviceFilter.value === 'judge' && !line.svc.startsWith('judge')) return false
    if (serviceFilter.value !== 'all' && serviceFilter.value !== 'judge') {
      const match = line.svc === serviceFilter.value || line.svc.startsWith(`${serviceFilter.value}-`)
      if (!match) return false
    }
    if (text && !`${line.svc} ${line.msg}`.toLowerCase().includes(text)) return false
    return true
  })
})

const visible = computed(() => filtered.value.slice(-800))

function normalizeService(name: string): string {
  const base = name.replace(/-\d+$/, '')
  return ['web', 'api', 'postgres', 'redis'].includes(base) ? base : name
}

function inferLevel(message: string): LogLevel {
  if (/\b(ERROR|ERR|FATAL|PANIC)\b/i.test(message)) return 'ERROR'
  if (/\bWARN(ING)?\b/i.test(message)) return 'WARN'
  if (/\b(DEBUG|TRACE)\b/i.test(message)) return 'DEBUG'
  return 'INFO'
}

function pushLine(raw: string): void {
  if (!raw) return
  const match = raw.match(/^([A-Za-z0-9_.-]+)\s+\|\s?(.*)$/)
  let svc = 'compose'
  let message = raw
  if (match) {
    svc = normalizeService(match[1])
    message = match[2]
  }
  lines.value.push({
    id: ++seq,
    time: formatClock(),
    svc,
    level: inferLevel(message),
    msg: message,
    raw,
  })
  if (lines.value.length > 5000) lines.value.splice(0, lines.value.length - 5000)
  if (follow.value) void scrollToBottom()
  else newCount.value += 1
}

async function scrollToBottom(): Promise<void> {
  await nextTick()
  if (body.value) body.value.scrollTop = body.value.scrollHeight
}

function jumpLatest(): void {
  follow.value = true
  newCount.value = 0
  void scrollToBottom()
}

function clearLogs(): void {
  lines.value = []
  newCount.value = 0
  toast('日志视图已清空', 'info')
}

function exportLogs(): void {
  if (!filtered.value.length) {
    toast('没有可导出的日志', 'info')
    return
  }
  const text = filtered.value.map((line) => `${line.time} [${line.level}] ${line.svc}: ${line.msg}`).join('\n')
  const blob = new Blob([text], { type: 'text/plain;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = `hgoj-deploy-${new Date().toISOString().replace(/[:.]/g, '-')}.log`
  document.body.appendChild(anchor)
  anchor.click()
  anchor.remove()
  URL.revokeObjectURL(url)
  toast(`已导出 ${filtered.value.length} 行日志`, 'ok')
}

watch(follow, (enabled) => {
  if (enabled) {
    newCount.value = 0
    void scrollToBottom()
  }
})

onMounted(async () => {
  if (state.logsPresetService) {
    serviceFilter.value = state.logsPresetService
    state.logsPresetService = null
  }
  try {
    await startLogs()
  } catch (error) {
    logError.value = errorMessage(error)
    toast(logError.value, 'err')
  }
  unlisteners.push(await onDeployEvent<string>('deploy://log', pushLine))
  unlisteners.push(await onDeployEvent<string>('deploy://log-error', (message) => {
    logError.value = message
    toast(message, 'err')
  }))
})

onUnmounted(() => {
  for (const unlisten of unlisteners) unlisten()
  unlisteners = []
  void stopLogs().catch(() => undefined)
})
</script>

<template>
  <section class="view active logs-view">
    <div class="panel logs-panel">
      <div class="log-toolbar">
        <div class="chips">
          <button
            v-for="chip in chips"
            :key="chip.id"
            type="button"
            class="chip"
            :class="{ active: serviceFilter === chip.id }"
            @click="serviceFilter = chip.id"
          >
            {{ chip.label }}
          </button>
        </div>
        <div class="log-tools">
          <div class="search">
            <Icon name="search" :size="13" />
            <input
              v-model="query"
              class="input"
              v-bind="hintAttr('搜索日志…')"
            />
          </div>
          <select v-model="levelFilter" class="select w-sm">
            <option v-for="level in levelOptions" :key="level" :value="level">
              {{ level === 'ALL' ? '全部级别' : level }}
            </option>
          </select>
          <label class="toggle">
            <input v-model="follow" type="checkbox" />跟随
          </label>
          <button type="button" class="btn sm" @click="exportLogs">
            <Icon name="download" :size="13" />导出
          </button>
          <button type="button" class="btn sm" @click="clearLogs">清空</button>
        </div>
        <div v-if="logError" class="banner danger">
          <Icon name="alert" :size="14" />
          <span class="grow">{{ logError }}</span>
        </div>
      </div>
      <div class="logpanel">
        <div class="log-head">
          <span class="dot" :class="logError ? 'danger' : 'ok'" />
          <span>实时日志</span>
          <span class="grow" />
          <span>{{ filtered.length }} 行</span>
        </div>
        <div ref="body" class="log-body">
          <div v-if="!visible.length" class="log-empty">
            {{ lines.length ? '没有匹配的日志' : '暂无日志。启动服务后 docker compose logs 的输出会显示在这里。' }}
          </div>
          <div v-for="line in visible" :key="line.id" class="log-line">
            <span class="l-time">{{ line.time }}</span>
            <span class="l-svc" :title="line.svc">{{ line.svc }}</span>
            <span class="l-lvl" :class="`lvl-${line.level}`">{{ line.level }}</span>
            <span class="l-msg">{{ line.msg }}</span>
          </div>
        </div>
        <div class="log-foot">
          <span class="grow">
            上限 5000 行
            <template v-if="follow"> · 实时跟随</template>
            <template v-else> · 已暂停（{{ newCount }} 条新日志）</template>
          </span>
          <button type="button" @click="jumpLatest">{{ follow ? '已是最新' : '跳到最新' }}</button>
        </div>
      </div>
    </div>
  </section>
</template>
