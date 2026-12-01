<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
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

const { t } = useI18n()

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
      ElMessage.error(extractApiError(error, 'adminJudges.hints.loadOverviewFailed'))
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
    if (error) throw new Error(extractApiError(error, 'common.hints.operationFailed'))
    ElMessage.success(
      nextDraining
        ? t('adminJudges.hints.drainEnabled', { node: node.node_id })
        : t('adminJudges.hints.drainDisabled', { node: node.node_id }),
    )
    await fetchOverview()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.operationFailed'))
  }
}

async function disconnectNode(node: JudgeNodeView) {
  try {
    await ElMessageBox.confirm(
      t('adminJudges.confirm.disconnectMessage', { node: node.node_id }),
      t('adminJudges.confirm.disconnectTitle'),
      {
        type: 'warning',
        confirmButtonText: t('adminJudges.actions.confirmDisconnect'),
        cancelButtonText: t('common.actions.cancel'),
      },
    )
    const { error } = await api.POST('/api/v1/admin/judges/{node_id}/disconnect', {
      params: { path: { node_id: node.node_id } },
      body: { reason: 'admin_manual_disconnect' },
    })
    if (error) throw new Error(extractApiError(error, 'adminJudges.hints.disconnectFailed'))
    ElMessage.success(t('adminJudges.hints.disconnectSent', { node: node.node_id }))
    await fetchOverview()
  } catch (e: unknown) {
    if (e === 'cancel') return
    ElMessage.error(e instanceof Error ? e.message : t('adminJudges.hints.disconnectFailed'))
  }
}

async function removeOfflineNode(node: JudgeNodeView) {
  try {
    await ElMessageBox.confirm(
      t('adminJudges.confirm.removeMessage', { node: node.node_id }),
      t('adminJudges.confirm.removeTitle'),
      {
        type: 'warning',
        confirmButtonText: t('common.actions.remove'),
        cancelButtonText: t('common.actions.cancel'),
      },
    )
    const { error } = await api.DELETE('/api/v1/admin/judges/{node_id}', {
      params: { path: { node_id: node.node_id } },
    })
    if (error) throw new Error(extractApiError(error, 'adminJudges.hints.removeFailed'))
    ElMessage.success(t('adminJudges.hints.removeSuccess'))
    await fetchOverview()
  } catch (e: unknown) {
    if (e === 'cancel') return
    ElMessage.error(e instanceof Error ? e.message : t('adminJudges.hints.removeFailed'))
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
      ElMessage.error(extractApiError(error, 'adminJudges.hints.loadTokensFailed'))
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
    ElMessage.warning(t('adminJudges.hints.tokenNameRequired'))
    return
  }
  creatingToken.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/judge-tokens', {
      body: { name },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminJudges.hints.issueTokenFailed'))
    freshlyCreated.value = data
    newTokenName.value = ''
    ElMessage.success(t('adminJudges.hints.issueSuccess'))
    await fetchTokens()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('adminJudges.hints.issueFailed'))
  } finally {
    creatingToken.value = false
  }
}

async function handleRevokeToken(row: JudgeTokenRow) {
  try {
    await ElMessageBox.confirm(
      t('adminJudges.confirm.revokeMessage', { name: row.name, prefix: row.token_prefix }),
      t('adminJudges.confirm.revokeTitle'),
      {
        type: 'warning',
        confirmButtonText: t('adminJudges.actions.confirmRevoke'),
        cancelButtonText: t('common.actions.cancel'),
      },
    )
    const { error } = await api.DELETE('/api/v1/admin/judge-tokens/{id}', {
      params: { path: { id: row.id } },
    })
    if (error) throw new Error(extractApiError(error, 'adminJudges.hints.revokeFailed'))
    ElMessage.success(t('adminJudges.hints.revokeSuccess'))
    await fetchTokens()
  } catch (e: unknown) {
    if (e === 'cancel') return
    ElMessage.error(e instanceof Error ? e.message : t('adminJudges.hints.revokeFailed'))
  }
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success(t('common.hints.copySuccess'))
  } catch {
    ElMessage.error(t('adminJudges.hints.copyFailed'))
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
  if (diffSec < 5) return t('common.time.justNow')
  if (diffSec < 60) return t('adminJudges.time.secondsAgo', { count: diffSec })
  if (diffSec < 3600) return t('common.time.minutesAgo', { count: Math.floor(diffSec / 60) })
  return t('common.time.hoursAgo', { count: Math.floor(diffSec / 3600) })
}

function statusTagType(status: JudgeNodeView['status']) {
  if (status === 'online') return 'success'
  if (status === 'draining') return 'warning'
  return 'info'
}

function statusLabel(status: JudgeNodeView['status']) {
  if (status === 'online') return t('adminJudges.status.online')
  if (status === 'draining') return t('adminJudges.status.draining')
  return t('adminJudges.status.offline')
}

function stageLabel(stage: string) {
  if (stage === 'fetching_data') return t('adminJudges.stage.fetchingData')
  if (stage === 'compiling') return t('common.judgeStage.compiling')
  return t('common.judgeStage.running')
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
        <h2>{{ t('adminJudges.title') }}</h2>
        <el-tag :type="sseConnected ? 'success' : 'warning'" size="small" effect="plain">
          {{ sseConnected ? t('adminJudges.connection.sseConnected') : t('adminJudges.connection.sseReconnecting') }}
        </el-tag>
        <el-tag v-if="overview" :type="overview.redis_enabled ? 'primary' : 'info'" size="small" effect="plain">
          {{
            t(
              overview.redis_enabled
                ? 'adminJudges.connection.replicasRedis'
                : 'adminJudges.connection.replicasStandalone',
              { count: overview.api_replicas_online },
            )
          }}
        </el-tag>
      </div>
      <div class="head-actions">
        <el-button :icon="Key" type="primary" plain @click="openTokensDrawer">
          {{ t('adminJudges.actions.openTokens') }}
        </el-button>
        <el-button :icon="Refresh" @click="fetchOverview">{{ t('adminJudges.actions.refreshNow') }}</el-button>
      </div>
    </div>

    <!-- Top 4 KPI Cards -->
    <div v-loading="loading" class="kpi-grid tabular-nums">
      <div class="surface-card kpi-card">
        <div class="kpi-label">{{ t('adminJudges.kpi.nodes.title') }}</div>
        <div class="kpi-value">
          <span class="val-ok">{{ overview?.nodes_online ?? 0 }}</span>
          <span class="val-sub">/ {{ overview?.nodes.length ?? 0 }}</span>
        </div>
        <div class="kpi-foot">
          <span>{{ t('adminJudges.kpi.nodes.draining', { count: overview?.nodes_draining ?? 0 }) }}</span>
          <span>{{ t('adminJudges.kpi.nodes.offline', { count: overview?.nodes_offline ?? 0 }) }}</span>
        </div>
      </div>

      <div class="surface-card kpi-card">
        <div class="kpi-label">{{ t('adminJudges.kpi.slots.title') }}</div>
        <div class="kpi-value">
          <span>{{ overview?.active_slots ?? 0 }}</span>
          <span class="val-sub">/ {{ overview?.total_concurrency ?? 0 }}</span>
        </div>
        <el-progress :percentage="slotPct" :stroke-width="6" :show-text="false" style="margin-top: 8px" />
      </div>

      <div class="surface-card kpi-card">
        <div class="kpi-label">{{ t('adminJudges.kpi.queue.title') }}</div>
        <div class="kpi-value">
          <span>{{ totalQueued }}</span>
          <span class="val-sub">{{ t('adminJudges.kpi.queue.summary', { judging: totalJudging }) }}</span>
        </div>
        <div class="kpi-foot">
          <span>{{ t('adminJudges.kpi.queue.formalQueued', { count: overview?.queue.queued_submissions ?? 0 }) }}</span>
          <span>{{ t('adminJudges.kpi.queue.customQueued', { count: overview?.queue.queued_custom_runs ?? 0 }) }}</span>
        </div>
      </div>

      <div class="surface-card kpi-card">
        <div class="kpi-label">{{ t('adminJudges.kpi.rolling.title') }}</div>
        <div class="kpi-value">
          <span>{{ overview?.rolling_5m.throughput_per_min ?? 0 }}</span>
          <span class="val-sub">{{ t('adminJudges.kpi.rolling.perMinute') }}</span>
        </div>
        <div class="kpi-foot">
          <span>{{ t('adminJudges.kpi.rolling.avgQueueWait', { value: overview?.rolling_5m.avg_queue_wait_ms ?? 0 }) }}</span>
          <span>{{ t('adminJudges.kpi.rolling.avgJudge', { value: overview?.rolling_5m.avg_judge_ms ?? 0 }) }}</span>
        </div>
      </div>
    </div>

    <!-- Judge Node Table -->
    <div class="surface-card table-card">
      <div class="scroll-x">
      <el-table :data="overview?.nodes ?? []" row-key="node_id" stripe class="w-full">
          <el-table-column type="expand">
            <template #default="{ row }">
              <div class="expand-box">
                <div class="expand-grid">
                  <div><strong>{{ t('adminJudges.node.hostname') }}</strong>{{ row.hostname || '-' }}</div>
                  <div><strong>{{ t('adminJudges.node.ip') }}</strong>{{ row.ip || '-' }}</div>
                  <div><strong>{{ t('adminJudges.node.version') }}</strong>{{ row.version || '-' }}</div>
                  <div><strong>{{ t('adminJudges.node.uptime') }}</strong>{{ formatUptime(row.metrics.uptime_sec) }}</div>
                  <div><strong>{{ t('adminJudges.node.load1m') }}</strong>{{ row.metrics.load_1m.toFixed(2) }}</div>
                  <div>
                    <strong>{{ t('adminJudges.node.cache') }}</strong>
                    {{
                      t('adminJudges.node.cacheSummary', {
                        size: formatBytes(row.metrics.cache_bytes),
                        count: row.metrics.cache_entries,
                        rate: formatHitRate(row.metrics.cache_hits, row.metrics.cache_misses),
                      })
                    }}
                  </div>
                  <div>
                    <strong>{{ t('adminJudges.node.supportedLanguages') }}</strong>
                    {{
                      row.supported_languages.length
                        ? row.supported_languages.join(', ')
                        : t('adminJudges.node.all')
                    }}
                  </div>
                </div>
              </div>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminJudges.columns.node')" min-width="170">
            <template #default="{ row }">
              <div class="node-title">
                <span class="mono node-id">{{ row.node_id }}</span>
                <span v-if="row.display_name && row.display_name !== row.node_id" class="node-sub">
                  {{ row.display_name }}
                </span>
              </div>
              <div class="node-meta mono">
                {{ row.api_instance_id || t('adminJudges.node.notConnected') }}
              </div>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminJudges.columns.status')" width="110">
            <template #default="{ row }">
              <el-tag :type="statusTagType(row.status)" size="small">
                {{ statusLabel(row.status) }}
              </el-tag>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminJudges.columns.concurrency')" width="120">
            <template #default="{ row }">
              <span class="mono tabular-nums">{{ row.active_jobs }} / {{ row.max_concurrency }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminJudges.columns.cpuMemory')" width="165">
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

          <el-table-column :label="t('adminJudges.columns.runningJobs')" min-width="190">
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
                  <span v-else class="mono">{{ t('adminJudges.node.customRun', { id: j.job_id }) }}</span>
                  <span class="job-stage">
                    {{ stageLabel(j.stage) }}
                    <template v-if="j.total_cases > 0"> ({{ j.completed_cases }}/{{ j.total_cases }})</template>
                  </span>
                </div>
              </div>
              <span v-else class="node-meta">{{ t('adminJudges.node.idle') }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminJudges.columns.completedFailed')" width="135">
            <template #default="{ row }">
              <span class="mono tabular-nums">{{ row.total_completed }} / {{ row.total_failed }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('adminJudges.columns.lastHeartbeat')" width="110">
            <template #default="{ row }">
              <span class="node-meta">{{ formatAgo(row.last_heartbeat_at) }}</span>
            </template>
          </el-table-column>

          <el-table-column :label="t('common.fields.actions')" width="210" fixed="right">
            <template #default="{ row }">
              <div class="row-actions">
                <el-button
                  size="small"
                  :type="row.admin_draining ? 'success' : 'warning'"
                  plain
                  :icon="row.admin_draining ? VideoPlay : VideoPause"
                  @click="toggleDrain(row)"
                >
                  {{ row.admin_draining ? t('adminJudges.actions.resume') : t('adminJudges.actions.drain') }}
                </el-button>
                <el-button
                  v-if="row.status !== 'offline'"
                  size="small"
                  type="danger"
                  plain
                  :icon="SwitchButton"
                  @click="disconnectNode(row)"
                >
                  {{ t('adminJudges.actions.disconnect') }}
                </el-button>
                <el-button
                  v-else
                  size="small"
                  type="danger"
                  text
                  :icon="Delete"
                  @click="removeOfflineNode(row)"
                >
                  {{ t('common.actions.remove') }}
                </el-button>
              </div>
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>

    <!-- Judge Token Management Drawer -->
    <el-drawer v-model="tokenDrawerOpen" :title="t('adminJudges.tokens.title')" size="560px">
      <div class="token-create-row">
        <el-input
          v-model="newTokenName"
          :placeholder="t('adminJudges.tokens.namePlaceholder')"
          @keyup.enter="handleCreateToken"
        />
        <el-button type="primary" :icon="Plus" :loading="creatingToken" @click="handleCreateToken">
          {{ t('adminJudges.tokens.issue') }}
        </el-button>
      </div>

      <el-alert
        v-if="freshlyCreated"
        type="success"
        :closable="false"
        style="margin-bottom: 16px"
        :title="t('adminJudges.tokens.alertTitle')"
      >
        <div class="secret-box">
          <div class="secret-line">
            <code class="mono">{{ freshlyCreated.raw_token }}</code>
            <el-button size="small" text :icon="CopyDocument" @click="copyText(freshlyCreated.raw_token)">
              {{ t('adminJudges.tokens.copyToken') }}
            </el-button>
          </div>
          <div class="cmd-label">{{ t('adminJudges.tokens.commandLabel') }}</div>
          <pre class="cmd-pre mono">{{ buildJoinCommand(freshlyCreated.raw_token) }}</pre>
          <el-button
            size="small"
            plain
            :icon="CopyDocument"
            @click="copyText(buildJoinCommand(freshlyCreated.raw_token))"
          >
            {{ t('adminJudges.tokens.copyCommand') }}
          </el-button>
        </div>
      </el-alert>

      <div class="scroll-x">
      <el-table v-loading="tokensLoading" :data="tokens" size="small" stripe>
          <el-table-column prop="name" :label="t('common.fields.name')" min-width="120" />
          <el-table-column :label="t('adminJudges.columns.prefix')" width="135">
            <template #default="{ row }">
              <code class="mono">{{ row.token_prefix }}...</code>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.status')" width="80">
            <template #default="{ row }">
              <el-tag :type="row.is_active ? 'success' : 'info'" size="small">
                {{ row.is_active ? t('adminJudges.tokens.active') : t('adminJudges.tokens.revoked') }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('adminJudges.columns.lastUsed')" width="95">
            <template #default="{ row }">
              <span class="node-meta">{{ formatAgo(row.last_used_at) }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('common.fields.actions')" width="76">
            <template #default="{ row }">
              <el-button
                v-if="row.is_active"
                size="small"
                type="danger"
                text
                @click="handleRevokeToken(row)"
              >
                {{ t('adminJudges.tokens.revoke') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </div>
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
  font-size: var(--fs-2xl);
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
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  margin-bottom: 8px;
}

.kpi-value {
  font-size: var(--fs-4xl);
  font-weight: 700;
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.val-ok {
  color: var(--verdict-ac, #16a34a);
}

.val-sub {
  font-size: var(--fs-sm);
  font-weight: 500;
  color: var(--text-secondary);
}

.kpi-foot {
  margin-top: 8px;
  display: flex;
  gap: 14px;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.table-card {
  padding: 14px;
}

.expand-box {
  padding: 10px 18px;
  background: var(--bg-subtle);
  border-radius: var(--radius-sm);
}

.expand-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 8px 18px;
  font-size: var(--fs-sm);
}

.node-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: 600;
}

.node-sub {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  font-weight: 400;
}

.node-meta {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.metric-lines {
  font-size: var(--fs-xs);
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
  font-size: var(--fs-xs);
}

.job-link {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 600;
}

.job-stage {
  font-size: var(--fs-xs);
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
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.cmd-pre {
  margin: 0;
  padding: 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  font-size: var(--fs-2xs);
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
