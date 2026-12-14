<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave, useRoute, useRouter, type LocationQueryRaw } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  api,
  extractApiError,
  type AdminSiteSettings,
  type AvatarProvider,
  type CaptchaProvider,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { useThemeStore } from '@/stores/theme'
import type { ThemeId } from '@/constants/themes'
import AdminStoragePanel from './AdminStoragePanel.vue'
import SiteBasicTab from './settings/SiteBasicTab.vue'
import SiteAppearanceTab from './settings/SiteAppearanceTab.vue'
import SiteSecurityTab from './settings/SiteSecurityTab.vue'
import SiteRanklistTab from './settings/SiteRanklistTab.vue'
import SiteAvatarTab from './settings/SiteAvatarTab.vue'
import SitePasskeyTab from './settings/SitePasskeyTab.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const theme = useThemeStore()

const loading = ref(false)

const SETTINGS_TABS = [
  'basic',
  'appearance',
  'security',
  'ranklist',
  'avatar',
  'passkey',
  'storage',
] as const
type SettingsTab = (typeof SETTINGS_TABS)[number]
type SettingsGroup = Exclude<SettingsTab, 'storage'>

const GROUPS: SettingsGroup[] = ['basic', 'appearance', 'security', 'ranklist', 'avatar', 'passkey']

/** 读取 ?tab=，未识别时回退到基础信息页签。 */
function normalizeTab(value: unknown): SettingsTab {
  return typeof value === 'string' && (SETTINGS_TABS as readonly string[]).includes(value)
    ? (value as SettingsTab)
    : 'basic'
}

const activeTab = ref<SettingsTab>(normalizeTab(route.query.tab))

interface SettingsForm {
  name: string
  default_theme: ThemeId
  registration_enabled: boolean
  captcha_provider: CaptchaProvider
  email_verification_required: boolean
  ranklist_exclude_staff: boolean
  avatar_provider: AvatarProvider
  passkey_enabled: boolean
}

type FormKey = keyof SettingsForm

const GROUP_FIELDS: Record<SettingsGroup, FormKey[]> = {
  basic: ['name'],
  appearance: ['default_theme'],
  security: ['registration_enabled', 'captcha_provider', 'email_verification_required'],
  ranklist: ['ranklist_exclude_staff'],
  avatar: ['avatar_provider'],
  passkey: ['passkey_enabled'],
}

function defaultForm(): SettingsForm {
  return {
    name: 'HGOJ',
    default_theme: 'classic',
    registration_enabled: true,
    captcha_provider: 'image',
    email_verification_required: false,
    ranklist_exclude_staff: false,
    avatar_provider: 'cravatar',
    passkey_enabled: true,
  }
}

const form = reactive<SettingsForm>(defaultForm())
const baseline = reactive<SettingsForm>(defaultForm())

const saving = reactive<Record<SettingsGroup, boolean>>({
  basic: false,
  appearance: false,
  security: false,
  ranklist: false,
  avatar: false,
  passkey: false,
})

// ---------------------------------------------------------------------------
// Read-only runtime state (not saved through the settings form)
// ---------------------------------------------------------------------------
const turnstileConfigured = ref(false)
const turnstileSiteKey = ref<string | null>(null)
const mailConfigured = ref(false)
const passkeyConfigured = ref(false)
const passkeyActive = ref(false)
const passkeyRpId = ref<string | null>(null)
const passkeyRpOrigins = ref<string[]>([])

function applyReadonly(data: AdminSiteSettings) {
  turnstileConfigured.value = Boolean(data.turnstile_configured)
  turnstileSiteKey.value = data.turnstile_site_key ?? null
  mailConfigured.value = Boolean(data.mail_configured)
  passkeyConfigured.value = Boolean(data.passkey_configured)
  passkeyActive.value = Boolean(data.passkey_active)
  passkeyRpId.value = data.passkey_rp_id ?? null
  passkeyRpOrigins.value = data.passkey_rp_origins ?? []
}

function snapshotBaseline() {
  for (const key of Object.keys(form) as FormKey[]) {
    Object.assign(baseline, { [key]: form[key] })
  }
}

function applySettings(data: AdminSiteSettings) {
  form.name = data.name
  form.default_theme = data.default_theme ?? 'classic'
  form.registration_enabled = data.registration_enabled
  form.captcha_provider = data.captcha_provider ?? (data.captcha_enabled ? 'image' : 'none')
  form.email_verification_required = Boolean(data.email_verification_required)
  form.ranklist_exclude_staff = Boolean(data.ranklist_exclude_staff)
  form.avatar_provider = data.avatar_provider ?? 'cravatar'
  form.passkey_enabled = Boolean(data.passkey_enabled)
  applyReadonly(data)
  snapshotBaseline()
}

/** 局部保存成功后只回写该组字段，避免覆盖其他页签未保存的编辑。 */
function applyGroup(data: AdminSiteSettings, group: SettingsGroup) {
  for (const key of GROUP_FIELDS[group]) {
    if (key === 'name') form.name = data.name
    else if (key === 'default_theme') form.default_theme = data.default_theme ?? 'classic'
    else if (key === 'registration_enabled') form.registration_enabled = data.registration_enabled
    else if (key === 'captcha_provider') {
      form.captcha_provider = data.captcha_provider ?? (data.captcha_enabled ? 'image' : 'none')
    } else if (key === 'email_verification_required') {
      form.email_verification_required = Boolean(data.email_verification_required)
    } else if (key === 'ranklist_exclude_staff') {
      form.ranklist_exclude_staff = Boolean(data.ranklist_exclude_staff)
    } else if (key === 'avatar_provider') {
      form.avatar_provider = data.avatar_provider ?? 'cravatar'
    } else {
      form.passkey_enabled = Boolean(data.passkey_enabled)
    }
    Object.assign(baseline, { [key]: form[key] })
  }
  applyReadonly(data)
}

// ---------------------------------------------------------------------------
// Dirty tracking
// ---------------------------------------------------------------------------
function isDirty(group: SettingsGroup): boolean {
  return GROUP_FIELDS[group].some((key) => form[key] !== baseline[key])
}

/** 存储面板自带保存按钮，由它上报自身是否有未保存改动。 */
const storageDirty = ref(false)

const hasDirty = computed(() => GROUPS.some((group) => isDirty(group)) || storageDirty.value)

// ---------------------------------------------------------------------------
// Load & save
// ---------------------------------------------------------------------------
onMounted(async () => {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/settings')
    if (data) applySettings(data)
  } finally {
    loading.value = false
  }
})

async function saveGroup(group: SettingsGroup) {
  if (group === 'basic' && !form.name.trim()) {
    ElMessage.warning(t('adminSettings.nameRequired'))
    return
  }
  if (group === 'passkey' && !passkeyConfigured.value) return

  saving[group] = true
  try {
    let body: Record<string, unknown>
    if (group === 'basic') {
      body = { name: form.name.trim() }
    } else if (group === 'appearance') {
      body = { default_theme: form.default_theme }
    } else if (group === 'security') {
      body = {
        registration_enabled: form.registration_enabled,
        captcha_provider: form.captcha_provider,
        email_verification_required: form.email_verification_required,
      }
    } else if (group === 'ranklist') {
      body = { ranklist_exclude_staff: form.ranklist_exclude_staff }
    } else if (group === 'avatar') {
      body = { avatar_provider: form.avatar_provider }
    } else {
      body = { passkey_enabled: form.passkey_enabled }
    }

    const { data, error } = await api.PATCH('/api/v1/admin/settings', {
      body: body as never,
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    applyGroup(data, group)
    if (group === 'basic') await auth.fetchMe()
    if (group === 'appearance') {
      auth.site.default_theme = data.default_theme
      theme.applySiteDefault(data.default_theme)
    }
    ElMessage.success(t('adminSettings.saved'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving[group] = false
  }
}

// ---------------------------------------------------------------------------
// ?tab= deep link: read, react to history/URL changes, write back
// ---------------------------------------------------------------------------
watch(
  () => route.query.tab,
  (value) => {
    const next = normalizeTab(value)
    if (next === activeTab.value) return
    activeTab.value = next
  },
)

watch(activeTab, (tab) => {
  if (normalizeTab(route.query.tab) === tab) return
  const query: LocationQueryRaw = { ...route.query }
  if (tab === 'basic') delete query.tab
  else query.tab = tab
  void router.replace({ query })
})

// ---------------------------------------------------------------------------
// Leave protection
// ---------------------------------------------------------------------------
onBeforeRouteLeave(async () => {
  if (!hasDirty.value) return true
  try {
    await ElMessageBox.confirm(
      t('adminSettings.leaveConfirmMessage'),
      t('adminSettings.leaveConfirmTitle'),
      {
        confirmButtonText: t('adminSettings.leaveConfirmLeave'),
        cancelButtonText: t('adminSettings.leaveConfirmStay'),
        type: 'warning',
      },
    )
    return true
  } catch {
    return false
  }
})
</script>

<template>
  <div v-loading="loading">
    <h1 class="title">{{ t('adminSettings.title') }}</h1>
    <p class="sub">{{ t('adminSettings.subtitle') }}</p>

    <div class="surface-card settings-card">
      <el-tabs v-model="activeTab">
        <el-tab-pane name="basic" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.basic') }}
              <span
                v-if="isDirty('basic')"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <SiteBasicTab
            v-model:name="form.name"
            :saving="saving.basic"
            @save="saveGroup('basic')"
          />
        </el-tab-pane>

        <el-tab-pane name="appearance" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.appearance') }}
              <span
                v-if="isDirty('appearance')"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <SiteAppearanceTab
            v-model="form.default_theme"
            :current-default="baseline.default_theme"
            :saving="saving.appearance"
            @save="saveGroup('appearance')"
          />
        </el-tab-pane>

        <el-tab-pane name="security" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.security') }}
              <span
                v-if="isDirty('security')"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <SiteSecurityTab
            v-model:registration-enabled="form.registration_enabled"
            v-model:captcha-provider="form.captcha_provider"
            v-model:email-verification-required="form.email_verification_required"
            :turnstile-configured="turnstileConfigured"
            :turnstile-site-key="turnstileSiteKey"
            :mail-configured="mailConfigured"
            :saving="saving.security"
            @save="saveGroup('security')"
          />
        </el-tab-pane>

        <el-tab-pane name="ranklist" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.ranklist') }}
              <span
                v-if="isDirty('ranklist')"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <SiteRanklistTab
            v-model:ranklist-exclude-staff="form.ranklist_exclude_staff"
            :saving="saving.ranklist"
            @save="saveGroup('ranklist')"
          />
        </el-tab-pane>

        <el-tab-pane name="avatar" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.avatar') }}
              <span
                v-if="isDirty('avatar')"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <SiteAvatarTab
            v-model:avatar-provider="form.avatar_provider"
            :saving="saving.avatar"
            @save="saveGroup('avatar')"
          />
        </el-tab-pane>

        <el-tab-pane name="passkey" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.passkey') }}
              <span
                v-if="isDirty('passkey')"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <SitePasskeyTab
            v-model:passkey-enabled="form.passkey_enabled"
            :passkey-configured="passkeyConfigured"
            :passkey-active="passkeyActive"
            :passkey-rp-id="passkeyRpId"
            :passkey-rp-origins="passkeyRpOrigins"
            :saving="saving.passkey"
            @save="saveGroup('passkey')"
          />
        </el-tab-pane>

        <el-tab-pane name="storage" lazy>
          <template #label>
            <span class="tab-label">
              {{ t('adminSettings.tabs.storage') }}
              <span
                v-if="storageDirty"
                class="dirty-dot"
                role="img"
                :aria-label="t('adminSettings.unsavedDot')"
              />
            </span>
          </template>
          <AdminStoragePanel embedded @dirty-change="storageDirty = $event" />
        </el-tab-pane>
      </el-tabs>
    </div>
  </div>
</template>

<style scoped>
.title {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: 700;
}
.sub {
  margin: var(--space-1) 0 var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.settings-card {
  padding: var(--space-3) var(--space-5) var(--space-5);
  max-width: 880px;
}
.tab-label {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}
.dirty-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--brand-primary);
}
</style>
