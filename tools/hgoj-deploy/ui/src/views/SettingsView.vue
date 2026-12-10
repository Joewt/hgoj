<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import Icon from '../components/Icon.vue'
import {
  adminLogout,
  checkPort,
  errorMessage,
  isTauri,
  openExternal,
  pollBrowserLogin as pollBrowserLoginApi,
  saveConfig,
  startBrowserLogin as startBrowserLoginApi,
} from '../api'
import { hintAttr } from '../attrs'
import { formatTimestamp } from '../format'
import {
  APP_VERSION,
  addEvent,
  applyConfigView,
  askConfirm,
  copyText,
  isServer,
  localJudges,
  localSlots,
  loadVersions,
  loginAdmin,
  minimizeToTray,
  openAddJudge,
  quitApp,
  refreshStatus,
  refreshTokens,
  remoteJudges,
  remoteOnline,
  remoteSlots,
  revokeJudgeToken,
  state,
  switchVersionFlow,
  toast,
} from '../store'
import type { DeployConfig, DeviceLoginStart, JudgeTokenInfo, PortCheck } from '../types'

const saving = ref(false)
const loggingIn = ref(false)
const switching = ref(false)
const versionDraft = ref('')
const portCheck = ref<PortCheck | null>(null)
const portChecking = ref(false)
const browserLogin = ref<DeviceLoginStart | null>(null)
const browserLoginError = ref('')
const browserLoginLoading = ref(false)
let browserPollTimer: number | undefined
let portTimer: number | undefined

async function refreshPortCheck(port: number): Promise<void> {
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    portCheck.value = null
    return
  }
  if (!isTauri()) return
  portChecking.value = true
  try {
    portCheck.value = await checkPort(port)
  } catch (error) {
    portCheck.value = {
      port,
      available: false,
      currentStack: false,
      reason: errorMessage(error),
    }
  } finally {
    portChecking.value = false
  }
}

async function ensurePortAvailable(): Promise<boolean> {
  const port = Number(draft.port)
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    toast('端口需在 1–65535 之间', 'err')
    return false
  }
  if (portCheck.value?.port !== port) await refreshPortCheck(port)
  if (!portCheck.value?.available) {
    toast(portCheck.value?.reason || '端口不可用', 'err')
    return false
  }
  return true
}

watch(() => draft.port, (port) => {
  window.clearTimeout(portTimer)
  portTimer = window.setTimeout(() => { void refreshPortCheck(Number(port)) }, 400)
})

onUnmounted(() => {
  window.clearTimeout(portTimer)
  stopBrowserPolling()
})

watch(() => state.config?.imageTag, (tag) => { versionDraft.value = tag ?? '' }, { immediate: true })

const selectedVersion = computed(() => state.versions.find((item) => item.tag === versionDraft.value))

function useImageSource(kind: 'official' | 'mirror'): void {
  const tag = versionDraft.value || state.config?.imageTag || 'v3.16.3'
  const prefix = kind === 'official' ? 'ghcr.io/joewt' : 'ghcr.hgoj.ac/joewt'
  draft.customApiImage = `${prefix}/hgoj-api:${tag}`
  draft.customJudgeImage = `${prefix}/hgoj-judge:${tag}`
  draft.customWebImage = ''
  toast(kind === 'official' ? '已填入 GitHub GHCR 镜像，Web 留空由源码构建' : '已填入 ghcr.hgoj.ac 镜像站，Web 留空由源码构建', 'info')
}

function useOfficialJudgeImage(): void {
  const tag = versionDraft.value || state.config?.imageTag || 'v3.16.3'
  draft.customJudgeImage = `ghcr.hgoj.ac/joewt/hgoj-judge:${tag}`
  toast('判题将使用官方镜像站镜像，不再从源码构建；该镜像为 amd64，Apple Silicon 需 Rosetta', 'info')
}

function clearCustomImages(): void {
  draft.customApiImage = ''
  draft.customJudgeImage = ''
  draft.customWebImage = ''
  draft.imagePlatform = ''
}
const hasCustomImages = computed(() => Boolean(
  state.config?.customImages?.api || state.config?.customImages?.judge || state.config?.customImages?.web,
))

const versionImages = computed(() => {
  const tag = versionDraft.value || state.config?.imageTag || 'v3.16.3'
  return {
    api: draft.customApiImage.trim() || selectedVersion.value?.apiImage || `ghcr.io/joewt/hgoj-api:${tag}`,
    judge: draft.customJudgeImage.trim() || selectedVersion.value?.judgeImage || `ghcr.io/joewt/hgoj-judge:${tag}`,
    web: draft.customWebImage.trim() || selectedVersion.value?.webImage || `ghcr.io/joewt/hgoj-web:${tag}`,
  }
})

async function switchVersion(): Promise<void> {
  if (switching.value || !versionDraft.value || versionDraft.value === state.config?.imageTag) return
  switching.value = true
  try {
    if (dirty.value) {
      await save()
      if (dirty.value) return
    }
    if (await switchVersionFlow(versionDraft.value)) versionDraft.value = state.config?.imageTag ?? versionDraft.value
  } finally {
    switching.value = false
  }
}

const draft = reactive({
  port: 8080,
  bindAddr: '0.0.0.0',
  serverUrl: '',
  dataDir: '',
  autoLocalJudge: true,
  localConcurrency: 4,
  adminUsername: 'admin',
  adminEmail: '',
  adminPassword: '',
  judgeServerUrl: '',
  judgeName: '',
  judgeInstances: 1,
  judgeConcurrency: 4,
  customApiImage: '',
  customJudgeImage: '',
  customWebImage: '',
  imagePlatform: '',
})

function syncDraft(): void {
  const config = state.config
  if (!config) return
  draft.port = config.port
  draft.bindAddr = config.server.bindAddr
  draft.serverUrl = config.serverUrl
  draft.dataDir = config.dataDir
  draft.autoLocalJudge = config.server.autoLocalJudge
  draft.localConcurrency = config.server.localJudgeConcurrency
  draft.adminUsername = config.admin.username
  draft.adminEmail = config.admin.email
  draft.adminPassword = ''
  draft.judgeServerUrl = config.judge.serverUrl
  draft.judgeName = config.judge.name
  draft.judgeInstances = config.judge.instances
  draft.judgeConcurrency = config.judge.concurrency
  draft.customApiImage = config.customImages?.api ?? ''
  draft.customJudgeImage = config.customImages?.judge ?? ''
  draft.customWebImage = config.customImages?.web ?? ''
  draft.imagePlatform = config.imagePlatform ?? ''
}

watch(() => state.config, syncDraft, { immediate: true })

watch(() => draft.port, (next, previous) => {
  if (!next || previous === undefined) return
  const oldDefault = `http://127.0.0.1:${previous}`
  if (!draft.serverUrl || draft.serverUrl === oldDefault) draft.serverUrl = `http://127.0.0.1:${next}`
})

const dirty = computed(() => {
  const config = state.config
  if (!config) return false
  if (draft.adminPassword.length > 0) return true
  return (
    draft.port !== config.port ||
    draft.bindAddr !== config.server.bindAddr ||
    draft.serverUrl !== config.serverUrl ||
    draft.dataDir !== config.dataDir ||
    draft.autoLocalJudge !== config.server.autoLocalJudge ||
    draft.localConcurrency !== config.server.localJudgeConcurrency ||
    draft.adminUsername !== config.admin.username ||
    draft.adminEmail !== config.admin.email ||
    draft.judgeServerUrl !== config.judge.serverUrl ||
    draft.judgeName !== config.judge.name ||
    draft.judgeInstances !== config.judge.instances ||
    draft.judgeConcurrency !== config.judge.concurrency ||
    draft.customApiImage.trim() !== (config.customImages?.api ?? '') ||
    draft.customJudgeImage.trim() !== (config.customImages?.judge ?? '') ||
    draft.customWebImage.trim() !== (config.customImages?.web ?? '') ||
    (draft.imagePlatform || null) !== (config.imagePlatform ?? null)
  )
})

const backupDir = computed(() => {
  const base = draft.dataDir.trim().replace(/[\\/]+$/, '')
  if (!base) return ''
  const separator = /^[A-Za-z]:/.test(base) || base.includes('\\') ? '\\' : '/'
  return `${base}${separator}backups`
})

const configJson = computed(() => JSON.stringify(state.config, null, 2))
const docker = computed(() => state.status?.docker)

const tokens = computed(() => state.tokens)

async function save(): Promise<void> {
  const config = state.config
  if (!config || saving.value) return
  const port = Number(draft.port)
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    toast('端口需在 1–65535 之间', 'err')
    return
  }
  if (isServer.value && !(await ensurePortAvailable())) return
  if (!/^https?:\/\//.test(draft.serverUrl.trim())) {
    toast('服务地址需以 http:// 或 https:// 开头', 'err')
    return
  }
  if (!draft.dataDir.trim()) {
    toast('请填写数据目录', 'err')
    return
  }
  if (!isServer.value && !/^https?:\/\//.test(draft.judgeServerUrl.trim())) {
    toast('主控端地址需以 http:// 或 https:// 开头', 'err')
    return
  }
  saving.value = true
  try {
    const next: DeployConfig = {
      ...config,
      port,
      serverUrl: draft.serverUrl.trim(),
      dataDir: draft.dataDir.trim(),
      admin: {
        ...config.admin,
        username: draft.adminUsername.trim() || 'admin',
        email: draft.adminEmail.trim(),
        remember: true,
      },
      server: {
        ...config.server,
        bindAddr: draft.bindAddr.trim() || '0.0.0.0',
        autoLocalJudge: draft.autoLocalJudge,
        localJudgeConcurrency: draft.localConcurrency,
      },
      judge: {
        ...config.judge,
        serverUrl: draft.judgeServerUrl.trim() || config.judge.serverUrl,
        name: draft.judgeName.trim() || config.judge.name,
        instances: draft.judgeInstances,
        concurrency: draft.judgeConcurrency,
      },
      imagePlatform: draft.imagePlatform || null,
      customImages: {
        api: draft.customApiImage.trim() || null,
        judge: draft.customJudgeImage.trim() || null,
        web: draft.customWebImage.trim() || null,
      },
    }
    applyConfigView(await saveConfig(next, draft.adminPassword || undefined))
    draft.adminPassword = ''
    toast('设置已保存', 'ok')
    addEvent('设置已保存')
    await refreshStatus(true)
    if (state.adminPasswordSet) void refreshTokens(true)
  } catch (error) {
    toast(errorMessage(error), 'err')
  } finally {
    saving.value = false
  }
}

function stopBrowserPolling(): void {
  window.clearTimeout(browserPollTimer)
  browserPollTimer = undefined
}

function browserAuthUrl(start: DeviceLoginStart): string {
  const base = state.config?.serverUrl || window.location.origin
  try {
    return new URL(start.verificationPath, base).toString()
  } catch {
    return `${base.replace(/\/$/, '')}${start.verificationPath}`
  }
}

function scheduleBrowserPoll(): void {
  const pending = browserLogin.value
  if (!pending) return
  stopBrowserPolling()
  browserPollTimer = window.setTimeout(async () => {
    try {
      const result = await pollBrowserLoginApi(pending.deviceCode)
      if (result.status === 'approved') {
        stopBrowserPolling()
        browserLogin.value = null
        browserLoginError.value = ''
        toast(`管理员 ${result.username || ''} 已登录`, 'ok')
        await refreshStatus(true)
        void refreshTokens(true)
        return
      }
      scheduleBrowserPoll()
    } catch (error) {
      stopBrowserPolling()
      browserLoginError.value = errorMessage(error)
    }
  }, Math.max(3, pending.interval || 5) * 1000)
}

async function browserLoginFlow(): Promise<void> {
  if (browserLoginLoading.value) return
  browserLoginLoading.value = true
  browserLoginError.value = ''
  try {
    const start = await startBrowserLoginApi()
    browserLogin.value = start
    await openExternal(browserAuthUrl(start))
    scheduleBrowserPoll()
  } catch (error) {
    browserLoginError.value = errorMessage(error)
  } finally {
    browserLoginLoading.value = false
  }
}

async function reopenBrowserAuth(): Promise<void> {
  if (browserLogin.value) await openExternal(browserAuthUrl(browserLogin.value))
}

async function logoutAdmin(): Promise<void> {
  stopBrowserPolling()
  browserLogin.value = null
  await adminLogout()
  await refreshStatus(true)
  state.tokens = []
  toast('已退出管理员登录', 'info')
}

async function login(): Promise<void> {
  if (!draft.adminPassword) { toast('请输入管理员密码以登录并测试 admin API', 'err'); return }
  const config = state.config
  if (!config || loggingIn.value) return
  loggingIn.value = true
  try {
    const overview = await loginAdmin(draft.adminUsername.trim() || 'admin', draft.adminPassword)
    if (!overview) return
    const next: DeployConfig = {
      ...config,
      admin: {
        ...config.admin,
        username: draft.adminUsername.trim() || 'admin',
        email: draft.adminEmail.trim(),
        remember: true,
      },
    }
    applyConfigView(await saveConfig(next))
    draft.adminPassword = ''
    void refreshTokens(true)
  } catch (error) {
    toast(errorMessage(error), 'err')
  } finally {
    loggingIn.value = false
  }
}

function firewallCommand(): string {
  const port = Number(draft.port) || 8080
  const windows = navigator.userAgent.includes('Windows')
  return windows
    ? `netsh advfirewall firewall add rule name="HGOJ Deploy" dir=in action=allow protocol=TCP localport=${port}`
    : `sudo ufw allow ${port}/tcp`
}

async function openDir(path: string, label: string): Promise<void> {
  if (!path) return
  try {
    await openExternal(path)
    toast(`已请求打开${label}`, 'info')
  } catch (error) {
    toast(errorMessage(error), 'err')
  }
}

async function quit(): Promise<void> {
  const confirmed = await askConfirm({
    title: '退出 HGOJ Deploy',
    message: '退出不会自动停止比赛服务；学生仍可访问，之后可从托盘重新打开控制台。',
    confirmLabel: '退出应用',
    danger: true,
  })
  if (!confirmed) return
  try {
    await quitApp()
  } catch (error) {
    toast(errorMessage(error), 'err')
  }
}

async function revoke(token: JudgeTokenInfo): Promise<void> {
  await revokeJudgeToken(token)
}

onMounted(() => {
  void loadVersions()
  void refreshPortCheck(Number(draft.port))
  if (state.adminPasswordSet) void refreshTokens(true)
})
</script>

<template>
  <section class="view active">
    <div class="settings-actions">
      <span class="muted small">{{ isServer ? '主控端设置' : '判题机设置' }}</span>
      <span v-if="dirty" class="dirty">有未保存的修改</span>
      <span class="grow" />
      <button type="button" class="btn" :disabled="!dirty || saving" @click="syncDraft">放弃修改</button>
      <button type="button" class="btn primary" :disabled="!dirty || saving" @click="save">
        <Icon name="save" :size="14" />{{ saving ? '保存中…' : '保存设置' }}
      </button>
    </div>

    <div class="settings-grid">
      <template v-if="isServer">
        <div class="section">
          <div class="section-head"><Icon name="web" :size="15" /><h3>网络</h3></div>
          <div class="section-body">
            <div class="form-grid">
              <div class="field">
                <label>对外端口</label>
                <input v-model.number="draft.port" class="input" type="number" min="1" max="65535" />
                <span v-if="portChecking" class="hint">正在检测端口…</span>
                <span v-else-if="portCheck" class="hint" :class="portCheck.available ? 'port-ok' : 'port-bad'">
                  {{ portCheck.reason }}
                </span>
                <span v-else class="hint">网站与 API 通过该端口对局域网暴露</span>
              </div>
              <div class="field">
                <label>监听地址</label>
                <input v-model="draft.bindAddr" class="input mono" />
              </div>
            </div>
            <div class="field">
              <label>服务地址</label>
              <div class="input-row">
                <input v-model="draft.serverUrl" class="input mono" />
                <button type="button" class="btn" @click="copyText(draft.serverUrl, '内网地址已复制')">
                  <Icon name="copy" :size="14" />复制
                </button>
              </div>
              <span class="hint">判题机与管理员 API 使用的地址；默认指向 127.0.0.1，内网判题请改成主控端局域网 IP</span>
            </div>
            <div class="field">
              <label>数据目录</label>
              <div class="input-row">
                <input v-model="draft.dataDir" class="input mono" />
                <button type="button" class="btn" @click="openDir(draft.dataDir, '数据目录')">打开</button>
              </div>
              <span class="hint">compose 文件、卷与备份都位于此目录；更改后需要重启服务</span>
            </div>
            <div class="row">
              <span class="muted small">Windows / Linux 自动切换防火墙命令</span>
              <span class="grow" />
              <button type="button" class="btn sm" @click="copyText(firewallCommand(), '防火墙放行命令已复制')">
                <Icon name="shield" :size="13" />复制放行命令
              </button>
            </div>
          </div>
        </div>

        <div class="section">
          <div class="section-head">
            <Icon name="judge" :size="15" /><h3>判题</h3>
            <span class="grow" />
            <span class="tiny muted">统一在“判题机”页添加/管理</span>
          </div>
          <div class="section-body">
            <div class="remote-summary">
              <div class="grow">
                <strong>本机判题</strong>
                <span>{{ localJudges.length }} 台 · {{ localSlots }} 判题位</span>
              </div>
              <button type="button" class="btn sm" @click="openAddJudge('local')">添加</button>
            </div>
            <div class="remote-summary">
              <div class="grow">
                <strong>远程判题机</strong>
                <span>{{ remoteOnline }}/{{ remoteJudges.length }} 在线 · {{ remoteSlots }} 判题位</span>
              </div>
              <button type="button" class="btn sm" @click="openAddJudge('remote')">添加</button>
            </div>
            <div class="form-grid">
              <div class="field">
                <label>启动后自动添加 1 台本机判题</label>
                <div class="switch-row">
                  <label class="switch"><input v-model="draft.autoLocalJudge" type="checkbox" /><span /></label>
                  <span class="tiny muted">{{ draft.autoLocalJudge ? '已开启' : '已关闭' }}</span>
                </div>
                <span class="hint">仅影响首次初始化；之后可在判题机页增删</span>
              </div>
              <div class="field">
                <label>本机判题并发</label>
                <select v-model.number="draft.localConcurrency" class="select">
                  <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
                </select>
                <span class="hint">每台判题机约 2 GB 内存；建议总判题位 ≤ CPU 核数 × 2</span>
              </div>
            </div>
          </div>
          <div class="section-foot">
            <span class="muted">令牌来自 HGOJ 后台；本机/远程共用“添加判题机”表单。</span>
          </div>
        </div>

        <div class="section">
          <div class="section-head">
            <Icon name="users" :size="15" /><h3>HGOJ 管理员</h3>
            <span class="grow" />
            <span class="pill" :class="state.status?.adminLoggedIn ? 'ok' : 'warn'">
              {{ state.status?.adminLoggedIn ? '已登录' : '未登录' }}
            </span>
          </div>
          <div class="section-body">
            <div class="banner">
              <Icon name="users" :size="15" />
              <span class="grow">
                浏览器登录不需要在客户端保存密码，也不会受登录验证码影响；只有读取节点、创建令牌等 admin API 操作才需要登录。
              </span>
              <button
                v-if="!state.status?.adminLoggedIn"
                type="button"
                class="btn primary sm"
                :disabled="browserLoginLoading"
                @click="browserLoginFlow"
              >
                {{ browserLoginLoading ? '正在打开…' : '浏览器登录' }}
              </button>
              <button v-else type="button" class="btn sm" @click="logoutAdmin">退出登录</button>
            </div>
            <div v-if="browserLogin" class="browser-login mt-10">
              <div class="grow">
                <strong>浏览器授权码：<span class="mono code-big">{{ browserLogin.userCode }}</span></strong>
                <div class="tiny muted">在浏览器中确认授权后，此窗口会自动完成登录。</div>
              </div>
              <button type="button" class="btn sm" @click="reopenBrowserAuth">重新打开授权页</button>
            </div>
            <div v-if="browserLoginError" class="banner danger mt-10">
              <Icon name="alert" :size="14" />
              <span class="grow">{{ browserLoginError }}</span>
            </div>
            <div class="form-grid mt-12">
              <div class="field span-2">
                <label>账号密码登录（备用）</label>
              </div>
              <div class="field">
                <label>账号</label>
                <input v-model="draft.adminUsername" class="input" autocomplete="username" />
              </div>
              <div class="field">
                <label>邮箱</label>
                <input v-model="draft.adminEmail" class="input" autocomplete="email" />
              </div>
              <div class="field span-2">
                <label>密码</label>
                <div class="input-row">
                  <input
                    v-model="draft.adminPassword"
                    class="input"
                    type="password"
                    autocomplete="current-password"
                    v-bind="hintAttr(state.adminPasswordSet ? '已保存到本机；留空表示不修改' : '输入 HGOJ 管理员密码')"
                  />
                  <button type="button" class="btn" :disabled="loggingIn" @click="login">
                    <Icon name="refresh" :size="13" />{{ loggingIn ? '登录中…' : '登录并测试' }}
                  </button>
                </div>
                <span class="hint">保存在本机数据目录 secrets.json（0600），仅用于 admin API：读取节点、创建/撤销令牌</span>
              </div>
            </div>
            <div class="tiny muted">
              初始账号 admin · admin@example.com。首次登录后请在比赛系统后台修改密码；若站点开启登录验证码，需先在浏览器完成一次登录。
            </div>
            <div class="row">
              <strong class="small">判题令牌</strong>
              <span class="grow" />
              <button type="button" class="btn sm" :disabled="state.tokensLoading" @click="refreshTokens(false)">
                <Icon name="refresh" :size="13" />刷新
              </button>
            </div>
            <div v-if="!state.status?.adminLoggedIn" class="banner mt-8">
              <Icon name="key" :size="14" />
              <span class="grow">需要管理员登录后才能读取/创建判题令牌。</span>
            </div>
            <div v-if="state.tokensError" class="banner danger">
              <Icon name="alert" :size="14" />
              <span class="grow">{{ state.tokensError }}</span>
            </div>
            <div v-if="state.tokensLoading" class="empty-state"><span class="boot-spinner" />正在读取令牌…</div>
            <div v-for="token in tokens" :key="token.id" class="token-line">
              <div class="grow">
                <strong>{{ token.name }}</strong>
                <span class="mono">
                  {{ token.tokenPrefix }}… · 创建 {{ token.createdAt }} · 最近使用
                  {{ formatTimestamp(token.lastUsedAt) }}
                </span>
              </div>
              <span class="pill" :class="token.isActive ? 'ok' : ''">{{ token.isActive ? '有效' : '已撤销' }}</span>
              <button
                v-if="token.isActive"
                type="button"
                class="btn sm ghost-danger"
                @click="revoke(token)"
              >
                撤销
              </button>
            </div>
            <div v-if="!state.tokensLoading && !tokens.length" class="empty-state">
              未读取到令牌。保存管理员凭据并登录后可在此查看。
            </div>
          </div>
        </div>

        <div class="section">
          <div class="section-head"><Icon name="folder" :size="15" /><h3>数据</h3></div>
          <div class="section-body">
            <div class="form-grid">
              <div class="field">
                <label>数据目录</label>
                <div class="input-row">
                  <input class="input mono" :value="draft.dataDir" readonly />
                  <button type="button" class="btn" @click="openDir(draft.dataDir, '数据目录')">打开</button>
                </div>
              </div>
              <div class="field">
                <label>备份目录</label>
                <div class="input-row">
                  <input class="input mono" :value="backupDir" readonly />
                  <button type="button" class="btn" @click="openDir(backupDir, '备份目录')">打开</button>
                </div>
              </div>
            </div>
            <div class="tiny muted">卷与判题缓存占用由 Docker 管理；可在“备份”页创建和恢复数据库备份。</div>
          </div>
        </div>
      </template>

      <template v-else>
        <div class="section">
          <div class="section-head">
            <Icon name="web" :size="15" /><h3>主控端</h3>
            <span class="grow" />
            <span class="pill" :class="state.judgeRunning === true ? 'ok' : 'warn'">
              {{ state.judgeRunning === true ? '已启动' : state.judgeRunning === false ? '已停止' : '待检测' }}
            </span>
          </div>
          <div class="section-body">
            <div class="form-grid">
              <div class="field">
                <label>主控端地址</label>
                <input v-model="draft.judgeServerUrl" class="input mono" />
              </div>
              <div class="field">
                <label>判题机名称</label>
                <input v-model="draft.judgeName" class="input" />
              </div>
              <div class="field">
                <label>实例数</label>
                <select v-model.number="draft.judgeInstances" class="select">
                  <option v-for="n in 4" :key="n" :value="n">{{ n }}</option>
                </select>
              </div>
              <div class="field">
                <label>单机并发</label>
                <select v-model.number="draft.judgeConcurrency" class="select">
                  <option v-for="n in 8" :key="n" :value="n">{{ n }}</option>
                </select>
              </div>
            </div>
            <div class="row">
              <span class="muted tiny">令牌在首次初始化时保存；更改令牌需要重新完成首次设置。</span>
              <span class="grow" />
              <button type="button" class="btn" @click="openAddJudge('local')">
                <Icon name="plus" :size="14" />添加判题机
              </button>
            </div>
            <div class="judge-box">
              <div class="j-title">
                <Icon name="judge" :size="15" /><span>总判题位</span>
                <span class="grow" />
                <b class="slot-big">{{ draft.judgeInstances * draft.judgeConcurrency }}</b>
              </div>
              <div class="tiny muted">每实例约 2 GB 内存；实例数建议不超过 CPU 核数的一半。</div>
            </div>
          </div>
        </div>

        <div class="section">
          <div class="section-head"><Icon name="folder" :size="15" /><h3>数据</h3></div>
          <div class="section-body">
            <div class="field">
              <label>数据目录</label>
              <div class="input-row">
                <input v-model="draft.dataDir" class="input mono" />
                <button type="button" class="btn" @click="openDir(draft.dataDir, '数据目录')">打开</button>
              </div>
            </div>
            <div class="tiny muted">判题容器与 compose 文件位于此目录；不包含数据库与网站。</div>
          </div>
        </div>
      </template>

      <div class="section">
        <div class="section-head"><Icon name="download" :size="15" /><h3>版本</h3></div>
        <div class="section-body">
          <div class="field">
            <label>HGOJ 服务版本</label>
            <div class="input-row">
              <select v-model="versionDraft" class="select mono">
                <option v-if="!state.versions.some((item) => item.tag === versionDraft)" :value="versionDraft">
                  {{ versionDraft || '未设置' }}（当前）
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
              <button
                type="button"
                class="btn primary"
                :disabled="switching || state.versionsLoading || !versionDraft || versionDraft === state.config?.imageTag"
                @click="switchVersion"
              >
                {{ switching ? '切换中…' : '切换并重启' }}
              </button>
              <button type="button" class="btn" :disabled="state.versionsLoading" @click="loadVersions(true)">
                <Icon name="refresh" :size="13" />刷新列表
              </button>
            </div>
            <span v-if="state.versionsLoading" class="hint">正在读取 GitHub Releases / Tags…</span>
            <span v-else-if="state.versionsError" class="hint">{{ state.versionsError }}</span>
            <span v-else class="hint">
              从 GitHub Release/Tag 读取；切换会准备该版本源码并重启。数据库迁移只能向前，降级可能失败，建议先创建备份。
            </span>
          </div>
          <div class="form-grid mt-12">
            <div v-if="isServer" class="field">
              <label>API 镜像</label>
              <input v-model="draft.customApiImage" class="input mono" :placeholder="versionImages.api" />
            </div>
            <div class="field">
              <label>判题镜像</label>
              <input v-model="draft.customJudgeImage" class="input mono" :placeholder="versionImages.judge" />
              <button type="button" class="btn sm mt-6" @click="useOfficialJudgeImage">使用官方 Judge 镜像（不构建）</button>
            </div>
            <div v-if="isServer" class="field span-2">
              <label>Web 镜像</label>
              <input v-model="draft.customWebImage" class="input mono" :placeholder="versionImages.web" />
            </div>
            <div class="field span-2">
              <label>镜像平台</label>
              <select v-model="draft.imagePlatform" class="select">
                <option value="">自动（Apple Silicon 官方镜像自动使用 linux/amd64）</option>
                <option value="linux/amd64">linux/amd64</option>
                <option value="linux/arm64">linux/arm64</option>
              </select>
              <span class="hint">HGOJ 官方 api/judge 镜像目前只有 linux/amd64；Apple Silicon 需 Docker Desktop/OrbStack 开启 Rosetta，或部署到 x86_64 服务器。</span>
            </div>
          </div>
          <div class="row mt-8">
            <button type="button" class="btn sm" @click="useImageSource('official')">GitHub 官方镜像</button>
            <button type="button" class="btn sm" @click="useImageSource('mirror')">ghcr.hgoj.ac 镜像站</button>
            <button type="button" class="btn sm" @click="clearCustomImages">清空自定义</button>
          </div>
          <div class="image-preview mt-10">
            <div v-if="isServer"><span>API</span><code>{{ versionImages.api }}</code></div>
            <div><span>Judge</span><code>{{ versionImages.judge }}</code></div>
            <div v-if="isServer"><span>Web</span><code>{{ versionImages.web }}</code></div>
          </div>
          <div v-if="hasCustomImages" class="warn-box mt-10">
            已设置自定义镜像：切换版本只会更新 tag 与源码目录，实际 API/判题/Web 镜像仍使用自定义引用；如需跟随版本，请清空对应输入并保存。
          </div>
          <div class="tiny muted">
            自定义镜像留空时使用上方版本对应的 GHCR 引用；填写后优先使用自定义镜像。修改自定义镜像后请先保存设置，再重启/切换版本。Web 留空且本地构建时会从版本源码构建。
          </div>
          <div class="kv-grid mt-12">
            <div class="kv"><span>HGOJ Deploy</span><strong>v{{ APP_VERSION }}</strong></div>
            <div class="kv"><span>当前 HGOJ</span><strong>{{ state.config?.imageTag || '—' }}</strong></div>
            <div class="kv"><span>镜像模式</span><strong>{{ state.config?.imageMode === 'build' ? '本地构建' : '发布镜像' }}</strong></div>
            <div class="kv"><span>Docker</span><strong>{{ docker?.version || '—' }}</strong></div>
            <div class="kv"><span>Docker Compose</span><strong>{{ docker?.composeVersion || '—' }}</strong></div>
            <div class="kv"><span>版本来源</span><strong>{{ state.versionSource || '—' }}</strong></div>
            <div class="kv"><span>HGOJ 源码目录</span><strong class="mono">{{ state.config?.hgojDir || '未检测到' }}</strong></div>
          </div>
          <div class="tiny muted">判题机版本需与主控端一致；发布镜像模式需要该 tag 的 api/judge 镜像，web 会从版本源码构建。</div>
        </div>
      </div>

      <details class="advanced">
        <summary><Icon name="sliders" :size="15" />高级（配置预览、托盘、退出）</summary>
        <div class="adv-body">
          <div class="tiny muted mb-10">配置预览（由后端保存，不包含密钥）</div>
          <pre class="code">{{ configJson }}</pre>
          <div class="row mt-12">
            <button type="button" class="btn" @click="minimizeToTray">
              <Icon name="tray" :size="14" />最小化到托盘
            </button>
            <span class="grow" />
            <button type="button" class="btn sm ghost-danger" @click="quit">退出应用</button>
          </div>
        </div>
      </details>
    </div>
  </section>
</template>
