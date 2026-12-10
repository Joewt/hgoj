<script setup lang="ts">
import { computed } from 'vue'
import Icon from '../components/Icon.vue'
import { healthLabel, serviceMeta, serviceStateDot, serviceStateLabel } from '../format'
import {
  localJudges,
  localSlots,
  openAddJudge,
  openLogs,
  refreshAll,
  removeLocalJudgeFlow,
  restartServerFlow,
  restartServiceFlow,
  serverRunning,
  startServerFlow,
  state,
  stopServerFlow,
} from '../store'

const busy = computed(() => Boolean(state.task?.running))
const stackServices = computed(() => state.status?.stack.services ?? [])
const total = computed(() => stackServices.value.length + localJudges.value.length)

function serviceDot(stateValue: string): string {
  return serviceStateDot(stateValue)
}

function judgeHealth(statusValue: string): string {
  return serviceStateDot(statusValue) === 'ok' ? '通过' : '—'
}
</script>

<template>
  <section class="view active">
    <div class="row">
      <span class="muted small">共 {{ total }} 个服务</span>
      <span class="grow" />
      <button v-if="!serverRunning" type="button" class="btn primary" :disabled="busy" @click="startServerFlow">
        <Icon name="play" :size="15" />启动服务
      </button>
      <button v-else type="button" class="btn" :disabled="busy" @click="restartServerFlow">
        <Icon name="rotate" :size="15" />全部重启
      </button>
      <button type="button" class="btn" @click="refreshAll">
        <Icon name="refresh" :size="15" />刷新
      </button>
    </div>

    <div v-if="state.status && !state.status.docker.daemonRunning" class="banner danger">
      <Icon name="alert" :size="15" />
      <span class="grow">Docker 守护进程未运行，服务无法启动。请先启动 Docker Desktop 或 docker 服务。</span>
    </div>

    <div class="panel">
      <div class="trow thead svc">
        <div>服务</div><div>状态</div><div>健康</div><div>镜像</div><div>端口</div>
        <div class="cell-actions">操作</div>
      </div>
      <div v-for="service in stackServices" :key="service.service" class="trow svc">
        <div class="cell-name">
          <span class="cell-icon"><Icon :name="serviceMeta(service.service).icon" :size="16" /></span>
          <div>
            <div class="cell-title">{{ serviceMeta(service.service).label }} <span class="tiny muted mono">{{ service.service }}</span></div>
            <div class="cell-desc">{{ serviceMeta(service.service).desc }}</div>
          </div>
        </div>
        <div><span class="dot" :class="serviceDot(service.state)" /> {{ serviceStateLabel(service.state) }}</div>
        <div class="muted">{{ healthLabel(service.health) }}</div>
        <div class="mono tiny" :title="service.image">{{ service.image || '—' }}</div>
        <div class="mono tiny">{{ service.ports || '—' }}</div>
        <div class="cell-actions">
          <button type="button" class="btn sm" :disabled="busy" @click="restartServiceFlow(service.service, serviceMeta(service.service).label)">重启</button>
          <button type="button" class="btn sm ghost-danger" :disabled="busy" @click="stopServerFlow">全部停止</button>
          <button type="button" class="btn sm" @click="openLogs(service.service)">日志</button>
        </div>
      </div>
      <div v-if="!stackServices.length" class="empty-state">
        还没有服务编排记录。首次初始化或点击“启动服务”后会显示每个容器的状态。
      </div>

      <div class="judge-group-head">
        <span class="dot" :class="localJudges.length ? 'ok' : ''" />
        <strong>判题服务</strong>
        <span>（{{ localJudges.length }} 台 · {{ localSlots }} 判题位）</span>
        <span class="grow" />
        <button type="button" class="btn sm" @click="openAddJudge('local')">
          <Icon name="plus" :size="13" />添加判题机
        </button>
      </div>
      <div v-for="judge in localJudges" :key="judge.id" class="node-row">
        <div class="cell-name">
          <span class="cell-icon"><Icon name="judge" :size="16" /></span>
          <div>
            <div class="cell-title">{{ judge.name }}</div>
            <div class="cell-desc">{{ judge.concurrency }} 并发 · 预计 {{ (judge.instances * 2).toFixed(1) }} GB</div>
          </div>
        </div>
        <div><span class="dot" :class="serviceDot(judge.status)" /> {{ serviceStateLabel(judge.status) }}</div>
        <div class="muted">{{ judgeHealth(judge.status) }}</div>
        <div class="mono tiny">{{ judge.version || '—' }}</div>
        <div class="muted tiny">—</div>
        <div class="cell-actions">
          <button type="button" class="btn sm" :disabled="busy" @click="restartServiceFlow(judge.id, judge.name)">重启</button>
          <button type="button" class="btn sm" @click="openLogs(judge.id)">日志</button>
          <button type="button" class="btn sm ghost-danger" :disabled="busy" @click="removeLocalJudgeFlow(judge.id, judge.name)">移除</button>
        </div>
      </div>
      <div v-if="!localJudges.length" class="empty-state">
        本机未运行判题（0 台）。点击“添加判题机”选择“本机”，或只使用远程判题机。
      </div>
      <div class="table-foot">
        <span>每台判题机独占约 2 GB 内存</span>
        <span>重启会重建全部服务，正在判题的提交会重新排队</span>
        <span>在“判题机”页添加/移除本机或远程判题机</span>
      </div>
    </div>
  </section>
</template>
