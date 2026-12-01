<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { ElMessage, type FormInstance, type FormRules } from 'element-plus'
import { useAuthStore } from '@/stores/auth'
import { maskEmail } from '@/utils/avatar'
import SectionHeader from '../SectionHeader.vue'

const { t } = useI18n()
const router = useRouter()
const auth = useAuthStore()
const formRef = ref<FormInstance>()
const loading = ref(false)
const form = reactive({ old_password: '', new_password: '', confirm_password: '' })

const rules = computed<FormRules>(() => ({
  old_password: [{ required: true, message: t('auth.changePassword.current'), trigger: 'blur' }],
  new_password: [{ required: true, min: 8, message: t('auth.changePassword.newPassword'), trigger: 'blur' }],
  confirm_password: [
    {
      validator: (_rule, value: string, cb: (err?: Error) => void) =>
        value === form.new_password ? cb() : cb(new Error(t('auth.changePassword.mismatch'))),
      trigger: 'blur',
    },
  ],
}))

const maskedEmail = computed(() => maskEmail(auth.user?.email ?? ''))

async function submit() {
  if (!formRef.value) return
  const ok = await formRef.value.validate().catch(() => false)
  if (!ok) return
  const wasForced = !!auth.user?.must_change_password
  loading.value = true
  try {
    await auth.changePassword({ old_password: form.old_password, new_password: form.new_password })
    ElMessage.success(t('auth.changePassword.success'))
    formRef.value.resetFields()
    if (wasForced) router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('auth.changePassword.failed'))
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <section>
    <SectionHeader :title="t('profile.menu.security')" />

    <el-alert
      v-if="auth.user?.must_change_password"
      type="warning"
      :closable="false"
      show-icon
      :title="t('auth.changePassword.mustChange')"
      class="force-alert"
    />

    <div class="block">
      <h3 class="block-title">{{ t('profile.security.passwordTitle') }}</h3>
      <p class="hint">{{ t('profile.security.passwordHint') }}</p>
      <el-form ref="formRef" :model="form" :rules="rules" label-position="top" class="pwd-form" @submit.prevent="submit">
        <el-form-item :label="t('auth.changePassword.current')" prop="old_password">
          <el-input v-model="form.old_password" type="password" show-password autocomplete="current-password" />
        </el-form-item>
        <el-form-item :label="t('auth.changePassword.newPassword')" prop="new_password">
          <el-input v-model="form.new_password" type="password" show-password autocomplete="new-password" />
        </el-form-item>
        <el-form-item :label="t('auth.changePassword.confirm')" prop="confirm_password">
          <el-input v-model="form.confirm_password" type="password" show-password autocomplete="new-password" />
        </el-form-item>
        <el-button type="primary" native-type="submit" :loading="loading">
          {{ t('auth.changePassword.submit') }}
        </el-button>
      </el-form>
    </div>

    <div v-if="auth.user" class="block">
      <h3 class="block-title">{{ t('profile.security.emailTitle') }}</h3>
      <el-descriptions :column="1" border>
        <el-descriptions-item :label="t('profile.settings.email')">
          <span class="email">{{ maskedEmail }}</span>
          <el-tag size="small" effect="plain" :type="auth.user.email_verified ? 'success' : 'warning'">
            {{ auth.user.email_verified ? t('profile.settings.verified') : t('profile.settings.unverified') }}
          </el-tag>
          <span class="hint inline">{{ t('profile.security.emailChangeLater') }}</span>
        </el-descriptions-item>
      </el-descriptions>
    </div>
  </section>
</template>

<style scoped>
.force-alert {
  margin-bottom: var(--space-5);
}
.block {
  margin-bottom: var(--space-8);
}
.block-title {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
}
.hint {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
.hint.inline {
  display: inline;
  margin: 0 0 0 var(--space-2);
}
.pwd-form {
  max-width: 420px;
}
.email {
  margin-right: var(--space-2);
}
</style>
