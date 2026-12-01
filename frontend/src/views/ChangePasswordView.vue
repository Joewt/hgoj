<script setup lang="ts">
import { reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const loading = ref(false)
const form = reactive({
  old_password: '',
  new_password: '',
  confirm_password: '',
})

async function handleSubmit() {
  if (form.new_password !== form.confirm_password) {
    ElMessage.warning(t('auth.changePassword.mismatch'))
    return
  }
  loading.value = true
  try {
    await auth.changePassword({
      old_password: form.old_password,
      new_password: form.new_password,
    })
    ElMessage.success(t('auth.changePassword.success'))
    router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.changePassword.failed'))
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>{{ t('auth.changePassword.title') }}</h1>
      <p v-if="auth.user?.must_change_password" class="warn-banner">
        {{ t('auth.changePassword.mustChange') }}
      </p>
      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item :label="t('auth.changePassword.current')">
          <el-input v-model="form.old_password" type="password" show-password />
        </el-form-item>
        <el-form-item :label="t('auth.changePassword.newPassword')">
          <el-input v-model="form.new_password" type="password" show-password />
        </el-form-item>
        <el-form-item :label="t('auth.changePassword.confirm')">
          <el-input v-model="form.confirm_password" type="password" show-password />
        </el-form-item>
        <el-button type="primary" native-type="submit" :loading="loading" class="w-full">
          {{ t('auth.changePassword.submit') }}
        </el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.auth-wrap {
  min-height: calc(100vh - 56px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}
.auth-card {
  width: 100%;
  max-width: 400px;
  padding: 28px;
}
.auth-card h1 {
  margin: 0 0 16px;
  font-size: var(--fs-2xl);
  font-weight: 700;
}
.warn-banner {
  padding: 10px 12px;
  border-radius: var(--radius-md);
  background: var(--verdict-tle-bg);
  color: var(--verdict-tle);
  font-size: var(--fs-sm);
  margin-bottom: 14px;
}
</style>