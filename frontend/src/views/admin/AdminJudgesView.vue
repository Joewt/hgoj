<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Key,
  Refresh,
  CopyDocument,
  VideoPause,
  VideoPlay,
  SwitchButton,
  Delete,
  Plus,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type CreatedJudgeTokenResponse,
  type JudgeClusterOverview,
  type JudgeNodeView,
  type JudgeTokenRow,
} from '@/api/client'

const loading = ref(true)
const overview = ref<JudgeClusterOverview | null>(null)
const sseConnected = ref(false)
let eventSource: EventSource | null = null
let reconnectTimer: number | null = null

// Token drawer state
const tokenDrawerOpen = ref(false)
const tokensLoading = ref(false)
const tokens = ref<JudgeTokenRow[]>([])
const newTokenName = ref('')
const creatingToken = ref(false)
const freshlyCreated = ref<CreatedJudgeTokenResponse | null>(null)

const slotPct = computed(() => {
  if (!overview.value || overview.value.total_concurrency <= 0) return 0
  return Math.min(
    100,
    Math.round((overview.value.active_slots / overview.value.total_concurrency) * 100),
  )
})

const totalQueued = computed(() => {
  if (!overview.value) return 0
  return overview.value.queue.queued_submissions + overview.value.queue.queued_custom_runs
})

const totalJudging = computed(() => {
  if (!overview.value) return 0
  return overview.value.queue.judging_submissions + overview.value.queue.judging_custom_runs
})

const wsHubUrl = computed(() => {
  const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
  return `${proto}//${window.location.host}/api/v1/internal/judge/ws`
})

async function fetchOverview() {
  try {
    const { data, error } = await api.GET('/api/v1/admin/judges/overview')
    if (error || !data) {
      ElMessage.error(extractApiError(error, '加载判题集群状态失败'))
      return
    }
    overview.value = data
  } finally {
    loading.value = false
  }
}

function stopSse() {
  if (eventSource) {
    eventSource.close()
    eventSource = null
  }
  if (reconnectTimer !== null) {
    window.clearTimeout(reconnectTimer)
    reconnectTimer = null
  }
  sseConnected.value = false
}

function startSse() {
  stopSse()
  if (typeof EventSource === 'undefined') return
  const es = new EventSource('/api/v1/admin/judges/events', { withCredentials: true })
  eventSource = es

  es.onopen = () => {
    sseConnected.value = true
  }

  es.addEventListener('overview', (e: MessageEvent) => {
    try {
      overview.value = JSON.parse(e.data) as JudgeClusterOverview
      loading.value = false
      sseConnected.value = true
    } catch {
      // ignore malformed event
    }
  })

  es.onerror = () => {
    sseConnected.value = false
    es.close()
    eventSource = null
    reconnectTimer = window.setTimeout(startSse, 3000)
  }
}

async function toggleDrain(node: JudgeNodeView) {
  const nextDraining = !node.admin_draining
  try {
    const { error } = await api.POST('/api/v1/admin/judges/{node_id}/drain', {
      params: { path: { node_id: node.node_id } },
      body: { draining: nextDraining },
    })
    if (error) throw new Error(extractApiError(error, '操作失败'))
    ElMessage.success(nextDraining ? `节点 ${node.node_id} 已进入排空维护模式` : `节点 ${node.node_id} 已恢复接单`)
    await fetchOverview()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '操作失败')
  }
}

async function disconnectNode(node: JudgeNodeView) {
  try {
    await ElMessageBox.confirm(
      `确定强制断开节点 ${node.node_id}？其进行中的任务将立刻重新入队并由其他在线节点接管。`,
      '强制断开节点',
      { type: 'warning', confirmButtonText: '确认断开', cancelButtonText: '取消' },
    )
    const { error } = await api.POST('/api/v1/admin/judges/{node_id}/disconnect', {
      params: { path: { node_id: node.node_id } },
      body: { reason: 'admin_manual_disconnect' },
    })
    if (error) throw new Error(extractApiError(error, '断开失败'))
    ElMessage.success(`已向 ${node.node_id} 下发断开指令`)
    await fetchOverview()
  } catch (e: unknown) {
    if (e === 'cancel') return
    ElMessage.error(e instanceof Error ? e.message : '断开失败')
  }
}

async function removeOfflineNode(node: JudgeNodeView) {
  try {
    await ElMessageBox.confirm(`移除离线节点记录 ${node.node_id}？`, '移除记录', {
      type: 'warning',
      confirmButtonText: '移除',
      cancelButtonText: '取消',
    })
    const { error } = await api.DELETE('/api/v1/admin/judges/{node_id}', {
      params: { path: { node_id: node.node_id } },
    })
    if (error) throw new Error(extractApiError(error, '移除失败'))
    ElMessage.success('节点记录已移除')
    await fetchOverview()
  } catch (e: unknown) {
    if (e === 'cancel') return
    ElMessage.error(e instanceof Error ? e.message : '移除失败')
  }
}

async function openTokensDrawer() {
  tokenDrawerOpen.value = true
  freshlyCreated.value = null
  await fetchTokens()
}

async function fetchTokens() {
  tokensLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/judge-tokens')
    if (error || !data) {
      ElMessage.error(extractApiError(error, '加载令牌列表失败'))
      return
    }
    tokens.value = data
  } finally {
    tokensLoading.value = false
  }
}

async function handleCreateToken() {
  const name = newTokenName.value.trim()
  if (!name) {
    ElMessage.warning('请输入令牌名称（如 cloud-node-01）')
    return
  }
  creatingToken.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/judge-tokens', {
      body: { name },
    })
    if (error || !data) throw new Error(extractApiError(error, '签发令牌失败'))
    freshlyCreated.value = data
    newTokenName.value = ''
    ElMessage.success('判题机接入令牌已签发，请及时复制保存')
    await fetchTokens()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '签发失败')
  } finally {
    creatingToken.value = false
  }
}

async function handleRevokeToken(row: JudgeTokenRow) {
  try {
    await ElMessageBox.confirm(`确定吊销令牌「${row.name}」(${row.token_prefix}...)？吊销后使用该令牌的新连接将被拒绝。`, '吊销令牌', {
      type: 'warning',
      confirmButtonText: '确认吊销',
      cancelButtonText: '取消',
    })
    const { error } = await api.DELETE('/api/v1/admin/judge-tokens/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, '吊销失败'))
    ElMessage.success('令牌已吊销')
    await fetchTokens()
  } catch (e: unknown) {
    if (e === 'cancel') return
    ElMessage.error(e instanceof Error ? e.message : '吊销失败')
  }
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success('已复制到剪贴板')
  } catch {
    ElMessage.error('复制失败')
  }
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`
}

function formatHitRate(hits: number, misses: number): string {
  const total = hits + misses
  if (total === 0) return '-'
  return `${((hits / total) * 100).toFixed(1)}%`
}

function formatUptime(sec: number): string {
  if (!sec) return '-'
  const h = Math.floor(sec / 3600)
  const m = Math.floor((sec % 3600) / 60)
  const s = sec % 60
  if (h > 0) return `${h}h ${m}m`
  if (m > 0) return `${m}m ${s}s`
  return `${s}s`
}

function formatAgo(iso?: string | null): string {
  if (!iso) return '-'
  const diffSec = Math.max(0, Math.floor((Date.now() - new Date(iso).getTime()) / 1000))
  if (diffSec < 5) return '刚刚'
  if (diffSec < 60) return `${diffSec} 秒前`
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)} 分钟前`
  return `${Math.floor(diffSec / 3600)} 小时前`
}

function statusTagType(status: JudgeNodeView['status']) {
  if (status === 'online') return 'success'
  if (status === 'draining') return 'warning'
  return 'info'
}

function statusLabel(status: JudgeNodeView['status']) {
  if (status === 'online') return '在线'
  if (status === 'draining') return '排空维护'
  return '离线'
}

function stageLabel(stage: string) {
  if (stage === 'fetching_data') return '拉取数据'
  if (stage === 'compiling') return '编译中'
  return '评测中'
}

function buildJoinCommand(rawToken: string): string {
  return `docker run -d --name hgoj-judge-remote --init --cap-add SYS_PTRACE --security-opt seccomp=unconfined --pids-limit 512 --memory 2g \\\n  -e JUDGE_HUB_URL="${wsHubUrl.value}" \\\n  -e JUDGE_TOKEN="${rawToken}" \\\n  -e JUDGE_WORKER_ID="remote-1" \\\n  -e JUDGE_CONCURRENCY=2 \\\n  hgoj-judge:latest`
}

onMounted(() => {
  fetchOverview()
  startSse()
})

onBeforeUnmount(stopSse)
</script>

<template>
  <div class="judges-page">
    <div class="page-head">
      <div class="head-left">
        <h2>判题集群监控</h2>
        <el-tag :type="sseConnected ? 'success' : 'warning'" size="small" effect="plain">
          {{ sseConnected ? 'SSE 实时流已连接' : 'SSE 重连中...' }}
        </el-tag>
        <el-tag v-if="overview" :type="overview.redis_enabled ? 'primary' : 'info'" size="small" effect="plain">
          API 副本: {{ overview.api_replicas_online }} · {{ overview.redis_enabled ? 'Redis 多副本同步' : '单机模式' }}
        </el-tag>
      </div>
      <div class="head-actions">
        <el-button :icon="Key" type="primary" plain @click="openTokensDrawer">接入令牌 / 扩容</el-button>
        <el-button :icon="Refresh" @click="fetchOverview">立即刷新</el-button>
      </div>
    </div>

    <!-- Top 4 KPI Cards -->
    <div v-loading="loading" class="kpi-grid tabular-nums">
      <div class="surface-card kpi-card">
        <div class="kpi-label">判题节点状态</div>
        <div class="kpi-value">
          <span class="val-ok">{{ overview?.nodes_online ?? 0 }}</span>
          <span class="val-sub">/ {{ overview?.nodes.length ?? 0 }}</span>
        </div>
        <div class="kpi-foot">
          <span>排空中 {{ overview?.nodes_draining ?? 0 }}</span>
          <span>离线 {{ overview?.nodes_offline ?? 0 }}</span>
        </div>
      </div>

      <div class="surface-card kpi-card">
        <div class="kpi-label">集群并发槽位</div>
        <div class="kpi-value">
          <span>{{ overview?.active_slots ?? 0 }}</span>
          <span class="val-sub">/ {{ overview?.total_concurrency ?? 0 }}</span>
        </div>
        <el-progress :percentage="slotPct" :stroke-width="6" :show-text="false" style="margin-top: 8px" />
      </div>

      <div class="surface-card kpi-card">
        <div class="kpi-label">当前任务队列</div>
        <div class="kpi-value">
          <span>{{ totalQueued }}</span>
          <span class="val-sub">排队 · {{ totalJudging }} 评测中</span>
        </div>
        <div class="kpi-foot">
          <span>正式提交排队 {{ overview?.queue.queued_submissions ?? 0 }}</span>
          <span>自测排队 {{ overview?.queue.queued_custom_runs ?? 0 }}</span>
        </div>
      </div>

      <div class="surface-card kpi-card">
        <div class="kpi-label">近 5 分钟吞吐 & 延迟</div>
        <div class="kpi-value">
          <span>{{ overview?.rolling_5m.throughput_per_min ?? 0 }}</span>
          <span class="val-sub">次/分</span>
        </div>
        <div class="kpi-foot">
          <span>排队均值 {{ overview?.rolling_5m.avg_queue_wait_ms ?? 0 }}ms</span>
          <span>判题均值 {{ overview?.rolling_5m.avg_judge_ms ?? 0 }}ms</span>
        </div>
      </div>
    </div>

    <!-- Judge Node Table -->
    <div class="surface-card table-card">
      <el-table :data="overview?.nodes ?? []" row-key="node_id" stripe style="width: 100%">
        <el-table-column type="expand">
          <template #default="{ row }">
            <div class="expand-box">
              <div class="expand-grid">
                <div><strong>主机名：</strong>{{ row.hostname || '-' }}</div>
                <div><strong>IP：</strong>{{ row.ip || '-' }}</div>
                <div><strong>版本：</strong>{{ row.version || '-' }}</div>
                <div><strong>在线时长：</strong>{{ formatUptime(row.metrics.uptime_sec) }}</div>
                <div><strong>1 分钟负载：</strong>{{ row.metrics.load_1m.toFixed(2) }}</div>
                <div>
                  <strong>测试数据缓存：</strong>
                  {{ formatBytes(row.metrics.cache_bytes) }}（{{ row.metrics.cache_entries }} 题，命中率
                  {{ formatHitRate(row.metrics.cache_hits, row.metrics.cache_misses) }}）
                </div>
                <div>
                  <strong>支持语言 ID：</strong>
                  {{ row.supported_languages.length ? row.supported_languages.join(', ') : '全部' }}
                </div>
              </div>
            </div>
          </template>
        </el-table-column>

        <el-table-column label="节点" min-width="170">
          <template #default="{ row }">
            <div class="node-title">
              <span class="mono node-id">{{ row.node_id }}</span>
              <span v-if="row.display_name && row.display_name !== row.node_id" class="node-sub">
                {{ row.display_name }}
              </span>
            </div>
            <div class="node-meta mono">{{ row.api_instance_id || '未连接' }}</div>
          </template>
        </el-table-column>

        <el-table-column label="状态" width="110">
          <template #default="{ row }">
            <el-tag :type="statusTagType(row.status)" size="small">
              {{ statusLabel(row.status) }}
            </el-tag>
          </template>
        </el-table-column>

        <el-table-column label="并发槽位" width="120">
          <template #default="{ row }">
            <span class="mono tabular-nums">{{ row.active_jobs }} / {{ row.max_concurrency }}</span>
          </template>
        </el-table-column>

        <el-table-column label="CPU / 内存" width="165">
          <template #default="{ row }">
            <div v-if="row.status !== 'offline'" class="mono tabular-nums metric-lines">
              <div>CPU {{ row.metrics.cpu_pct.toFixed(1) }}%</div>
              <div class="node-meta">
                MEM {{ row.metrics.mem_used_mb }} / {{ row.metrics.mem_total_mb || '-' }} MB
              </div>
            </div>
            <span v-else class="node-meta">-</span>
          </template>
        </el-table-column>

        <el-table-column label="运行中任务" min-width="190">
          <template #default="{ row }">
            <div v-if="row.running_jobs.length" class="running-list">
              <div v-for="j in row.running_jobs" :key="`${j.job_type}-${j.job_id}`" class="running-item">
                <router-link
                  v-if="j.job_type === 'submission'"
                  :to="`/submissions/${j.job_id}`"
                  class="job-link mono"
                >
                  #{{ j.job_id }}
                </router-link>
                <span v-else class="mono">自测 #{{ j.job_id }}</span>
                <span class="job-stage">
                  {{ stageLabel(j.stage) }}
                  <template v-if="j.total_cases > 0"> ({{ j.completed_cases }}/{{ j.total_cases }})</template>
                </span>
              </div>
            </div>
            <span v-else class="node-meta">空闲</span>
          </template>
        </el-table-column>

        <el-table-column label="累计完成 / 异常" width="135">
          <template #default="{ row }">
            <span class="mono tabular-nums">{{ row.total_completed }} / {{ row.total_failed }}</span>
          </template>
        </el-table-column>

        <el-table-column label="最近心跳" width="110">
          <template #default="{ row }">
            <span class="node-meta">{{ formatAgo(row.last_heartbeat_at) }}</span>
          </template>
        </el-table-column>

        <el-table-column label="操作" width="210" fixed="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                size="small"
                :type="row.admin_draining ? 'success' : 'warning'"
                plain
                :icon="row.admin_draining ? VideoPlay : VideoPause"
                @click="toggleDrain(row)"
              >
                {{ row.admin_draining ? '恢复' : '排空' }}
              </el-button>
              <el-button
                v-if="row.status !== 'offline'"
                size="small"
                type="danger"
                plain
                :icon="SwitchButton"
                @click="disconnectNode(row)"
              >
                断开
              </el-button>
              <el-button
                v-else
                size="small"
                type="danger"
                text
                :icon="Delete"
                @click="removeOfflineNode(row)"
              >
                移除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <!-- Judge Token Management Drawer -->
    <el-drawer v-model="tokenDrawerOpen" title="判题机接入令牌管理" size="560px">
      <div class="token-create-row">
        <el-input
          v-model="newTokenName"
          placeholder="输入节点或集群令牌名称，如 lab-server-01"
          @keyup.enter="handleCreateToken"
        />
        <el-button type="primary" :icon="Plus" :loading="creatingToken" @click="handleCreateToken">
          签发令牌
        </el-button>
      </div>

      <el-alert
        v-if="freshlyCreated"
        type="success"
        :closable="false"
        style="margin-bottom: 16px"
        title="新令牌仅本次显示，请立即妥善保存"
      >
        <div class="secret-box">
          <div class="secret-line">
            <code class="mono">{{ freshlyCreated.raw_token }}</code>
            <el-button size="small" text :icon="CopyDocument" @click="copyText(freshlyCreated.raw_token)">
              复制令牌
            </el-button>
          </div>
          <div class="cmd-label">一键启动远程判题机命令：</div>
          <pre class="cmd-pre mono">{{ buildJoinCommand(freshlyCreated.raw_token) }}</pre>
          <el-button
            size="small"
            plain
            :icon="CopyDocument"
            @click="copyText(buildJoinCommand(freshlyCreated.raw_token))"
          >
            复制启动命令
          </el-button>
        </div>
      </el-alert>

      <el-table v-loading="tokensLoading" :data="tokens" size="small" stripe>
        <el-table-column prop="name" label="名称" min-width="120" />
        <el-table-column label="前缀" width="135">
          <template #default="{ row }">
            <code class="mono">{{ row.token_prefix }}...</code>
          </template>
        </el-table-column>
        <el-table-column label="状态" width="80">
          <template #default="{ row }">
            <el-tag :type="row.is_active ? 'success' : 'info'" size="small">
              {{ row.is_active ? '有效' : '已吊销' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="最近使用" width="95">
          <template #default="{ row }">
            <span class="node-meta">{{ formatAgo(row.last_used_at) }}</span>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="76">
          <template #default="{ row }">
            <el-button
              v-if="row.is_active"
              size="small"
              type="danger"
              text
              @click="handleRevokeToken(row)"
            >
              吊销
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-drawer>
  </div>
</template>

<style scoped>
.judges-page {
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.page-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px;
}

.head-left {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.head-left h2 {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
}

.head-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 14px;
}

.kpi-card {
  padding: 16px 18px;
}

.kpi-label {
  font-size: 12.5px;
  color: var(--text-secondary);
  margin-bottom: 8px;
}

.kpi-value {
  font-size: 26px;
  font-weight: 700;
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.val-ok {
  color: var(--verdict-ac, #16a34a);
}

.val-sub {
  font-size: 13px;
  font-weight: 500;
  color: var(--text-secondary);
}

.kpi-foot {
  margin-top: 8px;
  display: flex;
  gap: 14px;
  font-size: 12px;
  color: var(--text-secondary);
}

.table-card {
  padding: 14px;
}

.expand-box {
  padding: 10px 18px;
  background: var(--bg-subtle);
  border-radius: 6px;
}

.expand-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 8px 18px;
  font-size: 13px;
}

.node-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: 600;
}

.node-sub {
  font-size: 12px;
  color: var(--text-secondary);
  font-weight: 400;
}

.node-meta {
  font-size: 12px;
  color: var(--text-secondary);
}

.metric-lines {
  font-size: 12.5px;
  line-height: 1.45;
}

.running-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.running-item {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
}

.job-link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 600;
}

.job-stage {
  font-size: 12px;
  color: var(--text-secondary);
}

.row-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.token-create-row {
  display: flex;
  gap: 8px;
  margin-bottom: 16px;
}

.secret-box {
  margin-top: 8px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.secret-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  word-break: break-all;
}

.cmd-label {
  font-size: 12px;
  color: var(--text-secondary);
}

.cmd-pre {
  margin: 0;
  padding: 10px;
  border-radius: 6px;
  background: var(--bg-subtle);
  font-size: 11.5px;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
