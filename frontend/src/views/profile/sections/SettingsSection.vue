<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave } from 'vue-router'
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import { maskEmail } from '@/utils/avatar'
import UserAvatar from '@/components/UserAvatar.vue'
import { formatDateTime } from '@/i18n/datetime'
import SectionHeader from '../SectionHeader.vue'
import AvatarSettingsCard from './AvatarSettingsCard.vue'

const BIO_MAX = 160

const { t } = useI18n()
const auth = useAuthStore()
const formRef = ref<FormInstance>()
const saving = ref(false)
const registeredAt = ref<string | null>(null)

const form = reactive({ nickname: '', school: '', bio: '' })
const baseline = ref({ nickname: '', school: '', bio: '' })

function resetFromUser() {
  const u = auth.user
  if (!u) return
  const snapshot = { nickname: u.nickname, school: u.school ?? '', bio: u.bio ?? '' }
  Object.assign(form, snapshot)
  baseline.value = { ...snapshot }
}
watch(() => auth.user, resetFromUser, { immediate: true })

const dirty = computed(
  () =>
    form.nickname !== baseline.value.nickname ||
    form.school !== baseline.value.school ||
    form.bio !== baseline.value.bio,
)

const rules = computed<FormRules>(() => ({
  nickname: [{ required: true, whitespace: true, message: t('profile.settings.nicknameRequired'), trigger: 'blur' }],
}))

const avatarUrl = computed(() => {
  switch (auth.site.avatar_provider) {
    case 'gravatar':
      return 'https://gravatar.com'
    case 'none':
      return null
    default:
      return 'https://cravatar.cn'
  }
})

const maskedEmail = computed(() => maskEmail(auth.user?.email ?? ''))

async function loadRegisteredAt() {
  const uid = auth.user?.id
  if (!uid) return
  const { data } = await api.GET('/api/v1/users/{id}', { params: { path: { id: uid } } })
  registeredAt.value = data?.created_at ?? null
}
loadRegisteredAt()

async function save() {
  if (!formRef.value) return
  const ok = await formRef.value.validate().catch(() => false)
  if (!ok) return
  saving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/users/me', {
      body: { nickname: form.nickname.trim(), school: form.school.trim() || null, bio: form.bio.trim() },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    auth.user = data
    resetFromUser()
    ElMessage.success(t('profile.messages.updated'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

onBeforeRouteLeave(async () => {
  if (!dirty.value) return true
  try {
    await ElMessageBox.confirm(t('profile.settings.unsavedConfirm'), t('profile.settings.unsavedTitle'), {
      confirmButtonText: t('profile.settings.leave'),
      cancelButtonText: t('profile.settings.stay'),
      type: 'warning',
    })
    return true
  } catch {
    return false
  }
})
</script>

<template>
  <section v-if="auth.user">
    <SectionHeader :title="t('profile.menu.settings')" />

    <el-alert
      v-if="!auth.user.email_verified"
      type="warning"
      :closable="false"
      show-icon
      class="unverified-alert"
    >
      <template #title>
        <span>{{
          auth.isEmailRestricted
            ? t('profile.security.settingsRestrictedHint')
            : t('profile.security.unverifiedBanner')
        }}</span>
        <router-link to="/profile/security" class="verify-link">
          {{ t('profile.security.goVerify') }} →
        </router-link>
      </template>
    </el-alert>

    <div class="form-grid block">
      <el-form ref="formRef" :model="form" :rules="rules" label-position="top" class="profile-form" @submit.prevent="save">
        <el-form-item :label="t('common.fields.nickname')" prop="nickname">
          <el-input v-model="form.nickname" maxlength="64" />
          <div class="help">{{ t('profile.settings.nicknameHelp') }}</div>
        </el-form-item>
        <el-form-item :label="t('profile.settings.bio')" prop="bio">
          <el-input
            v-model="form.bio"
            type="textarea"
            :rows="3"
            :maxlength="BIO_MAX"
            show-word-limit
            :placeholder="t('profile.settings.bioPlaceholder')"
          />
          <div class="help">{{ t('profile.settings.bioHelp') }}</div>
        </el-form-item>
        <el-form-item :label="t('common.fields.school')" prop="school">
          <el-input v-model="form.school" maxlength="128" />
        </el-form-item>
        <el-button
          type="primary"
          native-type="submit"
          :loading="saving"
          :disabled="!dirty || auth.isEmailRestricted"
        >
          {{ t('common.actions.saveChanges') }}
        </el-button>
      </el-form>

      <div class="avatar-col">
        <div class="label">{{ t('profile.settings.avatar') }}</div>
        <div class="avatar-box">
          <UserAvatar :url="auth.user.avatar_url" :username="auth.user.username" :name="auth.user.nickname" size="xl" />
          <a v-if="avatarUrl" :href="avatarUrl" target="_blank" rel="noopener noreferrer" class="avatar-link">
            {{ t('profile.settings.avatarGo') }} ↗
          </a>
        </div>
      </div>
    </div>

    <AvatarSettingsCard />

    <div class="block">
      <h3 class="block-title">{{ t('profile.settings.accountInfo') }}</h3>
      <el-descriptions :column="1" border class="account">
        <el-descriptions-item :label="t('profile.settings.username')">
          <span class="mono">{{ auth.user.username }}</span>
        </el-descriptions-item>
        <el-descriptions-item :label="t('profile.settings.email')">
          <span class="email">{{ maskedEmail }}</span>
          <el-tag size="small" effect="plain" :type="auth.user.email_verified ? 'success' : 'warning'">
            {{ auth.user.email_verified ? t('profile.settings.verified') : t('profile.settings.unverified') }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('profile.settings.role')">
          {{ t(`common.role.${auth.user.role}`) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('profile.settings.registeredAt')">
          <span class="tabular-nums">{{ formatDateTime(registeredAt, false) }}</span>
        </el-descriptions-item>
      </el-descriptions>
    </div>
  </section>
</template>

<style scoped>
.block {
  margin-bottom: var(--space-8);
}
.unverified-alert {
  margin-bottom: var(--space-5);
}
.verify-link {
  margin-left: var(--space-2);
  color: var(--brand-primary);
  font-weight: var(--fw-semibold);
  text-decoration: none;
}
.verify-link:hover {
  text-decoration: underline;
}
.block-title {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
}
.form-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 220px;
  gap: var(--space-8);
}
.profile-form {
  max-width: 520px;
}
.help {
  width: 100%;
  margin-top: var(--space-1);
  font-size: var(--fs-xs);
  line-height: var(--lh-normal);
  color: var(--text-secondary);
}
.help p {
  margin: 0 0 var(--space-1);
}
.help a {
  color: var(--brand-primary);
}
.label {
  margin-bottom: var(--space-2);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}
.avatar-box {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.avatar-link {
  font-size: var(--fs-xs);
  color: var(--brand-primary);
  text-decoration: none;
}
.avatar-link:hover {
  text-decoration: underline;
}
.email {
  margin-right: var(--space-2);
}
.account :deep(.el-descriptions__label) {
  width: 120px;
}
@media (max-width: 1023.98px) {
  .form-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-5);
  }
  .avatar-col {
    order: -1;
  }
  .avatar-box {
    flex-direction: row;
    align-items: center;
  }
  .avatar-box :deep(.user-avatar) {
    width: 72px;
    height: 72px;
  }
}
</style>
