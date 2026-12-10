<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import Icon from '../components/Icon.vue'
import { checkPort, errorMessage, firstRun, detectEnvironment } from '../api'
import { clearCreationLogs, completeFirstRun, copyText, loadVersions, state, toast } from '../store'
import { hintAttr } from '../attrs'
import type { DeployStatus, EnvironmentCheck, FirstRunInput, PortCheck, Role } from '../types'

const checks = ref<EnvironmentCheck[]>([])
const checksLoading = ref(false)
const checksError = ref('')
const portCheck = ref<PortCheck | null>(null)
const portChecking = ref(false)
let portTimer: number | undefined

const step = ref<1 | 2 | 3>(1)
const running = ref(false)
const done = ref(false)
const startError = ref('')
const elapsed = ref(0)
const progressIndex = ref(0)
const showPassword = ref(false)
let pendingStatus: DeployStatus | null = null
let progressTimer: number | undefined
let elapsedTimer: number | undefined
let enterTimer: number | undefined

function generatePassword(): string {
  const alphabet = 'abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789'
  const bytes = new Uint8Array(12)
  crypto.getRandomValues(bytes)
  let value = ''
  for (const byte of bytes) value += alphabet[byte % alphabet.length]
  return `HgOJ-${value}!`
}

const wizard = reactive({
  role: 'server' as Role,
  port: 8080,
  dataDir: state.config?.dataDir ?? '',
  adminUsername: state.config?.admin.username || 'admin',
  adminEmail: state.config?.admin.email || 'admin@example.com',
  adminPassword: generatePassword(),
  autoLocalJudge: true,
  localConcurrency: 4,
  judgeServerUrl: state.config?.judge.serverUrl || 'http://127.0.0.1:8080',
  judgeToken: '',
  judgeName: state.config?.judge.name || '本机判题',
  judgeConcurrency: state.config?.judge.concurrency || 4,
  version: state.config?.imageTag || 'v3.16.3',
  customApiImage: '',
  customJudgeImage: '',
  customWebImage: '',
  imagePlatform: '',
})

const selectedVersion = computed(() => state.versions.find((item) => item.tag === wizard.version))

function useImageSource(kind: 'official' | 'mirror'): void {
  const tag = wizard.version || 'v3.16.3'
  const prefix = kind === 'official' ? 'ghcr.io/joewt' : 'ghcr.hgoj.ac/joewt'
  wizard.customApiImage = `${prefix}/hgoj-api:${tag}`
  wizard.customJudgeImage = `${prefix}/hgoj-judge:${tag}`
  wizard.customWebImage = ''
  toast(kind === 'official' ? '已填入 GitHub GHCR 镜像' : '已填入 ghcr.hgoj.ac 镜像站', 'info')
}
const versionImages = computed(() => {
  const tag = wizard.version || 'v3.16.3'
  return {
    api: wizard.customApiImage.trim() || selectedVersion.value?.apiImage || `ghcr.io/joewt/hgoj-api:${tag}`,
    judge: wizard.customJudgeImage.trim() || selectedVersion.value?.judgeImage || `ghcr.io/joewt/hgoj-judge:${tag}`,
    web: wizard.customWebImage.trim() || selectedVersion.value?.webImage || `ghcr.io/joewt/hgoj-web:${tag}`,
  }
})

const steps = computed(() =>
  wizard.role === 'server' ? ['环境检查', '基本设置', '准备启动'] : ['环境检查', '连接主控端', '加入比赛'],
)

const progressSteps = computed(() =>
  wizard.role === 'server'
    ? ['准备 Docker 环境', '下载/复用 HGOJ 版本源码', '启动数据库与缓存', '启动业务接口与网站', ...(wizard.autoLocalJudge ? ['创建令牌并启动本机判题机'] : []), '等待健康检查']
    : ['生成判题编排', '启动判题容器', '连接主控端并注册节点'],
)

const progress = computed(() => {
  if (done.value) return 100
  if (!progressSteps.value.length) return 0
  return Math.round((progressIndex.value / progressSteps.value.length) * 100)
})

const error = ref('')

async function loadChecks(): Promise<void> {
  checksLoading.value = true
  checksError.value = ''
  try {
    checks.value = await detectEnvironment()
  } catch (caught) {
    checks.value = []
    checksError.value = errorMessage(caught)
  } finally {
    checksLoading.value = false
  }
}

async function refreshPortCheck(port: number): Promise<void> {
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    portCheck.value = null
    return
  }
  portChecking.value = true
  try {
    portCheck.value = await checkPort(port)
  } catch (caught) {
    portCheck.value = {
      port: Number(port),
      available: false,
      currentStack: false,
      reason: errorMessage(caught),
    }
  } finally {
    portChecking.value = false
  }
}

async function ensurePortAvailable(): Promise<boolean> {
  const port = Number(wizard.port)
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    error.value = '对外端口需在 1–65535 之间'
    return false
  }
  if (portCheck.value?.port !== port) await refreshPortCheck(port)
  if (!portCheck.value?.available) {
    error.value = portCheck.value?.reason || '端口不可用'
    return false
  }
  return true
}

watch(() => wizard.port, (port) => {
  if (wizard.role !== 'server') return
  window.clearTimeout(portTimer)
  portTimer = window.setTimeout(() => { void refreshPortCheck(Number(port)) }, 400)
})

onMounted(() => {
  void loadChecks()
  void loadVersions()
  void refreshPortCheck(Number(wizard.port))
})

onUnmounted(() => {
  if (progressTimer !== undefined) window.clearInterval(progressTimer)
  if (elapsedTimer !== undefined) window.clearInterval(elapsedTimer)
  if (enterTimer !== undefined) window.clearTimeout(enterTimer)
  window.clearTimeout(portTimer)
})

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

function validate(): boolean {
  error.value = ''
  if (wizard.role === 'server') {
    const port = Number(wizard.port)
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      error.value = '对外端口需在 1–65535 之间'
      return false
    }
    if (!wizard.dataDir.trim()) {
      error.value = '请填写数据目录'
      return false
    }
    if (!wizard.adminUsername.trim()) {
      error.value = '请填写管理员用户名'
      return false
    }
    if (!/^\S+@\S+\.\S+$/.test(wizard.adminEmail.trim())) {
      error.value = '请填写有效的管理员邮箱'
      return false
    }
    if (wizard.adminPassword.length < 8) {
      error.value = '管理员密码至少 8 位'
      return false
    }
  } else {
    if (!/^https?:\/\//.test(wizard.judgeServerUrl.trim())) {
      error.value = '主控端地址需以 http:// 或 https:// 开头'
      return false
    }
    if (!wizard.judgeToken.trim()) {
      error.value = '请填写主控端生成的判题令牌'
      return false
    }
    if (!wizard.judgeName.trim()) {
      error.value = '请填写判题机名称'
      return false
    }
  }
  return true
}

function next(): void {
  if (step.value === 1) { step.value = 2; return }
  void start()
}

function back(): void {
  if (running.value) return
  if (step.value === 3) {
    step.value = 2
    startError.value = ''
    done.value = false
    return
  }
  if (step.value === 2) step.value = 1
}

async function start(): Promise<void> {
  if (running.value || !validate()) return
  clearCreationLogs()
  if (wizard.role === 'server' && !(await ensurePortAvailable())) return
  step.value = 3
  running.value = true
  done.value = false
  startError.value = ''
  progressIndex.value = 0
  elapsed.value = 0
  progressTimer = window.setInterval(() => {
    if (progressIndex.value < progressSteps.value.length - 1) progressIndex.value += 1
  }, 2600)
  elapsedTimer = window.setInterval(() => { elapsed.value += 1 }, 1000)
  try {
    const input: FirstRunInput = {
      role: wizard.role,
      port: Number(wizard.port),
      dataDir: wizard.dataDir.trim(),
      adminUsername: wizard.adminUsername.trim(),
      adminEmail: wizard.adminEmail.trim(),
      adminPassword: wizard.adminPassword,
      autoLocalJudge: wizard.role === 'server' ? wizard.autoLocalJudge : false,
      localConcurrency: wizard.localConcurrency,
      judgeServerUrl: wizard.judgeServerUrl.trim(),
      judgeToken: wizard.judgeToken.trim(),
      judgeName: wizard.judgeName.trim(),
      judgeConcurrency: wizard.judgeConcurrency,
      version: wizard.version.trim(),
      customImages: {
        api: wizard.customApiImage.trim() || null,
        judge: wizard.customJudgeImage.trim() || null,
        web: wizard.customWebImage.trim() || null,
      },
      imagePlatform: wizard.imagePlatform || null,
    }
    const status = await firstRun(input)
    pendingStatus = status
    done.value = true
    running.value = false
    progressIndex.value = progressSteps.value.length
    if (progressTimer !== undefined) window.clearInterval(progressTimer)
    if (elapsedTimer !== undefined) window.clearInterval(elapsedTimer)
    enterTimer = window.setTimeout(() => { void enterConsole() }, 650)
  } catch (caught) {
    running.value = false
    startError.value = errorMessage(caught)
    if (progressTimer !== undefined) window.clearInterval(progressTimer)
    if (elapsedTimer !== undefined) window.clearInterval(elapsedTimer)
    toast(startError.value, 'err')
  }
}

async function enterConsole(): Promise<void> {
  if (!pendingStatus) return
  if (enterTimer !== undefined) window.clearTimeout(enterTimer)
  enterTimer = undefined
  await completeFirstRun(pendingStatus)
}

function copyPassword(): void {
  void copyText(wizard.adminPassword, '管理员密码已复制')
}

function regeneratePassword(): void {
  wizard.adminPassword = generatePassword()
  showPassword.value = true
}
</script>

<template>
  <div class="overlay">
    <div class="wizard">
      <aside class="wizard-rail">
        <div class="brand">
          <div class="brand-mark">H</div>
          <div class="brand-text">
            <div class="brand-name">HGOJ Deploy</div>
            <div class="brand-sub">首次启动初始化</div>
          </div>
        </div>
        <div class="sub">为这台电脑选择角色，完成后进入控制台。</div>
        <div v-for="(label, index) in steps" :key="label" class="wstep" :class="{ active: step === index + 1, done: step > index + 1 }">
          <span class="num">{{ step > index + 1 ? '✓' : index + 1 }}</span>
          <span>{{ label }}</span>
        </div>
      </aside>
      <div class="wizard-main">
        <div class="wizard-head">
          <h3>{{ steps[step - 1] }}</h3>
          <p>
            {{ step === 1 ? '选择本机角色并确认运行条件' : step === 2 ? (wizard.role === 'server' ? '设置访问方式与管理员；可选自动加入 1 台本机判题' : '填写主控端地址与令牌，设置本机判题实例') : (wizard.role === 'server' ? '加载镜像并启动全部服务' : '加载判题镜像并加入主控端') }}
          </p>
        </div>
        <div class="wizard-body">
          <template v-if="step === 1">
            <div class="role-cards">
              <button type="button" class="role-card" :class="{ selected: wizard.role === 'server' }" @click="wizard.role = 'server'">
                <Icon name="server" :size="22" />
                <div><strong>主控端</strong><span>运行比赛网站、数据库与 API；可本机判题</span></div>
              </button>
              <button type="button" class="role-card" :class="{ selected: wizard.role === 'judge' }" @click="wizard.role = 'judge'">
                <Icon name="judge" :size="22" />
                <div><strong>判题机</strong><span>只运行判题 worker，加入已有主控端</span></div>
              </button>
            </div>
            <div v-if="checksLoading" class="empty-state"><span class="boot-spinner" />正在检测本机环境…</div>
            <div v-else-if="checksError" class="banner danger">
              <Icon name="alert" :size="15" />
              <span class="grow">{{ checksError }}</span>
              <button type="button" class="btn sm" @click="loadChecks">重新检测</button>
            </div>
            <div v-else class="check-table">
              <div v-for="check in checks" :key="check.id" class="check" :class="levelClass(check.level)">
                <span class="c-icon"><Icon :name="levelIcon(check.level)" :size="16" /></span>
                <div class="grow"><strong>{{ check.label }}</strong><span>{{ check.detail }}</span></div>
              </div>
            </div>
          </template>

          <template v-else-if="step === 2">
            <div class="form-grid mb-10">
              <div class="field span-2">
                <label>HGOJ 版本</label>
                <select v-model="wizard.version" class="select mono">
                  <option v-if="!state.versions.some((item) => item.tag === wizard.version)" :value="wizard.version">
                    {{ wizard.version }}（当前）
                  </option>
                  <option v-for="item in state.versions" :key="item.tag" :value="item.tag">
                    {{ item.tag }}
                    <template v-if="item.source === 'release'"> · Release</template>
                    <template v-else-if="item.source === 'tag'"> · Tag</template>
                    <template v-else> · 本地标签</template>
                    <template v-if="item.publishedAt"> · {{ item.publishedAt.slice(0, 10) }}</template>
                    <template v-if="item.prerelease"> · 预发布</template>
                  </option>
                </select>
                <span v-if="state.versionsLoading" class="hint">正在读取 GitHub Releases / Tags…</span>
                <span v-else-if="state.versionsError" class="hint">{{ state.versionsError }}</span>
                <span v-else class="hint">从 GitHub Release/Tag 读取；服务端与判题机版本需一致。服务端默认准备该版本源码；填写三项自定义镜像时可直接使用镜像。</span>
                <div class="image-preview mt-10">
                  <div v-if="wizard.role === 'server'"><span>API</span><code>{{ versionImages.api }}</code></div>
                  <div><span>Judge</span><code>{{ versionImages.judge }}</code></div>
                  <div v-if="wizard.role === 'server'"><span>Web</span><code>{{ versionImages.web }}</code></div>
                </div>
                <details class="advanced mt-10">
                  <summary><Icon name="sliders" :size="14" />自定义镜像（可选）</summary>
                  <div class="adv-body">
                    <div class="form-grid">
                      <div v-if="wizard.role === 'server'" class="field">
                        <label>API 镜像</label>
                        <input v-model="wizard.customApiImage" class="input mono" :placeholder="versionImages.api" />
                      </div>
                      <div class="field">
                        <label>判题镜像</label>
                        <input v-model="wizard.customJudgeImage" class="input mono" :placeholder="versionImages.judge" />
                      </div>
                      <div v-if="wizard.role === 'server'" class="field span-2">
                        <label>Web 镜像</label>
                        <input v-model="wizard.customWebImage" class="input mono" :placeholder="versionImages.web" />
                      </div>
                      <div class="field span-2">
                        <label>镜像平台</label>
                        <select v-model="wizard.imagePlatform" class="select">
                          <option value="">自动（Apple Silicon 官方镜像自动使用 linux/amd64）</option>
                          <option value="linux/amd64">linux/amd64</option>
                          <option value="linux/arm64">linux/arm64</option>
                        </select>
                        <span class="hint">官方 api/judge 镜像目前只有 linux/amd64；Apple Silicon 需开启 Rosetta 或部署到 x86_64 服务器。</span>
                      </div>
                    </div>
                    <div class="row mt-8">
                      <button type="button" class="btn sm" @click="useImageSource('official')">GitHub 官方镜像</button>
                      <button type="button" class="btn sm" @click="useImageSource('mirror')">ghcr.hgoj.ac 镜像站</button>
                    </div>
                    <div class="tiny muted">留空使用上方版本镜像；Web 留空时从该版本源码构建。官方镜像在国内可能被拒绝或超时，可切镜像站。</div>
                  </div>
                </details>
              </div>
            </div>
            <div v-if="wizard.role === 'server'">
              <div class="form-grid">
                <div class="field">
                  <label>对外端口</label>
                  <input v-model.number="wizard.port" class="input" type="number" min="1" max="65535" />
                  <span v-if="portChecking" class="hint">正在检测端口…</span>
                  <span v-else-if="portCheck" class="hint" :class="portCheck.available ? 'port-ok' : 'port-bad'">
                    {{ portCheck.reason }}
                  </span>
                </div>
                <div class="field">
                  <label>数据目录</label>
                  <input v-model="wizard.dataDir" class="input mono" />
                </div>
                <div class="field">
                  <label>管理员用户名</label>
                  <input v-model="wizard.adminUsername" class="input" autocomplete="username" />
                </div>
                <div class="field">
                  <label>管理员邮箱</label>
                  <input v-model="wizard.adminEmail" class="input" autocomplete="email" />
                </div>
                <div class="field span-2">
                  <label>管理员密码</label>
                  <div class="input-row">
                    <input
                      v-model="wizard.adminPassword"
                      class="input mono"
                      :type="showPassword ? 'text' : 'password'"
                      autocomplete="new-password"
                      v-bind="hintAttr('至少 6 位；初始管理员密码')"
                    />
                    <button type="button" class="btn" @click="showPassword = !showPassword">{{ showPassword ? '隐藏' : '显示' }}</button>
                    <button type="button" class="btn" @click="copyPassword">复制</button>
                    <button type="button" class="btn" @click="regeneratePassword">生成</button>
                  </div>
                  <span class="hint">保存在 HGOJ 数据库与本机密钥链；首次登录后建议修改</span>
                </div>
              </div>
              <div class="judge-box mt-12">
                <div class="j-title">
                  <Icon name="judge" :size="15" /><span>本机判题</span>
                  <span class="grow" />
                  <span class="tiny muted">总判题位 <b class="slot-big">{{ wizard.autoLocalJudge ? wizard.localConcurrency : 0 }}</b></span>
                </div>
                <div class="switch-row">
                  <label class="switch"><input v-model="wizard.autoLocalJudge" type="checkbox" /><span /></label>
                  <span class="small">启动后自动添加 1 台本机判题</span>
                </div>
                <div class="judge-fields">
                  <div class="field">
                    <label>本机并发</label>
                    <select v-model.number="wizard.localConcurrency" class="select" :disabled="!wizard.autoLocalJudge">
                      <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
                    </select>
                  </div>
                  <div class="field">
                    <label>预计内存</label>
                    <input class="input" :value="`${wizard.autoLocalJudge ? 2 : 0} GB`" readonly />
                  </div>
                  <div class="field">
                    <label>说明</label>
                    <div class="input tiny muted">启动后可继续添加</div>
                  </div>
                </div>
              </div>
              <div class="banner mt-12">
                <Icon name="info" :size="15" />
                <span class="grow">启动完成后会自动加入 1 台本机判题；也可以稍后在“判题机”页继续添加本机或远程判题机。令牌由 HGOJ 后台生成。</span>
              </div>
            </div>
            <div v-else>
              <div class="form-grid">
                <div class="field">
                  <label>主控端地址</label>
                  <input v-model="wizard.judgeServerUrl" class="input mono" v-bind="hintAttr('http://主控端IP:8080')" />
                </div>
                <div class="field">
                  <label>判题令牌</label>
                  <input v-model="wizard.judgeToken" class="input mono" type="password" autocomplete="off" v-bind="hintAttr('粘贴主控端后台生成的令牌')" />
                  <span class="hint">向主控端管理员索取；泄露后请到后台撤销</span>
                </div>
                <div class="field">
                  <label>判题机名称</label>
                  <input v-model="wizard.judgeName" class="input" />
                </div>
                <div class="field">
                  <label>单机并发</label>
                  <select v-model.number="wizard.judgeConcurrency" class="select">
                    <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
                  </select>
                </div>
              </div>
              <div class="judge-box mt-12">
                <div class="j-title">
                  <Icon name="judge" :size="15" /><span>本机判题实例</span>
                  <span class="grow" />
                  <span class="tiny muted">判题位 <b class="slot-big">{{ wizard.judgeConcurrency }}</b></span>
                </div>
                <div class="tiny muted">首次初始化启动 1 个实例，之后可在“判题机”页调整。</div>
              </div>
              <div class="banner mt-12">
                <Icon name="info" :size="15" />
                <span class="grow">判题机只主动连出站，不需要开放端口；主控端需放行 8080。请确保两台机器时间同步。</span>
              </div>
            </div>
            <div v-if="error" class="banner danger mt-12">
              <Icon name="alert" :size="15" />
              <span class="grow">{{ error }}</span>
            </div>
          </template>

          <template v-else>
            <div class="img-checks">
              <div
                v-for="(label, index) in progressSteps"
                :key="label"
                class="img-check"
                :class="{ done: done || index < progressIndex }"
              >
                <span class="t-icon">
                  <Icon v-if="done || index < progressIndex" name="check" :size="14" />
                  <span v-else-if="index === progressIndex && running" class="spin" />
                  <span v-else-if="index === progressIndex && startError" class="task-step error">!</span>
                  <span v-else>○</span>
                </span>
                <span>{{ label }}</span>
              </div>
            </div>
            <div class="progress-line mt-12"><i :style="{ width: `${progress}%` }" /></div>
            <pre v-if="state.creationLogs.length" class="task-log wizard-log">{{ state.creationLogs.join('\n') }}</pre>
            <div class="task-note">
              <template v-if="done">初始化完成，正在进入控制台…</template>
              <template v-else-if="running">正在初始化，请勿关闭应用（已用 {{ elapsed }} 秒）。镜像构建可能持续数分钟。</template>
              <template v-else-if="startError">初始化失败，请检查环境后返回修改。</template>
            </div>
            <div v-if="startError" class="banner danger wizard-error">
              <Icon name="alert" :size="15" />
              <span class="grow">{{ startError }}</span>
            </div>
            <div v-if="!startError && !done" class="banner mt-12">
              <Icon name="info" :size="15" />
              <span class="grow">
                {{ wizard.role === 'server' ? '向导会写入 compose 编排并启动全部服务；完成后自动进入概览。' : '向导会启动判题容器并连接主控端；完成后自动进入概览。' }}
              </span>
            </div>
          </template>
        </div>
        <div class="wizard-foot">
          <template v-if="step === 1">
            <span class="muted tiny">检查在启动时自动执行</span>
            <span class="grow" />
            <button type="button" class="btn" :disabled="checksLoading" @click="loadChecks">
              <Icon name="refresh" :size="14" />重新检测
            </button>
            <button type="button" class="btn primary" @click="next">下一步 →</button>
          </template>
          <template v-else-if="step === 2">
            <button type="button" class="btn" @click="back">← 上一步</button>
            <span class="grow" />
            <button type="button" class="btn primary" @click="start">
              {{ wizard.role === 'server' ? '开始启动' : '加入比赛' }}
            </button>
          </template>
          <template v-else>
            <button v-if="startError" type="button" class="btn" @click="back">← 返回修改</button>
            <span v-else-if="running" class="muted tiny">请等待初始化完成…</span>
            <span class="grow" />
            <button type="button" class="btn primary" :disabled="!done" @click="enterConsole">
              {{ wizard.role === 'server' ? '进入控制台' : '进入判题机控制台' }}
            </button>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>
