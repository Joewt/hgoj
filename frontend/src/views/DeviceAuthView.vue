<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { CircleCheck, Monitor } from '@element-plus/icons-vue'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const userCode = ref(typeof route.query.code === 'string' ? route.query.code.toUpperCase() : '')
const approving = ref(false)
const approvedClient = ref<string | null>(null)

const signedInDisplay = computed(() => {
  if (!auth.user) return ''
  return auth.user.nickname
    ? `${auth.user.nickname} (${auth.user.username})`
    : auth.user.username
})

function goLogin() {
  router.push({
    path: '/login',
    query: { redirect: route.fullPath },
  })
}

async function handleApprove() {
  const trimmed = userCode.value.trim().toUpperCase()
  if (!trimmed) {
    ElMessage.warning(t('auth.deviceAuth.codeRequired'))
    return
  }

  approving.value = true
  try {
    if (!auth.csrfToken) {
      await auth.fetchMe()
    }
    const { data, error } = await api.POST('/api/v1/auth/device/approve', {
      body: { user_code: trimmed },
    })
    if (error || !data) {
      throw new Error(extractApiError(error, 'auth.deviceAuth.approveFailed'))
    }
    approvedClient.value = data.client_name
    ElMessage.success(t('auth.deviceAuth.approveSuccessTitle'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.deviceAuth.approveFailed'))
  } finally {
    approving.value = false
  }
}

onMounted(async () => {
  if (!auth.initialized) {
    await auth.fetchMe()
  }
})
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <div class="header-row">
        <el-icon class="header-icon"><Monitor /></el-icon>
        <h1>{{ t('auth.deviceAuth.title') }}</h1>
      </div>
      <p class="sub">{{ t('auth.deviceAuth.subtitle') }}</p>

      <div v-if="approvedClient" class="result-box">
        <el-icon class="result-icon"><CircleCheck /></el-icon>
        <h2>{{ t('auth.deviceAuth.approveSuccessTitle') }}</h2>
        <p class="result-desc">
          {{ t('auth.deviceAuth.approveSuccessDesc', { client: approvedClient }) }}
        </p>
        <el-button type="primary" class="action-btn" @click="router.push('/')">
          {{ t('auth.deviceAuth.backHome') }}
        </el-button>
      </div>

      <div v-else-if="!auth.isLoggedIn" class="login-prompt">
        <el-alert
          :title="t('auth.deviceAuth.loginRequiredTitle')"
          :description="t('auth.deviceAuth.loginRequiredDesc')"
          type="info"
          :closable="false"
          show-icon
          class="info-alert"
        />
        <el-button type="primary" class="action-btn" @click="goLogin">
          {{ t('auth.deviceAuth.goLogin') }}
        </el-button>
      </div>

      <el-form v-else label-position="top" @submit.prevent="handleApprove">
        <p class="signed-in-hint">
          {{ t('auth.deviceAuth.signedInAs', { user: signedInDisplay }) }}
        </p>

        <el-form-item :label="t('auth.deviceAuth.codeLabel')">
          <el-input
            v-model="userCode"
            maxlength="12"
            class="code-input mono"
            :placeholder="t('auth.deviceAuth.codePlaceholder')"
          />
        </el-form-item>

        <el-alert
          :title="t('auth.deviceAuth.securityHint')"
          type="warning"
          :closable="false"
          show-icon
          class="info-alert"
        />

        <el-button type="primary" native-type="submit" :loading="approving" class="action-btn">
          {{ t('auth.deviceAuth.approveButton') }}
        </el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.auth-wrap {
  position: relative;
  min-height: calc(100vh - var(--nav-height));
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-6);
}

.auth-card {
  width: 100%;
  max-width: 440px;
  padding: var(--space-8);
}

.header-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.header-icon {
  font-size: var(--fs-2xl);
  color: var(--brand-primary);
}

.auth-card h1 {
  margin: 0;
  font-size: var(--fs-2xl);
  font-weight: var(--fw-bold);
}

.sub {
  margin: var(--space-2) 0 var(--space-5);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}

.signed-in-hint {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
}

.code-input :deep(.el-input__inner) {
  font-size: var(--fs-xl);
  font-weight: var(--fw-bold);
  letter-spacing: 0.14em;
  text-align: center;
  text-transform: uppercase;
}

.info-alert {
  margin-bottom: var(--space-4);
}

.action-btn {
  width: 100%;
}

.result-box {
  text-align: center;
  padding: var(--space-4) 0 var(--space-2);
}

.result-icon {
  font-size: var(--fs-3xl);
  color: var(--verdict-ac);
  margin-bottom: var(--space-2);
}

.result-box h2 {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
}

.result-desc {
  margin: 0 0 var(--space-5);
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: var(--lh-normal);
}
</style>
