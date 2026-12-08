<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Delete, Edit, Key, Plus } from '@element-plus/icons-vue'
import { api, extractApiError, type PasskeyItem } from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'
import { useAuthStore } from '@/stores/auth'
import { useLocaleStore } from '@/stores/locale'
import { maskEmail } from '@/utils/avatar'
import { isDesktop, openExternalInDesktop } from '@/utils/desktop'
import {
  formatPasskeyEnvironment,
  isPasskeySupported,
  isUserCancelledPasskeyError,
  runPasskeyRegistration,
} from '@/utils/passkey'
import TurnstileWidget from '@/components/TurnstileWidget.vue'

const { t } = useI18n()
const auth = useAuthStore()
const localeStore = useLocaleStore()

const loading = ref(false)
const items = ref<PasskeyItem[]>([])
const maxCount = ref(10)

const desktopMode = computed(() => isDesktop())
const passkeySupported = isPasskeySupported()
const passkeyActive = computed(() => Boolean(auth.site.passkey_active))
const isEmailVerified = computed(() => Boolean(auth.user?.email_verified))
const isLimitReached = computed(() => items.value.length >= maxCount.value)
const canAddPasskey = computed(
  () =>
    !desktopMode.value &&
    passkeyActive.value &&
    passkeySupported &&
    isEmailVerified.value &&
    !isLimitReached.value &&
    !auth.user?.must_change_password,
)

async function openPasskeyBindInBrowser() {
  try {
    await openExternalInDesktop('/profile/security#passkeys')
  } catch {
    ElMessage.warning(t('auth.desktop.openBrowserFailed'))
  }
}
const maskedEmail = computed(() => maskEmail(auth.user?.email ?? ''))

// Bind dialog state
const dialogVisible = ref(false)
const bindStep = ref<0 | 1>(0)
const bindTicket = ref('')
const sendingCode = ref(false)
const verifyingTicket = ref(false)
const registering = ref(false)
const cooldown = ref(0)
let cooldownTimer: ReturnType<typeof setInterval> | null = null

const isImageCaptcha = computed(() => auth.captchaProvider === 'image')
const isTurnstile = computed(() => auth.captchaProvider === 'turnstile')
const turnstileSiteKey = computed(() => auth.site.turnstile_site_key ?? '')
const captchaImg = ref('')
const turnstileRef = ref<InstanceType<typeof TurnstileWidget> | null>(null)

const bindForm = reactive({
  password: '',
  email_code: '',
  captcha_id: '',
  captcha_code: '',
  turnstile_token: '',
  name: '',
})

const sendCodeDisabled = computed(
  () => cooldown.value > 0 || (isTurnstile.value && !bindForm.turnstile_token),
)

function startCooldown(seconds: number) {
  cooldown.value = seconds
  if (cooldownTimer) clearInterval(cooldownTimer)
  cooldownTimer = setInterval(() => {
    if (cooldown.value <= 1) {
      cooldown.value = 0
      if (cooldownTimer) {
        clearInterval(cooldownTimer)
        cooldownTimer = null
      }
    } else {
      cooldown.value -= 1
    }
  }, 1000)
}

async function refreshCaptcha() {
  if (!isImageCaptcha.value) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    bindForm.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    bindForm.captcha_code = ''
  }
}

async function resetHumanVerification() {
  if (isImageCaptcha.value) {
    await refreshCaptcha()
  } else if (isTurnstile.value) {
    bindForm.turnstile_token = ''
    turnstileRef.value?.reset()
  }
}

async function fetchPasskeys() {
  if (!auth.user) return
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/auth/passkeys')
    if (data) {
      items.value = data.items
      maxCount.value = data.max_count
    }
  } finally {
    loading.value = false
  }
}

function resetBindState() {
  bindStep.value = 0
  bindTicket.value = ''
  bindForm.password = ''
  bindForm.email_code = ''
  bindForm.captcha_code = ''
  bindForm.turnstile_token = ''
  bindForm.name = ''
}

async function openAddDialog() {
  resetBindState()
  dialogVisible.value = true
  await refreshCaptcha()
}

function backToStepOne() {
  bindStep.value = 0
  bindTicket.value = ''
  bindForm.email_code = ''
  void refreshCaptcha()
}

async function handleSendAddPasskeyCode() {
  if (isImageCaptcha.value && !bindForm.captcha_code.trim()) {
    ElMessage.warning(t('profile.security.captchaRequiredFirst'))
    return
  }
  if (isTurnstile.value && !bindForm.turnstile_token) {
    ElMessage.warning(t('profile.security.turnstileRequiredFirst'))
    return
  }
  sendingCode.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/email-code', {
      body: {
        purpose: 'add_passkey',
        captcha_id: isImageCaptcha.value ? bindForm.captcha_id : undefined,
        captcha_code: isImageCaptcha.value ? bindForm.captcha_code : undefined,
        turnstile_token: isTurnstile.value ? bindForm.turnstile_token : undefined,
        locale: localeStore.locale,
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.sendCodeFailed'))
    }
    ElMessage.success(t('profile.security.codeSent'))
    startCooldown(data.cooldown_seconds || 60)
    await resetHumanVerification()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.sendCodeFailed'))
    await resetHumanVerification()
  } finally {
    sendingCode.value = false
  }
}

async function handleRequestBindTicket() {
  if (!bindForm.password) {
    ElMessage.warning(t('profile.security.passkeys.dialog.passwordRequired'))
    return
  }
  if (!bindForm.email_code.trim()) {
    ElMessage.warning(t('profile.security.codeRequired'))
    return
  }
  verifyingTicket.value = true
  try {
    const { data, error } = await api.POST('/api/v1/auth/passkeys/bind-ticket', {
      body: {
        password: bindForm.password,
        email_code: bindForm.email_code.trim(),
      },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.passkeys.dialog.ticketFailed'))
    }
    bindTicket.value = data.bind_ticket
    bindForm.password = ''
    bindForm.email_code = ''
    bindStep.value = 1
  } catch (e: unknown) {
    ElMessage.error(
      e instanceof Error ? e.message : t('profile.security.passkeys.dialog.ticketFailed'),
    )
  } finally {
    verifyingTicket.value = false
  }
}

function getErrorCode(err: unknown): string | undefined {
  if (err && typeof err === 'object' && 'error' in err) {
    return (err as { error?: { code?: string } }).error?.code
  }
  return undefined
}

async function handleCreatePasskey() {
  if (!bindTicket.value) {
    backToStepOne()
    return
  }
  registering.value = true
  try {
    const { data: startData, error: startError } = await api.POST(
      '/api/v1/auth/passkeys/register/start',
      {
        body: { bind_ticket: bindTicket.value },
      },
    )
    if (startError || !startData) {
      if (getErrorCode(startError) === 'passkey_bind_ticket_invalid') {
        backToStepOne()
      }
      throw new Error(extractApiError(startError, 'profile.security.passkeys.dialog.bindFailed'))
    }

    const credential = await runPasskeyRegistration(startData.options)

    const { data: created, error: finishError } = await api.POST(
      '/api/v1/auth/passkeys/register/finish',
      {
        body: {
          bind_ticket: bindTicket.value,
          challenge_id: startData.challenge_id,
          name: bindForm.name.trim() || null,
          credential,
        },
      },
    )
    if (finishError || !created) {
      if (getErrorCode(finishError) === 'passkey_bind_ticket_invalid') {
        backToStepOne()
      }
      throw new Error(extractApiError(finishError, 'profile.security.passkeys.dialog.bindFailed'))
    }

    ElMessage.success(t('profile.security.passkeys.dialog.bindSuccess'))
    dialogVisible.value = false
    resetBindState()
    await fetchPasskeys()
  } catch (e: unknown) {
    if (isUserCancelledPasskeyError(e)) {
      return
    }
    ElMessage.error(
      e instanceof Error ? e.message : t('profile.security.passkeys.dialog.bindFailed'),
    )
  } finally {
    registering.value = false
  }
}

async function handleRename(item: PasskeyItem) {
  try {
    const result = await ElMessageBox.prompt(
      t('profile.security.passkeys.renamePromptMessage'),
      t('profile.security.passkeys.renamePromptTitle'),
      {
        inputValue: item.name,
        confirmButtonText: t('common.actions.save'),
        cancelButtonText: t('common.actions.cancel'),
        inputValidator: (val: string) => {
          const trimmed = val.trim()
          if (!trimmed || trimmed.length > 64) {
            return t('profile.security.passkeys.renameInvalid')
          }
          return true
        },
      },
    )
    const nextName = result.value.trim()
    if (nextName === item.name) return
    const { data, error } = await api.PATCH('/api/v1/auth/passkeys/{id}', {
      params: { path: { id: item.id } },
      body: { name: nextName },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'profile.security.passkeys.renameFailed'))
    }
    item.name = data.name
    ElMessage.success(t('profile.security.passkeys.renameSuccess'))
  } catch (e: unknown) {
    if (e === 'cancel' || e === 'close') return
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.passkeys.renameFailed'))
  }
}

async function handleDelete(item: PasskeyItem) {
  try {
    await ElMessageBox.confirm(
      t('profile.security.passkeys.deleteConfirmMessage', { name: item.name }),
      t('profile.security.passkeys.deleteConfirmTitle'),
      {
        type: 'warning',
        confirmButtonText: t('profile.security.passkeys.delete'),
        cancelButtonText: t('common.actions.cancel'),
      },
    )
    const { error } = await api.DELETE('/api/v1/auth/passkeys/{id}', {
      params: { path: { id: item.id } },
    })
    if (error) {
      throw new Error(extractApiError(error, 'profile.security.passkeys.deleteFailed'))
    }
    items.value = items.value.filter((p) => p.id !== item.id)
    ElMessage.success(t('profile.security.passkeys.deleteSuccess'))
  } catch (e: unknown) {
    if (e === 'cancel' || e === 'close') return
    ElMessage.error(e instanceof Error ? e.message : t('profile.security.passkeys.deleteFailed'))
  }
}

watch(
  () => auth.user?.id,
  (id) => {
    if (id) void fetchPasskeys()
  },
)

onMounted(() => {
  void fetchPasskeys()
})

onBeforeUnmount(() => {
  if (cooldownTimer) {
    clearInterval(cooldownTimer)
    cooldownTimer = null
  }
})
</script>

<template>
  <div id="passkeys" class="block">
    <div class="pk-header">
      <div class="pk-title-group">
        <div class="pk-title-row">
          <h3 class="block-title">{{ t('profile.security.passkeys.title') }}</h3>
          <el-tag size="small" effect="plain" type="info">
            {{ t('profile.security.passkeys.countLabel', { count: items.length, max: maxCount }) }}
          </el-tag>
        </div>
        <p class="hint">{{ t('profile.security.passkeys.hint') }}</p>
      </div>
      <div v-if="passkeyActive" class="pk-header-actions">
        <el-button
          v-if="desktopMode"
          type="primary"
          plain
          @click="openPasskeyBindInBrowser"
        >
          {{ t('profile.security.passkeys.openInBrowser') }}
        </el-button>
        <el-button
          type="primary"
          :icon="Plus"
          :disabled="!canAddPasskey"
          @click="openAddDialog"
        >
          {{ t('profile.security.passkeys.addButton') }}
        </el-button>
      </div>
    </div>

    <el-alert
      v-if="!passkeyActive"
      type="info"
      :closable="false"
      show-icon
      :title="t('profile.security.passkeys.disabledNotice')"
      class="pk-alert"
    />
    <el-alert
      v-else-if="desktopMode"
      type="info"
      :closable="false"
      show-icon
      :title="t('profile.security.passkeys.desktopBindNotice')"
      class="pk-alert"
    />
    <el-alert
      v-else-if="!passkeySupported"
      type="warning"
      :closable="false"
      show-icon
      :title="t('profile.security.passkeys.unsupportedNotice')"
      class="pk-alert"
    />
    <el-alert
      v-else-if="!isEmailVerified"
      type="warning"
      :closable="false"
      show-icon
      :title="t('profile.security.passkeys.unverifiedLock')"
      class="pk-alert"
    />
    <el-alert
      v-else-if="isLimitReached"
      type="info"
      :closable="false"
      show-icon
      :title="t('profile.security.passkeys.limitReached', { max: maxCount })"
      class="pk-alert"
    />

    <div v-loading="loading" class="pk-list-wrap">
      <div v-if="!loading && items.length === 0" class="surface-card pk-empty">
        {{ t('profile.security.passkeys.empty') }}
      </div>
      <div v-else class="pk-list">
        <div v-for="item in items" :key="item.id" class="surface-card pk-card">
          <div class="pk-main">
            <div class="pk-name-row">
              <el-icon class="pk-icon"><Key /></el-icon>
              <span class="pk-name">{{ item.name }}</span>
              <el-tag size="small" effect="plain">
                {{ item.provider_name || t('profile.security.passkeys.providerUnknown') }}
              </el-tag>
              <el-tag
                size="small"
                effect="plain"
                :type="item.backup_state ? 'success' : 'info'"
              >
                {{
                  item.backup_state
                    ? t('profile.security.passkeys.synced')
                    : t('profile.security.passkeys.deviceBound')
                }}
              </el-tag>
            </div>
            <div class="pk-meta">
              <span v-if="formatPasskeyEnvironment(item.device_os, item.device_browser)">
                {{ formatPasskeyEnvironment(item.device_os, item.device_browser) }}
              </span>
              <span class="tabular-nums">
                {{ t('profile.security.passkeys.createdAt', { time: formatDateTime(item.created_at, false) }) }}
              </span>
              <span class="tabular-nums">
                {{
                  item.last_used_at
                    ? t('profile.security.passkeys.lastUsedAt', { time: formatDateTime(item.last_used_at, false) })
                    : t('profile.security.passkeys.neverUsed')
                }}
              </span>
            </div>
          </div>
          <div class="pk-actions">
            <el-button size="small" :icon="Edit" @click="handleRename(item)">
              {{ t('profile.security.passkeys.rename') }}
            </el-button>
            <el-button size="small" type="danger" plain :icon="Delete" @click="handleDelete(item)">
              {{ t('profile.security.passkeys.delete') }}
            </el-button>
          </div>
        </div>
      </div>
    </div>

    <el-dialog
      v-model="dialogVisible"
      :title="t('profile.security.passkeys.dialog.title')"
      width="480px"
      :close-on-click-modal="false"
    >
      <el-steps :active="bindStep" simple class="pk-steps">
        <el-step :title="t('profile.security.passkeys.dialog.stepVerify')" />
        <el-step :title="t('profile.security.passkeys.dialog.stepCreate')" />
      </el-steps>

      <div v-if="bindStep === 0" class="pk-step-body">
        <p class="pk-step-desc">
          {{ t('profile.security.passkeys.dialog.step1Desc', { email: maskedEmail }) }}
        </p>

        <el-form label-position="top" @submit.prevent="handleRequestBindTicket">
          <el-form-item :label="t('profile.security.passkeys.dialog.currentPassword')">
            <el-input
              v-model="bindForm.password"
              type="password"
              show-password
              autocomplete="current-password"
              :placeholder="t('profile.security.passkeys.dialog.currentPasswordPlaceholder')"
            />
          </el-form-item>

          <el-form-item v-if="isImageCaptcha" :label="t('auth.login.captcha')">
            <div class="captcha-row">
              <el-input
                v-model="bindForm.captcha_code"
                :placeholder="t('auth.login.captchaPlaceholder')"
              />
              <img
                v-if="captchaImg"
                :src="captchaImg"
                alt="captcha"
                class="captcha-img"
                :title="t('auth.login.captchaRefresh')"
                @click="refreshCaptcha"
              />
            </div>
          </el-form-item>

          <el-form-item v-else-if="isTurnstile" :label="t('auth.turnstile.label')">
            <TurnstileWidget
              v-if="turnstileSiteKey"
              ref="turnstileRef"
              v-model="bindForm.turnstile_token"
              :site-key="turnstileSiteKey"
              action="email_code"
            />
            <el-alert
              v-else
              :title="t('auth.turnstile.notConfigured')"
              type="warning"
              :closable="false"
              show-icon
            />
          </el-form-item>

          <el-form-item :label="t('profile.security.passkeys.dialog.emailCode')">
            <div class="code-row">
              <el-input
                v-model="bindForm.email_code"
                maxlength="6"
                :placeholder="t('profile.security.passkeys.dialog.emailCodePlaceholder')"
              />
              <el-button
                :loading="sendingCode"
                :disabled="sendCodeDisabled"
                @click="handleSendAddPasskeyCode"
              >
                {{
                  cooldown > 0
                    ? t('profile.security.resendCountdown', { seconds: cooldown })
                    : t('profile.security.sendCode')
                }}
              </el-button>
            </div>
          </el-form-item>
        </el-form>
      </div>

      <div v-else class="pk-step-body">
        <el-alert
          type="success"
          :closable="false"
          show-icon
          :title="t('profile.security.passkeys.dialog.ticketReadyHint')"
          class="pk-alert"
        />
        <el-form label-position="top" @submit.prevent="handleCreatePasskey">
          <el-form-item :label="t('profile.security.passkeys.dialog.nameLabel')">
            <el-input
              v-model="bindForm.name"
              maxlength="64"
              show-word-limit
              :placeholder="t('profile.security.passkeys.dialog.namePlaceholder')"
            />
          </el-form-item>
        </el-form>
      </div>

      <template #footer>
        <template v-if="bindStep === 0">
          <el-button @click="dialogVisible = false">{{ t('common.actions.cancel') }}</el-button>
          <el-button
            type="primary"
            :loading="verifyingTicket"
            @click="handleRequestBindTicket"
          >
            {{ t('profile.security.passkeys.dialog.verifyAndContinue') }}
          </el-button>
        </template>
        <template v-else>
          <el-button :disabled="registering" @click="backToStepOne">
            {{ t('profile.security.passkeys.dialog.reverifyButton') }}
          </el-button>
          <el-button
            type="primary"
            :icon="Key"
            :loading="registering"
            @click="handleCreatePasskey"
          >
            {{ t('profile.security.passkeys.dialog.createButton') }}
          </el-button>
        </template>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.block {
  margin-bottom: var(--space-8);
}

.pk-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: var(--space-4);
  flex-wrap: wrap;
  margin-bottom: var(--space-3);
}

.pk-header-actions {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.pk-title-group {
  min-width: 0;
  flex: 1;
}

.pk-title-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-1);
}

.block-title {
  margin: 0;
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
}

.hint {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.pk-alert {
  margin-bottom: var(--space-4);
}

.pk-list-wrap {
  min-height: 56px;
}

.pk-empty {
  padding: var(--space-5);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  text-align: center;
}

.pk-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.pk-card {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-4) var(--space-5);
  flex-wrap: wrap;
}

.pk-main {
  min-width: 0;
  flex: 1;
}

.pk-name-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  margin-bottom: var(--space-1);
}

.pk-icon {
  color: var(--brand-primary);
  flex-shrink: 0;
}

.pk-name {
  font-size: var(--fs-md);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
  word-break: break-word;
}

.pk-meta {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.pk-actions {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
}

.pk-steps {
  margin-bottom: var(--space-5);
}

.pk-step-body {
  padding-top: var(--space-1);
}

.pk-step-desc {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.captcha-row,
.code-row {
  display: flex;
  gap: var(--space-2);
  width: 100%;
}

.captcha-img {
  height: 32px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-default);
  cursor: pointer;
}
</style>
