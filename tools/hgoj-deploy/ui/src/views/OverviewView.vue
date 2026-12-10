<script setup lang="ts">
import { computed } from 'vue'
import Icon from '../components/Icon.vue'
import { serviceMeta, serviceStateDot, serviceStateLabel, formatUptime, formatBytes } from '../format'
import {
  backupNowFlow,
  copyText,
  dismissTip,
  isServer,
  judgeElapsedSeconds,
  judgeSlots,
  lastBackup,
  localJudges,
  localSlots,
  openAddJudge,
  openLogs,
  openUrl,
  remoteJudges,
  remoteOnline,
  remoteSlots,
  restartServerFlow,
  serverRunning,
  serverUrl,
  setView,
  startJudgeFlow,
  startServerFlow,
  state,
  statusMeta,
  stopJudgeFlow,
  stopServerFlow,
  totalMachines,
  totalSlots,
  uptimeSeconds,
} from '../store'

const meta = computed(() => statusMeta.value)
const busy = computed(() => Boolean(state.task?.running))
const config = computed(() => state.config)

const services = computed(() => {
  const list = state.status?.stack.services ?? []
  if (list.length) return list
  return ['web', 'api', 'postgres', 'redis'].map((id) => ({ service: id, state: 'stopped', health: '', image: '', ports: '' }))
})

const uptimeLabel = computed(() => formatUptime(uptimeSeconds.value))

const lastBackupLabel = computed(() => {
  const backup = lastBackup.value
  if (!backup) return '暂无备份'
  return `${backup.createdAt} · ${formatBytes(backup.size)}`
})

const judgeSlotsValue = computed(() => judgeSlots.value)
const judgeInstances = computed(() => config.value?.judge.instances ?? 0)
const judgeConcurrency = computed(() => config.value?.judge.concurrency ?? 0)

async function copyAddress(): Promise<void> {
  await copyText(serverUrl.value, isServer.value ? '内网地址已复制' : '主控端地址已复制')
}

function chipDot(_service: string, value: string): string {
  if (!serverRunning.value) return ''
  return serviceStateDot(value)
}
</script>

<template>
  <section class="view active">
    <template v-if="isServer">
      <div v-if="meta.key === 'degraded'" class="banner warn">
        <Icon name="alert" :size="15" />
        <span class="grow">当前没有在线判题机，学生提交会排队但不会丢失。请检查 Docker 或添加判题机。</span>
        <button type="button" class="btn sm" @click="openAddJudge('remote')">添加判题机</button>
      </div>

      <div class="status-card" :class="meta.card">
        <div class="status-main">
          <div class="hero-line">
            <span class="dot" :class="meta.dot" />
            <span class="hero-state">{{ meta.label }}</span>
            <span class="hero-desc">{{ meta.desc }}</span>
          </div>
          <div class="hero-url">
            <code>{{ serverRunning ? serverUrl : '服务未启动' }}</code>
            <button v-if="serverRunning" type="button" class="btn sm" @click="copyAddress">
              <Icon name="copy" :size="13" />复制
            </button>
            <button
              type="button"
              class="btn sm primary"
              :disabled="!serverRunning"
              @click="openUrl(serverUrl)"
            >
              <Icon name="external" :size="13" />打开比赛系统
            </button>
          </div>
        </div>
        <div class="hero-side">
          <div v-if="serverRunning" class="uptime">已运行<strong>{{ uptimeLabel }}</strong></div>
          <span class="pill" :class="meta.pill">{{ serverRunning ? '比赛可访问' : '学生无法访问' }}</span>
        </div>
      </div>

      <div class="stat-grid cols-4">
        <div class="stat">
          <div class="stat-label"><Icon name="server" :size="14" />判题机</div>
          <div class="stat-value">{{ totalMachines }}<small>台</small></div>
          <div class="stat-sub">本机 {{ localJudges.length }} · 远程 {{ remoteOnline }}</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="judge" :size="14" />判题位</div>
          <div class="stat-value">{{ totalSlots }}<small>位</small></div>
          <div class="stat-sub">本机 {{ localSlots }} · 远程 {{ remoteSlots }}</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="cpu" :size="14" />本机判题</div>
          <div class="stat-value">{{ localJudges.length }}<small>台</small></div>
          <div class="stat-sub">本机判题容器</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="web" :size="14" />远程在线</div>
          <div class="stat-value">{{ remoteOnline }}<small>台</small></div>
          <div class="stat-sub">已登记 {{ remoteJudges.length }} 台</div>
        </div>
      </div>

      <div class="action-row">
        <template v-if="serverRunning">
          <button type="button" class="btn ghost-danger" :disabled="busy" @click="stopServerFlow">
            <Icon name="stop" :size="15" />停止服务
          </button>
          <button type="button" class="btn" :disabled="busy" @click="restartServerFlow">
            <Icon name="rotate" :size="15" />重启
          </button>
          <button type="button" class="btn" :disabled="busy" @click="backupNowFlow">
            <Icon name="save" :size="15" />立即备份
          </button>
        </template>
        <button v-else type="button" class="btn primary" :disabled="busy" @click="startServerFlow">
          <Icon name="play" :size="15" />启动比赛系统
        </button>
        <button type="button" class="btn" @click="openAddJudge('remote')">
          <Icon name="plus" :size="15" />添加判题机
        </button>
        <span class="muted">上次备份：{{ lastBackupLabel }}</span>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>服务状态</h2>
          <span class="grow" />
          <button type="button" class="link" @click="setView('services')">查看全部 →</button>
        </div>
        <div class="panel-body">
          <div class="service-strip">
            <button
              v-for="service in services"
              :key="service.service"
              type="button"
              class="svc-chip"
              @click="setView('services')"
            >
              <span class="dot" :class="chipDot(service.service, service.state)" />
              {{ serviceMeta(service.service).label }}
              <span v-if="service.state" class="tiny muted">{{ serviceStateLabel(service.state) }}</span>
            </button>
            <span class="svc-sep" />
            <button type="button" class="svc-chip" @click="setView('judges')">
              <span class="dot" :class="localJudges.length ? 'ok' : ''" />
              本机判题 <strong>{{ localJudges.length }} 台</strong>
            </button>
            <button type="button" class="svc-chip" @click="setView('judges')">
              <span class="dot" :class="remoteOnline ? 'ok' : ''" />
              远程判题 <strong>{{ remoteOnline }} 台</strong>
            </button>
            <button type="button" class="btn sm" @click="setView('judges')">管理判题机</button>
          </div>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head"><h2>最近事件</h2></div>
        <div class="panel-body">
          <ul v-if="state.events.length" class="event-list">
            <li v-for="(event, index) in state.events" :key="index" class="event">
              <time>{{ event.time }}</time>
              <span class="e-dot" :class="event.type" />
              <span>{{ event.text }}</span>
            </li>
          </ul>
          <div v-else class="empty-state">暂无事件，操作会记录在这里。</div>
        </div>
      </div>

      <div v-if="!state.tipDismissed" class="tip-banner">
        <Icon name="key" :size="15" />
        <span class="grow">建议登录比赛系统后台，修改初始管理员密码。</span>
        <button type="button" class="btn sm" @click="dismissTip">知道了</button>
      </div>
    </template>

    <template v-else>
      <div v-if="state.judgeRunning === false" class="banner warn">
        <Icon name="alert" :size="15" />
        <span class="grow">本机判题容器未启动，主控端不会收到本机判题位。</span>
        <button type="button" class="btn sm" :disabled="busy" @click="startJudgeFlow">启动判题</button>
      </div>

      <div class="status-card" :class="meta.card">
        <div class="status-main">
          <div class="hero-line">
            <span class="dot" :class="meta.dot" />
            <span class="hero-state">{{ meta.label }}</span>
            <span class="hero-desc">主控端 {{ serverUrl.replace(/^https?:\/\//, '') || '未配置' }}</span>
          </div>
          <div class="hero-url">
            <code>{{ serverUrl || '未配置主控端地址' }}</code>
            <button v-if="serverUrl" type="button" class="btn sm" @click="copyAddress">
              <Icon name="copy" :size="13" />复制
            </button>
            <button type="button" class="btn sm" :disabled="busy" @click="startJudgeFlow">
              <Icon name="rotate" :size="13" />重新连接
            </button>
            <button type="button" class="btn sm" @click="openLogs()">
              <Icon name="terminal" :size="13" />日志
            </button>
          </div>
        </div>
        <div class="hero-side">
          <div v-if="state.judgeRunning && state.judgeStartedAt" class="uptime">
            本次运行<strong>{{ formatUptime(judgeElapsedSeconds) }}</strong>
          </div>
          <span class="pill" :class="meta.pill">判题位 {{ judgeSlotsValue }}</span>
        </div>
      </div>

      <div class="stat-grid cols-4">
        <div class="stat">
          <div class="stat-label"><Icon name="judge" :size="14" />判题位</div>
          <div class="stat-value">{{ judgeSlotsValue }}<small>位</small></div>
          <div class="stat-sub">{{ judgeInstances }} 实例 × {{ judgeConcurrency }} 并发</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="server" :size="14" />实例数</div>
          <div class="stat-value">{{ judgeInstances }}<small>个</small></div>
          <div class="stat-sub">每实例约 2 GB 内存</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="scale" :size="14" />单机并发</div>
          <div class="stat-value">{{ judgeConcurrency }}<small>并发</small></div>
          <div class="stat-sub">可在设置中调整</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="memory" :size="14" />预计内存</div>
          <div class="stat-value">{{ (judgeInstances * 2).toFixed(1) }}<small>G</small></div>
          <div class="stat-sub">判题容器</div>
        </div>
      </div>

      <div class="action-row">
        <button v-if="state.judgeRunning !== true" type="button" class="btn primary" :disabled="busy" @click="startJudgeFlow">
          <Icon name="play" :size="15" />启动判题
        </button>
        <button v-else type="button" class="btn ghost-danger" :disabled="busy" @click="stopJudgeFlow">
          <Icon name="stop" :size="15" />停止判题
        </button>
        <button type="button" class="btn" :disabled="busy" @click="startJudgeFlow">
          <Icon name="rotate" :size="15" />重启判题
        </button>
        <button type="button" class="btn" @click="openAddJudge('local')">
          <Icon name="plus" :size="15" />添加判题机
        </button>
        <span class="muted">判题机只主动连出站，无需开放端口</span>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>连接信息</h2>
          <span class="grow" />
          <button type="button" class="link" @click="setView('judges')">修改配置 →</button>
        </div>
        <div class="panel-body">
          <div class="kv-grid">
            <div class="kv"><span>主控端地址</span><strong class="mono">{{ serverUrl || '—' }}</strong></div>
            <div class="kv"><span>判题机名称</span><strong>{{ config?.judge.name || '—' }}</strong></div>
            <div class="kv"><span>实例数</span><strong>{{ judgeInstances }} 个</strong></div>
            <div class="kv"><span>单机并发</span><strong>{{ judgeConcurrency }}</strong></div>
            <div class="kv"><span>自动重连</span><strong>{{ config?.judge.autoReconnect ? '已开启' : '已关闭' }}</strong></div>
            <div class="kv"><span>版本</span><strong>{{ config?.imageTag || '—' }}</strong></div>
          </div>
          <div class="tiny muted mt-10">判题机版本需与主控端一致；连接状态以主控端“判题机”页面显示为准。</div>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head"><h2>最近事件</h2></div>
        <div class="panel-body">
          <ul v-if="state.events.length" class="event-list">
            <li v-for="(event, index) in state.events" :key="index" class="event">
              <time>{{ event.time }}</time>
              <span class="e-dot" :class="event.type" />
              <span>{{ event.text }}</span>
            </li>
          </ul>
          <div v-else class="empty-state">暂无事件，操作会记录在这里。</div>
        </div>
      </div>
    </template>
  </section>
</template>
