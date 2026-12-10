<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import Icon from '../components/Icon.vue'
import { errorMessage, saveConfig } from '../api'
import {
  applyConfigView,
  dockerOnline,
  isServer,
  judgeSlots,
  localJudges,
  localSlots,
  loadAdminOverview,
  onlineNodes,
  openAddJudge,
  openLogs,
  refreshAll,
  remoteJudges,
  remoteOnline,
  remoteSlots,
  removeLocalJudgeFlow,
  removeRemoteJudgeFlow,
  restartServerFlow,
  serverUrl,
  setView,
  showRemoteDetail,
  startJudgeFlow,
  state,
  stopJudgeFlow,
  totalSlots,
  toast,
} from '../store'
import { formatRelativeHeartbeat, serviceStateDot, serviceStateLabel, versionsEqual } from '../format'

const busy = computed(() => Boolean(state.task?.running))
const config = computed(() => state.config)
const adminReady = computed(() => Boolean(state.status?.adminLoggedIn))

const mismatchCount = computed(() => {
  const tag = config.value?.imageTag
  if (!tag) return 0
  return onlineNodes.value.filter((node) => node.version && !versionsEqual(node.version, tag)).length
})

function nodeStatusLabel(value: string): string {
  if (value === 'online') return '在线'
  if (value === 'draining') return '排空中'
  if (value === 'offline') return '离线'
  return value || '未知'
}

function nodeStatusDot(value: string): string {
  if (value === 'online') return 'ok'
  if (value === 'draining') return 'warn'
  if (value === 'offline') return ''
  return 'warn'
}

function remoteStatusLabel(value: string): string {
  if (value === 'pending') return '待接入'
  if (value === 'online') return '在线'
  if (value === 'draining') return '排空中'
  return '离线'
}

function remoteStatusDot(value: string): string {
  if (value === 'pending' || value === 'draining') return 'warn'
  if (value === 'online') return 'ok'
  return ''
}

/* judge-role local editor */
const judgeDraft = reactive({ serverUrl: '', name: '', instances: 1, concurrency: 4 })
const saving = ref(false)

function syncJudgeDraft(): void {
  const judge = state.config?.judge
  if (!judge) return
  judgeDraft.serverUrl = judge.serverUrl
  judgeDraft.name = judge.name
  judgeDraft.instances = judge.instances
  judgeDraft.concurrency = judge.concurrency
}

watch(() => state.config, syncJudgeDraft, { immediate: true })

async function saveJudge(): Promise<void> {
  if (!state.config || saving.value) return
  if (!/^https?:\/\//.test(judgeDraft.serverUrl.trim())) { toast('主控端地址需要以 http:// 或 https:// 开头', 'err'); return }
  saving.value = true
  try {
    const next = {
      ...state.config,
      judge: {
        ...state.config.judge,
        name: judgeDraft.name.trim() || '本机判题',
        serverUrl: judgeDraft.serverUrl.trim(),
        instances: judgeDraft.instances,
        concurrency: judgeDraft.concurrency,
      },
    }
    applyConfigView(await saveConfig(next))
    toast('判题机配置已保存', 'ok')
    await startJudgeFlow()
  } catch (error) {
    toast(errorMessage(error), 'err')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <section class="view active">
    <template v-if="isServer">
      <div class="row">
        <span class="muted small">判题机可以分布在多台电脑上；主控端只负责调度与下发任务。</span>
        <span class="grow" />
        <button type="button" class="btn primary" @click="openAddJudge('remote')">
          <Icon name="plus" :size="15" />添加判题机
        </button>
        <button type="button" class="btn" @click="refreshAll">
          <Icon name="refresh" :size="15" />刷新
        </button>
      </div>

      <div class="stat-grid cols-3">
        <div class="stat">
          <div class="stat-label"><Icon name="judge" :size="14" />在线判题位</div>
          <div class="stat-value">{{ totalSlots }}<small>位</small></div>
          <div class="stat-sub">本机 {{ localSlots }} + 远程 {{ remoteSlots }}</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="server" :size="14" />本机判题</div>
          <div class="stat-value">{{ localJudges.length }}<small>台</small></div>
          <div class="stat-sub">共 {{ localSlots }} 判题位</div>
        </div>
        <div class="stat">
          <div class="stat-label"><Icon name="web" :size="14" />远程判题</div>
          <div class="stat-value">{{ remoteOnline }}<small>台在线</small></div>
          <div class="stat-sub">已登记 {{ remoteJudges.length }} 台 · {{ remoteSlots }} 判题位</div>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>本机判题</h2>
          <span class="grow" />
          <button type="button" class="btn sm" @click="openAddJudge('local')">
            <Icon name="plus" :size="13" />添加判题机
          </button>
        </div>
        <div class="node-head">
          <div>名称</div><div>状态</div><div>并发</div><div>版本</div><div>心跳</div>
          <div class="cell-actions">操作</div>
        </div>
        <div v-for="judge in localJudges" :key="judge.id" class="node-row">
          <div class="cell-name">
            <span class="cell-icon"><Icon name="judge" :size="16" /></span>
            <div>
              <div class="cell-title">{{ judge.name }}</div>
              <div class="cell-desc">本机 · {{ judge.concurrency }} 并发 · {{ judge.id }}</div>
            </div>
          </div>
          <div><span class="dot" :class="serviceStateDot(judge.status)" /> {{ serviceStateLabel(judge.status) }}</div>
          <div>{{ judge.concurrency }}</div>
          <div class="mono tiny">{{ judge.version || '—' }}</div>
          <div class="muted tiny">—</div>
          <div class="cell-actions">
            <button type="button" class="btn sm" :disabled="busy" @click="restartServerFlow">重启</button>
            <button type="button" class="btn sm" @click="openLogs(judge.id)">日志</button>
            <button type="button" class="btn sm ghost-danger" :disabled="busy" @click="removeLocalJudgeFlow(judge.id, judge.name)">移除</button>
          </div>
        </div>
        <div v-if="!localJudges.length" class="empty-state">
          本机未运行判题（0 台）。点击“添加判题机”选择“本机”，或只使用远程判题机。
        </div>
        <div class="table-foot">
          <span>每台本机判题独占约 2 GB 内存</span>
          <span>添加时可选择本机或远程</span>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>已登记的远程判题机</h2>
          <span class="grow" />
          <span class="tiny muted">来自本机配置</span>
          <button type="button" class="btn sm" @click="openAddJudge('remote')">添加</button>
        </div>
        <div class="node-head">
          <div>名称</div><div>状态</div><div>并发</div><div>版本</div><div>节点 ID</div>
          <div class="cell-actions">操作</div>
        </div>
        <div v-for="remote in remoteJudges" :key="remote.id" class="node-row">
          <div class="cell-name">
            <span class="cell-icon"><Icon name="server" :size="16" /></span>
            <div>
              <div class="cell-title">{{ remote.name }}</div>
              <div class="cell-desc mono">{{ remote.host }}</div>
            </div>
          </div>
          <div><span class="dot" :class="remoteStatusDot(remote.status)" /> {{ remoteStatusLabel(remote.status) }}</div>
          <div>{{ remote.concurrency }} 并发</div>
          <div class="mono tiny">
            {{ remote.version || '—' }}
            <span
              v-if="config?.imageTag && remote.version && !versionsEqual(remote.version, config.imageTag)"
              class="badge-warn"
            >版本不一致</span>
          </div>
          <div class="mono tiny">{{ remote.nodeId || '—' }}</div>
          <div class="cell-actions">
            <button type="button" class="btn sm" @click="showRemoteDetail(remote)">详情</button>
            <button type="button" class="btn sm ghost-danger" @click="removeRemoteJudgeFlow(remote)">移除</button>
          </div>
        </div>
        <div v-if="!remoteJudges.length" class="empty-state">
          还没有远程判题机。点击“添加判题机”，填写名称、API 地址和后台生成的令牌。
        </div>
        <div class="table-foot">
          <span>移除登记不会撤销令牌，请到 HGOJ 后台撤销</span>
          <span>远程判题机只主动连出站，无需开放端口</span>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>远程在线节点</h2>
          <span class="grow" />
          <span class="tiny muted">admin API</span>
          <button type="button" class="link" @click="loadAdminOverview(false)">刷新</button>
        </div>
        <div v-if="!adminReady" class="hint-line">
          <Icon name="key" :size="14" />
          <span class="grow">远程节点状态需要登录 HGOJ 管理员。未登录时只显示本机登记的远程判题机。</span>
          <button type="button" class="link" @click="setView('settings')">前往设置</button>
        </div>
        <div v-else-if="state.adminOverviewError" class="banner danger">
          <Icon name="alert" :size="14" />
          <span class="grow">{{ state.adminOverviewError }}</span>
          <button type="button" class="btn sm" @click="loadAdminOverview(false)">重试</button>
        </div>
        <div v-if="mismatchCount" class="banner warn">
          <Icon name="alert" :size="14" />
          <span class="grow">有 {{ mismatchCount }} 台远程判题机版本与主控端（{{ config?.imageTag }}）不一致，可能无法判题。</span>
        </div>
        <div class="node-head slim">
          <div>节点</div><div>状态</div><div>并发</div><div>版本</div><div>最后心跳</div>
        </div>
        <div v-for="node in onlineNodes" :key="node.nodeId" class="node-row slim">
          <div class="cell-name">
            <span class="cell-icon"><Icon name="server" :size="16" /></span>
            <div>
              <div class="cell-title">{{ node.displayName || node.hostname || node.nodeId }}</div>
              <div class="cell-desc">{{ node.hostname }} · {{ node.ip }}</div>
            </div>
          </div>
          <div><span class="dot" :class="nodeStatusDot(node.status)" /> {{ nodeStatusLabel(node.status) }}</div>
          <div>{{ node.activeJobs }} / {{ node.maxConcurrency }}</div>
          <div class="mono tiny">
            {{ node.version || '—' }}
            <span v-if="config?.imageTag && node.version && !versionsEqual(node.version, config.imageTag)" class="badge-warn">版本不一致</span>
          </div>
          <div class="muted tiny">{{ formatRelativeHeartbeat(node.lastHeartbeatAt) }}</div>
        </div>
        <div v-if="adminReady && !onlineNodes.length" class="empty-state">
          暂时没有在线节点。远程判题机完成添加并连接后会出现在这里。
        </div>
        <div class="table-foot">
          <span>数据来自 HGOJ admin API</span>
          <span>判题机版本需与主控端一致</span>
          <span>生成的节点信息在 {{ formatRelativeHeartbeat(state.adminOverview?.generatedAt) }}</span>
        </div>
      </div>

      <div class="banner">
        <Icon name="info" :size="15" />
        <span class="grow">添加判题机：先在 HGOJ 后台“判题机 → 令牌”生成令牌，再填写名称、API 地址和令牌。远程判题机上线后会自动出现在这里。</span>
        <button type="button" class="btn sm" @click="openAddJudge('remote')">添加判题机</button>
      </div>
    </template>

    <template v-else>
      <div class="row">
        <span class="muted small">判题机只运行 judge 容器，主动连接主控端，不开放任何端口。</span>
        <span class="grow" />
        <button type="button" class="btn primary" @click="openAddJudge('local')">
          <Icon name="plus" :size="15" />添加判题机
        </button>
        <button type="button" class="btn" @click="refreshAll">
          <Icon name="refresh" :size="15" />刷新
        </button>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>本机判题</h2>
          <span class="grow" />
          <span class="pill" :class="state.judgeRunning === true ? 'ok' : state.judgeRunning === false ? '' : 'warn'">
            {{ state.judgeRunning === true ? '已启动' : state.judgeRunning === false ? '已停止' : '待检测' }}
          </span>
        </div>
        <div class="panel-body">
          <div class="remote-summary">
            <span class="cell-icon"><Icon name="judge" :size="16" /></span>
            <div class="grow">
              <strong>{{ config?.judge.name || '本机判题' }}</strong>
              <span>{{ config?.judge.instances }} 实例 · {{ judgeSlots }} 判题位 · 主控端 {{ serverUrl }}</span>
            </div>
            <button type="button" class="btn sm" :disabled="busy" @click="startJudgeFlow">重启</button>
            <button type="button" class="btn sm" :disabled="busy" @click="stopJudgeFlow">停止</button>
            <button type="button" class="btn sm" @click="openLogs()">日志</button>
          </div>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head">
          <h2>接入配置</h2>
          <span class="grow" />
          <span class="tiny muted">修改后需要重新连接</span>
        </div>
        <div class="panel-body">
          <div class="form-grid">
            <div class="field">
              <label>主控端地址</label>
              <input v-model="judgeDraft.serverUrl" class="input mono" />
            </div>
            <div class="field">
              <label>判题机名称</label>
              <input v-model="judgeDraft.name" class="input" />
            </div>
            <div class="field">
              <label>实例数</label>
              <select v-model.number="judgeDraft.instances" class="select">
                <option v-for="n in 4" :key="n" :value="n">{{ n }}</option>
              </select>
            </div>
            <div class="field">
              <label>单机并发</label>
              <select v-model.number="judgeDraft.concurrency" class="select">
                <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
              </select>
            </div>
          </div>
          <div class="judge-box">
            <div class="j-title">
              <Icon name="judge" :size="15" />
              <span>总判题位</span>
              <span class="grow" />
              <b class="slot-big">{{ judgeDraft.instances * judgeDraft.concurrency }}</b>
            </div>
            <div class="tiny muted">每实例约 2 GB 内存；实例数建议不超过 CPU 核数的一半。</div>
          </div>
          <div class="row mt-12">
            <span class="tiny muted">令牌在首次初始化时保存到本机密钥；判题机只主动连出站。</span>
            <span class="grow" />
            <button type="button" class="btn primary" :disabled="saving || busy" @click="saveJudge">
              {{ saving ? '保存中…' : '保存并重连' }}
            </button>
          </div>
        </div>
      </div>

      <div class="panel">
        <div class="panel-head"><h2>本机资源</h2></div>
        <div class="panel-body">
          <div class="kv-grid">
            <div class="kv"><span>Docker</span><strong>{{ state.status?.docker.version || '—' }} {{ dockerOnline ? '正常' : '未运行' }}</strong></div>
            <div class="kv"><span>Docker Compose</span><strong>{{ state.status?.docker.composeVersion || '—' }}</strong></div>
            <div class="kv"><span>数据目录</span><strong class="mono">{{ state.config?.dataDir || '—' }}</strong></div>
            <div class="kv"><span>判题镜像</span><strong>{{ config?.imageTag || '—' }}</strong></div>
            <div class="kv"><span>预计内存</span><strong>{{ ((config?.judge.instances ?? 0) * 2).toFixed(1) }} GB</strong></div>
            <div class="kv"><span>主控端</span><strong>{{ serverUrl || '—' }}</strong></div>
          </div>
        </div>
      </div>
    </template>
  </section>
</template>
