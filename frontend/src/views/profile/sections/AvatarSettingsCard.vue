<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Upload, Delete } from '@element-plus/icons-vue'
import { api, extractApiError, type Schemas } from '@/api/client'
import { uploadAvatar } from '@/api/assets'
import { useAuthStore } from '@/stores/auth'
import UserAvatar from '@/components/UserAvatar.vue'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()
const auth = useAuthStore()
const status = ref<Schemas['AvatarStatusResponse'] | null>(null)
const loading = ref(false)
const uploading = ref(false)
const input = ref<HTMLInputElement | null>(null)

const previewUrl = computed(() => status.value?.approved?.url ?? auth.user?.avatar_url ?? null)

async function load() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/users/me/avatar')
    status.value = data ?? null
  } finally {
    loading.value = false
  }
}

function pick() {
  input.value?.click()
}

async function onFile(event: Event) {
  const target = event.target as HTMLInputElement
  const file = target.files?.[0]
  target.value = ''
  if (!file) return
  if (file.size > 2 * 1024 * 1024) {
    ElMessage.error(t('profile.avatar.tooLarge'))
    return
  }
  uploading.value = true
  try {
    const result = await uploadAvatar(file, auth.csrfToken, t('profile.avatar.uploadFailed'))
    status.value = result.avatar
    await auth.fetchMe()
    if (result.status === 'pending') ElMessage.success(t('profile.avatar.pendingSubmitted'))
    else ElMessage.success(t('profile.avatar.updated'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('profile.avatar.uploadFailed'))
  } finally {
    uploading.value = false
  }
}

async function removeCustom() {
  try {
    await ElMessageBox.confirm(t('profile.avatar.removeConfirm'), t('profile.avatar.removeTitle'), { type: 'warning' })
    const { error } = await api.DELETE('/api/v1/users/me/avatar')
    if (error) throw new Error(extractApiError(error, 'profile.avatar.removeFailed'))
    ElMessage.success(t('profile.avatar.removed'))
    await Promise.all([load(), auth.fetchMe()])
  } catch (e: unknown) {
    if (e !== 'cancel') ElMessage.error(e instanceof Error ? e.message : t('profile.avatar.removeFailed'))
  }
}

async function cancelPending() {
  const { error } = await api.DELETE('/api/v1/users/me/avatar/pending')
  if (error) {
    ElMessage.error(extractApiError(error, 'profile.avatar.cancelFailed'))
    return
  }
  ElMessage.success(t('profile.avatar.canceled'))
  await load()
}

onMounted(load)
</script>

<template>
  <div v-loading="loading" class="surface-card avatar-card">
    <div class="avatar-left">
      <UserAvatar :url="previewUrl" :username="auth.user?.username ?? ''" :name="auth.user?.nickname" size="lg" />
      <div v-if="status?.pending" class="pending-preview">
        <img :src="status.pending.thumb_url" :alt="t('profile.avatar.pendingPreview')" class="pending-img" />
        <span class="pending-label">{{ t('profile.avatar.pendingPreview') }}</span>
      </div>
    </div>
    <div class="avatar-main">
      <h3 class="title">{{ t('profile.avatar.title') }}</h3>
      <p class="hint">{{ t('profile.avatar.hint') }}</p>

      <el-tag v-if="status?.pending" type="warning" effect="plain" class="status-tag">
        {{ t('profile.avatar.pendingSince', { date: formatDateTime(status.pending.submitted_at) }) }}
      </el-tag>
      <el-tag v-else-if="status?.rejected" type="danger" effect="plain" class="status-tag">
        {{ t('profile.avatar.rejected', { reason: status.rejected.reason || t('profile.avatar.noReason') }) }}
      </el-tag>
      <el-tag v-else-if="status?.is_custom" type="success" effect="plain" class="status-tag">
        {{ t('profile.avatar.customActive') }}
      </el-tag>

      <div class="actions">
        <el-button :icon="Upload" :loading="uploading" :disabled="!status?.can_upload" @click="pick">
          {{ status?.review_required ? t('profile.avatar.submit') : t('profile.avatar.upload') }}
        </el-button>
        <el-button v-if="status?.pending" :loading="uploading" @click="cancelPending">{{ t('profile.avatar.cancelPending') }}</el-button>
        <el-button v-if="status?.is_custom" type="danger" plain :icon="Delete" @click="removeCustom">{{ t('profile.avatar.remove') }}</el-button>
      </div>

      <p v-if="status && !status.upload_enabled" class="warning">{{ t('profile.avatar.disabled') }}</p>
      <p v-else-if="status && !status.can_upload" class="warning">{{ t('profile.avatar.verifyFirst') }}</p>
      <p v-else-if="status" class="hint small">{{ t('profile.avatar.requirements') }}</p>

      <input ref="input" type="file" accept="image/png,image/jpeg,image/webp,image/gif" class="hidden-input" @change="onFile" />
    </div>
  </div>
</template>

<style scoped>
.avatar-card {
  display: flex;
  gap: var(--space-5);
  align-items: flex-start;
  padding: var(--space-5);
  margin-bottom: var(--space-8);
}
.avatar-left {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
}
.pending-preview {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-1);
}
.pending-img {
  width: 48px;
  height: 48px;
  border-radius: 50%;
  object-fit: cover;
  border: 2px dashed var(--accent-amber);
}
.pending-label {
  font-size: var(--fs-2xs);
  color: var(--text-tertiary);
}
.avatar-main {
  flex: 1;
  min-width: 0;
}
.title {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-lg);
}
.hint {
  margin: 0 0 var(--space-3);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}
.small {
  font-size: var(--fs-xs);
}
.status-tag {
  margin-bottom: var(--space-3);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-2);
}
.warning {
  margin: var(--space-2) 0 0;
  font-size: var(--fs-sm);
  color: var(--accent-amber);
}
.hidden-input {
  display: none;
}
@media (max-width: 767.98px) {
  .avatar-card {
    flex-direction: column;
  }
}
</style>
