<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Icon from './Icon.vue'
import {
  createJudgeToken,
  isServer,
  localJudges,
  remoteJudges,
  serverUrl,
  showAccessInfo,
  state,
  submitAddJudge,
} from '../store'
import type { AddJudgeLocation } from '../store'
import { hintAttr } from '../attrs'

const props = defineProps<{ initialLocation: AddJudgeLocation }>()
const emit = defineEmits<{ close: [] }>()

const judgeMode = computed(() => !isServer.value)
const location = ref<AddJudgeLocation>(judgeMode.value ? 'local' : props.initialLocation)
const name = ref('')
const address = ref('')
const token = ref('')
const showToken = ref(false)
const concurrency = ref(judgeMode.value ? state.config?.judge.concurrency ?? 4 : 4)
const busy = ref(false)
const generating = ref(false)
const error = ref('')
const nameTouched = ref(false)
const addressTouched = ref(false)
const generated = ref(false)

const canGenerate = computed(() => Boolean(state.status?.adminLoggedIn))

function defaultName(loc: AddJudgeLocation): string {
  if (judgeMode.value) return state.config?.judge.name || '本机判题'
  return loc === 'local' ? `本机判题 ${localJudges.value.length + 1}` : `远程判题 ${remoteJudges.value.length + 1}`
}

function defaultAddress(loc: AddJudgeLocation): string {
  if (judgeMode.value) {
    return state.config?.judge.serverUrl || state.config?.serverUrl || `http://127.0.0.1:${state.config?.port ?? 8080}`
  }
  const port = state.config?.port ?? 8080
  return loc === 'local' ? `http://127.0.0.1:${port}` : (state.status?.lanUrl || serverUrl.value)
}

name.value = defaultName(location.value)
address.value = defaultAddress(location.value)

watch(location, () => {
  if (!nameTouched.value) name.value = defaultName(location.value)
  if (!addressTouched.value) address.value = defaultAddress(location.value)
})

function validate(): boolean {
  if (!name.value.trim()) { error.value = '请填写判题机名称'; return false }
  if (!/^https?:\/\//.test(address.value.trim())) { error.value = 'API 地址需要以 http:// 或 https:// 开头'; return false }
  if (!judgeMode.value && !token.value.trim() && !canGenerate.value) {
    error.value = '请粘贴令牌，或先在设置中登录 HGOJ 管理员以从后台生成令牌'
    return false
  }
  error.value = ''
  return true
}

async function generate(): Promise<void> {
  if (!name.value.trim()) { error.value = '请先填写判题机名称，后台用它命名令牌'; return }
  generating.value = true
  const created = await createJudgeToken(name.value.trim())
  generating.value = false
  if (!created) return
  token.value = created.rawToken
  showToken.value = true
  generated.value = true
}

async function submit(): Promise<void> {
  if (busy.value || !validate()) return
  busy.value = true
  const outcome = await submitAddJudge({
    location: location.value,
    name: name.value.trim(),
    address: address.value.trim(),
    token: token.value.trim(),
    concurrency: concurrency.value,
  })
  busy.value = false
  if (!outcome) return
  emit('close')
  if (outcome.result.access) showAccessInfo(outcome.result.access)
}
</script>

<template>
  <div class="modal">
    <h3>添加判题机</h3>
    <p>
      {{ judgeMode ? '在本机添加一个判题机，保存后会重新启动判题容器。' : '添加本机或远程判题机；两端使用同一套表单。' }}
    </p>
    <div v-if="!judgeMode" class="row mb-10">
      <span class="muted small">运行位置</span>
      <span class="grow" />
      <div class="seg">
        <button type="button" class="seg-btn" :class="{ selected: location === 'local' }" @click="location = 'local'">本机</button>
        <button type="button" class="seg-btn" :class="{ selected: location === 'remote' }" @click="location = 'remote'">远程</button>
      </div>
    </div>
    <div class="form-grid">
      <div class="field">
        <label>判题机名称</label>
        <input v-model="name" class="input" @input="nameTouched = true" />
      </div>
      <div class="field">
        <label>API 地址</label>
        <input v-model="address" class="input mono" @input="addressTouched = true" />
      </div>
      <div class="field span-2">
        <label>令牌</label>
        <div class="input-row">
          <input
            v-model="token"
            class="input mono"
            :type="showToken ? 'text' : 'password'"
            v-bind="hintAttr(judgeMode ? '判题机沿用首次初始化保存的令牌' : '粘贴后台生成的令牌')"
            autocomplete="off"
          />
          <button type="button" class="btn" @click="showToken = !showToken">{{ showToken ? '隐藏' : '显示' }}</button>
          <button
            type="button"
            class="btn"
            :disabled="generating || !canGenerate || busy"
            @click="generate"
          >
            {{ generating ? '生成中…' : '从后台生成' }}
          </button>
        </div>
        <div class="row mt-6">
          <span class="tiny muted">
            {{
              canGenerate
                ? '没有令牌？用设置中的管理员登录调用 admin API 创建。'
                : '需要管理员登录才能生成令牌，请粘贴令牌或在设置中使用浏览器登录。'
            }}
          </span>
        </div>
        <div v-if="generated" class="tiny muted mt-6">已在 HGOJ 后台创建令牌并填入，关闭后不会再次显示。</div>
      </div>
      <div class="field">
        <label>单机并发</label>
        <select v-model.number="concurrency" class="select">
          <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
        </select>
      </div>
      <div class="field">
        <label>预计内存</label>
        <input class="input" :value="`${(concurrency * 2).toFixed(1)} GB`" readonly />
      </div>
    </div>
    <div class="hint-line">
      <Icon name="info" :size="14" />
      <span class="grow">令牌由 HGOJ 后台创建；可直接粘贴，或用管理员 API 生成。工具不自行发令牌。</span>
    </div>
    <div class="tiny muted">
      {{
        location === 'local'
          ? '添加后会立即在本机启动 judge 容器。'
          : '远程判题机在另一台电脑选择“判题机”，填写同样三项即可接入。'
      }}
    </div>
    <div v-if="judgeMode" class="banner warn mt-10">
      <Icon name="alert" :size="14" />
      <span class="grow">判题机端使用首次初始化保存的令牌；此处填写的令牌不会覆盖本机密钥，如需更换请重新运行首启向导。</span>
    </div>
    <div v-if="error" class="banner danger mt-10">
      <Icon name="x" :size="14" />
      <span class="grow">{{ error }}</span>
    </div>
    <div class="modal-actions">
      <button type="button" class="btn" :disabled="busy" @click="emit('close')">取消</button>
      <button type="button" class="btn primary" :disabled="busy" @click="submit">
        {{ busy ? '添加中…' : '添加' }}
      </button>
    </div>
  </div>
</template>
