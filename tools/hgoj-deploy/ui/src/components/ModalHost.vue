<script setup lang="ts">
import { computed } from 'vue'
import AddJudgeModal from './AddJudgeModal.vue'
import { versionsEqual } from '../format'
import {
  closeModal,
  copyText,
  removeRemoteJudgeFlow,
  resolveConfirm,
  state,
} from '../store'

const remote = computed(() => (state.modal?.kind === 'remote-detail' ? state.modal.remote : null))
const imageTag = computed(() => state.config?.imageTag ?? '')

const accessText = computed(() => {
  if (state.modal?.kind !== 'access') return ''
  const info = state.modal.access
  return `HGOJ Deploy 判题机接入信息\n名称: ${info.name}\nAPI 地址: ${info.address}\n令牌: ${info.token}`
})

const remoteMismatch = computed(() =>
  remote.value ? Boolean(remote.value.version && imageTag.value && !versionsEqual(remote.value.version, imageTag.value)) : false,
)

function statusLabel(status: string): string {
  if (status === 'online') return '在线'
  if (status === 'draining') return '排空中'
  if (status === 'pending') return '待接入'
  return '离线'
}

async function removeRemote(): Promise<void> {
  if (!remote.value) return
  const target = remote.value
  closeModal()
  await removeRemoteJudgeFlow(target)
}
</script>

<template>
  <div v-if="state.modal" class="modal-overlay" @click.self="closeModal">
    <AddJudgeModal
      v-if="state.modal.kind === 'add-judge'"
      :initial-location="state.modal.location"
      @close="closeModal"
    />

    <div v-else-if="state.modal.kind === 'access'" class="modal">
      <h3>判题机接入信息</h3>
      <p>在远程判题机选择“判题机”，填写以下三项即可接入。</p>
      <div class="kv-grid access-grid">
        <div class="kv"><span>名称</span><strong>{{ state.modal.access.name }}</strong></div>
        <div class="kv"><span>API 地址</span><strong class="mono">{{ state.modal.access.address }}</strong></div>
        <div class="kv"><span>令牌</span><strong class="mono">{{ state.modal.access.token }}</strong></div>
      </div>
      <div class="warn-box">令牌只在这里显示一次；关闭后请到 HGOJ 后台重新获取。不要截图外传。</div>
      <div class="modal-actions">
        <button type="button" class="btn" @click="copyText(accessText, '接入信息已复制')">复制接入信息</button>
        <button type="button" class="btn primary" @click="closeModal">完成</button>
      </div>
    </div>

    <div v-else-if="remote" class="modal">
      <h3>{{ remote.name }}</h3>
      <div class="kv-grid">
        <div class="kv"><span>状态</span><strong>{{ statusLabel(remote.status) }}</strong></div>
        <div class="kv"><span>地址</span><strong>{{ remote.host }}</strong></div>
        <div class="kv"><span>节点 ID</span><strong class="mono">{{ remote.nodeId || '—' }}</strong></div>
        <div class="kv"><span>并发</span><strong>{{ remote.concurrency }}</strong></div>
        <div class="kv"><span>版本</span><strong>{{ remote.version || '—' }}</strong></div>
        <div class="kv"><span>令牌 ID</span><strong>{{ remote.tokenId ?? '—' }}</strong></div>
      </div>
      <div v-if="remoteMismatch" class="warn-box">版本与主控端（{{ imageTag }}）不一致，建议升级该判题机。</div>
      <div class="modal-actions">
        <button type="button" class="btn ghost-danger" @click="removeRemote">移除登记</button>
        <button type="button" class="btn" @click="closeModal">关闭</button>
      </div>
    </div>

    <div v-else-if="state.modal.kind === 'confirm'" class="modal">
      <h3>{{ state.modal.title }}</h3>
      <p>{{ state.modal.message }}</p>
      <div v-if="state.modal.danger" class="danger-box">此操作可能影响学生访问或正在判题的提交。</div>
      <div class="modal-actions">
        <button type="button" class="btn" @click="resolveConfirm(false)">取消</button>
        <button
          type="button"
          class="btn"
          :class="state.modal.danger ? 'danger' : 'primary'"
          @click="resolveConfirm(true)"
        >
          {{ state.modal.confirmLabel }}
        </button>
      </div>
    </div>
  </div>
</template>
